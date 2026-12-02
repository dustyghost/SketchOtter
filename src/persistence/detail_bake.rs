//! A new directory per candidate; completion metadata is written last.
use crate::sculpt::{
    Mesh,
    detail_bake::{
        SampleStatus,
        normals::{NormalMap, Tangents},
    },
};
use image::ImageEncoder;
use std::{
    fs,
    io::{BufWriter, Write},
    path::Path,
};

pub fn export_normal_candidate(
    directory: &Path,
    target: &Mesh,
    map: &NormalMap,
    source_description: &str,
    cancel: &impl Fn() -> bool,
) -> Result<(), String> {
    map.options.validate()?;
    let size = map.options.capture.size;
    let count = size as usize * size as usize;
    if map.pixels.len() != count || map.status.len() != count || map.report.valid == 0 {
        return Err("Bake a candidate with valid samples before exporting".into());
    }
    let tangents = Tangents::new(target, cancel)?;
    if tangents.signature() != map.target_signature {
        return Err("The target differs from the baked reference; bake again before export".into());
    }
    if cancel() {
        return Err("Normal export cancelled".into());
    }
    // An existing directory, even an empty one, is never overwritten.
    fs::create_dir(directory).map_err(|e| format!("Choose a new export directory: {e}"))?;
    let result = (|| {
        let file = fs::File::create_new(directory.join("normal.png")).map_err(|e| e.to_string())?;
        image::codecs::png::PngEncoder::new(&file)
            .write_image(
                bytemuck::cast_slice(map.pixels.as_slice()),
                size,
                size,
                image::ExtendedColorType::Rgba16,
            )
            .map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        if cancel() {
            return Err("Normal export cancelled".into());
        }
        let validity: Vec<u8> = map.status.iter().map(|s| status_code(*s)).collect();
        let file =
            fs::File::create_new(directory.join("validity.png")).map_err(|e| e.to_string())?;
        image::codecs::png::PngEncoder::new(&file)
            .write_image(&validity, size, size, image::ExtendedColorType::L8)
            .map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        let mut obj = BufWriter::new(
            fs::File::create_new(directory.join("target.obj")).map_err(|e| e.to_string())?,
        );
        writeln!(
            obj,
            "# SketchOtter bake target: exact triangles and split normals"
        )
        .map_err(|e| e.to_string())?;
        // One vertex per face corner keeps hard edges and UV seams explicit.
        for (f, triangle) in target.triangles.iter().enumerate() {
            if f.is_multiple_of(1024) && cancel() {
                return Err("Normal export cancelled".into());
            }
            for (k, &v) in triangle.iter().enumerate() {
                let p = target.vertices[v];
                let n = tangents.shading.vertices[tangents.shading.triangles[f][k]].1;
                let uv = target.uv.corners[f][k];
                writeln!(
                    obj,
                    "v {} {} {}\nvt {} {}\nvn {} {} {}",
                    p.0, p.1, p.2, uv[0], uv[1], n.0, n.1, n.2
                )
                .map_err(|e| e.to_string())?;
            }
        }
        for &f in &tangents.faces {
            let [a, b, c] = [f * 3 + 1, f * 3 + 2, f * 3 + 3];
            writeln!(obj, "f {a}/{a}/{a} {b}/{b}/{b} {c}/{c}/{c}").map_err(|e| e.to_string())?;
        }
        obj.flush().map_err(|e| e.to_string())?;
        obj.get_ref().sync_all().map_err(|e| e.to_string())?;
        let report = &map.report;
        let metadata = serde_json::json!({
            "schema": "sketchotter.normal-bake.v1", "complete": true,
            "source": source_description,
            "normal": {"file":"normal.png", "encoding":"RGB UNORM16", "colour_space":"linear data; disable sRGB", "orientation":map.options.orientation.label(), "image_origin":"top-left", "alpha":"65535 for valid samples, zero otherwise; padding changes RGB only"},
            "target": {"file":"target.obj", "surface":"current triangulated target", "normals":"explicit split corner normals; import these normals without recalculation", "tangent_basis":"MikkTSpace 0.3.0", "interpolation":"unnormalized vertex T/B/N; B generated per vertex as sign * cross(N,T)", "uv":"authored UVs, single 0–1 tile", "subdivision":"none; do not subdivide or retriangulate this reference"},
            "projection": {"inward":map.options.capture.inward,"outward":map.options.capture.outward,"units":"model units", "direction":"interpolated target display normal", "source_normals":"geometric face normals"},
            "size":size, "padding_pixels":map.options.padding,"padded_texels":map.padded,
            "sampling":"one pixel-centre sample; no antialiasing",
            "validity":{"file":"validity.png","codes":{"uncovered":0,"valid":255,"missed":32,"opposed":64,"ambiguous":96,"overlapping_uv":128,"invalid_direction":160}},
            "report":{"valid":report.valid,"uncovered":report.uncovered,"missed":report.missed,"opposed":report.opposed,"ambiguous":report.ambiguous,"overlapping_uv":report.overlapping_uv,"invalid_direction":report.invalid_direction,"height_range_model_units":report.height_range,"max_encode_decode_normal_vector_error":map.max_normal_error},
            "limits":"Candidate export, not independent renderer acceptance; geometry and silhouette remain unchanged."
        });
        if cancel() {
            return Err("Normal export cancelled".into());
        }
        let mut file =
            fs::File::create_new(directory.join("bake.json")).map_err(|e| e.to_string())?;
        file.write_all(&serde_json::to_vec_pretty(&metadata).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        fs::File::open(directory)
            .and_then(|f| f.sync_all())
            .map_err(|e| e.to_string())?;
        Ok(())
    })();
    if result.is_err() {
        for file in ["normal.png", "validity.png", "target.obj", "bake.json"] {
            let _ = fs::remove_file(directory.join(file));
        }
        let _ = fs::remove_dir(directory);
    }
    result
}
pub(crate) fn status_code(status: SampleStatus) -> u8 {
    match status {
        SampleStatus::Uncovered => 0,
        SampleStatus::Valid => 255,
        SampleStatus::Missed => 32,
        SampleStatus::Opposed => 64,
        SampleStatus::Ambiguous => 96,
        SampleStatus::OverlappingUv => 128,
        SampleStatus::InvalidDirection => 160,
    }
}

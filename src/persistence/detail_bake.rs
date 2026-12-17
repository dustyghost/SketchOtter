//! A new directory per candidate; completion metadata is written last.
use crate::sculpt::{
    Mesh,
    detail_bake::normals::{NormalMap, Tangents},
};
use image::ImageEncoder;
use std::{
    fs,
    io::{BufWriter, Write},
    path::Path,
};

pub(crate) const EXPORT_FILES: [&str; 12] = [
    "normal.png",
    "validity.png",
    "target.obj",
    "bake.json",
    "height.png",
    "displacement.exr",
    "reference.obj",
    "displaced-preview.obj",
    "cage.obj",
    "ambient-occlusion.png",
    "curvature.exr",
    "thickness.exr",
];

pub fn export_normal_candidate(
    directory: &Path,
    target: &Mesh,
    map: &NormalMap,
    source_description: &str,
    cancel: &impl Fn() -> bool,
) -> Result<(), String> {
    export_candidate(
        directory,
        target,
        map,
        crate::sculpt::detail_bake::displacement::Settings::default(),
        source_description,
        cancel,
    )
}
pub fn export_candidate(
    directory: &Path,
    target: &Mesh,
    map: &NormalMap,
    settings: crate::sculpt::detail_bake::displacement::Settings,
    source_description: &str,
    cancel: &impl Fn() -> bool,
) -> Result<(), String> {
    settings.validate()?;
    map.options.validate()?;
    let size = map.options.capture.size;
    let count = size as usize * size as usize;
    if map.pixels.len() != count
        || map.status.len() != count
        || map.heights.len() != count
        || map
            .ambient
            .as_ref()
            .is_some_and(|a| a.pixels.len() != (a.size as usize).pow(2))
        || map.report.valid == 0
    {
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
        let validity: Vec<u8> = map.status.iter().map(|s| s.code()).collect();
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
        let height_file = if settings.precision
            == crate::sculpt::detail_bake::displacement::Precision::Integer16
        {
            "height.png"
        } else {
            "displacement.exr"
        };
        let height_error = write_height(&directory.join(height_file), map, settings)?;
        if cancel() {
            return Err("Displacement export cancelled".into());
        }
        let reference = write_reference(directory, target, map, settings, cancel)?;
        if let Some(positions) = &map.cage_positions {
            let mut cage = BufWriter::new(
                fs::File::create_new(directory.join("cage.obj")).map_err(|e| e.to_string())?,
            );
            for (i, p) in positions.iter().enumerate() {
                if i.is_multiple_of(1024) && cancel() {
                    return Err("Cage export cancelled".into());
                }
                writeln!(cage, "v {} {} {}", p.0, p.1, p.2).map_err(|e| e.to_string())?;
            }
            for t in &target.triangles {
                writeln!(cage, "f {} {} {}", t[0] + 1, t[1] + 1, t[2] + 1)
                    .map_err(|e| e.to_string())?;
            }
            cage.flush().map_err(|e| e.to_string())?;
            cage.get_ref().sync_all().map_err(|e| e.to_string())?;
        }
        let ambient = if let Some(ambient) = &map.ambient {
            let file = fs::File::create_new(directory.join("ambient-occlusion.png"))
                .map_err(|e| e.to_string())?;
            image::codecs::png::PngEncoder::new(&file)
                .write_image(
                    bytemuck::cast_slice(&ambient.pixels),
                    ambient.size,
                    ambient.size,
                    image::ExtendedColorType::L16,
                )
                .map_err(|e| e.to_string())?;
            file.sync_all().map_err(|e| e.to_string())?;
            Some(serde_json::json!({
                "file": "ambient-occlusion.png", "size": ambient.size, "encoding": "grayscale UNORM16",
                "colour_space": "linear data; disable sRGB", "image_origin": "top-left",
                "meaning": "cosine-weighted ambient visibility; 1 open, 0 fully occluded; indirect lighting only",
                "distance": ambient.settings.distance, "distance_units": "model units",
                "rays_per_subpixel": ambient.settings.samples, "include_other_models": ambient.settings.include_others,
                "occluder_models": ambient.other_meshes,
                "uncovered_or_invalid": "1 if not padded; consult validity.png",
                "padding": "copy visibility into uncovered neighbours only; never conceal invalid captures",
            }))
        } else {
            None
        };
        if map.curvature.is_some() || map.thickness.is_some() {
            use crate::sculpt::texture::baked::{self, Selection};
            for image in baked::images(
                map,
                settings,
                "Target",
                source_description,
                Selection {
                    normal: false,
                    displacement: false,
                    ambient_occlusion: false,
                    curvature: true,
                    thickness: true,
                },
            )? {
                let file = format!(
                    "{}.exr",
                    image.baked.as_ref().unwrap().kind.label().to_lowercase()
                );
                super::texture::save(&directory.join(file), &image)?;
                if cancel() {
                    return Err("Mask export cancelled".into());
                }
            }
        }
        let report = &map.report;
        let mut metadata = serde_json::json!({
            "schema": "sketchotter.detail-bake.v2", "complete": true,
            "source": source_description,
            "normal": {"file":"normal.png", "encoding":"RGB UNORM16", "colour_space":"linear data; disable sRGB", "orientation":map.options.orientation.label(), "image_origin":"top-left", "alpha":"65535 for valid samples, zero otherwise; padding changes RGB only"},
            "target": {"file":"target.obj", "surface":"current triangulated target", "normals":"explicit split corner normals; import these normals without recalculation", "tangent_basis":"MikkTSpace 0.3.0", "interpolation":"unnormalized vertex T/B/N; B generated per vertex as sign * cross(N,T)", "uv":"authored UVs, single 0–1 tile", "subdivision":"none; do not subdivide or retriangulate this reference"},
            "projection": {"inward":map.options.capture.inward,"outward":map.options.capture.outward,"units":"model units", "direction":"interpolated welded angle-weighted target normal", "source_normals":map.options.source_normals.label(),"cage":if map.cage_positions.is_some() {serde_json::json!({"file":"cage.obj","topology":"exact target vertex order and triangles","outward":"per-sample distance to the barycentrically interpolated cage; uniform outward control is ignored","height":"signed normal component along the welded reference normal; lateral changes are not represented"})} else {serde_json::Value::Null}},
            "displacement":{"file":height_file,"precision":settings.precision.label(),"encoding":if settings.precision==crate::sculpt::detail_bake::displacement::Precision::Integer16 {serde_json::json!({"equation":"distance = (sample - midlevel) * scale","midlevel":settings.encoding.midlevel,"scale":settings.encoding.scale})} else {serde_json::json!({"equation":"distance = sample","midlevel":0.,"scale":1.})},"units":"model units","sign":"positive outward","max_quantization_error":height_error,"colour_space":"linear data; disable sRGB","channel":"R (EXR RGB channels are identical)","image_origin":"top-left","reference":reference},
            "map_combination":"Normal and bump/displacement encode the full detail; use separately. The normal map is not a residual after displacement.",
            "size":size, "padding_pixels":map.options.padding,"padded_texels":map.padded,
            "sampling":{"grid_per_pixel":map.options.antialiasing,"samples_per_pixel":map.options.antialiasing*map.options.antialiasing,"aggregation":"average valid covered subpixels; any failed covered subpixel invalidates the texel; distinct charts are not mixed","source_normals":map.options.source_normals.label()},
            "validity":{"file":"validity.png","codes":{"uncovered":0,"valid":255,"missed":32,"opposed":64,"ambiguous":96,"overlapping_uv":128,"invalid_direction":160}},
            "report":{"valid":report.valid,"uncovered":report.uncovered,"missed":report.missed,"opposed":report.opposed,"ambiguous":report.ambiguous,"overlapping_uv":report.overlapping_uv,"invalid_direction":report.invalid_direction,"height_range_model_units":report.height_range,"max_encode_decode_normal_vector_error":map.max_normal_error},
            "limits":"Normal/bump change shading only; displacement uses the explicit triangulated reference and changes geometry. Preview OBJ is diagnostic; invalid/folded triangles retain the original reference positions."
        });
        if let Some(values) = &map.curvature {
            metadata["curvature"] = serde_json::json!({"file":"curvature.exr","size":values.size,"units":"inverse model units","meaning":"signed cotangent mean curvature; positive convex with outward winding","alpha":"1 valid;0 unavailable"});
        }
        if let Some(values) = &map.thickness {
            metadata["thickness"] = serde_json::json!({"file":"thickness.exr","size":values.size,"units":"model units","meaning":"nearest exit distance along inward geometric source normal; closed source required","alpha":"1 valid;0 unavailable"});
        }
        if let Some(ambient) = ambient {
            metadata["ambient_occlusion"] = ambient;
        }
        if cancel() {
            return Err("Normal export cancelled".into());
        }
        let mut file =
            fs::File::create_new(directory.join("bake.json")).map_err(|e| e.to_string())?;
        file.write_all(&serde_json::to_vec_pretty(&metadata).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        #[cfg(unix)]
        fs::File::open(directory)
            .and_then(|f| f.sync_all())
            .map_err(|e| e.to_string())?;
        Ok(())
    })();
    if result.is_err() {
        for file in EXPORT_FILES {
            let _ = fs::remove_file(directory.join(file));
        }
        let _ = fs::remove_dir(directory);
    }
    result
}

fn write_height(
    path: &Path,
    map: &NormalMap,
    settings: crate::sculpt::detail_bake::displacement::Settings,
) -> Result<f32, String> {
    use crate::sculpt::detail_bake::displacement::Precision;
    use exr::prelude::*;
    let size = map.options.capture.size as usize;
    let mut error = 0f32;
    for &h in &map.heights {
        error = error.max((settings.quantize(h)? - h).abs());
    }
    let file = fs::File::create_new(path).map_err(|e| e.to_string())?;
    match settings.precision {
        Precision::Half => Image::from_channels(
            (size, size),
            SpecificChannels::rgb(|p: Vec2<usize>| {
                let h = f16::from_f32(map.heights[p.y() * size + p.x()]);
                (h, h, h)
            }),
        )
        .write()
        .non_parallel()
        .to_unbuffered(&file)
        .map_err(|e| e.to_string())?,
        Precision::Full => Image::from_channels(
            (size, size),
            SpecificChannels::rgb(|p: Vec2<usize>| {
                let h = map.heights[p.y() * size + p.x()];
                (h, h, h)
            }),
        )
        .write()
        .non_parallel()
        .to_unbuffered(&file)
        .map_err(|e| e.to_string())?,
        Precision::Integer16 => {
            let pixels: Vec<u16> = map
                .heights
                .iter()
                .map(|&h| {
                    settings
                        .encoding
                        .encode(h)
                        .map(|v| (v * 65535.).round() as u16)
                })
                .collect::<std::result::Result<_, _>>()?;
            image::codecs::png::PngEncoder::new(&file)
                .write_image(
                    bytemuck::cast_slice(&pixels),
                    size as u32,
                    size as u32,
                    image::ExtendedColorType::L16,
                )
                .map_err(|e| e.to_string())?;
        }
    }
    file.sync_all().map_err(|e| e.to_string())?;
    Ok(error)
}
fn write_reference(
    directory: &Path,
    target: &Mesh,
    map: &NormalMap,
    settings: crate::sculpt::detail_bake::displacement::Settings,
    cancel: &impl Fn() -> bool,
) -> Result<serde_json::Value, String> {
    let reference = crate::sculpt::detail_bake::displacement::Reconstruction::new(
        target, map, settings, cancel,
    )?;
    for displaced in [false, true] {
        let file = fs::File::create_new(directory.join(if displaced {
            "displaced-preview.obj"
        } else {
            "reference.obj"
        }))
        .map_err(|e| e.to_string())?;
        let mut obj = BufWriter::new(file);
        for (i, v) in reference.vertices.iter().enumerate() {
            if i.is_multiple_of(1024) && cancel() {
                return Err("Displacement export cancelled".into());
            }
            let p = if displaced && v.valid {
                v.position + v.normal * v.height
            } else {
                v.position
            };
            writeln!(
                obj,
                "v {} {} {}\nvt {} {}\nvn {} {} {}",
                p.0, p.1, p.2, v.uv[0], v.uv[1], v.normal.0, v.normal.1, v.normal.2
            )
            .map_err(|e| e.to_string())?;
        }
        for (i, triangle) in reference.vertices.as_chunks::<3>().0.iter().enumerate() {
            let a = i * 3 + 1;
            let b = a + 1;
            let c = a + 2;
            writeln!(
                obj,
                "g {}\nf {a}/{a}/{a} {b}/{b}/{b} {c}/{c}/{c}",
                if triangle.iter().all(|v| v.valid) {
                    "reconstructed"
                } else {
                    "invalid_kept_original"
                }
            )
            .map_err(|e| e.to_string())?;
        }
        obj.flush().map_err(|e| e.to_string())?;
        obj.get_ref().sync_all().map_err(|e| e.to_string())?;
    }
    Ok(
        serde_json::json!({"file":"reference.obj","reconstructed_preview":"displaced-preview.obj","evaluation":"linear barycentric interpolation of current target triangles; no Catmull-Clark subdivision", "direction":"normalized barycentric interpolation of welded angle-weighted target vertex normals", "refinement_per_edge":reference.refinement,"requested_refinement":settings.refinement,"triangles":reference.vertices.len()/3,"invalid_triangles_kept_original":reference.vertices.as_chunks::<3>().0.iter().filter(|t|t.iter().any(|v|!v.valid)).count(),"receiving_settings":"Use explicit reference normals for displacement direction; do not subdivide or recalculate the reference normals before displacement. Recalculate shading normals after displacement."}),
    )
}

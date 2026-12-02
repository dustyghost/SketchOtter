//! MikkTSpace normal candidates. Nothing here modifies authored textures.
//! The inverse uses interpolated, unnormalized T/B/N, as specified in
//! https://github.com/mmikk/MikkTSpace/blob/master/mikktspace.h .
use super::*;
use crate::sculpt::SurfaceShading;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NormalOrientation {
    #[default]
    OpenGl,
    DirectX,
}
impl NormalOrientation {
    pub fn label(self) -> &'static str {
        match self {
            Self::OpenGl => "OpenGL (+Y)",
            Self::DirectX => "DirectX (−Y)",
        }
    }
    fn sign(self) -> f32 {
        if self == Self::OpenGl { 1. } else { -1. }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NormalBakeOptions {
    pub capture: DetailBakeOptions,
    pub orientation: NormalOrientation,
    pub padding: u32,
}
impl Default for NormalBakeOptions {
    fn default() -> Self {
        Self {
            capture: DetailBakeOptions {
                size: 256,
                inward: 0.1,
                outward: 0.1,
            },
            orientation: NormalOrientation::OpenGl,
            padding: 4,
        }
    }
}
impl NormalBakeOptions {
    pub fn validate(self) -> Result<(), String> {
        self.capture.validate()?;
        // Bound candidate + raw capture + review images on the supported laptop.
        if self.capture.size > 1024 || self.padding > 32 {
            return Err(
                "Normal review supports up to 1024 pixels and 0–32 pixels of padding".into(),
            );
        }
        Ok(())
    }
}

pub struct NormalMap {
    pub(crate) target_signature: u64,
    pub options: NormalBakeOptions,
    /// Linear RGB, 16-bit UNORM. Invalid texels are neutral with alpha zero;
    /// padding copies RGB only and never changes validity or alpha.
    pub pixels: Vec<[u16; 4]>,
    pub status: Vec<SampleStatus>,
    pub report: DetailBakeReport,
    pub padded: usize,
    /// Padding support is separate from the raw hit validity.
    pub(crate) padding_mask: Vec<bool>,
    /// Maximum world-normal vector error after 16-bit encode/decode.
    pub max_normal_error: f32,
    /// Target and reconstructed model-space normals for UV lighting inspection.
    pub(crate) review: Vec<[Vec3; 2]>,
}

pub(crate) struct Tangents<'a> {
    pub mesh: &'a Mesh,
    pub shading: SurfaceShading,
    pub faces: Vec<usize>,
    pub corners: Vec<[[f32; 4]; 3]>,
}
impl mikktspace::Geometry for Tangents<'_> {
    fn num_faces(&self) -> usize {
        self.faces.len()
    }
    fn num_vertices_of_face(&self, _: usize) -> usize {
        3
    }
    fn position(&self, face: usize, vert: usize) -> [f32; 3] {
        let p = self.mesh.vertices[self.mesh.triangles[self.faces[face]][vert]];
        [p.0, p.1, p.2]
    }
    fn normal(&self, face: usize, vert: usize) -> [f32; 3] {
        let n = self.shading.vertices[self.shading.triangles[self.faces[face]][vert]].1;
        [n.0, n.1, n.2]
    }
    fn tex_coord(&self, face: usize, vert: usize) -> [f32; 2] {
        self.mesh.uv.corners[self.faces[face]][vert]
    }
    fn set_tangent_encoded(&mut self, tangent: [f32; 4], face: usize, vert: usize) {
        self.corners[self.faces[face]][vert] = tangent;
    }
}
impl<'a> Tangents<'a> {
    pub fn signature(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        for &f in &self.faces {
            self.mesh.triangles[f].hash(&mut hash);
            for k in 0..3 {
                let p = self.mesh.vertices[self.mesh.triangles[f][k]];
                let n = self.shading.vertices[self.shading.triangles[f][k]].1;
                [p.0, p.1, p.2, n.0, n.1, n.2]
                    .map(f32::to_bits)
                    .hash(&mut hash);
                self.mesh.uv.corners[f][k].map(f32::to_bits).hash(&mut hash);
            }
        }
        hash.finish()
    }
    pub fn new(mesh: &'a Mesh, cancel: &impl Fn() -> bool) -> Result<Self, String> {
        if cancel() {
            return Err("Normal bake cancelled".into());
        }
        mesh.validate()?;
        if !mesh.uv.current(mesh) {
            return Err("Unwrap the target before baking details".into());
        }
        let faces: Vec<_> = (0..mesh.triangles.len())
            .filter(|&f| mesh.face_visible(f) && mesh.uv.mapped(f))
            .collect();
        // MikkTSpace has no cancellation callback. Keep its single stage bounded.
        if mesh.triangles.len() > 100_000 {
            return Err("Normal review supports targets up to 100,000 triangles".into());
        }
        for &f in &faces {
            let uv = mesh.uv.corners[f];
            if crate::sculpt::uv::area(uv).abs() < 1e-12
                || uv.iter().flatten().any(|v| !(0. ..=1.).contains(v))
            {
                return Err(
                    "Normal baking needs nondegenerate target UVs inside one 0–1 tile".into(),
                );
            }
        }
        let mut result = Self {
            mesh,
            shading: mesh.surface_shading(),
            faces,
            corners: vec![[[0.; 4]; 3]; mesh.triangles.len()],
        };
        if !mikktspace::generate_tangents(&mut result) {
            return Err("Cannot generate target tangents".into());
        }
        if cancel() {
            return Err("Normal bake cancelled".into());
        }
        Ok(result)
    }
    fn basis(&self, face: usize, weights: [f32; 3]) -> [Vec3; 3] {
        let mut result = [Vec3::default(); 3];
        for (k, w) in weights.into_iter().enumerate() {
            let n = self.shading.vertices[self.shading.triangles[face][k]].1;
            let [x, y, z, sign] = self.corners[face][k];
            let t = Vec3(x, y, z);
            result[0] = result[0] + t * w;
            result[1] = result[1] + n.cross(t) * (sign * w);
            result[2] = result[2] + n * w;
        }
        result
    }
}

impl Mesh {
    pub fn bake_normal_map(
        &self,
        source: &Mesh,
        options: NormalBakeOptions,
        cancel: &impl Fn() -> bool,
        progress: &impl Fn(f32),
    ) -> Result<NormalMap, String> {
        options.validate()?;
        let tangents = Tangents::new(self, cancel)?;
        let count = options.capture.size as usize * options.capture.size as usize;
        let mut pixels = vec![[32768, 32768, 65535, 0]; count];
        let mut review = vec![[Vec3::default(); 2]; count];
        let mut max_error = 0f32;
        let captured = self.capture_detail_map(
            source,
            options.capture,
            cancel,
            &|p| progress(p * 0.9),
            &mut |index, face, weights, sample| {
                let [t, b, n] = tangents.basis(face, weights);
                let determinant = t.dot(b.cross(n));
                if !determinant.is_finite() || determinant.abs() < 1e-8 {
                    sample.status = SampleStatus::InvalidDirection;
                    return;
                }
                let source = sample.source_normal;
                let local = Vec3(
                    source.dot(b.cross(n)),
                    source.dot(n.cross(t)),
                    source.dot(t.cross(b)),
                ) * determinant.signum();
                let local = local.norm();
                let encoded = [local.0, local.1 * options.orientation.sign(), local.2]
                    .map(|v| ((v * 0.5 + 0.5).clamp(0., 1.) * 65535.).round() as u16);
                pixels[index] = [encoded[0], encoded[1], encoded[2], 65535];
                let decoded = encoded.map(|v| v as f32 / 65535. * 2. - 1.);
                let reconstructed = (t * decoded[0]
                    + b * (decoded[1] * options.orientation.sign())
                    + n * decoded[2])
                    .norm();
                max_error = max_error.max((reconstructed - source).len());
                review[index] = [n.norm(), reconstructed];
            },
        )?;
        let report = captured.report();
        let status: Vec<_> = captured.samples.into_iter().map(|s| s.status).collect();
        // Later UV overlap owners can invalidate a previously written pixel.
        for (i, status) in status.iter().enumerate() {
            if *status != SampleStatus::Valid {
                pixels[i] = [32768, 32768, 65535, 0];
                review[i] = [Vec3::default(); 2];
            }
        }
        let (padded, padding_mask) = pad(
            &mut pixels,
            &status,
            options.capture.size as usize,
            options.padding,
            cancel,
        )?;
        progress(1.);
        Ok(NormalMap {
            target_signature: tangents.signature(),
            options,
            pixels,
            status,
            report,
            padded,
            padding_mask,
            max_normal_error: max_error,
            review,
        })
    }
}

fn pad(
    pixels: &mut [[u16; 4]],
    status: &[SampleStatus],
    size: usize,
    steps: u32,
    cancel: &impl Fn() -> bool,
) -> Result<(usize, Vec<bool>), String> {
    let mut filled: Vec<bool> = status.iter().map(|s| *s == SampleStatus::Valid).collect();
    let mut frontier: Vec<usize> = filled
        .iter()
        .enumerate()
        .filter_map(|(i, &v)| v.then_some(i))
        .collect();
    let mut padded = 0;
    for _ in 0..steps {
        if cancel() {
            return Err("Normal bake cancelled".into());
        }
        let mut next = Vec::new();
        for (work, &i) in frontier.iter().enumerate() {
            if work.is_multiple_of(1024) && cancel() {
                return Err("Normal bake cancelled".into());
            }
            let x = i % size;
            let y = i / size;
            for j in [
                x.checked_sub(1).map(|_| i - 1),
                (x + 1 < size).then_some(i + 1),
                y.checked_sub(1).map(|_| i - size),
                (y + 1 < size).then_some(i + size),
            ]
            .into_iter()
            .flatten()
            {
                // Never cover a ray miss, ambiguity, opposed sheet or overlap.
                if !filled[j] && status[j] == SampleStatus::Uncovered {
                    filled[j] = true;
                    pixels[j] = [pixels[i][0], pixels[i][1], pixels[i][2], 0];
                    next.push(j);
                    padded += 1;
                }
            }
        }
        frontier = next;
    }
    if cancel() {
        return Err("Normal bake cancelled".into());
    }
    for (i, value) in filled.iter_mut().enumerate() {
        if status[i] == SampleStatus::Valid {
            *value = false;
        }
    }
    Ok((padded, filled))
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests;

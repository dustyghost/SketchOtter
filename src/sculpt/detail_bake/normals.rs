//! MikkTSpace normal candidates. Nothing here modifies authored textures.
//! The inverse uses interpolated, unnormalized T/B/N, as specified in
//! https://github.com/mmikk/MikkTSpace/blob/master/mikktspace.h .
use super::*;
use crate::sculpt::SurfaceShading;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SourceNormals {
    Geometric,
    #[default]
    Smooth,
}
impl SourceNormals {
    pub fn label(self) -> &'static str {
        match self {
            Self::Geometric => "Geometric source faces",
            Self::Smooth => "Smooth source — respect hard edges",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct NormalBakeOptions {
    pub capture: DetailBakeOptions,
    pub orientation: NormalOrientation,
    pub padding: u32,
    pub antialiasing: u32,
    pub source_normals: SourceNormals,
    pub ambient: ambient::Settings,
    pub masks: super::scalar_maps::Settings,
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
            antialiasing: 1,
            source_normals: SourceNormals::Smooth,
            ambient: Default::default(),
            masks: Default::default(),
        }
    }
}
impl NormalBakeOptions {
    pub(crate) fn working_bytes(
        self,
        target_vertices: usize,
        target_triangles: usize,
        source_vertices: usize,
        source_triangles: usize,
    ) -> usize {
        // Conservative peak: 22 bytes of accumulators, 8 bytes of output,
        // one-byte capture statuses, allocator/padding/export headroom. Review
        // normals are capped separately; geometry estimates remain unchanged.
        let source_stride = if self.source_normals == SourceNormals::Smooth {
            224
        } else {
            96
        };
        self.masks
            .working_bytes(source_vertices, source_triangles)
            .saturating_add(source_triangles.saturating_mul(source_stride))
            .saturating_add(source_vertices.saturating_mul(24))
            .saturating_add(target_triangles.saturating_mul(160))
            .saturating_add(target_vertices.saturating_mul(32))
            .saturating_add(
                (self.capture.size as usize)
                    .saturating_pow(2)
                    .saturating_mul(40),
            )
            .saturating_add(
                (self.capture.size.min(1024) as usize)
                    .pow(2)
                    .saturating_mul(24),
            )
    }
    pub(crate) fn require_budget(self, target: &Mesh, source: &Mesh) -> Result<(), String> {
        let bytes = self.working_bytes(
            target.vertices.len(),
            target.triangles.len(),
            source.vertices.len(),
            source.triangles.len(),
        );
        if bytes > 768 * 1024 * 1024 {
            return Err(format!(
                "Bake working memory is estimated at {} MiB; reduce resolution, use a lighter source, or choose geometric source normals (768 MiB review budget)",
                bytes / (1024 * 1024)
            ));
        }
        Ok(())
    }
    pub fn validate(self) -> Result<(), String> {
        self.capture.validate()?;
        self.ambient.validate(self.capture.size)?;
        self.masks.validate()?;
        // Bound candidate + raw capture + review images on the supported laptop.
        if self.padding > 32 || ![1, 2].contains(&self.antialiasing) {
            return Err(
                "Bake supports up to 4096 pixels, 0–32 pixels of padding and 1×1 or 2×2 antialiasing".into(),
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
    /// Signed model-unit displacement along the reference normal.
    pub heights: Vec<f32>,
    pub ambient: Option<ambient::AmbientMap>,
    pub curvature: Option<super::scalar_maps::ScalarMap>,
    pub thickness: Option<super::scalar_maps::ScalarMap>,
    pub(crate) cage_positions: Option<Vec<Vec3>>,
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
impl NormalMap {
    pub(crate) fn review_size(&self) -> usize {
        self.options.capture.size.min(1024) as usize
    }
    /// Nearest centre sample, shared by UV lighting and GPU review. Full-size
    /// pixels, heights and validity remain authoritative for export and picking.
    pub(crate) fn review_index(&self, index: usize) -> usize {
        review_index(
            self.options.capture.size as usize,
            self.review_size(),
            index,
        )
    }
}
fn review_index(size: usize, preview: usize, index: usize) -> usize {
    let x = index % preview;
    let y = index / preview;
    ((2 * y + 1) * size / (2 * preview)) * size + (2 * x + 1) * size / (2 * preview)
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
        self.bake_normal_map_with_cage(source, None, options, cancel, progress)
    }
    pub fn bake_normal_map_with_cage(
        &self,
        source: &Mesh,
        cage: Option<&Mesh>,
        options: NormalBakeOptions,
        cancel: &impl Fn() -> bool,
        progress: &impl Fn(f32),
    ) -> Result<NormalMap, String> {
        self.bake_detail_bundle(source, cage, &[], options, cancel, progress)
    }

    pub(crate) fn bake_detail_bundle(
        &self,
        source: &Mesh,
        cage: Option<&Mesh>,
        occluders: &[Mesh],
        mut options: NormalBakeOptions,
        cancel: &impl Fn() -> bool,
        progress: &dyn Fn(f32),
    ) -> Result<NormalMap, String> {
        if options.ambient.enabled
            && options.ambient.resolved_size(options.capture.size) != options.capture.size
        {
            options.validate()?;
            let original = options;
            let mut normal_options = options;
            normal_options.ambient.enabled = false;
            let mut ao_estimate = options;
            ao_estimate.masks = Default::default();
            ao_estimate.capture.size = options.ambient.resolved_size(options.capture.size);
            let peak = normal_options
                .working_bytes(
                    self.vertices.len(),
                    self.triangles.len(),
                    source.vertices.len(),
                    source.triangles.len(),
                )
                .saturating_add(ao_estimate.working_bytes(
                    self.vertices.len(),
                    self.triangles.len(),
                    source.vertices.len(),
                    source.triangles.len(),
                ));
            let peak = peak.saturating_add(
                occluders
                    .iter()
                    .map(|mesh| {
                        mesh.vertices
                            .len()
                            .saturating_mul(64)
                            .saturating_add(mesh.triangles.len().saturating_mul(128))
                    })
                    .sum::<usize>(),
            );
            if peak > 768 * 1024 * 1024 {
                return Err("Combined normal and AO passes exceed the768MiB budget. Reduce AO or normal resolution.".into());
            }
            let mut normal =
                self.bake_detail_bundle(source, cage, &[], normal_options, cancel, &|p| {
                    progress(p * 0.65)
                })?;
            let mut ao_options = options;
            ao_options.capture.size = options.ambient.resolved_size(options.capture.size);
            ao_options.masks = Default::default();
            ao_options.ambient.resolution = ao_options.capture.size;
            let ao =
                self.bake_detail_bundle(source, cage, occluders, ao_options, cancel, &|p| {
                    progress(0.65 + p * 0.35)
                })?;
            normal.ambient = ao.ambient;
            normal.options = NormalBakeOptions {
                capture: normal.options.capture,
                ..original
            };
            return Ok(normal);
        }
        self.validate()?;
        source.validate()?;
        if let Some(cage) = cage {
            options.capture.outward = validate_cage(self, cage)?;
        }
        options.validate()?;
        options.require_budget(self, source)?;
        let settings = options.ambient;
        let settings = settings.enabled.then_some(settings);
        let occluders = occluders
            .iter()
            .filter(|_| settings.is_some_and(|s| s.include_others))
            .collect::<Vec<_>>();
        let base_bytes = options.working_bytes(
            self.vertices.len(),
            self.triangles.len(),
            source.vertices.len(),
            source.triangles.len(),
        );
        let other_bytes = occluders.iter().fold(0usize, |n, mesh| {
            n.saturating_add(
                mesh.vertices
                    .len()
                    .saturating_mul(64)
                    .saturating_add(mesh.triangles.len().saturating_mul(128)),
            )
        });
        let ao_bytes = if settings.is_some() {
            (options.capture.size as usize).pow(2) * 6
        } else {
            0
        };
        if base_bytes
            .saturating_add(other_bytes)
            .saturating_add(ao_bytes)
            > 768 * 1024 * 1024
        {
            return Err("The detail bake exceeds the 768 MiB budget with ambient occlusion. Reduce resolution or exclude other models.".into());
        }
        let others = occluders
            .into_iter()
            .filter(|mesh| {
                mesh.triangles
                    .iter()
                    .enumerate()
                    .any(|(f, _)| mesh.face_visible(f))
            })
            .map(|mesh| {
                mesh.validate()?;
                Surface::new(mesh, cancel)
            })
            .collect::<Result<Vec<_>, String>>()?;
        let mut sampler = settings.map(ambient::Sampler::new);
        let tangents = Tangents::new(self, cancel)?;
        let source_shading =
            (options.source_normals == SourceNormals::Smooth).then(|| source.surface_shading());
        let size = options.capture.size as usize;
        let count = size * size;
        let mut sums = vec![Vec3::default(); count];
        let mut heights = vec![0.; count];
        let mut counts = vec![0u8; count];
        let mut visibility = settings.map(|_| vec![0.; count]);
        let mut owners = vec![u32::MAX; count];
        let mut status = vec![SampleStatus::Uncovered; count];
        let passes = options.antialiasing * options.antialiasing;
        let mut work = 250_000_000;
        for pass in 0..passes {
            let n = options.antialiasing;
            let offset = [
                ((pass % n) as f64 + 0.5) / n as f64,
                ((pass / n) as f64 + 0.5) / n as f64,
            ];
            let captured = self.capture_detail_map_at(
                source,
                options.capture,
                cancel,
                &|p| progress((pass as f32 + p) / passes as f32 * 0.9),
                Capture {
                    offset,
                    work: &mut work,
                    cage,
                },
                &mut |index, face, weights, source_hit, sample, surface| {
                    if owners[index] != u32::MAX && owners[index] as usize != face {
                        let old = owners[index] as usize;
                        let shared = self.triangles[old]
                            .iter()
                            .filter(|v| self.triangles[face].contains(v))
                            .count();
                        let same_chart = self.triangles[old].iter().enumerate().all(|(k, v)| {
                            self.triangles[face]
                                .iter()
                                .position(|other| other == v)
                                .is_none_or(|j| self.uv.corners[old][k] == self.uv.corners[face][j])
                        });
                        if shared < 2
                            || !same_chart
                            || tangents.corners[old][0][3] != tangents.corners[face][0][3]
                        {
                            sample.status = SampleStatus::Ambiguous;
                            return Ok(());
                        }
                    }
                    let [t, b, n] = tangents.basis(face, weights);
                    let determinant = t.dot(b.cross(n));
                    if !determinant.is_finite() || determinant.abs() < 1e-8 {
                        sample.status = SampleStatus::InvalidDirection;
                        return Ok(());
                    }
                    let source_normal =
                        source_shading
                            .as_ref()
                            .map_or(sample.source_normal, |shading| {
                                (0..3)
                                    .fold(Vec3::default(), |v, k| {
                                        v + shading.vertices[shading.triangles[source_hit.face][k]]
                                            .1
                                            * source_hit.weights[k]
                                    })
                                    .norm()
                            });
                    if source_normal.len() < 0.5 {
                        sample.status = SampleStatus::InvalidDirection;
                        return Ok(());
                    }
                    let local = (Vec3(
                        source_normal.dot(b.cross(n)),
                        source_normal.dot(n.cross(t)),
                        source_normal.dot(t.cross(b)),
                    ) * determinant.signum())
                    .norm();
                    if let (Some(sampler), Some(visibility)) = (&mut sampler, &mut visibility) {
                        visibility[index] +=
                            sampler.visibility(source, surface, &others, source_hit, cancel)?;
                    }
                    sums[index] = sums[index] + local;
                    heights[index] += sample.height;
                    counts[index] += 1;
                    if owners[index] == u32::MAX {
                        owners[index] = face as u32;
                    }
                    Ok(())
                },
            )?;
            for (i, sample) in captured.into_iter().enumerate() {
                if i.is_multiple_of(1024) && cancel() {
                    return Err("Detail bake cancelled".into());
                }
                if sample == SampleStatus::Uncovered {
                    continue;
                }
                if status[i] == SampleStatus::Uncovered || rank(sample) > rank(status[i]) {
                    status[i] = sample;
                }
            }
        }
        let mut pixels = vec![[32768, 32768, 65535, 0]; count];
        let review_size = size.min(1024);
        let mut review = vec![[Vec3::default(); 2]; review_size * review_size];
        let mut report = DetailBakeReport::default();
        let mut max_error = 0f32;
        let mut ambient_pixels = settings.map(|_| vec![u16::MAX; count]);
        for i in 0..count {
            if i.is_multiple_of(1024) && cancel() {
                return Err("Detail bake cancelled".into());
            }
            if status[i] == SampleStatus::Valid && counts[i] > 0 {
                let local = sums[i].norm();
                let encoded = [local.0, local.1 * options.orientation.sign(), local.2]
                    .map(|v| ((v * 0.5 + 0.5).clamp(0., 1.) * 65535.).round() as u16);
                pixels[i] = [encoded[0], encoded[1], encoded[2], 65535];
                heights[i] /= counts[i] as f32;
                if let (Some(visibility), Some(ambient_pixels)) = (&visibility, &mut ambient_pixels)
                {
                    ambient_pixels[i] =
                        (visibility[i] / f32::from(counts[i]) * 65535.).round() as u16;
                }
                let decoded = encoded.map(|v| v as f32 / 65535. * 2. - 1.);
                let decoded = Vec3(
                    decoded[0],
                    decoded[1] * options.orientation.sign(),
                    decoded[2],
                );
                let face = owners[i] as usize;
                let uv = self.uv.corners[face].map(|p| [f64::from(p[0]), 1. - f64::from(p[1])]);
                let point = [
                    (i % size) as f64 / size as f64 + 0.5 / size as f64,
                    (i / size) as f64 / size as f64 + 0.5 / size as f64,
                ];
                let area = (uv[1][0] - uv[0][0]) * (uv[2][1] - uv[0][1])
                    - (uv[1][1] - uv[0][1]) * (uv[2][0] - uv[0][0]);
                let b = ((point[0] - uv[0][0]) * (uv[2][1] - uv[0][1])
                    - (point[1] - uv[0][1]) * (uv[2][0] - uv[0][0]))
                    / area;
                let c = ((uv[1][0] - uv[0][0]) * (point[1] - uv[0][1])
                    - (uv[1][1] - uv[0][1]) * (point[0] - uv[0][0]))
                    / area;
                let mut weights = [
                    (1. - b - c).max(0.) as f32,
                    b.max(0.) as f32,
                    c.max(0.) as f32,
                ];
                let sum = weights.iter().sum::<f32>();
                for w in &mut weights {
                    *w /= sum;
                }
                let [t, b, n] = tangents.basis(face, weights);
                let reconstructed = (t * decoded.0 + b * decoded.1 + n * decoded.2).norm();
                let expected = (t * local.0 + b * local.1 + n * local.2).norm();
                max_error = max_error.max((reconstructed - expected).len());
                let r =
                    (i / size * review_size / size) * review_size + (i % size * review_size / size);
                if review_index(size, review_size, r) == i {
                    review[r] = [n.norm(), reconstructed];
                }
                report.valid += 1;
                report.height_range =
                    Some(report.height_range.map_or([heights[i]; 2], |[lo, hi]| {
                        [lo.min(heights[i]), hi.max(heights[i])]
                    }));
            } else {
                heights[i] = 0.;
                match status[i] {
                    SampleStatus::Uncovered => report.uncovered += 1,
                    SampleStatus::Missed => report.missed += 1,
                    SampleStatus::Opposed => report.opposed += 1,
                    SampleStatus::Ambiguous => report.ambiguous += 1,
                    SampleStatus::OverlappingUv => report.overlapping_uv += 1,
                    SampleStatus::InvalidDirection => report.invalid_direction += 1,
                    SampleStatus::Valid => {
                        status[i] = SampleStatus::InvalidDirection;
                        report.invalid_direction += 1;
                    }
                }
            }
        }
        // These are never needed by padding or review/export. Release them
        // before allocating the padding frontier (up to one index per texel).
        drop(sums);
        drop(visibility);
        drop(counts);
        drop(owners);
        let (padded, padding_mask) = pad(
            &mut pixels,
            &mut heights,
            ambient_pixels.as_deref_mut(),
            &status,
            size,
            options.padding,
            cancel,
        )?;
        let (curvature, thickness) =
            super::scalar_maps::bake(self, source, cage, options.capture, options.masks, cancel)?;
        progress(1.);
        Ok(NormalMap {
            curvature,
            thickness,
            target_signature: tangents.signature(),
            options,
            pixels,
            heights,
            ambient: settings
                .zip(ambient_pixels)
                .map(|(settings, pixels)| ambient::AmbientMap {
                    size: options.capture.size,
                    settings,
                    pixels,
                    other_meshes: others.len(),
                }),
            cage_positions: cage.map(|c| c.vertices.clone()),
            status,
            report,
            padded,
            padding_mask,
            max_normal_error: max_error,
            review,
        })
    }
}
fn rank(status: SampleStatus) -> u8 {
    match status {
        SampleStatus::Uncovered => 0,
        SampleStatus::Valid => 1,
        SampleStatus::Missed => 2,
        SampleStatus::Opposed => 3,
        SampleStatus::Ambiguous => 4,
        SampleStatus::InvalidDirection => 5,
        SampleStatus::OverlappingUv => 6,
    }
}
fn validate_cage(target: &Mesh, cage: &Mesh) -> Result<f32, String> {
    cage.validate()?;
    if target.vertices.len() != cage.vertices.len() || target.triangles != cage.triangles {
        return Err(
            "The cage must retain the target's exact vertex order and triangle topology".into(),
        );
    }
    let directions = target.angle_weighted_normals();
    let mut outward = 0f32;
    for (i, (&p, &c)) in target.vertices.iter().zip(&cage.vertices).enumerate() {
        let delta = c - p;
        let length = delta.len();
        if !length.is_finite()
            || !(0.000001..=1000.).contains(&length)
            || delta.norm().dot(directions[i]) <= 0.01
        {
            return Err(
                "Each cage vertex must lie outward from its target, within 1000 model units".into(),
            );
        }
        outward = outward.max(length);
    }
    for t in &target.triangles {
        let [a, b, c] = t.map(|i| target.vertices[i]);
        let original = (b - a).cross(c - a);
        let [a, b, c] = t.map(|i| cage.vertices[i]);
        if (b - a).cross(c - a).dot(original) <= 0. {
            return Err("The cage contains a folded or reversed triangle".into());
        }
    }
    Ok(outward)
}

fn pad(
    pixels: &mut [[u16; 4]],
    heights: &mut [f32],
    mut ambient: Option<&mut [u16]>,
    status: &[SampleStatus],
    size: usize,
    steps: u32,
    cancel: &impl Fn() -> bool,
) -> Result<(usize, Vec<bool>), String> {
    let mut filled: Vec<bool> = status.iter().map(|s| *s == SampleStatus::Valid).collect();
    let mut frontier: Vec<u32> = filled
        .iter()
        .enumerate()
        .filter_map(|(i, &v)| v.then_some(i as u32))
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
            let i = i as usize;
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
                    heights[j] = heights[i];
                    if let Some(ambient) = ambient.as_deref_mut() {
                        ambient[j] = ambient[i];
                    }
                    pixels[j] = [pixels[i][0], pixels[i][1], pixels[i][2], 0];
                    next.push(j as u32);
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

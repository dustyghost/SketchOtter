//! Raw geometric detail capture, independent of painting and render conventions.
//!
//! The reference is the target's current triangulated surface in the same model
//! coordinate system as the source. Height is signed model-unit distance along
//! the target's interpolated display normal. Source normals are geometric face
//! normals, not encoded tangent-space normals. No padding or filtering hides
//! invalid samples. Subdivision-limit displacement and render previews follow.
use super::{
    Mesh, Vec3,
    projection::{
        Surface,
        bake::{BakeHit, spend},
    },
};
pub mod displacement;
pub mod normals;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DetailBakeOptions {
    pub size: u32,
    pub inward: f32,
    pub outward: f32,
}
impl DetailBakeOptions {
    pub fn validate(self) -> Result<(), String> {
        if !(16..=super::texture::MAX_SIZE).contains(&self.size)
            || !self.inward.is_finite()
            || !self.outward.is_finite()
            || !(0. ..=1000.).contains(&self.inward)
            || !(0. ..=1000.).contains(&self.outward)
            || self.inward + self.outward == 0.
        {
            return Err("Detail bake needs size 16–4096 and inward/outward distances 0–1000, with at least one positive distance".into());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SampleStatus {
    #[default]
    Uncovered,
    Valid,
    Missed,
    Opposed,
    Ambiguous,
    OverlappingUv,
    InvalidDirection,
}

impl SampleStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Uncovered => "Uncovered",
            Self::Valid => "Valid",
            Self::Missed => "Missed",
            Self::Opposed => "Opposed",
            Self::Ambiguous => "Ambiguous",
            Self::OverlappingUv => "Overlapping UV",
            Self::InvalidDirection => "Invalid direction",
        }
    }
    /// Stable lossless code shared by exported masks and GPU diagnostics.
    pub fn code(self) -> u8 {
        match self {
            Self::Uncovered => 0,
            Self::Valid => 255,
            Self::Missed => 32,
            Self::Opposed => 64,
            Self::Ambiguous => 96,
            Self::OverlappingUv => 128,
            Self::InvalidDirection => 160,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DetailSample {
    pub status: SampleStatus,
    /// Defined only for Valid samples. Positive is outward; neutral is zero.
    pub height: f32,
    /// Geometric source normal in model space, defined only for Valid samples.
    pub source_normal: Vec3,
}

#[derive(Debug, PartialEq)]
pub struct DetailMap {
    pub size: u32,
    /// Row-major, top-left image origin (UV V is flipped once during capture).
    pub samples: Vec<DetailSample>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DetailBakeReport {
    pub valid: usize,
    pub uncovered: usize,
    pub missed: usize,
    pub opposed: usize,
    pub ambiguous: usize,
    pub overlapping_uv: usize,
    pub invalid_direction: usize,
    /// Range over valid samples only, in signed model units.
    pub height_range: Option<[f32; 2]>,
}
impl DetailMap {
    pub fn report(&self) -> DetailBakeReport {
        let mut report = DetailBakeReport::default();
        for sample in &self.samples {
            match sample.status {
                SampleStatus::Valid => {
                    report.valid += 1;
                    report.height_range =
                        Some(report.height_range.map_or([sample.height; 2], |[lo, hi]| {
                            [lo.min(sample.height), hi.max(sample.height)]
                        }));
                }
                SampleStatus::Uncovered => report.uncovered += 1,
                SampleStatus::Missed => report.missed += 1,
                SampleStatus::Opposed => report.opposed += 1,
                SampleStatus::Ambiguous => report.ambiguous += 1,
                SampleStatus::OverlappingUv => report.overlapping_uv += 1,
                SampleStatus::InvalidDirection => report.invalid_direction += 1,
            }
        }
        report
    }
}

/// Linear scalar encoding: distance = (sample - midlevel) * scale.
/// Scale is in model units. This is normalized integer height, not half float.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HeightEncoding {
    pub midlevel: f32,
    pub scale: f32,
}
impl HeightEncoding {
    pub fn validate(self) -> Result<(), String> {
        if !self.midlevel.is_finite()
            || !(0. ..=1.).contains(&self.midlevel)
            || !self.scale.is_finite()
            || self.scale <= 0.
        {
            return Err(
                "Height encoding needs midlevel 0–1 and a finite positive model-unit scale".into(),
            );
        }
        Ok(())
    }
    /// Reject clipping rather than silently flattening detail at the range ends.
    pub fn encode(self, distance: f32) -> Result<f32, String> {
        self.validate()?;
        let value = distance / self.scale + self.midlevel;
        if !distance.is_finite() || !value.is_finite() || !(0. ..=1.).contains(&value) {
            return Err("Displacement exceeds the chosen height range".into());
        }
        Ok(value)
    }
    pub fn decode(self, sample: f32) -> Result<f32, String> {
        self.validate()?;
        let distance = (sample - self.midlevel) * self.scale;
        if !sample.is_finite() || !(0. ..=1.).contains(&sample) || !distance.is_finite() {
            return Err("Invalid normalized height sample".into());
        }
        Ok(distance)
    }
}

struct Capture<'a> {
    offset: [f64; 2],
    work: &'a mut usize,
    cage: Option<&'a Mesh>,
}

impl Mesh {
    /// Capture a separate source surface without changing either input or maps.
    /// Unmapped and hidden target faces stay uncovered. Sculpt masks do not
    /// change baking. Multiple distinct intersections are conservatively invalid.
    pub fn bake_detail_map(
        &self,
        source: &Mesh,
        options: DetailBakeOptions,
        cancel: &impl Fn() -> bool,
        progress: &impl Fn(f32),
    ) -> Result<DetailMap, String> {
        let mut work = 250_000_000;
        options.validate()?;
        if cancel() {
            return Err("Detail bake cancelled".into());
        }
        let mut result = DetailMap {
            size: options.size,
            samples: vec![DetailSample::default(); (options.size as usize).pow(2)],
        };
        let status = self.capture_detail_map_at(
            source,
            options,
            cancel,
            progress,
            Capture {
                offset: [0.5; 2],
                work: &mut work,
                cage: None,
            },
            &mut |index, _, _, _, _, sample| result.samples[index] = *sample,
        )?;
        for (sample, status) in result.samples.iter_mut().zip(status) {
            sample.status = status;
            if status != SampleStatus::Valid {
                *sample = DetailSample {
                    status,
                    ..Default::default()
                };
            }
        }
        Ok(result)
    }

    #[allow(clippy::too_many_arguments)]
    fn capture_detail_map_at(
        &self,
        source: &Mesh,
        options: DetailBakeOptions,
        cancel: &impl Fn() -> bool,
        progress: &impl Fn(f32),
        context: Capture<'_>,
        visit: &mut impl FnMut(usize, usize, [f32; 3], usize, [f32; 3], &mut DetailSample),
    ) -> Result<Vec<SampleStatus>, String> {
        options.validate()?;
        if cancel() {
            return Err("Detail bake cancelled".into());
        }
        self.validate()?;
        source.validate()?;
        if !self.uv.current(self) {
            return Err("Unwrap the target before baking details".into());
        }
        let mut any = false;
        for (face, uv) in self.uv.corners.iter().enumerate() {
            if !self.face_visible(face) || !self.uv.mapped(face) {
                continue;
            }
            any = true;
            if super::uv::area(*uv).abs() < 1e-12
                || uv.iter().flatten().any(|v| !(0. ..=1.).contains(v))
            {
                return Err(
                    "Detail baking needs nondegenerate target UVs inside one 0–1 tile".into(),
                );
            }
        }
        if !any {
            return Err("The target has no visible UV-mapped faces".into());
        }
        let surface = Surface::new(source, cancel)?;
        let directions = self.angle_weighted_normals();
        let size = options.size as usize;
        // Only ownership/validity survives a pass. Hit payloads go straight to
        // the consumer, avoiding a 20-byte raw sample per export texel.
        let mut result = vec![SampleStatus::Uncovered; size * size];
        let work = context.work;
        progress(0.);
        for (face, triangle) in self.triangles.iter().enumerate() {
            if cancel() {
                return Err("Detail bake cancelled".into());
            }
            if !self.face_visible(face) || !self.uv.mapped(face) {
                continue;
            }
            let uv = self.uv.corners[face].map(|p| [f64::from(p[0]), 1. - f64::from(p[1])]);
            let lo: [usize; 2] = std::array::from_fn(|k| {
                (uv.iter().map(|p| p[k]).fold(1., f64::min) * size as f64).floor() as usize
            });
            let hi: [usize; 2] = std::array::from_fn(|k| {
                ((uv.iter().map(|p| p[k]).fold(0., f64::max) * size as f64).ceil() as usize)
                    .min(size)
            });
            for y in lo[1]..hi[1] {
                if cancel() {
                    return Err("Detail bake cancelled".into());
                }
                for x in lo[0]..hi[0] {
                    spend(work, cancel)?;
                    let Some(weights) = coverage(
                        [
                            (x as f64 + context.offset[0]) / size as f64,
                            (y as f64 + context.offset[1]) / size as f64,
                        ],
                        uv,
                    ) else {
                        continue;
                    };
                    let status = &mut result[y * size + x];
                    if *status != SampleStatus::Uncovered {
                        *status = SampleStatus::OverlappingUv;
                        continue;
                    }
                    let mut sample = DetailSample::default();
                    let position = (0..3).fold(Vec3::default(), |p, k| {
                        p + self.vertices[triangle[k]] * weights[k]
                    });
                    let normal = (0..3).fold(Vec3::default(), |n, k| {
                        n + directions[triangle[k]] * weights[k]
                    });
                    if normal.len() < 1e-8 || !normal.len().is_finite() {
                        *status = SampleStatus::InvalidDirection;
                        continue;
                    }
                    let reference_normal = normal.norm();
                    let (direction, outward) = if let Some(cage) = context.cage {
                        let point = (0..3).fold(Vec3::default(), |p, k| {
                            p + cage.vertices[triangle[k]] * weights[k]
                        });
                        let delta = point - position;
                        if delta.len() < 1e-8 || delta.norm().dot(reference_normal) <= 0.01 {
                            *status = SampleStatus::InvalidDirection;
                            continue;
                        }
                        (delta.norm(), delta.len())
                    } else {
                        (reference_normal, options.outward)
                    };
                    match surface.bake_hit(
                        position,
                        direction,
                        options.inward,
                        outward,
                        work,
                        cancel,
                    )? {
                        BakeHit::Missed => sample.status = SampleStatus::Missed,
                        BakeHit::Opposed => sample.status = SampleStatus::Opposed,
                        BakeHit::Ambiguous => sample.status = SampleStatus::Ambiguous,
                        BakeHit::Hit(hit) => {
                            sample = DetailSample {
                                status: SampleStatus::Valid,
                                height: hit.height * direction.dot(reference_normal),
                                source_normal: hit.normal,
                            };
                            visit(
                                y * size + x,
                                face,
                                weights,
                                hit.face,
                                hit.weights,
                                &mut sample,
                            );
                        }
                    }
                    *status = sample.status;
                }
                progress(
                    (face as f32 + (y - lo[1] + 1) as f32 / (hi[1] - lo[1]).max(1) as f32)
                        / self.triangles.len() as f32,
                );
            }
        }
        if cancel() {
            return Err("Detail bake cancelled".into());
        }
        progress(1.);
        Ok(result)
    }
}

fn edge(a: [f64; 2], b: [f64; 2], p: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

// Half-open edges assign a shared UV edge to exactly one triangle, for either
// winding. Real overlaps retain multiple owners and are never overwritten.
fn coverage(p: [f64; 2], uv: [[f64; 2]; 3]) -> Option<[f32; 3]> {
    let area = edge(uv[0], uv[1], uv[2]);
    let sign = area.signum();
    let mut weights = [0.; 3];
    for k in 0..3 {
        let a = uv[(k + 1) % 3];
        let b = uv[(k + 2) % 3];
        let value = edge(a, b, p) * sign;
        let dx = (b[0] - a[0]) * sign;
        let dy = (b[1] - a[1]) * sign;
        if value < 0. || (value == 0. && !(dy > 0. || (dy == 0. && dx < 0.))) {
            return None;
        }
        weights[k] = (value / area.abs()) as f32;
    }
    Some(weights)
}

#[cfg(all(test, not(feature = "focused-retopology")))]
pub(crate) mod tests;

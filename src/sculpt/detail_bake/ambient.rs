//! Short-range ambient visibility sampled from the accepted detailed surface.
use super::{Hit, Mesh, Surface, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    /// Zero matches the main bake up to the AO limit.
    pub resolution: u32,
    pub distance: f32,
    pub samples: u32,
    pub include_others: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            resolution: 0,
            distance: 0.1,
            samples: 16,
            include_others: false,
        }
    }
}

impl Settings {
    pub fn resolved_size(self, capture_size: u32) -> u32 {
        if self.resolution == 0 {
            capture_size.min(1024)
        } else {
            self.resolution
        }
    }
    pub(crate) fn validate(self, size: u32) -> Result<(), String> {
        if !self.enabled {
            return Ok(());
        }
        if !(16..=1024).contains(&self.resolved_size(size)) {
            return Err("Ambient occlusion resolution must be16–1024 pixels.".into());
        }
        if !self.distance.is_finite()
            || !(0.000001..=1000.).contains(&self.distance)
            || ![8, 16, 32, 64].contains(&self.samples)
        {
            return Err("Ambient occlusion needs 8, 16, 32 or 64 rays and a distance between 0.000001 and 1000 model units.".into());
        }
        Ok(())
    }
}

pub struct AmbientMap {
    pub size: u32,
    pub settings: Settings,
    /// Linear visibility: 1 white/open, 0 black/fully occluded.
    /// Uncovered/unpadded and failed pixels are neutral white; see validity.
    pub pixels: Vec<u16>,
    pub other_meshes: usize,
}

pub(super) struct Sampler {
    settings: Settings,
    rays: Vec<Vec3>,
    work: usize,
}

impl Sampler {
    pub(super) fn new(settings: Settings) -> Self {
        let rays = (0..settings.samples)
            .map(|i| {
                let r2 = (i as f32 + 0.5) / settings.samples as f32;
                let angle = 2.399_963_1 * i as f32;
                let (sin, cos) = angle.sin_cos();
                let r = r2.sqrt();
                Vec3(r * cos, r * sin, (1. - r2).sqrt())
            })
            .collect();
        Self {
            settings,
            rays,
            work: 160_000_000,
        }
    }

    pub(super) fn visibility(
        &mut self,
        source: &Mesh,
        surface: &Surface<'_>,
        others: &[Surface<'_>],
        source_hit: Hit,
        cancel: &impl Fn() -> bool,
    ) -> Result<f32, String> {
        if cancel() {
            return Err("Ambient occlusion cancelled".into());
        }
        let triangle = source.triangles[source_hit.face];
        let normal = source_hit.normal;
        let point = (0..3).fold(Vec3::default(), |p, i| {
            p + source.vertices[triangle[i]] * source_hit.weights[i]
        });
        let axis = if normal.2.abs() < 0.95 {
            Vec3(0., 0., 1.)
        } else {
            Vec3(0., 1., 0.)
        };
        let tangent = axis.cross(normal).norm();
        let bitangent = normal.cross(tangent);
        let far = f64::from(self.settings.distance);
        // Near-plane bias is absolute in model units, derived from f32
        // position rounding; never enlarge the user's search distance.
        let magnitude = point.0.abs().max(point.1.abs()).max(point.2.abs());
        let near = f64::from(magnitude * f32::EPSILON * 8.).max(far * 1e-5);
        if near >= far {
            return Err("Ambient occlusion distance is below the precision of the model's coordinates. Increase distance or move the model nearer the origin.".into());
        }
        let mut clear = 0;
        for &sample in &self.rays {
            let ray = tangent * sample.0 + bitangent * sample.1 + normal * sample.2;
            if surface.occludes(
                point,
                ray,
                [near, far],
                Some(source_hit.face),
                &mut self.work,
                cancel,
            )? {
                continue;
            }
            let mut covered = false;
            for other in others {
                if other.occludes(point, ray, [near, far], None, &mut self.work, cancel)? {
                    covered = true;
                    break;
                }
            }
            clear += u32::from(!covered);
        }
        Ok(clear as f32 / self.settings.samples as f32)
    }
}

impl AmbientMap {
    pub fn sample(&self, index: usize, reference_size: usize) -> u16 {
        if reference_size == 0 || self.size == 0 {
            return u16::MAX;
        }
        let x = index % reference_size;
        let y = index / reference_size;
        let side = self.size as usize;
        self.pixels[((2 * y + 1) * side / (2 * reference_size)).min(side - 1) * side
            + ((2 * x + 1) * side / (2 * reference_size)).min(side - 1)]
    }
}

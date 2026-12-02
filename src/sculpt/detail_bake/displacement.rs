//! Explicit scalar encoding and bounded linear-triangle reconstruction.
use super::{normals::NormalMap, *};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Precision {
    Half,
    #[default]
    Full,
    Integer16,
}
impl Precision {
    pub fn label(self) -> &'static str {
        match self {
            Self::Half => "16-bit float EXR",
            Self::Full => "32-bit float EXR",
            Self::Integer16 => "16-bit integer PNG",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Settings {
    pub precision: Precision,
    pub encoding: HeightEncoding,
    pub refinement: u32,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            precision: Precision::Full,
            encoding: HeightEncoding {
                midlevel: 0.5,
                scale: 1.,
            },
            refinement: 8,
        }
    }
}
impl Settings {
    pub fn validate(self) -> Result<(), String> {
        self.encoding.validate()?;
        if ![1, 2, 4, 8, 16, 32].contains(&self.refinement) {
            return Err("Displacement refinement must be 1, 2, 4, 8, 16 or 32".into());
        }
        Ok(())
    }
    pub fn quantize(self, h: f32) -> Result<f32, String> {
        self.validate()?;
        if !h.is_finite() {
            return Err("Non-finite displacement cannot be exported".into());
        }
        match self.precision {
            Precision::Full => Ok(h),
            Precision::Half => {
                let value = exr::prelude::f16::from_f32(h).to_f32();
                if value.is_finite() {
                    Ok(value)
                } else {
                    Err("Displacement exceeds the 16-bit float range; choose 32-bit float".into())
                }
            }
            Precision::Integer16 => self
                .encoding
                .decode((self.encoding.encode(h)? * 65535.).round() / 65535.),
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct BakeSettings {
    pub normal: super::normals::NormalBakeOptions,
    pub displacement: Settings,
}
impl BakeSettings {
    pub fn validate(self) -> Result<(), String> {
        self.normal.validate()?;
        self.displacement.validate()
    }
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct ReferenceVertex {
    pub position: Vec3,
    pub normal: Vec3,
    pub uv: [f32; 2],
    pub valid: bool,
    pub height: f32,
}
pub(crate) struct Reconstruction {
    pub vertices: Vec<ReferenceVertex>,
    pub refinement: u32,
}
pub(crate) fn sample_values(map: &NormalMap, values: &[f32], uv: [f32; 2]) -> Option<f32> {
    if uv
        .into_iter()
        .any(|v| !v.is_finite() || !(0. ..=1.).contains(&v))
    {
        return None;
    }
    let size = map.options.capture.size as usize;
    let xy = [uv[0] * size as f32 - 0.5, (1. - uv[1]) * size as f32 - 0.5];
    let lo = xy.map(|v| v.floor().clamp(0., (size - 1) as f32) as usize);
    let hi = xy.map(|v| (v.floor() + 1.).clamp(0., (size - 1) as f32) as usize);
    let f = xy.map(|v| v - v.floor());
    let indices = [
        lo[1] * size + lo[0],
        lo[1] * size + hi[0],
        hi[1] * size + lo[0],
        hi[1] * size + hi[0],
    ];
    let weights = [
        (1. - f[0]) * (1. - f[1]),
        f[0] * (1. - f[1]),
        (1. - f[0]) * f[1],
        f[0] * f[1],
    ];
    let mut h = 0.;
    for (i, w) in indices.into_iter().zip(weights) {
        if w > 1e-6 && map.status[i] != SampleStatus::Valid && !map.padding_mask[i] {
            return None;
        }
        h += values[i] * w;
    }
    h.is_finite().then_some(h)
}
impl Reconstruction {
    pub fn new(
        target: &Mesh,
        map: &NormalMap,
        settings: Settings,
        cancel: &impl Fn() -> bool,
    ) -> Result<Self, String> {
        settings.validate()?;
        let values: Vec<_> = map
            .heights
            .iter()
            .map(|&h| settings.quantize(h))
            .collect::<Result<_, _>>()?;
        let directions = target.angle_weighted_normals();
        let faces = target
            .triangles
            .iter()
            .enumerate()
            .filter(|(f, _)| target.face_visible(*f))
            .count();
        let mut refinement = settings.refinement;
        while refinement > 1 && faces * (refinement * refinement) as usize > 500_000 {
            refinement /= 2;
        }
        let mut out = Self {
            vertices: Vec::with_capacity(faces * (refinement * refinement) as usize * 3),
            refinement,
        };
        for (face, triangle) in target.triangles.iter().enumerate() {
            if cancel() {
                return Err("Displacement preview cancelled".into());
            }
            if !target.face_visible(face) {
                continue;
            }
            let vertex = |i: u32, j: u32| -> ReferenceVertex {
                let b = i as f32 / refinement as f32;
                let c = j as f32 / refinement as f32;
                let weights = [1. - b - c, b, c];
                let mut p = Vec3::default();
                let mut n = Vec3::default();
                let mut uv = [0.; 2];
                for k in 0..3 {
                    p = p + target.vertices[triangle[k]] * weights[k];
                    n = n + directions[triangle[k]] * weights[k];
                    for (axis, value) in uv.iter_mut().enumerate() {
                        *value += target.uv.corners[face][k][axis] * weights[k];
                    }
                }
                let h = if target.uv.mapped(face) {
                    sample_values(map, &values, uv)
                } else {
                    None
                };
                ReferenceVertex {
                    position: p,
                    normal: n.norm(),
                    uv,
                    valid: h.is_some(),
                    height: h.unwrap_or(0.),
                }
            };
            for i in 0..refinement {
                for j in 0..(refinement - i) {
                    out.vertices
                        .extend([vertex(i, j), vertex(i + 1, j), vertex(i, j + 1)]);
                    if i + j + 1 < refinement {
                        out.vertices.extend([
                            vertex(i + 1, j),
                            vertex(i + 1, j + 1),
                            vertex(i, j + 1),
                        ]);
                    }
                }
            }
        }
        for triangle in out.vertices.as_chunks_mut::<3>().0 {
            let base = (triangle[1].position - triangle[0].position)
                .cross(triangle[2].position - triangle[0].position);
            let q: [Vec3; 3] = std::array::from_fn(|k| {
                triangle[k].position + triangle[k].normal * triangle[k].height
            });
            let moved = (q[1] - q[0]).cross(q[2] - q[0]);
            if triangle.iter().any(|v| !v.valid) || moved.dot(base) <= base.dot(base) * 1e-6 {
                for vertex in triangle {
                    vertex.valid = false;
                    vertex.height = 0.;
                }
            }
        }
        Ok(out)
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::super::{normals::NormalBakeOptions, tests::plane};
    use super::*;
    fn map(height: f32) -> (Mesh, NormalMap) {
        let target = plane(0.);
        let options = NormalBakeOptions {
            capture: DetailBakeOptions {
                size: 16,
                inward: 0.5,
                outward: 0.5,
            },
            ..Default::default()
        };
        let map = target
            .bake_normal_map(&plane(height), options, &|| false, &|_| {})
            .unwrap();
        (target, map)
    }
    #[test]
    fn detail_bake_level_snapshots_match_level_switching_without_cloning_dormant_stack() {
        let mut base = crate::sculpt::Geometry::new(plane(0.));
        base.subdivide().unwrap();
        base.subdivide().unwrap();
        for active in 1..=3 {
            let mut geometry = base.clone();
            geometry.set_level(active).unwrap();
            geometry.mesh.vertices[0].2 += 0.03;
            geometry.mesh.mask[0] = 0.7;
            for desired in 1..=3 {
                let mut oracle = geometry.clone();
                oracle.set_level(desired).unwrap();
                let snapshot = geometry
                    .settings
                    .snapshot_level(&geometry.mesh, desired)
                    .unwrap();
                assert_eq!(snapshot, oracle.mesh, "active {active}, source {desired}");
            }
        }
    }
    #[test]
    fn detail_bake_displacement_reference_moves_geometry_and_preserves_inputs() {
        let (target, map) = map(-0.125);
        let original = target.clone();
        let reference = Reconstruction::new(
            &target,
            &map,
            Settings {
                refinement: 8,
                ..Default::default()
            },
            &|| false,
        )
        .unwrap();
        assert_eq!(reference.vertices.len(), 2 * 64 * 3);
        assert!(
            reference
                .vertices
                .iter()
                .all(|v| v.valid && (v.position + v.normal * v.height).2 == -0.125)
        );
        assert_eq!(target, original);
        assert!(Reconstruction::new(&target, &map, Settings::default(), &|| true).is_err());
        assert!(
            Settings {
                precision: Precision::Half,
                ..Default::default()
            }
            .quantize(70_000.)
            .is_err()
        );
        assert!(
            Settings {
                precision: Precision::Integer16,
                encoding: HeightEncoding {
                    midlevel: 0.5,
                    scale: 0.1
                },
                ..Default::default()
            }
            .quantize(-0.125)
            .is_err()
        );
    }
    #[test]
    fn detail_bake_displacement_exports_actual_half_full_and_integer_samples() {
        let (target, map) = map(-0.12345);
        for precision in [Precision::Half, Precision::Full, Precision::Integer16] {
            let dir = std::env::temp_dir().join(format!(
                "sketchotter-displacement-{}-{}",
                std::process::id(),
                crate::sculpt::texture::Texture::new_id()
            ));
            let settings = Settings {
                precision,
                ..Default::default()
            };
            crate::persistence::detail_bake::export_candidate(
                &dir,
                &target,
                &map,
                settings,
                "negative plane",
                &|| false,
            )
            .unwrap();
            let decoded = if precision == Precision::Integer16 {
                let image = image::open(dir.join("height.png")).unwrap().into_luma16();
                settings
                    .encoding
                    .decode(image.as_raw()[0] as f32 / 65535.)
                    .unwrap()
            } else {
                let path = dir.join("displacement.exr");
                let metadata = exr::meta::MetaData::read_from_file(&path, false).unwrap();
                assert!(
                    metadata.headers[0]
                        .channels
                        .list
                        .iter()
                        .all(|c| c.sample_type
                            == if precision == Precision::Half {
                                exr::meta::attribute::SampleType::F16
                            } else {
                                exr::meta::attribute::SampleType::F32
                            })
                );
                image::open(path).unwrap().into_rgb32f().as_raw()[0]
            };
            assert_eq!(decoded, settings.quantize(-0.12345).unwrap());
            let reference = std::fs::read_to_string(dir.join("reference.obj")).unwrap();
            let displaced = std::fs::read_to_string(dir.join("displaced-preview.obj")).unwrap();
            assert_ne!(reference, displaced);
            let manifest: serde_json::Value =
                serde_json::from_slice(&std::fs::read(dir.join("bake.json")).unwrap()).unwrap();
            assert_eq!(manifest["complete"], true);
            assert_eq!(
                manifest["displacement"]["reference"]["invalid_triangles_kept_original"],
                0
            );
            std::fs::remove_dir_all(dir).unwrap();
        }
    }
    #[test]
    fn detail_bake_displacement_clipping_failure_leaves_no_completion_or_files() {
        let (target, map) = map(0.125);
        let dir = std::env::temp_dir().join(format!(
            "sketchotter-displacement-reject-{}",
            crate::sculpt::texture::Texture::new_id()
        ));
        let settings = Settings {
            precision: Precision::Integer16,
            encoding: HeightEncoding {
                midlevel: 0.5,
                scale: 0.1,
            },
            ..Default::default()
        };
        assert!(
            crate::persistence::detail_bake::export_candidate(
                &dir,
                &target,
                &map,
                settings,
                "clipped",
                &|| false
            )
            .is_err()
        );
        assert!(!dir.exists());
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
#[test]
#[ignore = "manual export fixtures for independent Blender reconstruction"]
fn detail_bake_displacement_export_review() {
    use super::{normals::NormalBakeOptions, tests::plane};
    let root = std::path::PathBuf::from(
        std::env::var("SKETCHOTTER_DISPLACEMENT_REVIEW_DIR")
            .expect("set a disk-backed review directory"),
    );
    std::fs::create_dir_all(&root).unwrap();
    let target = plane(0.);
    for kind in ["ramp", "positive", "negative"] {
        let mut source = plane(0.);
        for p in &mut source.vertices {
            p.2 = match kind {
                "ramp" => 0.05 + 0.1 * p.0 + 0.2 * p.1,
                "positive" => 0.1875,
                _ => -0.12345,
            };
        }
        let opts = NormalBakeOptions {
            capture: DetailBakeOptions {
                size: 64,
                inward: 0.5,
                outward: 0.5,
            },
            antialiasing: 2,
            ..Default::default()
        };
        let map = target
            .bake_normal_map(&source, opts, &|| false, &|_| {})
            .unwrap();
        for precision in [Precision::Full, Precision::Half, Precision::Integer16] {
            let name = format!(
                "{kind}-{}",
                match precision {
                    Precision::Full => "full",
                    Precision::Half => "half",
                    Precision::Integer16 => "integer",
                }
            );
            crate::persistence::detail_bake::export_candidate(
                &root.join(name),
                &target,
                &map,
                Settings {
                    precision,
                    ..Default::default()
                },
                kind,
                &|| false,
            )
            .unwrap();
        }
    }
}

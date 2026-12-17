//! Geometry-derived signed mean curvature and local normal-ray thickness.
use super::*;
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Settings {
    pub curvature: bool,
    pub thickness: bool,
    pub resolution: u32,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            curvature: false,
            thickness: false,
            resolution: 256,
        }
    }
}
impl Settings {
    /// Conservative additional peak: hash-table growth (old plus new buckets),
    /// source curvature vectors, both mask outputs and capture validity/scratch.
    pub(crate) fn working_bytes(self, vertices: usize, triangles: usize) -> usize {
        if !self.curvature && !self.thickness {
            return 0;
        }
        triangles
            .saturating_mul(384)
            .saturating_add(vertices.saturating_mul(64))
            .saturating_add((self.resolution as usize).saturating_pow(2).saturating_mul(
                8 + 5 * (usize::from(self.curvature) + usize::from(self.thickness)),
            ))
    }
    pub fn validate(self) -> Result<(), String> {
        if (self.curvature || self.thickness) && !(16..=1024).contains(&self.resolution) {
            Err("Mask bake resolution must be16–1024 pixels".into())
        } else {
            Ok(())
        }
    }
}
#[derive(Clone, Debug)]
pub struct ScalarMap {
    pub size: u32,
    pub pixels: Vec<f32>,
    pub valid: Vec<bool>,
}
impl ScalarMap {
    pub fn sample(&self, index: usize, reference: usize) -> Option<f32> {
        let s = self.size as usize;
        let x = ((index % reference) * s / reference).min(s - 1);
        let y = ((index / reference) * s / reference).min(s - 1);
        self.valid[y * s + x].then_some(self.pixels[y * s + x])
    }
}
const PREPASS_WORK: usize = 4_000_000;
fn prepass_step(work: &mut usize, cancel: &impl Fn() -> bool) -> Result<(), String> {
    if *work == 0 {
        return Err(
            "Mask geometry preparation work limit exceeded; use a lighter detailed source.".into(),
        );
    }
    *work -= 1;
    if (*work).is_multiple_of(256) && cancel() {
        return Err("Mask bake cancelled during geometry preparation.".into());
    }
    Ok(())
}
fn curvature(mesh: &Mesh, cancel: &impl Fn() -> bool) -> Result<(Vec<f32>, bool), String> {
    if cancel() {
        return Err("Mask bake cancelled during geometry preparation.".into());
    }
    let mut work = PREPASS_WORK;
    let mut parents: Vec<usize> = (0..mesh.vertices.len()).collect();
    let mut ranks = vec![0u8; mesh.vertices.len()];
    fn root(parents: &mut [usize], mut i: usize) -> usize {
        while parents[i] != i {
            parents[i] = parents[parents[i]];
            i = parents[i];
        }
        i
    }
    for (face, t) in mesh.triangles.iter().enumerate() {
        prepass_step(&mut work, cancel)?;
        if !mesh.face_visible(face) {
            continue;
        }
        for &i in &t[1..] {
            let mut a = root(&mut parents, t[0]);
            let mut b = root(&mut parents, i);
            if a != b {
                if ranks[a] < ranks[b] {
                    std::mem::swap(&mut a, &mut b);
                }
                parents[b] = a;
                if ranks[a] == ranks[b] {
                    ranks[a] += 1;
                }
            }
        }
    }
    let mut volumes = vec![0_f64; mesh.vertices.len()];
    let mut used = vec![false; mesh.vertices.len()];
    let mut edges = std::collections::HashMap::<(usize, usize), (usize, i32)>::new();
    let mut area = vec![0.; mesh.vertices.len()];
    let mut normals = vec![Vec3::default(); mesh.vertices.len()];
    let mut lap = normals.clone();
    for (face, t) in mesh.triangles.iter().enumerate() {
        prepass_step(&mut work, cancel)?;
        if !mesh.face_visible(face) {
            continue;
        }
        let [a, b, c] = t.map(|i| mesh.vertices[i]);
        let component = root(&mut parents, t[0]);
        used[component] = true;
        volumes[component] += (f64::from(a.0)
            * (f64::from(b.1) * f64::from(c.2) - f64::from(b.2) * f64::from(c.1))
            + f64::from(a.1) * (f64::from(b.2) * f64::from(c.0) - f64::from(b.0) * f64::from(c.2))
            + f64::from(a.2) * (f64::from(b.0) * f64::from(c.1) - f64::from(b.1) * f64::from(c.0)))
            / 6.;
        let cross = (b - a).cross(c - a);
        let magnitude = cross.len();
        if magnitude <= 1e-12 {
            continue;
        }
        for &i in t {
            area[i] += magnitude / 6.;
            normals[i] = normals[i] + cross;
        }
        for k in 0..3 {
            prepass_step(&mut work, cancel)?;
            let i = t[k];
            let j = t[(k + 1) % 3];
            let opposite = t[(k + 2) % 3];
            let u = mesh.vertices[i] - mesh.vertices[opposite];
            let v = mesh.vertices[j] - mesh.vertices[opposite];
            let cot = u.dot(v) / u.cross(v).len().max(1e-12);
            lap[i] = lap[i] + (mesh.vertices[j] - mesh.vertices[i]) * cot;
            lap[j] = lap[j] + (mesh.vertices[i] - mesh.vertices[j]) * cot;
            let entry = edges.entry((i.min(j), i.max(j))).or_default();
            entry.0 += 1;
            entry.1 += if i < j { 1 } else { -1 };
        }
    }
    let mut closed = !edges.is_empty();
    for (i, &active) in used.iter().enumerate() {
        prepass_step(&mut work, cancel)?;
        if active {
            closed &= volumes[i] > 0.;
        }
    }
    for &(count, direction) in edges.values() {
        prepass_step(&mut work, cancel)?;
        closed &= count == 2 && direction == 0;
    }
    drop(edges);
    let mut values = Vec::with_capacity(area.len());
    for i in 0..area.len() {
        prepass_step(&mut work, cancel)?;
        values.push(if area[i] > 1e-12 {
            -lap[i].dot(normals[i].norm()) / (4. * area[i])
        } else {
            0.
        });
    }
    Ok((values, closed))
}

pub(super) fn bake(
    target: &Mesh,
    source: &Mesh,
    cage: Option<&Mesh>,
    capture: DetailBakeOptions,
    settings: Settings,
    cancel: &impl Fn() -> bool,
) -> Result<(Option<ScalarMap>, Option<ScalarMap>), String> {
    settings.validate()?;
    if !settings.curvature && !settings.thickness {
        return Ok((None, None));
    }
    if cancel() {
        return Err("Mask bake cancelled".into());
    }
    if source.triangles.len() > 500_000 || source.vertices.len() > 500_000 {
        return Err("Curvature/thickness masks support detailed sources up to500,000 vertices and triangles. Disable these masks for larger sources.".into());
    }
    if settings
        .working_bytes(source.vertices.len(), source.triangles.len())
        .saturating_add(source.triangles.len().saturating_mul(224))
        .saturating_add(target.vertices.len().saturating_mul(64))
        > 768 * 1024 * 1024
    {
        return Err("Mask bake exceeds the768MiB working-memory budget; use a lighter source or lower resolution.".into());
    }
    let (values, closed) = curvature(source, cancel)?;
    if settings.thickness && !closed {
        return Err("Thickness requires a closed, consistently outward-wound detailed source without boundary or non-manifold edges. Disable thickness for this source.".into());
    }
    let size = settings.resolution;
    let count = (size as usize).pow(2);
    let blank = || ScalarMap {
        size,
        pixels: vec![0.; count],
        valid: vec![false; count],
    };
    let mut curve = settings.curvature.then(blank);
    let mut thickness = settings.thickness.then(blank);
    let diameter = source.vertices.iter().fold(
        (
            Vec3(f32::INFINITY, f32::INFINITY, f32::INFINITY),
            Vec3(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY),
        ),
        |(a, b), p| {
            (
                Vec3(a.0.min(p.0), a.1.min(p.1), a.2.min(p.2)),
                Vec3(b.0.max(p.0), b.1.max(p.1), b.2.max(p.2)),
            )
        },
    );
    let far = (diameter.1 - diameter.0).len() as f64 * 1.01;
    let mut work = 160_000_000;
    let mut rays = 160_000_000;
    let statuses = target.capture_detail_map_at(
        source,
        DetailBakeOptions { size, ..capture },
        cancel,
        &|_| {},
        Capture {
            offset: [0.5, 0.5],
            work: &mut work,
            cage,
        },
        &mut |index, _, _, hit, _, surface| {
            if let Some(map) = &mut curve {
                map.pixels[index] = (0..3)
                    .map(|k| values[source.triangles[hit.face][k]] * hit.weights[k])
                    .sum();
                map.valid[index] = true;
            }
            if let Some(map) = &mut thickness {
                let point = (0..3).fold(Vec3::default(), |p, k| {
                    p + source.vertices[source.triangles[hit.face][k]] * hit.weights[k]
                });
                let direction = hit.normal * -1.;
                let near = (far * 1e-6).max(f64::from(
                    point.0.abs().max(point.1.abs()).max(point.2.abs()) * f32::EPSILON * 8.,
                ));
                if far > near
                    && surface.occludes(
                        point,
                        direction,
                        [near, far],
                        Some(hit.face),
                        &mut rays,
                        cancel,
                    )?
                {
                    let (mut low, mut high) = (near, far);
                    for _ in 0..20 {
                        let mid = (low + high) * 0.5;
                        if surface.occludes(
                            point,
                            direction,
                            [near, mid],
                            Some(hit.face),
                            &mut rays,
                            cancel,
                        )? {
                            high = mid;
                        } else {
                            low = mid;
                        }
                    }
                    map.pixels[index] = high as f32;
                    map.valid[index] = true;
                }
            }
            Ok(())
        },
    )?;
    for map in [&mut curve, &mut thickness].into_iter().flatten() {
        for (i, status) in statuses.iter().enumerate() {
            if *status != SampleStatus::Valid {
                map.valid[i] = false;
                map.pixels[i] = 0.;
            }
        }
    }
    Ok((curve, thickness))
}
#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    fn octahedron(scale: f32) -> Mesh {
        Mesh {
            vertices: vec![
                Vec3(scale, 0., 0.),
                Vec3(-scale, 0., 0.),
                Vec3(0., scale, 0.),
                Vec3(0., -scale, 0.),
                Vec3(0., 0., scale),
                Vec3(0., 0., -scale),
            ],
            triangles: vec![
                [0, 2, 4],
                [2, 1, 4],
                [1, 3, 4],
                [3, 0, 4],
                [2, 0, 5],
                [1, 2, 5],
                [3, 1, 5],
                [0, 3, 5],
            ],
            mask: vec![0.; 6],
            ..Default::default()
        }
    }
    fn slab(scale: f32, thickness: f32) -> Mesh {
        Mesh {
            vertices: vec![
                Vec3(-2. * scale, -2. * scale, 0.),
                Vec3(2. * scale, -2. * scale, 0.),
                Vec3(2. * scale, 2. * scale, 0.),
                Vec3(-2. * scale, 2. * scale, 0.),
                Vec3(-2. * scale, -2. * scale, -thickness),
                Vec3(2. * scale, -2. * scale, -thickness),
                Vec3(2. * scale, 2. * scale, -thickness),
                Vec3(-2. * scale, 2. * scale, -thickness),
            ],
            triangles: vec![
                [0, 1, 2],
                [0, 2, 3],
                [4, 6, 5],
                [4, 7, 6],
                [0, 7, 4],
                [0, 3, 7],
                [1, 6, 2],
                [1, 5, 6],
                [0, 5, 1],
                [0, 4, 5],
                [3, 6, 7],
                [3, 2, 6],
            ],
            mask: vec![0.; 8],
            ..Default::default()
        }
    }
    #[test]
    fn mask_thickness_rejects_oppositely_wound_disconnected_shells() {
        let mut source = slab(1., 0.25);
        let mut reversed = slab(0.5, 0.125);
        for p in &mut reversed.vertices {
            p.0 += 8.;
        }
        let offset = source.vertices.len();
        source.vertices.extend(reversed.vertices);
        source.mask.extend(reversed.mask);
        source.triangles.extend(
            reversed
                .triangles
                .into_iter()
                .map(|[a, b, c]| [a + offset, c + offset, b + offset]),
        );
        let target = super::super::tests::plane(0.);
        let error = bake(
            &target,
            &source,
            None,
            DetailBakeOptions {
                size: 16,
                inward: 0.05,
                outward: 0.05,
            },
            Settings {
                thickness: true,
                resolution: 16,
                ..Default::default()
            },
            &|| false,
        )
        .unwrap_err();
        assert!(error.contains("outward"), "{error}");
    }
    #[test]
    fn mask_actual_uv_slab_thickness_scale_winding_and_uncovered_oracles() {
        for scale in [0.5, 1., 2.] {
            let expected = 0.25 * scale;
            let source = slab(scale, expected);
            let mut target = super::super::tests::plane(0.);
            for p in &mut target.vertices {
                p.0 *= scale;
                p.1 *= scale;
            }
            for uv in target.uv.corners.iter_mut().flatten() {
                uv[0] *= 0.5;
            }
            let options = DetailBakeOptions {
                size: 16,
                inward: 0.05 * scale,
                outward: 0.05 * scale,
            };
            let settings = Settings {
                thickness: true,
                resolution: 16,
                ..Default::default()
            };
            let (_, map) = bake(&target, &source, None, options, settings, &|| false).unwrap();
            let map = map.unwrap();
            let count = map.valid.iter().filter(|&&v| v).count();
            assert!(count > 0 && count < 256);
            for (&value, &valid) in map.pixels.iter().zip(&map.valid) {
                if valid {
                    assert!(
                        (value - expected).abs() < 2e-5 * scale,
                        "{value} vs {expected}"
                    );
                } else {
                    assert_eq!(value, 0.);
                }
            }
            let mut inward = source.clone();
            for triangle in &mut inward.triangles {
                triangle.swap(1, 2);
            }
            assert!(
                bake(&target, &inward, None, options, settings, &|| false)
                    .unwrap_err()
                    .contains("outward")
            );
        }
    }
    #[test]
    fn mask_prepass_cancellation_and_conservative_budget_oracles() {
        let mut mesh = slab(1., 0.25);
        let triangles = mesh.triangles.clone();
        mesh.triangles = triangles.into_iter().cycle().take(2000).collect();
        let polls = std::cell::Cell::new(0);
        let error = curvature(&mesh, &|| {
            polls.set(polls.get() + 1);
            polls.get() > 1
        })
        .unwrap_err();
        assert!(error.contains("cancelled"));
        assert_eq!(polls.get(), 2);
        let mut work = 0;
        assert!(
            prepass_step(&mut work, &|| false)
                .unwrap_err()
                .contains("work limit")
        );
        let masks = Settings {
            curvature: true,
            thickness: true,
            resolution: 1024,
        };
        assert!(
            masks.working_bytes(500_000, 500_000)
                >= 500_000 * 384 + 500_000 * 32 + 1024 * 1024 * 18
        );
        let options = super::super::normals::NormalBakeOptions {
            masks,
            ..Default::default()
        };
        let plain = super::super::normals::NormalBakeOptions::default();
        assert!(
            options.working_bytes(4, 2, 500_000, 500_000)
                > plain.working_bytes(4, 2, 500_000, 500_000)
        );
        assert_eq!(masks.working_bytes(usize::MAX, usize::MAX), usize::MAX);
        let plane = super::super::tests::plane(0.);
        let (map, _) = bake(
            &plane,
            &plane,
            None,
            DetailBakeOptions {
                size: 16,
                inward: 0.1,
                outward: 0.1,
            },
            Settings {
                curvature: true,
                resolution: 16,
                ..Default::default()
            },
            &|| false,
        )
        .unwrap();
        let map = map.unwrap();
        assert!(
            map.pixels
                .iter()
                .zip(&map.valid)
                .any(|(&value, &valid)| valid && value == 0.)
        );
    }
    #[test]
    fn mask_curvature_sphere_vertices_and_inverse_scale_oracle() {
        for scale in [1., 2., 0.5] {
            let (values, closed) = curvature(&octahedron(scale), &|| false).unwrap();
            assert!(closed);
            assert!(
                values.iter().all(|v| (v - 1. / scale).abs() < 1e-5),
                "{values:?}"
            );
        }
    }
    #[test]
    fn mask_thickness_closed_shell_ray_oracle() {
        let mesh = octahedron(1.);
        let surface = Surface::new(&mesh, &|| false).unwrap();
        let point = Vec3(1. / 3., 1. / 3., 1. / 3.);
        let ray = Vec3(-1., -1., -1.).norm();
        let mut work = 1_000_000;
        let (mut low, mut high) = (1e-6, 3.);
        for _ in 0..22 {
            let mid = (low + high) * 0.5;
            if surface
                .occludes(point, ray, [1e-6, mid], Some(0), &mut work, &|| false)
                .unwrap()
            {
                high = mid
            } else {
                low = mid
            }
        }
        assert!((high as f32 - 2. / 3_f32.sqrt()).abs() < 1e-5);
    }
    #[test]
    fn mask_curvature_plane_and_scale_oracles() {
        let plane = super::super::tests::plane(0.);
        let (values, closed) = curvature(&plane, &|| false).unwrap();
        assert!(!closed);
        assert!(values.iter().all(|v| v.abs() < 1e-6));
        let settings = Settings {
            thickness: true,
            ..Default::default()
        };
        assert!(
            bake(
                &plane,
                &plane,
                None,
                DetailBakeOptions {
                    size: 16,
                    inward: 0.1,
                    outward: 0.1
                },
                settings,
                &|| false
            )
            .unwrap_err()
            .contains("closed")
        );
    }
}

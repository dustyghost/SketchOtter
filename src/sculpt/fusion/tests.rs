use super::*;

pub(crate) fn tube(n: usize, bottom: f32, top: f32, radius: f32) -> Mesh {
    let mut mesh = Mesh::default();
    for z in [bottom, top] {
        for i in 0..n {
            let angle = i as f32 * std::f32::consts::TAU / n as f32;
            mesh.vertices
                .push(Vec3(radius * angle.cos(), radius * angle.sin(), z));
            mesh.mask.push(0.);
        }
    }
    for i in 0..n {
        let j = (i + 1) % n;
        mesh.push_polygon(&[i, j, j + n, i + n], 0, false);
    }
    mesh
}

#[test]
fn open_ends_preserve_sources_and_join_unequal_loops() {
    for (a_count, b_count) in [(8, 8), (8, 12), (7, 13)] {
        let a = tube(a_count, -2., -0.5, 0.7);
        let b = tube(b_count, 0.5, 2., 1.);
        let mesh = merge(&a, &b).unwrap();
        let loops = boundaries(&mesh).unwrap();
        let first = &loops
            .iter()
            .find(|l| (l.center.2 + 0.5).abs() < 0.01)
            .unwrap()
            .vertices;
        let second = &loops
            .iter()
            .find(|l| (l.center.2 - 0.5).abs() < 0.01)
            .unwrap()
            .vertices;
        for segments in [1, 4, 9] {
            let joined = bridge(
                &mesh,
                first,
                second,
                JoinOptions {
                    segments,
                    ..Default::default()
                },
                &|| false,
            )
            .unwrap();
            assert_eq!(boundaries(&joined).unwrap().len(), 2);
            assert_eq!(&joined.vertices[..mesh.vertices.len()], mesh.vertices);
            assert_eq!(&joined.triangles[..mesh.triangles.len()], mesh.triangles);
            assert_eq!(&joined.quads[..mesh.quads.len()], mesh.quads);
            assert_eq!(&joined.mask[..mesh.mask.len()], mesh.mask);
            let mut incident = BTreeMap::<_, usize>::new();
            for t in &joined.triangles {
                for i in 0..3 {
                    *incident.entry(edge(t[i], t[(i + 1) % 3])).or_default() += 1;
                }
            }
            for ring in [first, second] {
                for i in 0..ring.len() {
                    assert_eq!(incident[&edge(ring[i], ring[(i + 1) % ring.len()])], 2);
                }
            }
        }
    }
}

#[test]
fn open_ends_keep_uvs_materials_groups_and_reject_protected_rims() {
    let mut a = tube(8, -2., -0.5, 0.7);
    let mut b = tube(12, 0.5, 2., 0.9);
    for mesh in [&mut a, &mut b] {
        mesh.uv = UvMap {
            topology: mesh.triangles.clone(),
            corners: vec![[[0., 0.], [1., 0.], [0., 1.]]; mesh.triangles.len()],
            ..Default::default()
        };
        mesh.create_vertex_group("Source".into(), 0.5, true)
            .unwrap();
        mesh.materials = vec![super::super::Material::default(); mesh.vertices.len()];
        mesh.hidden_faces.resize(mesh.triangles.len(), false);
    }
    b.materials[0].base_color = [0.2, 0.7, 0.4];
    let mesh = merge(&a, &b).unwrap();
    let loops = boundaries(&mesh).unwrap();
    let first = &loops[1].vertices;
    let second = &loops[2].vertices;
    let joined = bridge(&mesh, first, second, JoinOptions::default(), &|| false).unwrap();
    assert!(joined.uv.current(&joined));
    assert_eq!(&joined.uv.corners[..mesh.triangles.len()], mesh.uv.corners);
    assert_eq!(&joined.materials[..mesh.vertices.len()], mesh.materials);
    for (old, new) in mesh.vertex_groups.iter().zip(&joined.vertex_groups) {
        assert_eq!(&new.weights[..mesh.vertices.len()], old.weights);
    }
    assert!(joined.uv.removed[mesh.triangles.len()..].iter().all(|x| *x));
    assert!(bridge(&mesh, first, second, JoinOptions::default(), &|| true).is_err());
    let mut protected = mesh.clone();
    protected.mask[first[0]] = 0.1;
    assert!(
        bridge(&protected, first, second, JoinOptions::default(), &|| false)
            .unwrap_err()
            .contains("mask")
    );
    let mut hidden = mesh.clone();
    hidden.hidden_faces[0] = true;
    let lower = &loops[0].vertices;
    assert!(
        bridge(&hidden, lower, second, JoinOptions::default(), &|| false)
            .unwrap_err()
            .contains("Show")
    );
}

#[test]
fn fusion_intersection_keeps_distant_faces_and_removes_buried_surfaces() {
    let mut a = super::super::Primitive::for_kind(super::super::PrimitiveKind::UvSphere)
        .mesh()
        .unwrap();
    let mut b = a.clone();
    for p in &mut a.vertices {
        *p = *p + Vec3(-0.3, 0., 0.);
    }
    for p in &mut b.vertices {
        *p = *p + Vec3(0.3, 0.03, 0.02);
    }
    let (joined, report) = fuse(&a, &b, 1, JoinOptions::default(), &|| false).unwrap();
    joined.validate_closed().unwrap();
    assert_eq!(report.joins, 1);
    assert!(report.removed_faces.iter().all(|n| *n > 0));
    assert!(report.retained_faces > 0);
    assert_eq!(&joined.vertices[..a.vertices.len()], a.vertices);
    assert_eq!(
        &joined.vertices[a.vertices.len()..a.vertices.len() + b.vertices.len()],
        b.vertices
    );
    let faces: BTreeSet<_> = joined.triangles.iter().copied().collect();
    for t in &a.triangles {
        if t.iter().all(|&v| a.vertices[v].0 < -0.5) {
            assert!(faces.contains(t));
        }
    }
    let mut far = b.clone();
    for p in &mut far.vertices {
        p.0 += 10.;
    }
    assert!(
        fuse(&a, &far, 0, JoinOptions::default(), &|| false)
            .unwrap_err()
            .contains("do not cross")
    );
}

#[test]
fn open_ends_reject_obstructing_surfaces_and_folded_connectors() {
    let a = tube(8, -2., -0.5, 0.7);
    let b = tube(12, 0.5, 2., 1.);
    let mut mesh = merge(&a, &b).unwrap();
    let loops = boundaries(&mesh).unwrap();
    let first = loops[1].vertices.clone();
    let second = loops[2].vertices.clone();
    let base = mesh.vertices.len();
    mesh.vertices.extend([
        Vec3(-3., -3., 0.),
        Vec3(3., -3., 0.),
        Vec3(3., 3., 0.),
        Vec3(-3., 3., 0.),
    ]);
    mesh.mask.resize(mesh.vertices.len(), 0.);
    mesh.polygroups.resize(mesh.triangles.len(), 0);
    mesh.hidden_faces.resize(mesh.triangles.len(), false);
    mesh.push_polygon(&[base, base + 1, base + 2, base + 3], 0, false);
    assert!(
        bridge(&mesh, &first, &second, JoinOptions::default(), &|| false)
            .unwrap_err()
            .contains("intersects")
    );
}

#[test]
fn open_ends_accept_offset_nonplanar_rims_and_keep_unselected_holes() {
    let a = tube(9, -2., -0.5, 0.7);
    let mut b = tube(14, 0.5, 2., 0.9);
    for p in &mut b.vertices {
        let wave = 0.035 * (p.0 * 4.).sin();
        *p = p.rotated(Vec3(0., 1., 0.), 0.15) + Vec3(0.15, 0.07, wave);
    }
    let mesh = merge(&a, &b).unwrap();
    let loops = boundaries(&mesh).unwrap();
    let joined = bridge(
        &mesh,
        &loops[1].vertices,
        &loops[2].vertices,
        JoinOptions::default(),
        &|| false,
    )
    .unwrap();
    let left = boundaries(&joined).unwrap();
    assert_eq!(left.len(), 2);
    assert_eq!(left[0].vertices, loops[0].vertices);
    assert_eq!(left[1].vertices, loops[3].vertices);
    assert_eq!(&joined.triangles[..mesh.triangles.len()], mesh.triangles);
    assert_eq!(&joined.vertices[..mesh.vertices.len()], mesh.vertices);
    assert!(
        bridge(
            &mesh,
            &loops[1].vertices,
            &loops[1].vertices,
            JoinOptions::default(),
            &|| false
        )
        .is_err()
    );
}

#[test]
fn fusion_rejects_branched_vertex_fans_and_invalid_settings() {
    let a = tube(6, -2., -0.5, 0.7);
    let b = tube(8, 0.5, 2., 0.9);
    let mesh = merge(&a, &b).unwrap();
    let loops = boundaries(&mesh).unwrap();
    for options in [
        JoinOptions {
            twist: i32::MIN,
            ..Default::default()
        },
        JoinOptions {
            segments: 0,
            ..Default::default()
        },
        JoinOptions {
            curvature: f32::NAN,
            ..Default::default()
        },
    ] {
        assert!(
            bridge(
                &mesh,
                &loops[1].vertices,
                &loops[2].vertices,
                options,
                &|| false
            )
            .is_err()
        );
    }
    let mut cube = super::super::Primitive::for_kind(super::super::PrimitiveKind::Cube)
        .mesh()
        .unwrap();
    let offset = cube.vertices.len();
    let extra = cube.clone();
    cube = merge(&cube, &extra).unwrap();
    for p in &mut cube.vertices[offset..] {
        *p = *p + Vec3(3., 3., 3.);
    }
    // Identify only a corner vertex between otherwise disconnected closed shells.
    for t in &mut cube.triangles {
        for v in t {
            if *v == offset {
                *v = 0;
            }
        }
    }
    for q in &mut cube.quads {
        for v in q {
            if *v == offset {
                *v = 0;
            }
        }
    }
    assert!(validate_surface(&cube).unwrap_err().contains("face fan"));
}

#[test]
fn fusion_checks_budgets_and_cancels_during_connector_work() {
    let mesh = merge(&tube(8, -2., -0.5, 0.7), &tube(12, 0.5, 2., 0.9)).unwrap();
    let loops = boundaries(&mesh).unwrap();
    super::super::capacity::with_test_capacity(
        super::super::capacity::MeshCapacity {
            vertices: mesh.vertices.len(),
            triangles: mesh.triangles.len(),
        },
        || {
            assert!(
                bridge(
                    &mesh,
                    &loops[1].vertices,
                    &loops[2].vertices,
                    JoinOptions::default(),
                    &|| false
                )
                .unwrap_err()
                .contains("budget")
            );
        },
    );
    let calls = std::cell::Cell::new(0);
    let cancel = || {
        calls.set(calls.get() + 1);
        calls.get() > 5
    };
    assert!(
        bridge(
            &mesh,
            &loops[1].vertices,
            &loops[2].vertices,
            JoinOptions::default(),
            &cancel
        )
        .unwrap_err()
        .contains("cancelled")
    );
    assert!(calls.get() > 5);
    let rotated = bridge(
        &mesh,
        &loops[1].vertices,
        &loops[2].vertices,
        JoinOptions {
            twist: 1,
            curvature: 0.,
            ..Default::default()
        },
        &|| false,
    )
    .unwrap();
    assert_eq!(&rotated.vertices[..mesh.vertices.len()], mesh.vertices);
    assert_eq!(&rotated.triangles[..mesh.triangles.len()], mesh.triangles);
}

fn spheres(segments: [u32; 2], separation: f32) -> [Mesh; 2] {
    std::array::from_fn(|side| {
        let mut p = super::super::Primitive::for_kind(super::super::PrimitiveKind::UvSphere);
        p.segments = segments[side];
        p.rings = segments[side] / 2;
        let mut mesh = p.mesh().unwrap();
        let shift = if side == 0 {
            Vec3(-separation * 0.5, 0., 0.)
        } else {
            Vec3(separation * 0.5, 0.03, 0.02)
        };
        for p in &mut mesh.vertices {
            *p = *p + shift;
        }
        mesh
    })
}

pub(crate) fn small_cube(center: Vec3, scale: f32) -> Mesh {
    let mut primitive = super::super::Primitive::for_kind(super::super::PrimitiveKind::Cube);
    primitive.divisions = [1; 3];
    let mut mesh = primitive.mesh().unwrap();
    for p in &mut mesh.vertices {
        *p = *p * scale + center;
    }
    mesh
}

pub(crate) fn cap_tube_end(mesh: &mut Mesh, top: bool) {
    let n = mesh.vertices.len() / 2;
    let offset = if top { n } else { 0 };
    let center = mesh.vertices.len();
    mesh.vertices.push(Vec3(0., 0., mesh.vertices[offset].2));
    mesh.mask.push(0.);
    for i in 0..n {
        let a = offset + i;
        let b = offset + (i + 1) % n;
        mesh.push_polygon(&if top { [center, a, b] } else { [center, b, a] }, 0, false);
    }
}

#[test]
fn fusion_culls_nested_shells_without_creating_spurious_cut_loops() {
    let [a, b] = spheres([48, 48], 0.6);
    let (exterior, _) = fuse(&a, &b, 1, JoinOptions::default(), &|| false).unwrap();
    // This cube is inside A but crosses B. Its inward-facing child is two shells deep.
    let center = Vec3(-0.7, 0.03, 0.02);
    let cube = small_cube(center, 0.12);
    let mut nested = small_cube(center, 0.03);
    nested.quads.clear();
    for triangle in &mut nested.triangles {
        triangle.swap(1, 2);
    }
    let inner = merge(&cube, &nested).unwrap();
    let mut source = merge(&a, &inner).unwrap();
    let (joined, report) = fuse(&source, &b, 1, JoinOptions::default(), &|| false).unwrap();
    assert_eq!(report.enclosed_faces, inner.polygons().len());
    assert_eq!(report.joins, 1);
    assert_eq!(compact(joined), compact(exterior));
    source.mask[a.vertices.len()] = 1.;
    assert!(
        fuse(&source, &b, 1, JoinOptions::default(), &|| false)
            .unwrap_err()
            .contains("masked")
    );
}

#[test]
fn fusion_keeps_components_exposed_through_a_tunnel() {
    let p = super::super::Primitive::for_kind(super::super::PrimitiveKind::Torus);
    let torus = p.mesh().unwrap();
    let exposed = merge(&torus, &small_cube(Vec3::default(), 0.04)).unwrap();
    let mesh = merge(&exposed, &small_cube(Vec3(p.radius, 0., 0.), 0.04)).unwrap();
    let buried = spatial::enclosed_triangles(&mesh, true, &|| false).unwrap();
    assert!(buried[..exposed.triangles.len()].iter().all(|&b| !b));
    assert!(buried[exposed.triangles.len()..].iter().all(|&b| b));
}

#[test]
fn open_ends_cull_only_when_closed_and_only_inside_the_actual_surface() {
    let inner = small_cube(Vec3::default(), 0.08);
    // This shell is inside the joined tube's bounding box, outside its octagonal cross-section.
    let outside = small_cube(Vec3(0.85, 0.85, 0.), 0.03);
    for closed in [false, true] {
        let mut a = tube(8, -1., -0.35, 1.);
        let mut b = tube(8, 0.35, 1., 1.);
        if closed {
            cap_tube_end(&mut a, false);
        }
        cap_tube_end(&mut b, true);
        let source = merge(&merge(&a, &b).unwrap(), &outside).unwrap();
        let with_inside = merge(&source, &inner).unwrap();
        let rings = boundaries(&source).unwrap();
        let first = &rings
            .iter()
            .find(|r| r.center.2 < 0. && r.center.2 > -0.5)
            .unwrap()
            .vertices;
        let second = &rings.iter().find(|r| r.center.2 > 0.).unwrap().vertices;
        let (joined, report) =
            join_open_ends(&with_inside, first, second, JoinOptions::default(), &|| {
                false
            })
            .unwrap();
        if closed {
            let baseline =
                bridge(&source, first, second, JoinOptions::default(), &|| false).unwrap();
            assert_eq!(report.enclosed_faces, inner.polygons().len());
            assert_eq!(report.retained_triangles, source.triangles.len());
            assert_eq!(compact(joined), compact(baseline));
        } else {
            assert_eq!(report.enclosed_faces, 0);
            assert_eq!(
                &joined.triangles[..with_inside.triangles.len()],
                with_inside.triangles
            );
        }
    }
}

#[test]
fn fusion_preserves_retained_face_attributes_through_compaction() {
    let [mut a, mut b] = spheres([48, 48], 0.6);
    for (side, mesh) in [&mut a, &mut b].into_iter().enumerate() {
        mesh.uv = UvMap {
            topology: mesh.triangles.clone(),
            corners: vec![[[0.1, 0.2], [0.3, 0.4], [0.5, 0.6]]; mesh.triangles.len()],
            masks: vec![[0.1, 0.2, 0.3]; mesh.triangles.len()],
            ..Default::default()
        };
        mesh.create_vertex_group("Shared name".into(), 0.5, true)
            .unwrap();
        mesh.vertex_groups[0]
            .weights
            .fill(if side == 0 { 0.3 } else { 0.7 });
        mesh.materials = vec![super::super::Material::default(); mesh.vertices.len()];
        mesh.hidden_faces.resize(mesh.triangles.len(), false);
        for (i, p) in mesh.vertices.iter().enumerate() {
            mesh.materials[i].base_color = [(i % 7) as f32 / 7., 0.2, 0.8];
            if (side == 0 && p.0 < -1.) || (side == 1 && p.0 > 1.) {
                mesh.mask[i] = 0.6;
            }
        }
        for (i, t) in mesh.triangles.iter().enumerate() {
            if t.iter().all(|&v| mesh.mask[v] > 0.) {
                mesh.hidden_faces[i] = true;
                mesh.creases.push(edge(t[0], t[1]));
                mesh.uv.seams.push(edge(t[0], t[1]));
            }
        }
        mesh.creases.sort_unstable();
        mesh.creases.dedup();
        mesh.uv.seams.sort_unstable();
        mesh.uv.seams.dedup();
    }
    let source = merge(&a, &b).unwrap();
    let (joined, report) = fuse(&a, &b, 1, JoinOptions::default(), &|| false).unwrap();
    // Source indices are an explicit identity/offset correspondence until compact.
    let source_faces: BTreeMap<_, _> = source
        .triangles
        .iter()
        .enumerate()
        .map(|(i, &t)| (t, i))
        .collect();
    for (i, t) in joined.triangles[..report.retained_triangles]
        .iter()
        .enumerate()
    {
        let old = source_faces[t];
        assert_eq!(joined.polygroups[i], source.polygroups[old]);
        assert_eq!(joined.hidden_faces[i], source.hidden_faces[old]);
        assert_eq!(joined.uv.corners[i], source.uv.corners[old]);
        assert_eq!(joined.uv.masks[i], source.uv.masks[old]);
    }
    let used: BTreeSet<_> = joined.triangles.iter().flatten().copied().collect();
    let mapping: BTreeMap<_, _> = used
        .iter()
        .enumerate()
        .map(|(new, &old)| (old, new))
        .collect();
    let compacted = compact(joined.clone());
    compacted.validate().unwrap();
    assert!(compacted.uv.current(&compacted));
    for (&old, &new) in &mapping {
        assert_eq!(compacted.vertices[new], joined.vertices[old]);
        assert_eq!(compacted.mask[new], joined.mask[old]);
        assert_eq!(compacted.materials[new], joined.materials[old]);
        for (a, b) in compacted.vertex_groups.iter().zip(&joined.vertex_groups) {
            assert_eq!(a.weights[new], b.weights[old]);
        }
    }
    for (old, new) in joined.quads.iter().zip(&compacted.quads) {
        assert_eq!(old.map(|v| mapping[&v]), *new);
    }
    assert_eq!(compacted.uv.corners, joined.uv.corners);
    assert_eq!(
        compacted.creases,
        joined
            .creases
            .iter()
            .map(|e| e.map(|v| mapping[&v]))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        compacted.uv.seams,
        joined
            .uv
            .seams
            .iter()
            .map(|e| e.map(|v| mapping[&v]))
            .collect::<Vec<_>>()
    );
    a.mask.fill(0.1);
    assert!(
        fuse(&a, &b, 1, JoinOptions::default(), &|| false)
            .unwrap_err()
            .contains("masked")
    );
}

#[test]
fn fusion_handles_multiple_regions_mixed_density_and_shallow_overlap() {
    for (counts, separation, multiple) in [
        ([48, 48], 0.6, true),
        ([48, 36], 0.6, false),
        ([48, 48], 1.7, false),
    ] {
        let [mut a, mut b] = spheres(counts, separation);
        // One source is triangle-only; the other retains its mixed sphere poles/quads.
        a.quads.clear();
        if multiple {
            let mut extra_a = a.clone();
            let mut extra_b = b.clone();
            for mesh in [&mut extra_a, &mut extra_b] {
                for p in &mut mesh.vertices {
                    p.2 += 5.;
                }
            }
            a = merge(&a, &extra_a).unwrap();
            b = merge(&b, &extra_b).unwrap();
        }
        let (joined, r) = fuse(
            &a,
            &b,
            1,
            JoinOptions {
                segments: 2,
                curvature: 0.,
                twist: 0,
            },
            &|| false,
        )
        .unwrap_or_else(|e| {
            panic!("{counts:?}, separation {separation}, multiple {multiple}: {e}")
        });
        joined.validate_closed().unwrap();
        assert_eq!(r.joins, if multiple { 2 } else { 1 });
    }
    let [a, mut b] = spheres([24, 24], 0.6);
    b.quads.clear();
    for t in &mut b.triangles {
        t.swap(1, 2);
    }
    assert!(
        fuse(&a, &b, 1, JoinOptions::default(), &|| false)
            .unwrap_err()
            .contains("outward")
    );
}

#[test]
#[ignore = "manual dense-source timing and RSS measurement"]
fn fusion_dense_source_profile() {
    for count in [48, 96, 192] {
        let [a, b] = spheres([count, count], 1.7);
        let input = a.triangles.len() + b.triangles.len();
        let start = std::time::Instant::now();
        let (joined, r) = fuse(
            &a,
            &b,
            2,
            JoinOptions {
                segments: 2,
                curvature: 0.,
                twist: 0,
            },
            &|| false,
        )
        .unwrap();
        let seconds = start.elapsed().as_secs_f64();
        let patch = joined.triangles.len() - r.retained_triangles;
        let rss = std::fs::read_to_string("/proc/self/status")
            .unwrap_or_default()
            .lines()
            .find(|l| l.starts_with("VmHWM:"))
            .unwrap_or("peak RSS unavailable")
            .to_owned();
        eprintln!(
            "fusion input_triangles={input}, retained_triangles={}, patch_triangles={patch}, elapsed_seconds={seconds:.3}, {rss}",
            r.retained_triangles
        );
        joined.validate_closed().unwrap();
    }
}

#[test]
#[ignore = "manual UV-mapped source preparation timing"]
fn fusion_uv_merge_profile() {
    for segments in [48, 96, 144] {
        let [mut a, mut b] = spheres([segments; 2], 1.7);
        for mesh in [&mut a, &mut b] {
            mesh.uv.topology = mesh.triangles.clone();
            mesh.uv.corners = vec![[[0., 0.], [1., 0.], [0., 1.]]; mesh.triangles.len()];
        }
        let mut elapsed = Vec::new();
        for _ in 0..3 {
            let start = std::time::Instant::now();
            let merged = merge(&a, &b).unwrap();
            elapsed.push(start.elapsed());
            assert!(merged.uv.current(&merged));
        }
        elapsed.sort_unstable();
        eprintln!(
            "{} source triangles, median merge {:?}",
            a.triangles.len() + b.triangles.len(),
            elapsed[1]
        );
    }
}

#[test]
fn fusion_open_ends_keep_marked_seams_before_unwrap() {
    let mut a = tube(8, -2., -0.5, 0.7);
    let mut b = tube(12, 0.5, 2., 0.9);
    a.uv.seams.push([0, 8]);
    b.uv.seams.push([1, 13]);
    let offset = a.vertices.len();
    for mapped in [false, true] {
        if mapped {
            b.uv.topology = b.triangles.clone();
            b.uv.corners = vec![[[0., 0.], [1., 0.], [0., 1.]]; b.triangles.len()];
            b.uv.remove_islands(&[0]).unwrap();
            b.uv.masks = vec![[0.2, 0.3, 0.4]; b.triangles.len()];
        }
        let mesh = merge(&a, &b).unwrap();
        let loops = boundaries(&mesh).unwrap();
        let (joined, _) = join_open_ends(
            &mesh,
            &loops[1].vertices,
            &loops[2].vertices,
            JoinOptions::default(),
            &|| false,
        )
        .unwrap();
        let joined = compact(joined);
        assert_eq!(joined.uv.seams, [[0, 8], [offset + 1, offset + 13]]);
        assert_eq!(joined.uv.current(&joined), mapped);
        if mapped {
            let b_start = a.triangles.len();
            let patch = b_start + b.triangles.len();
            assert_eq!(joined.uv.corners[b_start..patch], b.uv.corners);
            assert_eq!(joined.uv.masks[b_start..patch], b.uv.masks);
            assert!((0..b_start).all(|f| !joined.uv.mapped(f)));
            assert!(!joined.uv.mapped(b_start));
            assert!((b_start + 1..patch).all(|f| joined.uv.mapped(f)));
            assert!((patch..joined.triangles.len()).all(|f| !joined.uv.mapped(f)));
        }
    }
}

#[test]
fn fusion_intersection_keeps_exposed_seam_marks_before_unwrap() {
    let [mut a, mut b] = spheres([48, 48], 0.6);
    let mut expected = Vec::new();
    for (mesh, outward) in [(&mut a, -1.), (&mut b, 1.)] {
        let edge_beyond = |axis: f32, threshold: f32| {
            let t = mesh
                .triangles
                .iter()
                .find(|t| t.iter().all(|&v| axis * mesh.vertices[v].0 > threshold))
                .unwrap();
            edge(t[0], t[1])
        };
        let exposed = edge_beyond(outward, 1.);
        let buried = edge_beyond(-outward, 0.6);
        mesh.uv.seams = vec![exposed, buried];
        expected.push(exposed.map(|i| mesh.vertices[i]));
    }
    let (joined, _) = fuse(&a, &b, 1, JoinOptions::default(), &|| false).unwrap();
    let joined = compact(joined);
    assert!(joined.uv.corners.is_empty());
    assert_eq!(
        joined
            .uv
            .seams
            .iter()
            .map(|s| s.map(|v| joined.vertices[v]))
            .collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn fusion_uv_rejects_stale_maps_and_seams_before_reindexing_sources() {
    let a = tube(8, -2., -0.5, 0.7);
    let mut b = tube(12, 0.5, 2., 0.9);
    for seam in [[0, 6], [0, usize::MAX]] {
        b.uv.seams = vec![seam];
        assert!(merge(&a, &b).unwrap_err().contains("seams"));
    }
    b.uv.seams.clear();
    b.uv.corners = vec![[[0.; 2]; 3]; b.triangles.len()];
    b.uv.topology = b.triangles.clone();
    b.uv.topology.swap(0, 1);
    assert!(merge(&a, &b).unwrap_err().contains("inactive UV"));
}

#[test]
fn fusion_uv_preserves_texture_bindings_on_mapped_faces() {
    use super::super::texture::{Channel, Texture};
    let mut a = tube(8, -2., -0.5, 0.7);
    a.uv.corners = vec![[[0.; 2]; 3]; a.triangles.len()];
    a.uv.topology = a.triangles.clone();
    let mut b = a.clone();
    a.uv.textures = [Channel::Color, Channel::Roughness]
        .into_iter()
        .map(|channel| Texture::new(channel, 32, &Default::default()).unwrap())
        .collect();
    for (left, right) in [(&a, &b), (&b, &a)] {
        assert!(merge(left, right).unwrap_err().contains("shared atlas"));
    }
    b.uv.removed = vec![true; b.triangles.len()];
    let merged = merge(&b, &a).unwrap();
    assert_eq!(merged.uv.textures, a.uv.textures);
    assert!((0..b.triangles.len()).all(|f| !merged.uv.mapped(f)));
    b.uv.removed.clear();
    b.uv.textures = a.uv.textures.iter().rev().cloned().collect();
    assert_eq!(merge(&a, &b).unwrap().uv.textures, a.uv.textures);
    b.uv.textures[0].pixels.u16_mut()[0] ^= 1;
    assert!(merge(&a, &b).unwrap_err().contains("shared atlas"));
}

/// Unequal, relief-covered parts with seam marks. The thin plate sits just above the join.
pub(crate) fn relief_parts(segments: u32) -> [Mesh; 2] {
    let [mut left, mut right] = spheres([segments, segments - 8], 1.6);
    for (mesh, center) in [
        (&mut left, Vec3(-0.8, 0., 0.)),
        (&mut right, Vec3(0.8, 0.03, 0.02)),
    ] {
        for p in &mut mesh.vertices {
            let d = *p - center;
            let relief = 0.045 * (16. * d.1).cos() * (9. * d.2).cos();
            *p = center + d * (1. + relief);
        }
        let face = mesh
            .triangles
            .iter()
            .find(|t| t.iter().all(|&i| mesh.vertices[i].0.abs() > 1.))
            .unwrap();
        mesh.uv.seams.push(edge(face[0], face[1]));
    }
    let mut plate = small_cube(Vec3::default(), 1.);
    for p in &mut plate.vertices {
        *p = Vec3(0.12 * p.0, 0.012 * p.1 + 0.84, 0.12 * p.2);
    }
    [merge(&left, &plate).unwrap(), right]
}

#[cfg(target_os = "linux")]
pub(crate) fn fluted_open_parts() -> [Mesh; 2] {
    [(96, -1.4, -0.22), (112, 0.22, 1.4)].map(|(sides, start, end)| {
        let mut mesh = Mesh::default();
        for row in 0..=64 {
            let t = row as f32 / 64.;
            let z = start + (end - start) * t;
            for i in 0..sides {
                let angle = i as f32 * std::f32::consts::TAU / sides as f32;
                let radius = 0.56 + 0.04 * (10. * angle + 2. * z).cos() + 0.035 * (14. * z).cos();
                mesh.vertices
                    .push(Vec3(radius * angle.cos(), radius * angle.sin(), z));
                mesh.mask.push(0.);
                if row > 0 {
                    let lo = (row - 1) * sides;
                    let hi = row * sides;
                    let j = (i + 1) % sides;
                    mesh.push_polygon(&[lo + i, lo + j, hi + j, hi + i], 0, false);
                }
            }
        }
        mesh.uv.seams = (0..64).map(|r| [r * sides, (r + 1) * sides]).collect();
        mesh
    })
}

#[test]
fn fusion_relief_transition_deviation_and_thin_neighbor() {
    use crate::sculpt::projection::Surface;
    let [a, b] = relief_parts(48);
    let originals = [&a, &b].map(|m| Surface::new(m, &|| false).unwrap());
    let plate = *originals[0].components.last().unwrap();
    // The wider collar hits the underside of the nearby plate (y = 0.828).
    let blocked = fuse(
        &a,
        &b,
        2,
        JoinOptions {
            segments: 5,
            ..Default::default()
        },
        &|| false,
    )
    .unwrap_err();
    assert!(
        blocked.contains("intersects retained geometry"),
        "{blocked}"
    );
    for (segments, curvature) in [(4, 0.5), (5, 0.7)] {
        let (joined, report) = fuse(
            &a,
            &b,
            1,
            JoinOptions {
                segments,
                curvature,
                ..Default::default()
            },
            &|| false,
        )
        .unwrap();
        joined.validate_closed().unwrap();
        assert_eq!(report.joins, 1);
        let result = Surface::new(&joined, &|| false).unwrap();
        assert_eq!(result.components.iter().collect::<BTreeSet<_>>().len(), 2);
        // The last six source quads are the disjoint plate, including its top and bottom.
        for quad in a.quads.iter().rev().take(6) {
            assert!(joined.quads.contains(quad));
            for &i in quad {
                assert_eq!(joined.vertices[i], a.vertices[i]);
            }
        }
        assert_eq!(joined.uv.seams.len(), 2);
        let mut worst = 0_f32;
        let mut sum = 0.;
        let mut count = 0;
        for triangle in &joined.triangles[report.retained_triangles..] {
            let [p, q, r] = triangle.map(|v| joined.vertices[v]);
            for point in [p, q, r, (p + q + r) * (1. / 3.)] {
                let distance = originals
                    .iter()
                    .zip([Some(plate), None])
                    .filter_map(|(s, exclude)| {
                        s.nearest(point, 1., exclude, &mut 100_000)
                            .unwrap()
                            .map(|(_, _, d)| d)
                    })
                    .reduce(f32::min)
                    .unwrap();
                worst = worst.max(distance);
                sum += distance * distance;
                count += 1;
            }
        }
        assert!(count > 0);
        eprintln!(
            "collar 1, segments {segments}, curvature {curvature}, patch samples {count}, RMS {:.5}, max {worst:.5} model units",
            (sum / count as f32).sqrt()
        );
        assert!(
            worst < 0.16,
            "patch moved {worst} model units from the source surfaces"
        );
    }
}

#[test]
fn fusion_open_end_compaction_keeps_loose_modeling_geometry() {
    let mut a = tube(8, -1., -0.3, 0.4);
    let b = tube(12, 0.3, 1., 0.5);
    let loose = a.vertices.len();
    // An unreferenced slot forces the explicit point and edge to be renumbered.
    a.vertices.extend([
        Vec3(3., 0., 0.),
        Vec3(4., 0., 0.),
        Vec3(5., 0., 0.),
        Vec3(6., 0., 0.),
    ]);
    a.mask.resize(a.vertices.len(), 0.);
    a.loose_edges.push([loose + 1, loose + 2]);
    a.loose_vertices.push(loose + 3);
    let source = merge(&a, &b).unwrap();
    let rims = boundaries(&source).unwrap();
    let (mesh, _) = join_open_ends(
        &source,
        &rims[1].vertices,
        &rims[2].vertices,
        JoinOptions::default(),
        &|| false,
    )
    .unwrap();
    let joined = compact(mesh);
    joined.validate().unwrap();
    assert_eq!(
        joined.loose_edges[0].map(|v| joined.vertices[v]),
        [Vec3(4., 0., 0.), Vec3(5., 0., 0.)]
    );
    assert_eq!(joined.vertices[joined.loose_vertices[0]], Vec3(6., 0., 0.));
}

#[test]
fn fusion_rejects_contact_without_a_crossing_and_invalid_source_surfaces() {
    let a = small_cube(Vec3::default(), 1.);
    for (center, scale) in [
        (Vec3::default(), 1.),   // identical exterior
        (Vec3::default(), 0.25), // enclosed with no seam
        (Vec3(2., 0., 0.), 1.),  // common face
        (Vec3(2., 2., 2.), 1.),  // one touching corner
    ] {
        let b = small_cube(center, scale);
        assert!(
            fuse(&a, &b, 0, JoinOptions::default(), &|| false).is_err(),
            "center {center:?} scale {scale}"
        );
    }
    let crossing = merge(&a, &small_cube(Vec3(0.3, 0.2, 0.1), 1.)).unwrap();
    let target = small_cube(Vec3(0.7, 0., 0.), 0.5);
    assert!(fuse(&crossing, &target, 1, JoinOptions::default(), &|| false).is_err());
}

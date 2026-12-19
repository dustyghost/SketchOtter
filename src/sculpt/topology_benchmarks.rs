//! Manual CPU benchmarks for topology workflows.
use super::{
    AdaptiveBudget, AdaptiveSettings, Brush, Dab, Kind, Mesh, Primitive, PrimitiveKind, Project,
    QuadRemeshAlgorithm, Topology, Vec3, retopology,
};
use crate::sculpt::AdaptivePhase::BeforeDeformation;
use std::{cell::Cell, time::Instant};

#[derive(Clone, Copy, Default)]
struct ScanTotals {
    candidate_vertices: usize,
    candidate_faces: usize,
    adjacency_vertices: usize,
    adjacency_faces: usize,
    candidate_ms: f64,
    adjacency_ms: f64,
}

thread_local! {
    static SCANS: Cell<Option<ScanTotals>> = const { Cell::new(None) };
}

pub(super) fn scan_start() -> Option<Instant> {
    SCANS.get().map(|_| Instant::now())
}

pub(super) fn record_candidate_scan(start: Instant, vertices: usize, faces: usize) {
    let mut totals = SCANS.get().unwrap();
    totals.candidate_vertices += vertices;
    totals.candidate_faces += faces;
    totals.candidate_ms += start.elapsed().as_secs_f64() * 1_000.;
    SCANS.set(Some(totals));
}

pub(super) fn record_adjacency_scan(start: Instant, vertices: usize, faces: usize) {
    let mut totals = SCANS.get().unwrap();
    totals.adjacency_vertices += vertices;
    totals.adjacency_faces += faces;
    totals.adjacency_ms += start.elapsed().as_secs_f64() * 1_000.;
    SCANS.set(Some(totals));
}

fn max_vertex_distance(from: &Mesh, to: &Mesh) -> f32 {
    let reference = super::projection::Surface::new(to, &|| false).unwrap();
    from.vertices.iter().fold(0_f32, |max, &point| {
        let (_, _, distance) = reference
            .nearest(point, 10., None, &mut 100_000)
            .unwrap()
            .expect("benchmark surfaces stay within the search distance");
        max.max(distance)
    })
}

fn percentile(samples: &mut [f64], percent: usize) -> f64 {
    samples.sort_unstable_by(f64::total_cmp);
    samples[(samples.len() * percent).div_ceil(100) - 1]
}

#[test]
#[ignore = "manual CPU benchmark"]
fn topology_benchmark_matched_quads() {
    let mut sphere = Primitive::for_kind(PrimitiveKind::Icosphere);
    sphere.subdivisions = 2;
    let mut torus = Primitive::for_kind(PrimitiveKind::Torus);
    torus.segments = 32;
    let mut fixtures = vec![
        ("icosphere", sphere.mesh().unwrap(), 16),
        ("torus", torus.mesh().unwrap(), 16),
    ];
    if let Some(path) = std::env::var_os("CLAY_REVIEW_PROJECT") {
        let project: Project = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        fixtures.push((
            "saved_project",
            project.mesh,
            project.mesh_settings.resolution,
        ));
    }
    for (name, input, resolution) in fixtures {
        let optimized = || {
            input.remesh_algorithm_cancellable(
                resolution,
                Topology::Quads,
                QuadRemeshAlgorithm::Optimized,
                &|| false,
            )
        };
        let reference = optimized().expect("Optimised Quads fixture");
        let target = reference.quads.len();
        assert!(target > 0);
        let guided = || {
            input
                .guided_retopology(
                    retopology::Options {
                        target,
                        ..Default::default()
                    },
                    None,
                    &|| false,
                )
                .map(|layout| layout.mesh)
        };
        for (method, run) in [
            ("optimised", &optimized as &dyn Fn() -> Result<Mesh, String>),
            ("integer_grid", &guided),
        ] {
            let mut elapsed = Vec::new();
            let mut output = None;
            for _ in 0..3 {
                let start = Instant::now();
                let result = run();
                elapsed.push(start.elapsed().as_secs_f64() * 1_000.);
                match result {
                    Ok(mesh) => output = Some(mesh),
                    Err(error) => {
                        eprintln!("{name} {method} target={target} failed: {error}");
                        output = None;
                        break;
                    }
                }
            }
            let Some(output) = output else {
                continue;
            };
            output.validate().unwrap();
            if let Some(directory) = std::env::var_os("CLAY_QUAD_REVIEW_OUTPUT") {
                let directory = std::path::PathBuf::from(directory);
                std::fs::create_dir_all(&directory).unwrap();
                let file = directory.join(format!("{name}-{method}.json"));
                std::fs::write(file, serde_json::to_vec(&output).unwrap()).unwrap();
            }
            let quads = output.quads.len();
            let mut valence = vec![0; output.vertices.len()];
            for &vertex in output.quads.iter().flatten() {
                valence[vertex] += 1;
            }
            let poles = valence.into_iter().filter(|&degree| degree != 4).count();
            let density_delta = (quads as f64 / target as f64 - 1.).abs();
            let max_output_to_input = max_vertex_distance(&output, &input);
            let max_input_to_output = max_vertex_distance(&input, &output);
            eprintln!(
                "{name} {method} target={target} quads={quads} within_10_percent={} \
                 irregular_valence={poles} output_to_input_max={max_output_to_input:.5} \
                 input_to_output_max={max_input_to_output:.5} median_ms={:.3} max_ms={:.3}",
                density_delta <= 0.1,
                percentile(&mut elapsed, 50),
                percentile(&mut elapsed, 100),
            );
        }
    }
}

fn adaptive_fixture(copies: usize) -> Mesh {
    let mut cube = Primitive::for_kind(PrimitiveKind::Cube);
    cube.divisions = [24; 3];
    let patch = cube.mesh().unwrap();
    let mut mesh = Mesh::default();
    for i in 0..copies {
        let offset = mesh.vertices.len();
        let shift = Vec3(4. * i as f32, 0., 0.);
        mesh.vertices
            .extend(patch.vertices.iter().map(|&v| v + shift));
        mesh.triangles
            .extend(patch.triangles.iter().map(|face| face.map(|v| v + offset)));
    }
    mesh.mask.resize(mesh.vertices.len(), 0.);
    mesh.validate().unwrap();
    mesh
}

#[test]
#[ignore = "manual CPU benchmark"]
fn topology_benchmark_local_adaptive() {
    let output = std::env::var_os("CLAY_ADAPTIVE_REVIEW_OUTPUT").map(std::path::PathBuf::from);
    if let Some(output) = &output {
        std::fs::create_dir_all(output).unwrap();
    }
    for copies in [1, 4, 16] {
        let fixture = adaptive_fixture(copies);
        for (case, kind, detail, radius, z, expected_direction) in [
            ("split", Kind::Standard, 8., 0.55, 1., 1),
            ("mirrored_split", Kind::Standard, 8., 0.55, 1., 1),
            ("collapse", Kind::Decimate, 32., 0.55, 1., -1),
            ("no_edit", Kind::Standard, 8., 0.55, 3., 0),
            ("broad", Kind::Standard, 2., 3., 1., 1),
        ] {
            let brush = Brush::new(kind);
            let settings = AdaptiveSettings {
                enabled: true,
                relative: true,
                simplify: kind == Kind::Decimate,
                detail,
                ..Default::default()
            };
            let dab = Dab {
                center: Vec3(0., 0., z),
                normal: Vec3(0., 0., 1.),
                right: Vec3(1., 0., 0.),
                up: Vec3(0., 1., 0.),
                radius,
                pressure: 1.,
                delta: Vec3::default(),
                invert: false,
            };
            let mirrored = [
                Dab {
                    center: dab.center - Vec3(0.3, 0., 0.),
                    ..dab
                },
                Dab {
                    center: dab.center + Vec3(0.3, 0., 0.),
                    ..dab
                },
            ];
            let dabs = if case == "mirrored_split" {
                mirrored.as_slice()
            } else {
                std::slice::from_ref(&dab)
            };
            let mut first = Vec::new();
            let mut subsequent = Vec::new();
            let mut first_delta = 0;
            let mut first_scans = None;
            let mut total_delta = 0;
            for repetition in 0..5 {
                let mut mesh = fixture.clone();
                for frame in 0..8 {
                    let mut budget = AdaptiveBudget::default();
                    if frame == 0 {
                        SCANS.set(Some(ScanTotals::default()));
                    }
                    let start = Instant::now();
                    mesh.adapt(&brush, dabs, &settings, &mut budget, BeforeDeformation);
                    let millis = start.elapsed().as_secs_f64() * 1_000.;
                    if frame == 0 {
                        first.push(millis);
                        first_scans = SCANS.take();
                        first_delta =
                            mesh.vertices.len() as isize - fixture.vertices.len() as isize;
                        assert_eq!(first_delta.signum(), expected_direction, "{case}");
                    } else {
                        subsequent.push(millis);
                    }
                }
                mesh.validate().unwrap();
                total_delta = mesh.vertices.len() as isize - fixture.vertices.len() as isize;
                if repetition == 4
                    && let Some(output) = &output
                {
                    let path = output.join(format!("{case}-{copies}.json"));
                    let file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
                    serde_json::to_writer(file, &mesh).unwrap();
                }
            }
            let scans = first_scans.unwrap();
            eprintln!(
                "{case} vertices={} triangles={} first_vertex_delta={first_delta} \
                 total_vertex_delta={total_delta} first_p50_ms={:.3} first_p95_ms={:.3} \
                 subsequent_p50_ms={:.3} subsequent_p95_ms={:.3} \
                 candidate_vertex_visits={} candidate_face_visits={} candidate_ms={:.3} \
                 adjacency_vertex_visits={} adjacency_face_visits={} adjacency_ms={:.3}",
                fixture.vertices.len(),
                fixture.triangles.len(),
                percentile(&mut first, 50),
                percentile(&mut first, 95),
                percentile(&mut subsequent, 50),
                percentile(&mut subsequent, 95),
                scans.candidate_vertices,
                scans.candidate_faces,
                scans.candidate_ms,
                scans.adjacency_vertices,
                scans.adjacency_faces,
                scans.adjacency_ms,
            );
        }
    }
}

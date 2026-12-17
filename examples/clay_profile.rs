//! Bounded comparison of mesh and document Clay strokes on the reported sphere.
use sketchotter::{
    document::Document,
    sculpt::{AdaptiveSettings, Brush, Dab, Geometry, Kind, Mesh, Symmetry, Vec3},
};
use std::{error::Error, fmt::Write as _, time::Instant};
fn hash(mesh: &Mesh) -> u64 {
    let mut hash = 0xcbf29ce484222325_u64;
    for p in &mesh.vertices {
        for value in [p.0, p.1, p.2] {
            for byte in value.to_bits().to_le_bytes() {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
            }
        }
    }
    hash
}
fn main() -> Result<(), Box<dyn Error>> {
    let output = std::env::args().nth(1).ok_or("output CSV path required")?;
    let mut csv = String::from(
        "phase,level,vertices,triangles,brush,symmetry,trial,first_ms,median_later_ms,max_ms,total_ms,output_hash\n",
    );
    let mut geometry = Geometry::new(Mesh::starting_sphere());
    for level in 2..=4 {
        geometry.subdivide()?;
        if level < 3 {
            continue;
        }
        if level == 4 {
            assert_eq!(geometry.mesh.vertices.len(), 301058);
        }
        for kind in [Kind::Standard, Kind::Clay] {
            let brush = Brush::new(kind);
            for symmetry in [false, true] {
                let symmetry = Symmetry {
                    enabled: symmetry,
                    ..Default::default()
                };
                for phase in ["mesh", "document"] {
                    for trial in 0..2 {
                        let mut mesh = geometry.mesh.clone();
                        let mut doc = Document::default();
                        if phase == "document" {
                            let mut project = doc.project();
                            project.mesh = geometry.mesh.clone();
                            project.mesh_settings = geometry.settings.clone();
                            doc.replace_project(project, "synthetic-clay-profile.clay")?;
                            doc.set_adaptive(AdaptiveSettings {
                                enabled: false,
                                ..Default::default()
                            })?;
                            doc.set_symmetry(symmetry.clone())?;
                        }
                        let mut times = Vec::new();
                        for step in 0..6 {
                            let normal = Vec3(-0.12 + step as f32 * 0.04, 0.04, 1.).norm();
                            let dab = Dab {
                                center: normal,
                                normal,
                                right: Vec3(1., 0., 0.),
                                up: Vec3(0., 1., 0.),
                                radius: 0.18,
                                pressure: 0.75,
                                delta: Vec3::default(),
                                invert: false,
                            };
                            let start = Instant::now();
                            let changed = if phase == "mesh" {
                                mesh.stamp_many(&brush, &symmetry.dabs(dab))
                            } else {
                                doc.apply_dab(&brush, dab)
                            };
                            times.push(start.elapsed().as_secs_f64() * 1000.);
                            assert!(
                                changed,
                                "{phase} {kind:?} step{step} must actually modify geometry"
                            );
                        }
                        if phase == "document" {
                            doc.end_stroke();
                        }
                        let result = if phase == "mesh" { &mesh } else { doc.mesh() };
                        let total = times.iter().sum::<f64>();
                        let max = times.iter().copied().fold(0., f64::max);
                        let first = times[0];
                        let mut later = times[1..].to_vec();
                        later.sort_by(f64::total_cmp);
                        writeln!(
                            csv,
                            "{phase},{level},{},{},{kind:?},{},{trial},{first:.4},{:.4},{max:.4},{total:.4},{:016x}",
                            geometry.mesh.vertices.len(),
                            geometry.mesh.triangles.len(),
                            symmetry.enabled,
                            later[later.len() / 2],
                            hash(result)
                        )?;
                        eprintln!(
                            "{phase} level{level} {kind:?} symmetry={} trial{trial}: median later={:.2}ms",
                            symmetry.enabled,
                            later[later.len() / 2]
                        );
                    }
                }
            }
        }
    }
    std::fs::write(output, csv)?;
    Ok(())
}

//! Opt-in solid unions of already-generated Tube shells. Never edits operands.
use super::{Mesh, boolean, cancelled, edge};
use crate::sculpt::{BooleanRole, boolean::Operand};
use std::collections::HashMap;

const MAX_TUBES: usize = 16;
const MAX_INPUT_TRIANGLES: usize = 100_000;

/// Weld overlapping generated tubes without resampling their shafts. Inputs and
/// the result stay independent; callers decide whether to preview or commit it.
pub(crate) fn weld_tube_junction(
    meshes: &[&Mesh],
    cancel: &dyn Fn() -> bool,
) -> Result<Mesh, String> {
    cancelled(cancel)?;
    if !(2..=MAX_TUBES).contains(&meshes.len()) {
        return Err("Choose 2–16 tubes to weld at a junction".into());
    }
    let triangles = meshes.iter().fold(0usize, |count, mesh| {
        count.saturating_add(mesh.triangles.len())
    });
    if triangles > MAX_INPUT_TRIANGLES {
        return Err("The junction exceeds 100,000 input triangles; use fewer tubes".into());
    }
    let mut operands = Vec::with_capacity(meshes.len());
    for (index, mesh) in meshes.iter().enumerate() {
        cancelled(cancel)?;
        operands.push(Operand {
            mesh: (*mesh).clone(),
            role: BooleanRole::Add,
            name: format!("Tube {}", index + 1),
        });
    }
    let result = boolean::evaluate(&operands, cancel)
        .map_err(|error| format!("Tube junction could not be welded: {error}"))?;
    cancelled(cancel)?;
    result
        .validate_closed()
        .map_err(|error| format!("The welded junction is not a closed solid: {error}"))?;
    require_one_shell(&result, cancel)?;
    Ok(result)
}

/// Closed validation alone allows disconnected solids, including shells whose
/// vertices touch without sharing an edge. Check adjacency by surface triangles.
fn require_one_shell(mesh: &Mesh, cancel: &dyn Fn() -> bool) -> Result<(), String> {
    let mut parent: Vec<_> = (0..mesh.triangles.len()).collect();
    let mut sizes = vec![1usize; parent.len()];
    let mut faces = HashMap::new();
    let mut components = parent.len();
    for (i, &[a, b, c]) in mesh.triangles.iter().enumerate() {
        if i.is_multiple_of(1024) {
            cancelled(cancel)?;
        }
        for key in [edge(a, b), edge(b, c), edge(c, a)] {
            let Some(previous) = faces.insert(key, i) else {
                continue;
            };
            let (mut p, mut q) = (root(&mut parent, previous), root(&mut parent, i));
            if p == q {
                continue;
            }
            if sizes[p] < sizes[q] {
                std::mem::swap(&mut p, &mut q);
            }
            parent[q] = p;
            sizes[p] += sizes[q];
            components -= 1;
        }
    }
    cancelled(cancel)?;
    if components != 1 {
        return Err("Weld needs one connected solid. Make the tube ends overlap at the junction; touching is not enough.".into());
    }
    Ok(())
}

fn root(parent: &mut [usize], mut index: usize) -> usize {
    while parent[index] != index {
        parent[index] = parent[parent[index]];
        index = parent[index];
    }
    index
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    use crate::sculpt::{
        Vec3,
        instances::{Layout, Set, Thickness, tube},
        paths::{PathMode, PathPoint, SurfacePath},
    };

    fn generated_tube(start: Vec3, end: Vec3, radius: f32) -> Mesh {
        let path = SurfacePath {
            id: 1,
            target: 1,
            name: "Weld test".into(),
            mode: PathMode::Free,
            points: [start, end]
                .map(|position| PathPoint {
                    position,
                    normal: Vec3(0., 0., 1.),
                })
                .to_vec(),
            closed: false,
            seam: 0,
            smoothing: 0.,
            surface_signature: 0,
            offset: 0.,
            ring_orientation: None,
            attached_route: None,
            corner_rounding: Vec::new(),
        };
        let source = tube::source_unassigned(tube::Profile::Round).unwrap();
        let set = Set {
            id: 1,
            name: "Tube".into(),
            visible: true,
            adjustments: Vec::new(),
            layout: Layout::Path(tube::recipe(path.id, 1, radius, Thickness::default())),
        };
        let mut generated = set
            .generated(&[path], |_| Some(source.mesh.as_ref()), &|| false)
            .unwrap()
            .unwrap();
        assert_eq!(generated.len(), 1);
        generated.pop().unwrap().mesh
    }

    #[test]
    fn tube_junction_welds_perpendicular_round_ends_without_mutating_sources() {
        let trunk = generated_tube(Vec3(-1.2, 0., 0.), Vec3(1.2, 0., 0.), 0.16);
        let branch = generated_tube(Vec3(0.073, 0.04, 0.02), Vec3(0.073, 1.04, 0.02), 0.105);
        let (trunk_before, branch_before) = (trunk.clone(), branch.clone());
        let welded = weld_tube_junction(&[&trunk, &branch], &|| false).unwrap();
        assert!(welded.vertices.iter().any(|p| p.0 < -1.1));
        assert!(welded.vertices.iter().any(|p| p.0 > 1.1));
        assert!(welded.vertices.iter().any(|p| p.1 > 1.0));
        assert_eq!(trunk, trunk_before);
        assert_eq!(branch, branch_before);
    }

    #[test]
    fn tube_junction_welds_one_asymmetric_y_with_three_radii() {
        let left = generated_tube(Vec3(-1.0, 0.9, 0.1), Vec3(0.07, -0.08, 0.02), 0.11);
        let right = generated_tube(Vec3(0.83, 0.83, -0.14), Vec3(-0.06, -0.09, 0.01), 0.075);
        let stem = generated_tube(Vec3(0.04, -1.16, 0.04), Vec3(0.03, 0.14, -0.025), 0.16);
        let welded = weld_tube_junction(&[&stem, &left, &right], &|| false).unwrap();
        assert!(welded.vertices.iter().any(|p| p.0 < -0.9));
        assert!(welded.vertices.iter().any(|p| p.0 > 0.8));
        assert!(welded.vertices.iter().any(|p| p.1 < -1.1));
    }

    #[test]
    fn tube_junction_rejects_disconnected_closed_shells_and_early_cancel() {
        let a = generated_tube(Vec3(-1., 0., 0.), Vec3(1., 0., 0.), 0.1);
        let b = generated_tube(Vec3(0., 1., 0.), Vec3(0., 2., 0.), 0.08);
        let mut disconnected = a.clone();
        let offset = disconnected.vertices.len();
        disconnected.vertices.extend(&b.vertices);
        disconnected.mask.extend(&b.mask);
        disconnected
            .triangles
            .extend(b.triangles.iter().map(|t| t.map(|v| v + offset)));
        disconnected.polygroups.extend(&b.polygroups);
        disconnected.validate_closed().unwrap();
        assert!(
            require_one_shell(&disconnected, &|| false)
                .unwrap_err()
                .contains("one connected solid")
        );
        assert!(
            weld_tube_junction(&[&a, &b], &|| false)
                .unwrap_err()
                .contains("one connected solid")
        );
        assert!(
            weld_tube_junction(&[&a, &b], &|| true)
                .unwrap_err()
                .contains("cancelled")
        );
    }
}

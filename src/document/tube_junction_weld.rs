//! Snapshot a junction's live Tube sources without modifying the document.
use super::*;
use crate::sculpt::{
    ValidatedGeometry,
    instances::{Layout, Set, Source, tube},
    paths::SurfacePath,
};
use std::{collections::BTreeSet, sync::Arc};

struct TubeSource {
    path: SurfacePath,
    set: Set,
    asset: u64,
    mesh: Arc<Mesh>,
}

pub(crate) struct TubeJunctionWeldInput {
    sources: Vec<TubeSource>,
    geometry: Geometry,
}

impl TubeJunctionWeldInput {
    pub(crate) fn source_count(&self) -> usize {
        self.sources.len()
    }

    pub(crate) fn weld(self, cancel: &dyn Fn() -> bool) -> Result<ValidatedGeometry, String> {
        let meshes = self
            .sources
            .iter()
            .map(|source| {
                if cancel() {
                    return Err("Operation cancelled".into());
                }
                let mut copies = source
                    .set
                    .generated(
                        std::slice::from_ref(&source.path),
                        |key| (key == Source::Asset(source.asset)).then_some(source.mesh.as_ref()),
                        cancel,
                    )?
                    .ok_or("A linked Tube has no generated mesh")?;
                if copies.len() != 1 {
                    return Err("Each linked Tube must generate one mesh before welding".into());
                }
                Ok(copies.remove(0).mesh)
            })
            .collect::<Result<Vec<_>, String>>()?;
        let refs: Vec<_> = meshes.iter().collect();
        let mesh = crate::sculpt::fusion::weld_tube_junction(&refs, cancel)?;
        ValidatedGeometry::new(install_weld(self.geometry, mesh), &|| cancel())
    }
}

fn install_weld(mut g: Geometry, mesh: Mesh) -> Geometry {
    let prefix = "Welded Tube junction";
    let name = if g.name != prefix && !g.submodels.iter().any(|model| model.name == prefix) {
        prefix.to_owned()
    } else {
        (2..)
            .map(|n| format!("{prefix} {n}"))
            .find(|name| &g.name != name && !g.submodels.iter().any(|model| &model.name == name))
            .unwrap()
    };
    let original = crate::sculpt::Submodel {
        name: std::mem::replace(&mut g.name, name),
        metadata: std::mem::take(&mut g.scene.active_metadata),
        mesh: std::mem::replace(&mut g.mesh, mesh),
        mesh_settings: std::mem::take(&mut g.settings),
    };
    g.submodels.insert(g.scene.active_index, original);
    g.scene.active_index = g.submodels.len();
    g
}

impl Document {
    pub(crate) fn tube_junction_weld_input(
        &self,
        junction_id: u64,
    ) -> Result<TubeJunctionWeldInput, String> {
        if self.instance_preview_active() {
            return Err("Apply or cancel the current instance preview first".into());
        }
        if self.model_count() >= 64 {
            return Err("There is no room for another sculptable submodel (64-model limit)".into());
        }
        let junction = self
            .path_junctions()
            .iter()
            .find(|j| j.id == junction_id)
            .ok_or("Choose a linked Tube junction first")?;
        let paths: BTreeSet<u64> = junction.members.iter().map(|member| member.path).collect();
        if paths.len() < 2 {
            return Err("Link at least two editable Tubes before welding".into());
        }
        let library = self.instances();
        let mut sources = Vec::with_capacity(paths.len());
        for id in paths {
            let path = self.path(id).ok_or("A linked path no longer exists")?;
            let mut candidates = library.sets.iter().filter_map(|set| {
                let Layout::Path(recipe) = &set.layout else {
                    return None;
                };
                let Source::Asset(asset_id) = recipe.middle.source else {
                    return None;
                };
                if recipe.path != id || !set.visible {
                    return None;
                }
                let asset = library.assets.iter().find(|a| a.id == asset_id)?;
                tube::is_source_name(&asset.name).then_some((set, asset))
            });
            let (set, asset) = candidates
                .next()
                .ok_or("Show the live editable Tube for each linked path before welding")?;
            if candidates.next().is_some() {
                return Err("Only one live visible Tube per linked path can be welded".into());
            }
            sources.push(TubeSource {
                path: path.clone(),
                set: set.clone(),
                asset: asset.id,
                mesh: asset.mesh.clone(),
            });
        }
        let sets: BTreeSet<u64> = sources.iter().map(|source| source.set.id).collect();
        let mut geometry = self.geometry_snapshot();
        for set in &mut geometry.scene.instances.sets {
            if sets.contains(&set.id) {
                set.visible = false;
            }
        }
        Ok(TubeJunctionWeldInput { sources, geometry })
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    use crate::sculpt::{
        Vec3,
        instances::Thickness,
        paths::{PathBranchAnchor, PathMode, PathPoint},
    };

    fn path(points: &[Vec3]) -> SurfacePath {
        SurfacePath {
            id: 0,
            target: 0,
            name: "Tube weld test".into(),
            mode: PathMode::Free,
            points: points
                .iter()
                .map(|&position| PathPoint {
                    position,
                    normal: Vec3(0., 0., 1.),
                })
                .collect(),
            closed: false,
            smoothing: 0.,
            corner_rounding: Vec::new(),
            seam: 0,
            surface_signature: 0,
            attached_route: None,
            offset: 0.,
            ring_orientation: None,
        }
    }

    #[test]
    fn tube_junction_weld_preview_is_private_and_apply_is_one_undo() {
        let mut doc = Document::default();
        let joint = Vec3(0.073, 0., 0.);
        let (trunk, trunk_set) = doc
            .apply_tube(
                path(&[Vec3(-1.2, 0., 0.), joint, Vec3(1.2, 0., 0.)]),
                0.16,
                Thickness::default(),
                tube::Profile::Round,
            )
            .unwrap();
        let (branch, branch_set) = doc
            .apply_tube(
                path(&[joint, Vec3(0.073, 1.04, 0.02)]),
                0.105,
                Thickness::default(),
                tube::Profile::Round,
            )
            .unwrap();
        let (_, unrelated_set) = doc
            .apply_tube(
                path(&[Vec3(0., 0., 2.), Vec3(1., 0., 2.)]),
                0.09,
                Thickness::default(),
                tube::Profile::Round,
            )
            .unwrap();
        let junction = doc
            .connect_path_branch(trunk, PathBranchAnchor::Point(1), branch, 0)
            .unwrap();
        let before = doc.geometry_snapshot();
        let history = doc.history_counts();
        let cancelled = doc.tube_junction_weld_input(junction).unwrap();
        assert!(cancelled.weld(&|| true).is_err());
        assert_eq!(doc.geometry_snapshot(), before);
        assert_eq!(doc.history_counts(), history);
        let input = doc.tube_junction_weld_input(junction).unwrap();
        assert_eq!(input.source_count(), 2);
        let prepared = input.weld(&|| false).unwrap();
        assert_eq!(doc.geometry_snapshot(), before);
        doc.commit_validated_geometry(prepared, "Weld Tube junction", None)
            .unwrap();
        assert_eq!(doc.history_counts(), (history.0 + 1, 0));
        assert_eq!(doc.path_junctions(), before.scene.path_junctions);
        assert_eq!(doc.paths(), before.paths);
        assert!(doc.mesh().validate_closed().is_ok());
        for (set_id, visible) in [
            (trunk_set, false),
            (branch_set, false),
            (unrelated_set, true),
        ] {
            assert_eq!(
                doc.instances()
                    .sets
                    .iter()
                    .find(|s| s.id == set_id)
                    .unwrap()
                    .visible,
                visible
            );
        }
        doc.undo();
        assert_eq!(doc.geometry_snapshot(), before);
    }

    #[test]
    fn tube_weld_result_retains_original_model_order() {
        let mut original = Document::default().geometry_snapshot();
        original.name = "Original active".into();
        original.scene.active_index = 1;
        original.submodels.push(crate::sculpt::Submodel {
            name: "Original first".into(),
            mesh: original.mesh.clone(),
            mesh_settings: Default::default(),
            metadata: Default::default(),
        });
        let original_active = original.mesh.clone();
        let result = install_weld(original, original_active);
        assert_eq!(result.name, "Welded Tube junction");
        assert_eq!(result.scene.active_index, 2);
        assert_eq!(result.submodels[0].name, "Original first");
        assert_eq!(result.submodels[1].name, "Original active");
    }
}

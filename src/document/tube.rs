//! Apply a Tube brush path and its live assembly as one document transaction.
use super::*;
use crate::sculpt::{
    instances::{self, Layout, Set, Source, Thickness, tube},
    paths::SurfacePath,
};

impl Document {
    fn tube_set_for_path(&self, id: u64) -> Option<(usize, &instances::PathAssembly)> {
        let library = self.instances();
        library.sets.iter().enumerate().find_map(|(index, set)| {
            let Layout::Path(recipe) = &set.layout else {
                return None;
            };
            let Source::Asset(asset) = recipe.middle.source else {
                return None;
            };
            (recipe.path == id
                && library
                    .assets
                    .iter()
                    .any(|a| a.id == asset && a.name == tube::SOURCE_NAME))
            .then_some((index, recipe))
        })
    }

    pub(crate) fn tube_radius(&self, id: u64) -> Option<f32> {
        self.tube_set_for_path(id).map(|(_, recipe)| recipe.scale)
    }

    pub(crate) fn tube_thickness_at(&self, id: u64, fraction: f32) -> Option<f32> {
        let (_, recipe) = self.tube_set_for_path(id)?;
        let path = self.path(id)?;
        Some(recipe.thickness.at(fraction, path.closed))
    }

    pub(crate) fn edit_tube_thickness(
        &mut self,
        id: u64,
        fraction: f32,
        factor: f32,
    ) -> Result<(), String> {
        if self.instance_preview_active() {
            return Err(
                "Apply or cancel the current instance preview before editing tube thickness".into(),
            );
        }
        if !(0. ..=1.).contains(&fraction) {
            return Err("Invalid tube thickness position".into());
        }
        let (index, old) = self.tube_set_for_path(id).ok_or("Tube is no longer live")?;
        let path = self.path(id).ok_or("Tube path is missing")?;
        let mut recipe = old.clone();
        let current = recipe.thickness.at(fraction, path.closed);
        if (current - factor).abs() <= 1e-6 {
            return Ok(());
        }
        recipe.thickness.edit_at(fraction, factor, path.closed)?;
        tube::check_bends(path, &recipe)?;
        let mut next = self.geometry_snapshot();
        next.scene.instances.sets[index].layout = Layout::Path(recipe);
        self.replace_geometry_named(next, "Edit tube thickness")
    }

    pub(crate) fn resize_tube(&mut self, id: u64, radius: f32) -> Result<(), String> {
        if !(tube::MIN_RADIUS..=tube::MAX_RADIUS).contains(&radius) {
            return Err("Tube radius is out of range".into());
        }
        let (index, old) = self.tube_set_for_path(id).ok_or("Tube is no longer live")?;
        if old.scale == radius {
            return Ok(());
        }
        let path = self.path(id).ok_or("Tube path is missing")?;
        let mut recipe = old.clone();
        recipe.scale = radius;
        tube::check_bends(path, &recipe)?;
        let mut next = self.geometry_snapshot();
        next.scene.instances.sets[index].layout = Layout::Path(recipe);
        self.replace_geometry_named(next, "Resize tube")
    }

    pub(crate) fn apply_tube(
        &mut self,
        mut path: SurfacePath,
        radius: f32,
        thickness: Thickness,
    ) -> Result<(u64, u64), String> {
        if self.instance_preview_active() {
            return Err(
                "Apply or cancel the current instance preview before creating a tube".into(),
            );
        }
        if !(tube::MIN_RADIUS..=tube::MAX_RADIUS).contains(&radius) {
            return Err("Tube radius is out of range".into());
        }
        let mut next = self.geometry_snapshot();
        let path_id = if path.id == 0 {
            path.name = "Tube path".into();
            self.append_path_draft(&mut next, path)?
        } else {
            let saved = self.path(path.id).ok_or("Tube path is missing")?;
            if saved != &path {
                return Err("Save the edits to this path before creating a tube from it".into());
            }
            path.id
        };
        let library = &mut next.scene.instances;
        let mut source = tube::source_unassigned()?;
        let asset = if let Some(existing) = library.assets.iter().find(|a| {
            a.name == source.name
                && a.mesh == source.mesh
                && a.pivot == source.pivot
                && a.forward == source.forward
                && a.up == source.up
        }) {
            existing.id
        } else {
            if library.assets.len() >= instances::MAX_ASSETS {
                return Err("The project's captured source library is full".into());
            }
            source.id = library
                .assets
                .iter()
                .map(|a| a.id)
                .max()
                .unwrap_or(0)
                .checked_add(1)
                .ok_or("Object identity limit reached")?;
            let id = source.id;
            library.assets.push(source);
            id
        };
        let set_id = self.next_instance_set_id()?;
        let recipe = tube::recipe(path_id, asset, radius, thickness);
        let saved = next
            .paths
            .iter()
            .find(|p| p.id == path_id)
            .ok_or("Tube path is missing")?;
        tube::check_bends(saved, &recipe)?;
        let set = Set {
            id: set_id,
            name: "Tube".into(),
            visible: true,
            adjustments: Vec::new(),
            layout: Layout::Path(recipe),
        };
        set.generated(
            &next.paths,
            |s| match s {
                Source::Asset(id) => library
                    .assets
                    .iter()
                    .find(|a| a.id == id)
                    .map(|a| a.mesh.as_ref()),
                _ => None,
            },
            &|| false,
        )?;
        library.sets.push(set);
        self.replace_geometry_named(next, "Create tube")?;
        Ok((path_id, set_id))
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    use crate::sculpt::{
        Vec3,
        instances::{BakeDestination, BakeRequest, BakeScope, ThicknessMode},
        paths::{PathMode, PathPoint},
    };
    use std::collections::HashMap;

    fn draft(points: &[(f32, f32)], closed: bool) -> SurfacePath {
        SurfacePath {
            id: 0,
            target: 0,
            name: "Drawn hose".into(),
            mode: PathMode::Free,
            points: points
                .iter()
                .map(|&(x, y)| PathPoint {
                    position: Vec3(x, y, 0.),
                    normal: Vec3(0., 0., 1.),
                })
                .collect(),
            closed,
            smoothing: 1.,
            corner_rounding: Vec::new(),
            seam: 0,
            surface_signature: 0,
            attached_route: None,
            offset: 0.,
            ring_orientation: None,
        }
    }

    fn closed_shell(mesh: &Mesh) {
        assert!(!mesh.triangles.is_empty());
        let mut edges = HashMap::new();
        for &[a, b, c] in &mesh.triangles {
            let area = (mesh.vertices[b] - mesh.vertices[a])
                .cross(mesh.vertices[c] - mesh.vertices[a])
                .len();
            assert!(area > 1e-9);
            for (i, j) in [(a, b), (b, c), (c, a)] {
                let edge = edges.entry((i.min(j), i.max(j))).or_insert((0, 0));
                edge.0 += 1;
                edge.1 += if i < j { 1 } else { -1 };
            }
        }
        assert!(edges.values().all(|&(n, dir)| n == 2 && dir == 0));
    }

    #[test]
    fn tube_brush_apply_edit_bake_and_undo() {
        let mut d = Document::default();
        let before = d.project();
        let taper = Thickness {
            mode: ThicknessMode::Taper,
            start: 1.,
            end: 0.6,
            ..Default::default()
        };
        let path = draft(&[(-1., 0.), (-0.5, 0.35), (0.5, -0.35), (1., 0.)], false);
        let (id, set) = d.apply_tube(path, 0.035, taper).unwrap();
        assert_eq!(d.history_counts(), (1, 0));
        assert_eq!(d.mesh(), &before.mesh);
        {
            let resolved = d.instance_placements().unwrap();
            assert_eq!(resolved.len(), 1);
            closed_shell(resolved.meshes.get(&(set, 0)).unwrap());
        }
        let saved = d.project();
        d.undo();
        assert!(d.project() == before);
        d.redo();
        assert!(d.project() == saved);
        let mut reopened = Document::default();
        reopened
            .replace_project(
                serde_json::from_slice(&serde_json::to_vec(&saved).unwrap()).unwrap(),
                "tube.clay",
            )
            .unwrap();
        assert_eq!(
            d.instance_placements().unwrap(),
            reopened.instance_placements().unwrap()
        );
        let before_reshape = d.instance_placements().unwrap();
        let mut path = d.path(id).unwrap().clone();
        path.points[1].position.2 += 0.15;
        d.update_path(path).unwrap();
        assert_ne!(
            d.instance_placements().unwrap().meshes,
            before_reshape.meshes
        );
        let mut result = d.geometry_snapshot();
        result
            .bake_instances(
                BakeRequest {
                    scope: BakeScope::Set(set),
                    destination: BakeDestination::New,
                    fuse: false,
                },
                &|| false,
            )
            .unwrap();
        assert!(result.scene.instances.sets.is_empty());
        assert_eq!(d.mesh(), &before.mesh);
    }

    #[test]
    fn tube_brush_resize_keeps_the_curve_and_undo_restores_radius() {
        let mut d = Document::default();
        let (id, set) = d
            .apply_tube(
                draft(&[(-1., 0.), (1., 0.)], false),
                0.05,
                Thickness::default(),
            )
            .unwrap();
        let path = d.path(id).unwrap().clone();
        let before_resize = d.instance_placements().unwrap();
        assert_eq!(d.tube_radius(id), Some(0.05));
        d.resize_tube(id, 0.10).unwrap();
        assert_eq!(d.tube_radius(id), Some(0.10));
        assert_eq!(d.path(id), Some(&path));
        assert_ne!(
            d.instance_placements().unwrap().meshes[&(set, 0)],
            before_resize.meshes[&(set, 0)]
        );
        assert!(d.resize_tube(id, 0.).is_err());
        assert_eq!(d.history_counts(), (2, 0));
        d.undo();
        assert_eq!(d.tube_radius(id), Some(0.05));
        assert_eq!(d.instance_placements().unwrap(), before_resize);
    }

    #[test]
    fn tube_point_thickness_preserves_curve_and_taper_and_undoes_in_one_step() {
        let mut document = Document::default();
        let taper = Thickness {
            mode: ThicknessMode::Taper,
            start: 0.5,
            end: 1.5,
            ..Default::default()
        };
        let (id, set_id) = document
            .apply_tube(draft(&[(-2., 0.), (-1., 0.), (2., 0.)], false), 0.04, taper)
            .unwrap();
        let curve = document.path(id).unwrap().clone();
        let original = document.instance_placements().unwrap();
        assert_eq!(document.tube_thickness_at(id, 0.), Some(0.5));
        assert_eq!(document.tube_thickness_at(id, 1.), Some(1.5));
        let same = document.tube_thickness_at(id, 0.25).unwrap();
        document.edit_tube_thickness(id, 0.25, same).unwrap();
        assert_eq!(document.history_counts(), (1, 0));

        document.edit_tube_thickness(id, 0.25, 2.).unwrap();
        assert_eq!(document.tube_thickness_at(id, 0.), Some(0.5));
        assert_eq!(document.tube_thickness_at(id, 0.25), Some(2.));
        assert_eq!(document.tube_thickness_at(id, 1.), Some(1.5));
        assert_eq!(document.path(id), Some(&curve));
        assert_eq!(document.tube_radius(id), Some(0.04));
        assert_ne!(
            document.instance_placements().unwrap().meshes[&(set_id, 0)],
            original.meshes[&(set_id, 0)]
        );
        assert!(document.edit_tube_thickness(id, f32::NAN, 0.5).is_err());
        assert!(document.edit_tube_thickness(id, 0.7, 11.).is_err());
        assert_eq!(document.history_counts(), (2, 0));
        document.undo();
        assert_eq!(document.tube_thickness_at(id, 0.25), Some(same));
        assert_eq!(document.instance_placements().unwrap(), original);
        document.redo();
        assert_eq!(document.tube_thickness_at(id, 0.25), Some(2.));
    }

    #[test]
    fn tube_brush_rejects_unsafe_bend_and_welds_closed_seam() {
        let mut d = Document::default();
        let before = d.project();
        let path = draft(&[(-1., 0.), (0., 0.), (-0.9, 0.1)], false);
        assert!(d.apply_tube(path, 0.3, Thickness::default()).is_err());
        assert!(d.project() == before);
        assert_eq!(d.history_counts(), (0, 0));
        let loop_points: Vec<_> = (0..12)
            .map(|i| {
                let a = i as f32 * std::f32::consts::TAU / 12.;
                (a.cos(), a.sin())
            })
            .collect();
        let (_, set) = d
            .apply_tube(draft(&loop_points, true), 0.07, Thickness::default())
            .unwrap();
        let mesh = &d.instance_placements().unwrap().meshes[&(set, 0)];
        closed_shell(mesh);
    }
}

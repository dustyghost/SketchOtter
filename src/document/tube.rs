//! Apply a Tube brush path and its live assembly as one document transaction.
use super::*;
use crate::sculpt::{
    instances::{self, Layout, Set, Source, Thickness, TubeEnds, tube},
    paths::{PathBranchAnchor, PathMode, SurfacePath},
};

// Built-in profiles are shared like captured assets; switching a shape does
// not duplicate meshes or change the live assembly's layout or identity.
fn same_source(a: &instances::Asset, b: &instances::Asset) -> bool {
    (a.name == b.name
        || (tube::alpha_label(&a.name).is_some() && tube::alpha_label(&b.name).is_some()))
        && (std::sync::Arc::ptr_eq(&a.mesh, &b.mesh) || a.mesh == b.mesh)
        && a.pivot == b.pivot
        && a.forward == b.forward
        && a.up == b.up
}

fn profile_asset(
    library: &mut instances::Library,
    mut source: instances::Asset,
) -> Result<u64, String> {
    if let Some(existing) = library.assets.iter().find(|a| same_source(a, &source)) {
        return Ok(existing.id);
    }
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
    Ok(id)
}

fn validate_tube(
    set: &Set,
    paths: &[SurfacePath],
    library: &instances::Library,
) -> Result<(), String> {
    set.generated(
        paths,
        |source| match source {
            Source::Asset(id) => library
                .assets
                .iter()
                .find(|a| a.id == id)
                .map(|a| a.mesh.as_ref()),
            _ => None,
        },
        &|| false,
    )?;
    Ok(())
}

mod mirrors;

impl Document {
    pub(super) fn tube_set_for_path(
        &self,
        id: u64,
    ) -> Option<(usize, &instances::PathAssembly, &instances::Asset)> {
        let library = self.instances();
        library.sets.iter().enumerate().find_map(|(index, set)| {
            let Layout::Path(recipe) = &set.layout else {
                return None;
            };
            let Source::Asset(asset) = recipe.middle.source else {
                return None;
            };
            if recipe.path != id {
                return None;
            }
            let source = library.assets.iter().find(|a| a.id == asset)?;
            tube::is_source_name(&source.name).then_some((index, recipe, source))
        })
    }

    pub(crate) fn tube_set_id(&self, path: u64) -> Option<u64> {
        let (index, _, _) = self.tube_set_for_path(path)?;
        Some(self.instances().sets[index].id)
    }

    pub(crate) fn tube_path_id(&self, set: u64) -> Option<u64> {
        let set = self.instances().sets.iter().find(|item| item.id == set)?;
        let Layout::Path(recipe) = &set.layout else {
            return None;
        };
        (self.tube_set_id(recipe.path) == Some(set.id)).then_some(recipe.path)
    }

    pub(crate) fn tube_radius(&self, id: u64) -> Option<f32> {
        self.tube_set_for_path(id)
            .map(|(_, recipe, _)| recipe.scale)
    }

    pub(crate) fn tube_ends(&self, id: u64) -> Option<TubeEnds> {
        self.tube_set_for_path(id)
            .map(|(_, recipe, _)| recipe.tube_ends)
    }

    pub(crate) fn set_tube_ends(&mut self, id: u64, ends: TubeEnds) -> Result<(), String> {
        if self.instance_preview_active() {
            return Err(
                "Apply or cancel the current instance preview before changing tube ends".into(),
            );
        }
        ends.validate()?;
        let (index, old, _) = self.tube_set_for_path(id).ok_or("Tube is no longer live")?;
        if old.tube_ends == ends {
            return Ok(());
        }
        let mut recipe = old.clone();
        recipe.tube_ends = ends;
        let mut next = self.geometry_snapshot();
        let library = &mut next.scene.instances;
        library.sets[index].layout = Layout::Path(recipe);
        validate_tube(&library.sets[index], &next.paths, library)?;
        self.commit_tube_settings(next, index, "Change tube ends")
    }

    pub(crate) fn tube_profile(&self, id: u64) -> Option<tube::Profile> {
        tube::Profile::from_source_name(&self.tube_set_for_path(id)?.2.name)
    }

    pub(crate) fn tube_profile_label(&self, id: u64) -> Option<&str> {
        let name = &self.tube_set_for_path(id)?.2.name;
        tube::alpha_label(name).or_else(|| self.tube_profile(id).map(tube::Profile::label))
    }

    pub(crate) fn change_tube_profile(
        &mut self,
        id: u64,
        profile: impl Into<tube::ProfileSource>,
    ) -> Result<(), String> {
        if self.instance_preview_active() {
            return Err(
                "Apply or cancel the current instance preview before changing the tube profile"
                    .into(),
            );
        }
        let (index, old, previous) = self.tube_set_for_path(id).ok_or("Tube is no longer live")?;
        let source = profile.into().asset()?;
        if same_source(previous, &source) {
            return Ok(());
        }
        let path = self.path(id).ok_or("Tube path is missing")?;
        let mut recipe = old.clone();
        tube::check_bends(path, &recipe)?;
        let mut next = self.geometry_snapshot();
        let library = &mut next.scene.instances;
        recipe.middle.source = Source::Asset(profile_asset(library, source)?);
        library.sets[index].layout = Layout::Path(recipe);
        validate_tube(&library.sets[index], &next.paths, library)?;
        self.commit_tube_settings(next, index, "Change tube profile")
    }

    pub(crate) fn tube_thickness_at(&self, id: u64, fraction: f32) -> Option<f32> {
        let (_, recipe, _) = self.tube_set_for_path(id)?;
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
        let (index, old, _) = self.tube_set_for_path(id).ok_or("Tube is no longer live")?;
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
        self.commit_tube_settings(next, index, "Edit tube thickness")
    }

    pub(crate) fn resize_tube(&mut self, id: u64, radius: f32) -> Result<(), String> {
        if !(tube::MIN_RADIUS..=tube::MAX_RADIUS).contains(&radius) {
            return Err("Tube radius is out of range".into());
        }
        let (index, old, _) = self.tube_set_for_path(id).ok_or("Tube is no longer live")?;
        if old.scale == radius {
            return Ok(());
        }
        let path = self.path(id).ok_or("Tube path is missing")?;
        let mut recipe = old.clone();
        recipe.scale = radius;
        tube::check_bends(path, &recipe)?;
        let mut next = self.geometry_snapshot();
        next.scene.instances.sets[index].layout = Layout::Path(recipe);
        self.commit_tube_settings(next, index, "Resize tube")
    }

    pub(crate) fn apply_tube(
        &mut self,
        path: SurfacePath,
        radius: f32,
        thickness: Thickness,
        profile: impl Into<tube::ProfileSource>,
    ) -> Result<(u64, u64), String> {
        self.apply_tube_with_detail(tube::FreehandDetail::Off, path, radius, thickness, profile)
    }

    pub(crate) fn apply_tube_with_detail(
        &mut self,
        detail: tube::FreehandDetail,
        mut path: SurfacePath,
        radius: f32,
        thickness: Thickness,
        profile: impl Into<tube::ProfileSource>,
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
            let id = self.append_path_draft(&mut next, path)?;
            tube::simplify_surface(&mut next.paths, id, radius, detail);
            id
        } else {
            let saved = self.path(path.id).ok_or("Tube path is missing")?;
            if saved != &path {
                return Err("Save the edits to this path before creating a tube from it".into());
            }
            path.id
        };
        let set = self.append_tube_set(&mut next, path_id, radius, thickness, profile.into())?;
        self.replace_geometry_named(next, "Create tube")?;
        Ok((path_id, set))
    }

    /// Create separate live tubes linked across the original mirror planes.
    pub(crate) fn apply_tube_with_symmetry(
        &mut self,
        path: SurfacePath,
        radius: f32,
        thickness: Thickness,
        profile: tube::ProfileSource,
    ) -> Result<(u64, u64, usize), String> {
        let symmetry = self.symmetry();
        if !symmetry.enabled || (!symmetry.radial && !symmetry.mirror.iter().any(|&on| on)) {
            let (id, set) = self.apply_tube(path, radius, thickness, profile)?;
            return Ok((id, set, 0));
        }
        if symmetry.radial {
            return Err(
                "Tube symmetry currently supports mirror planes, not radial symmetry".into(),
            );
        }
        if path.id != 0
            || path.mode != PathMode::Free
            || path.closed
            || path.ring_orientation.is_some()
        {
            return Err("Tube symmetry requires a new open path in Free space".into());
        }
        if profile != tube::Profile::Round.into() {
            return Err("Tube symmetry currently requires the Round profile".into());
        }
        if self.instance_preview_active() {
            return Err(
                "Apply or cancel the current instance preview before creating a tube".into(),
            );
        }
        if !(tube::MIN_RADIUS..=tube::MAX_RADIUS).contains(&radius) {
            return Err("Tube radius is out of range".into());
        }
        let mut next = self.geometry_snapshot();
        let mut original = path;
        original.name = "Tube path".into();
        original.attached_route = None;
        let id = self.append_path_draft(&mut next, original.clone())?;
        let paths = tube::mirror_members(original, symmetry, &thickness);
        let copies = paths.len() - 1;
        let set =
            self.append_tube_set(&mut next, id, radius, thickness.clone(), profile.clone())?;
        let mut members = vec![(id, 0)];
        for (i, (mut copy, mask)) in paths.into_iter().skip(1).enumerate() {
            copy.name = format!("Tube path · Mirror {}", i + 1);
            let copy_id = self.append_path_draft(&mut next, copy)?;
            members.push((copy_id, mask));
            self.append_tube_set(
                &mut next,
                copy_id,
                radius,
                thickness.clone(),
                profile.clone(),
            )?;
        }
        Self::link_tubes(&mut next, &members, symmetry.center)?;
        self.replace_geometry_named(
            next,
            if copies == 0 {
                "Create tube"
            } else {
                "Create mirrored tubes"
            },
        )?;
        Ok((id, set, copies))
    }

    pub(crate) fn apply_tube_branch(
        &mut self,
        (trunk, anchor): (u64, PathBranchAnchor),
        detail: tube::FreehandDetail,
        path: SurfacePath,
        radius: f32,
        thickness: Thickness,
        profile: tube::ProfileSource,
    ) -> Result<(u64, u64), String> {
        if self.instance_preview_active() {
            return Err(
                "Apply or cancel the instance preview before creating a Tube branch".into(),
            );
        }
        if !(tube::MIN_RADIUS..=tube::MAX_RADIUS).contains(&radius) {
            return Err("Tube radius is out of range".into());
        }
        let mut next = self.geometry_snapshot();
        let partners = self.tube_partners(trunk);
        let (id, _) = self.append_path_branch(&mut next, trunk, anchor, path.clone())?;
        tube::simplify_surface(&mut next.paths, id, radius, detail);
        if let Some((_, recipe, _)) = self.tube_set_for_path(trunk) {
            let saved = next
                .paths
                .iter()
                .find(|p| p.id == trunk)
                .ok_or("Trunk path is missing")?;
            tube::check_bends(saved, recipe)
                .map_err(|error| format!("The trunk cannot accept the branch here: {error}"))?;
        }
        let set =
            self.append_tube_set(&mut next, id, radius, thickness.clone(), profile.clone())?;
        if let Some((_, first)) = partners.first() {
            let mut members = vec![(id, 0)];
            for &(other, reflection) in &partners {
                let mut mirrored_anchor = anchor;
                if let PathBranchAnchor::Segment { point, .. } = &mut mirrored_anchor {
                    reflection.reflect(point);
                }
                let (child, _) = self.append_path_branch(
                    &mut next,
                    other,
                    mirrored_anchor,
                    reflection.reflected(&path),
                )?;
                self.append_tube_set(&mut next, child, radius, thickness.clone(), profile.clone())?;
                members.push((child, reflection.mask));
            }
            Self::link_tubes(&mut next, &members, first.center)?;
        }
        tube::check_edited_bends(&self.geometry, &next)?;
        self.replace_geometry_named(next, "Create Tube branch")?;
        Ok((id, set))
    }

    fn append_tube_set(
        &self,
        next: &mut Geometry,
        path: u64,
        radius: f32,
        thickness: Thickness,
        profile: tube::ProfileSource,
    ) -> Result<u64, String> {
        let library = &mut next.scene.instances;
        let asset = profile_asset(library, profile.asset()?)?;
        // All IDs must come from the staged library: symmetry appends
        // several tubes before anything is visible in the active document.
        let set_id = library
            .sets
            .iter()
            .map(|s| s.id)
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or("Instance identity limit reached")?;
        let recipe = tube::recipe(path, asset, radius, thickness);
        let saved = next
            .paths
            .iter()
            .find(|p| p.id == path)
            .ok_or("Tube path is missing")?;
        tube::check_bends(saved, &recipe)?;
        let set = Set {
            id: set_id,
            name: "Tube".into(),
            visible: true,
            adjustments: Vec::new(),
            layout: Layout::Path(recipe),
        };
        validate_tube(&set, &next.paths, library)?;
        library.sets.push(set);
        Ok(set_id)
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    use crate::sculpt::{
        Vec3,
        instances::{BakeDestination, BakeRequest, BakeScope, ThicknessMode},
        paths::PathPoint,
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

    #[test]
    fn tube_freehand_surface_keeps_projected_route_and_branch_anchor() {
        let mut d = Document::default();
        let mesh = crate::sculpt::Mesh {
            vertices: vec![
                Vec3(-1., -1., 0.),
                Vec3(1., -1., 0.),
                Vec3(1., 1., 0.),
                Vec3(-1., 1., 0.),
            ],
            triangles: vec![[0, 1, 2], [0, 2, 3]],
            mask: vec![0.; 4],
            ..Default::default()
        };
        d.replace_geometry(Geometry::new(mesh)).unwrap();
        let surface = |branch: bool| {
            let mut p = draft(
                &(0..=16)
                    .map(|i| {
                        let t = i as f32 / 16.;
                        if branch { (0., t * 0.7) } else { (t - 0.5, 0.) }
                    })
                    .collect::<Vec<_>>(),
                false,
            );
            p.mode = PathMode::Surface;
            p
        };
        let mut expected = surface(false);
        expected.id = 1;
        expected.target = 1;
        expected.reproject(d.mesh(), 0.01).unwrap();
        let detail = tube::FreehandDetail::Balanced;
        let (root, _) = d
            .apply_tube_with_detail(
                detail,
                surface(false),
                0.02,
                Thickness::default(),
                tube::Profile::Round,
            )
            .unwrap();
        let path = d.path(root).unwrap();
        assert_eq!(path.points.len(), 3);
        assert_eq!(path.dense_curve(), expected.dense_curve());
        assert!(path.has_attached_route());
        let before = d.geometry_snapshot();
        let (child, _) = d
            .apply_tube_branch(
                (root, PathBranchAnchor::Point(1)),
                detail,
                surface(true),
                0.02,
                Thickness::default(),
                tube::Profile::Round.into(),
            )
            .unwrap();
        let branch = d.path(child).unwrap();
        assert!(branch.has_attached_route());
        assert_eq!(branch.points.len(), 3);
        assert_eq!(branch.points[0], d.path(root).unwrap().points[1]);
        d.undo();
        assert_eq!(d.geometry_snapshot(), before);
    }

    #[test]
    fn tube_symmetry_respects_offset_planes_and_is_one_undo() {
        let mut document = Document::default();
        document
            .set_symmetry(Symmetry {
                enabled: true,
                mirror: [true, true, false],
                center: Vec3(0.25, -0.5, 0.),
                ..Default::default()
            })
            .unwrap();
        let before = document.project();
        let thickness = Thickness {
            mode: ThicknessMode::Taper,
            start: 1.,
            end: 0.6,
            ..Default::default()
        };
        let (original, set, copies) = document
            .apply_tube_with_symmetry(
                draft(&[(1., 0.), (1.5, 0.4)], false),
                0.035,
                thickness.clone(),
                tube::Profile::Round.into(),
            )
            .unwrap();
        assert_eq!(copies, 3);
        let positions = [
            (Vec3(1., 0., 0.), Vec3(1.5, 0.4, 0.)),
            (Vec3(-0.5, 0., 0.), Vec3(-1., 0.4, 0.)),
            (Vec3(1., -1., 0.), Vec3(1.5, -1.4, 0.)),
            (Vec3(-0.5, -1., 0.), Vec3(-1., -1.4, 0.)),
        ];
        assert_eq!(document.instances().assets.len(), 1);
        assert_eq!(document.instances().sets.len(), positions.len());
        let placement = document.instance_placements().unwrap();
        for (i, (start, end)) in positions.into_iter().enumerate() {
            let path = document.path(original + i as u64).unwrap();
            assert!((path.points[0].position - start).len() < 1e-6);
            assert!((path.points[1].position - end).len() < 1e-6);
            let (_, recipe, _) = document.tube_set_for_path(path.id).unwrap();
            assert_eq!(recipe.thickness, thickness);
            closed_shell(&placement.meshes[&(set + i as u64, 0)]);
        }
        assert_eq!(document.history_counts(), (1, 0));
        let saved = document.project();
        document.undo();
        assert!(document.project() == before);
        document.redo();
        assert!(document.project() == saved);
        document.unlink_tubes(original).unwrap();
        let original_path = document.path(original).unwrap().clone();
        let mut copy = document.path(original + 1).unwrap().clone();
        copy.points[1].position.1 += 0.1;
        document.update_path(copy.clone()).unwrap();
        assert_eq!(document.path(original + 1), Some(&copy));
        assert_eq!(document.path(original), Some(&original_path));
    }

    #[test]
    fn tube_symmetry_twisted_profile_keeps_reflected_shape_after_unlink() {
        let mut d = Document::default();
        d.set_symmetry(Symmetry {
            enabled: true,
            ..Default::default()
        })
        .unwrap();
        let (id, set, _) = d
            .apply_tube_with_symmetry(
                draft(&[(1., 0.), (1., 1.)], false),
                0.04,
                Thickness::default(),
                tube::Profile::Round.into(),
            )
            .unwrap();
        d.change_tube_profile(id, tube::Profile::Oval).unwrap();
        let mut twist = instances::TwistProfile::default();
        for p in &mut twist.points {
            p.degrees = 30.;
        }
        d.set_tube_curves(id, Thickness::default(), twist, false)
            .unwrap();
        let meshes = d.instance_placements().unwrap().meshes.clone();
        let original = &meshes[&(set, 0)];
        let mirror = &meshes[&(set + 1, 0)];
        closed_shell(mirror);
        assert_eq!(original.vertices.len(), mirror.vertices.len());
        for p in &original.vertices {
            assert!(
                mirror
                    .vertices
                    .iter()
                    .any(|q| (*q - Vec3(-p.0, p.1, p.2)).len() < 1e-5)
            );
        }
        d.unlink_tubes(id).unwrap();
        assert_eq!(d.instance_placements().unwrap().meshes, meshes);
    }

    #[test]
    fn tube_symmetry_linked_edits_reopen_branch_and_unlink() {
        let mut d = Document::default();
        d.set_symmetry(Symmetry {
            enabled: true,
            mirror: [true, true, false],
            center: Vec3(0.25, -0.5, 0.),
            ..Default::default()
        })
        .unwrap();
        let (id, _, _) = d
            .apply_tube_with_symmetry(
                draft(&[(1., 0.), (2., 0.)], false),
                0.03,
                Thickness::default(),
                tube::Profile::Round.into(),
            )
            .unwrap();
        let before = d.project();
        let mut copy = d.path(id + 3).unwrap().clone();
        copy.points[1].position.2 = 0.25;
        copy.insert_point(
            1,
            PathPoint {
                position: Vec3(-1., -1.1, 0.1),
                normal: Vec3(0., 0., 1.),
            },
        )
        .unwrap();
        d.update_path(copy).unwrap();
        for (n, x, y) in [(0, 1.5, 0.1), (1, -1., 0.1), (2, 1.5, -1.1), (3, -1., -1.1)] {
            let points = &d.path(id + n).unwrap().points;
            assert_eq!(points.len(), 3);
            assert!((points[1].position - Vec3(x, y, 0.1)).len() < 1e-5);
            assert_eq!(points[2].position.2, 0.25);
        }
        let edited = d.project();
        d.undo();
        assert!(d.project() == before);
        d.redo();
        assert!(d.project() == edited);
        let mut reopened = Document::default();
        reopened
            .replace_project(
                serde_json::from_slice(&serde_json::to_vec(&edited).unwrap()).unwrap(),
                "linked.clay",
            )
            .unwrap();
        let mut d = reopened;
        d.set_symmetry(Symmetry::default()).unwrap();
        d.resize_tube(id + 2, 0.04).unwrap();
        let mut ends = TubeEnds::default();
        ends.end.style = instances::TubeEndStyle::Rounded;
        d.set_tube_ends(id + 1, ends).unwrap();
        d.change_tube_profile(id + 3, tube::Profile::Oval).unwrap();
        d.edit_tube_thickness(id, 0.5, 1.2).unwrap();
        for n in 0..4 {
            assert_eq!(d.tube_radius(id + n), Some(0.04));
            assert_eq!(d.tube_ends(id + n), Some(ends));
            assert_eq!(d.tube_profile(id + n), Some(tube::Profile::Oval));
            assert_eq!(d.tube_thickness_at(id + n, 0.5), Some(1.2));
        }
        let (child, _) = d
            .apply_tube_branch(
                (id, PathBranchAnchor::Point(1)),
                tube::FreehandDetail::Off,
                draft(&[(1.5, 0.1), (1.5, 1.)], false),
                0.02,
                Thickness::default(),
                tube::Profile::Round.into(),
            )
            .unwrap();
        assert_eq!(d.path_junctions().len(), 4);
        assert_eq!(d.tube_partners(child).len(), 3);
        let mut branch = d.path(child).unwrap().clone();
        branch.points[0].position.2 = 0.2;
        d.update_path(branch).unwrap();
        for n in 0..4 {
            assert_eq!(d.path(id + n).unwrap().points[1].position.2, 0.2);
        }
        let linked = d.project();
        d.detach_path_junction(child, 0).unwrap();
        assert!(d.path_junctions().is_empty());
        d.undo();
        assert!(d.project() == linked);
        d.unlink_tubes(child).unwrap();
        assert!(d.tube_partners(id).is_empty());
        d.undo();
        assert!(d.project() == linked);
        d.redo();
        assert!(d.tube_partners(child).is_empty());
    }

    #[test]
    fn tube_symmetry_does_not_duplicate_coplanar_paths_or_commit_invalid_requests() {
        let mut document = Document::default();
        let planar = Symmetry {
            enabled: true,
            center: Vec3(0.25, 0., 0.),
            ..Default::default()
        };
        document.set_symmetry(planar.clone()).unwrap();
        let coplanar = draft(&[(0.25, 0.), (0.25, 1.)], false);
        let (_, _, copies) = document
            .apply_tube_with_symmetry(
                coplanar,
                0.035,
                Thickness::default(),
                tube::Profile::Round.into(),
            )
            .unwrap();
        assert_eq!(copies, 0);
        let before = document.project();
        for (path, profile, message) in [
            (
                draft(&[(1., 0.), (2., 0.)], false),
                tube::Profile::Triangle,
                "Round profile",
            ),
            (
                draft(&[(1., 0.), (2., 0.), (2., 1.)], true),
                tube::Profile::Round,
                "new open path",
            ),
        ] {
            let result = document.apply_tube_with_symmetry(
                path,
                0.035,
                Thickness::default(),
                profile.into(),
            );
            assert!(result.unwrap_err().contains(message));
            assert!(document.project() == before);
        }
        document
            .set_symmetry(Symmetry {
                radial: true,
                ..planar
            })
            .unwrap();
        let before = document.project();
        let result = document.apply_tube_with_symmetry(
            draft(&[(1., 0.), (2., 0.)], false),
            0.035,
            Thickness::default(),
            tube::Profile::Round.into(),
        );
        assert!(result.unwrap_err().contains("not radial"));
        assert!(document.project() == before);
        assert_eq!(document.history_counts(), (1, 0));
    }

    #[test]
    fn tube_symmetry_crossing_preserves_the_whole_curve_and_mirrors_once() {
        let mut document = Document::default();
        document
            .set_symmetry(Symmetry {
                enabled: true,
                center: Vec3(0.25, 0., 0.),
                ..Default::default()
            })
            .unwrap();
        let (id, _, copies) = document
            .apply_tube_with_symmetry(
                draft(&[(-0.75, -0.3), (0.6, 0.1), (1.35, 0.65)], false),
                0.035,
                Thickness::default(),
                tube::Profile::Round.into(),
            )
            .unwrap();
        assert_eq!(copies, 1);
        let source = document.path(id).unwrap();
        let reflected = document.paths().iter().find(|path| path.id != id).unwrap();
        assert_eq!(source.points.len(), 3);
        assert_eq!(source.points.len(), reflected.points.len());
        for (a, b) in source.points.iter().zip(&reflected.points) {
            assert!((a.position.0 + b.position.0 - 0.5).abs() < 1e-6);
            assert_eq!(a.position.1, b.position.1);
        }
        assert_eq!(document.instances().sets.len(), 2);
        assert_eq!(document.history_counts(), (1, 0));
        document.undo();
        assert!(document.paths().is_empty());
        assert!(document.instances().sets.is_empty());

        let (_, _, copies) = document
            .apply_tube_with_symmetry(
                draft(&[(-0.75, 0.), (1.25, 0.)], false),
                0.035,
                Thickness::default(),
                tube::Profile::Round.into(),
            )
            .unwrap();
        assert_eq!(
            copies, 0,
            "the reflected straight tube exactly overlaps the original"
        );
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
    fn tube_end_shapes_extend_by_local_radius_and_roundtrip_without_moving_shaft() {
        use instances::{TubeEnd, TubeEndStyle};
        let mut document = Document::default();
        let (id, set) = document
            .apply_tube(
                draft(&[(-1., 0.), (1., 0.)], false),
                0.1,
                Thickness {
                    mode: ThicknessMode::Taper,
                    start: 0.5,
                    end: 1.5,
                    ..Default::default()
                },
                tube::Profile::Round,
            )
            .unwrap();
        let path = document.path(id).unwrap().clone();
        let before = document.instance_placements().unwrap();
        let Layout::Path(old) = &document.instances().sets[0].layout else {
            unreachable!()
        };
        let legacy_json = serde_json::to_value(old).unwrap();
        assert!(legacy_json.get("tube_ends").is_none());
        assert_eq!(
            serde_json::from_value::<instances::PathAssembly>(legacy_json)
                .unwrap()
                .tube_ends,
            TubeEnds::default()
        );

        let ends = TubeEnds {
            start: TubeEnd {
                style: TubeEndStyle::Rounded,
                length: 2.,
            },
            end: TubeEnd {
                style: TubeEndStyle::Pointed,
                length: 1.5,
            },
        };
        document.set_tube_ends(id, ends).unwrap();
        assert_eq!(document.path(id), Some(&path));
        assert_eq!(document.tube_ends(id), Some(ends));
        let after = document.instance_placements().unwrap();
        let mesh = &after.meshes[&(set, 0)];
        closed_shell(mesh);
        let (lo, hi) = mesh
            .vertices
            .iter()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), p| {
                (lo.min(p.0), hi.max(p.0))
            });
        assert!((lo - (-1. - 0.1 * 0.5 * 2.)).abs() < 1e-5, "{lo}");
        assert!((hi - (1. + 0.1 * 1.5 * 1.5)).abs() < 1e-5, "{hi}");
        assert!(mesh.quads.len() > before.meshes[&(set, 0)].quads.len());
        assert!(
            before.meshes[&(set, 0)]
                .vertices
                .iter()
                .filter(|p| p.0.abs() < 1. - 1e-6)
                .all(|p| mesh.vertices.contains(p))
        );

        document.set_tube_ends(id, ends).unwrap();
        let bad = TubeEnds {
            start: TubeEnd {
                length: f32::NAN,
                ..ends.start
            },
            ..ends
        };
        assert!(document.set_tube_ends(id, bad).is_err());
        assert_eq!(document.history_counts(), (2, 0));
        document.undo();
        assert_eq!(document.tube_ends(id), Some(TubeEnds::default()));
        assert_eq!(document.instance_placements().unwrap(), before);
        document.redo();
        let mut reopened = Document::default();
        reopened
            .replace_project(
                serde_json::from_slice(&serde_json::to_vec(&document.project()).unwrap()).unwrap(),
                "tube ends.clay",
            )
            .unwrap();
        assert_eq!(reopened.tube_ends(id), Some(ends));
        assert_eq!(reopened.instance_placements().unwrap(), after);
    }

    #[test]
    fn tube_end_shapes_ignore_closed_seam_and_return_after_opening() {
        use instances::{TubeEnd, TubeEndStyle};
        let mut document = Document::default();
        let points: Vec<_> = (0..12)
            .map(|i| {
                let angle = std::f32::consts::TAU * i as f32 / 12.;
                (angle.cos(), angle.sin())
            })
            .collect();
        let (id, set) = document
            .apply_tube(
                draft(&points, true),
                0.03,
                Thickness::default(),
                tube::Profile::Triangle,
            )
            .unwrap();
        let loop_mesh = document.instance_placements().unwrap();
        let ends = TubeEnds {
            start: TubeEnd {
                style: TubeEndStyle::Rounded,
                length: 1.,
            },
            ..Default::default()
        };
        document.set_tube_ends(id, ends).unwrap();
        assert_eq!(document.instance_placements().unwrap(), loop_mesh);
        let mut path = document.path(id).unwrap().clone();
        path.set_closed(false).unwrap();
        document.update_path(path).unwrap();
        assert_eq!(document.tube_ends(id), Some(ends));
        let opened = document.instance_placements().unwrap();
        closed_shell(&opened.meshes[&(set, 0)]);
        document.set_tube_ends(id, TubeEnds::default()).unwrap();
        let flat = document.instance_placements().unwrap();
        assert!(opened.meshes[&(set, 0)].quads.len() > flat.meshes[&(set, 0)].quads.len());
    }

    #[test]
    fn tube_end_shapes_follow_a_concave_alpha_perimeter() {
        use instances::{TubeEnd, TubeEndStyle};
        let rows = ["##..", "##..", "####", "####"];
        let alpha = crate::sculpt::Alpha::Image {
            width: 4,
            height: 4,
            pixels: rows
                .iter()
                .flat_map(|row| row.bytes().map(|v| f32::from(v == b'#')))
                .collect::<Vec<_>>()
                .into(),
        };
        let mut document = Document::default();
        let (id, set) = document
            .apply_tube(
                draft(&[(-1., 0.), (1., 0.)], false),
                0.08,
                Thickness::default(),
                tube::alpha_source("concave test", &alpha).unwrap(),
            )
            .unwrap();
        document
            .set_tube_ends(
                id,
                TubeEnds {
                    start: TubeEnd {
                        style: TubeEndStyle::Pointed,
                        length: 0.5,
                    },
                    end: TubeEnd {
                        style: TubeEndStyle::Rounded,
                        length: 2.,
                    },
                },
            )
            .unwrap();
        let result = document.instance_placements().unwrap();
        closed_shell(&result.meshes[&(set, 0)]);
        assert!(result.meshes[&(set, 0)].vertices.iter().any(|p| p.0 < -1.));
        assert!(result.meshes[&(set, 0)].vertices.iter().any(|p| p.0 > 1.));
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
        let (id, set) = d
            .apply_tube(path, 0.035, taper, tube::Profile::Round)
            .unwrap();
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
                tube::Profile::Round,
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
            .apply_tube(
                draft(&[(-2., 0.), (-1., 0.), (2., 0.)], false),
                0.04,
                taper,
                tube::Profile::Round,
            )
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
    fn tube_profiles_generate_distinct_closed_shells_on_open_and_looped_paths() {
        let profile_meshes: Vec<_> = tube::Profile::ALL
            .into_iter()
            .map(|profile| tube::source_unassigned(profile).unwrap().mesh)
            .collect();
        for (i, mesh) in profile_meshes.iter().enumerate() {
            assert!(mesh.vertices.iter().all(|v| v.0.hypot(v.2) <= 1.000_001));
            assert!(profile_meshes[..i].iter().all(|other| other != mesh));
            mesh.validate_closed().unwrap();
        }
        assert!(!profile_meshes[3].creases.is_empty());
        let loop_points: Vec<_> = (0..12)
            .map(|i| {
                let a = i as f32 * std::f32::consts::TAU / 12.;
                (a.cos(), a.sin())
            })
            .collect();
        for profile in tube::Profile::ALL {
            for (points, closed) in [
                (&[(-1., 0.), (1., 0.)][..], false),
                (loop_points.as_slice(), true),
            ] {
                let mut document = Document::default();
                let (id, set) = document
                    .apply_tube(draft(points, closed), 0.04, Thickness::default(), profile)
                    .unwrap();
                assert_eq!(document.tube_profile(id), Some(profile));
                let resolved = document.instance_placements().unwrap();
                let mesh = resolved.meshes.get(&(set, 0)).unwrap();
                closed_shell(mesh);
                if profile == tube::Profile::Triangle {
                    assert!(!mesh.creases.is_empty());
                }
            }
        }
    }

    #[test]
    fn tube_profiles_switch_once_and_roundtrip_without_duplicate_sources() {
        use tube::Profile;
        let mut document = Document::default();
        let taper = Thickness {
            mode: ThicknessMode::Taper,
            start: 0.6,
            end: 1.4,
            ..Default::default()
        };
        let (path, set) = document
            .apply_tube(
                draft(&[(0., 0.), (1., 0.)], false),
                0.04,
                taper,
                Profile::Round,
            )
            .unwrap();
        assert_eq!(
            document.instances().assets[0].name,
            "Tube brush · round section"
        );
        let original_path = document.path(path).unwrap().clone();
        let original = document.instance_placements().unwrap();
        document.change_tube_profile(path, Profile::Round).unwrap();
        assert_eq!(document.history_counts(), (1, 0));
        document
            .change_tube_profile(path, Profile::RoundedSquare)
            .unwrap();
        assert_eq!(document.history_counts(), (2, 0));
        assert_eq!(document.tube_profile(path), Some(Profile::RoundedSquare));
        assert_eq!(document.path(path), Some(&original_path));
        assert_eq!(document.tube_radius(path), Some(0.04));
        assert_eq!(document.tube_thickness_at(path, 0.), Some(0.6));
        assert_eq!(document.tube_thickness_at(path, 1.), Some(1.4));
        assert_eq!(document.instances().sets[0].id, set);
        let reshaped = document.instance_placements().unwrap();
        assert_ne!(original.meshes[&(set, 0)], reshaped.meshes[&(set, 0)]);
        document.undo();
        assert_eq!(document.tube_profile(path), Some(Profile::Round));
        assert_eq!(document.instance_placements().unwrap(), original);
        document.redo();
        assert_eq!(document.instance_placements().unwrap(), reshaped);

        let mut reopened = Document::default();
        reopened
            .replace_project(
                serde_json::from_slice(&serde_json::to_vec(&document.project()).unwrap()).unwrap(),
                "profiles.clay",
            )
            .unwrap();
        assert_eq!(reopened.tube_profile(path), Some(Profile::RoundedSquare));
        assert_eq!(reopened.instance_placements().unwrap(), reshaped);

        let (second, _) = reopened
            .apply_tube(
                draft(&[(0., 1.), (1., 1.)], false),
                0.08,
                Thickness::default(),
                Profile::RoundedSquare,
            )
            .unwrap();
        assert_eq!(reopened.instances().assets.len(), 2);
        reopened
            .change_tube_profile(second, Profile::Round)
            .unwrap();
        assert_eq!(reopened.instances().assets.len(), 2);
        assert_eq!(reopened.tube_profile(path), Some(Profile::RoundedSquare));
    }

    #[test]
    fn tube_alpha_silhouette_roundtrips_and_swaps_once_without_duplicating_sources() {
        let alpha = crate::sculpt::Alpha::Image {
            width: 3,
            height: 3,
            pixels: vec![1., 0., 0., 1., 0., 0., 1., 1., 1.].into(),
        };
        let mut d = Document::default();
        let path = draft(&[(0., 0.), (1., 0.)], false);
        let taper = Thickness {
            mode: ThicknessMode::Taper,
            start: 0.6,
            end: 1.4,
            ..Default::default()
        };
        let (id, set) = d
            .apply_tube(path, 0.04, taper, tube::Profile::Round)
            .unwrap();
        let original_path = d.path(id).unwrap().clone();
        d.change_tube_profile(id, tube::alpha_source("L section", &alpha).unwrap())
            .unwrap();
        assert_eq!(d.tube_profile_label(id), Some("L section"));
        assert_eq!(d.tube_profile(id), None);
        assert_eq!(d.history_counts(), (2, 0));
        assert_eq!(d.path(id), Some(&original_path));
        assert_eq!(d.tube_radius(id), Some(0.04));
        assert_eq!(d.tube_thickness_at(id, 0.), Some(0.6));
        assert_eq!(d.tube_thickness_at(id, 1.), Some(1.4));
        let resolved = d.instance_placements().unwrap();
        closed_shell(&resolved.meshes[&(set, 0)]);
        d.undo();
        assert_eq!(d.tube_profile(id), Some(tube::Profile::Round));
        d.redo();
        assert_eq!(d.instance_placements().unwrap(), resolved);

        let mut reopened = Document::default();
        reopened
            .replace_project(
                serde_json::from_slice(&serde_json::to_vec(&d.project()).unwrap()).unwrap(),
                "alpha tube.clay",
            )
            .unwrap();
        assert_eq!(reopened.tube_profile_label(id), Some("L section"));
        assert_eq!(reopened.instance_placements().unwrap(), resolved);

        let before = reopened.history_counts();
        reopened
            .change_tube_profile(id, tube::alpha_source("Same shape", &alpha).unwrap())
            .unwrap();
        assert_eq!(reopened.history_counts(), before);
        let loop_points: Vec<_> = (0..12)
            .map(|i| {
                let angle = i as f32 * std::f32::consts::TAU / 12.;
                (angle.cos(), angle.sin())
            })
            .collect();
        let (_, next) = reopened
            .apply_tube(
                draft(&loop_points, true),
                0.02,
                Thickness::default(),
                tube::alpha_source("Again", &alpha).unwrap(),
            )
            .unwrap();
        assert_eq!(reopened.instances().assets.len(), 2);
        closed_shell(&reopened.instance_placements().unwrap().meshes[&(next, 0)]);
    }

    #[test]
    fn tube_bend_limit_tolerates_small_freehand_jitter_but_keeps_curvature_limit() {
        let jittered: Vec<_> = (0..=18)
            .map(|i| {
                let bend = 0.14 * (i as f32 * std::f32::consts::PI / 18.).sin();
                let jitter = if i % 2 == 0 { -0.0075 } else { 0.0075 };
                (i as f32 * 0.1, bend + jitter)
            })
            .collect();
        let mut path = draft(&jittered, false);
        path.smoothing = 1.;
        let recipe = tube::recipe(path.id, 1, 0.12, Thickness::default());
        let length: f32 = path
            .dense_curve()
            .windows(2)
            .map(|p| (p[1].position - p[0].position).len())
            .sum();
        let mut saved_path = path.clone();
        saved_path.id = 1;
        saved_path.target = 1;
        let samples = saved_path.sample(length / 192.).unwrap();
        assert!(
            samples.windows(5).any(|w| {
                recipe.scale * (w[4].tangent - w[0].tangent).len()
                    > (w[4].distance - w[0].distance) * 0.9
            }),
            "fixture should trigger the old chord-tangent check"
        );
        let mut d = Document::default();
        let (_, set) = d
            .apply_tube(path, 0.12, Thickness::default(), tube::Profile::Round)
            .unwrap();
        closed_shell(&d.instance_placements().unwrap().meshes[&(set, 0)]);

        let tight_arc: Vec<_> = (0..=12)
            .map(|i| {
                let a = i as f32 * std::f32::consts::PI / 12.;
                (0.15 * a.cos(), 0.15 * a.sin())
            })
            .collect();
        let mut path = draft(&tight_arc, false);
        path.smoothing = 1.;
        assert!(
            d.apply_tube(path, 0.25, Thickness::default(), tube::Profile::Round)
                .is_err()
        );
    }

    #[test]
    fn tube_edit_bend_keeps_project_saveable_and_undo_atomic() {
        let mut d = Document::default();
        let mut path = draft(&[(-1., 0.), (0., 0.), (1., 0.)], false);
        path.smoothing = 0.;
        let (id, _) = d
            .apply_tube(path, 0.08, Thickness::default(), tube::Profile::Round)
            .unwrap();
        let before = d.project();
        before.validate().unwrap();
        let history = d.history_counts();
        let mut edit = d.path(id).unwrap().clone();
        edit.points[1].position.1 = 0.8;
        let error = d.update_path(edit.clone()).unwrap_err();
        assert!(
            error.contains("This bend is too tight for the tube"),
            "{error}"
        );
        assert!(d.project() == before);
        assert_eq!(d.history_counts(), history);

        edit.points[1].position.1 = 0.01;
        d.update_path(edit).unwrap();
        d.project().validate().unwrap();
        assert_eq!(d.history_counts(), (history.0 + 1, 0));
        d.undo();
        assert!(d.project() == before);
    }

    #[test]
    fn tube_edit_bend_checks_linked_tube_when_editing_a_guide_only_branch() {
        let mut d = Document::default();
        let mut path = draft(&[(-1., 0.), (0., 0.), (1., 0.)], false);
        path.smoothing = 0.;
        let (tube, _) = d
            .apply_tube(path, 0.08, Thickness::default(), tube::Profile::Round)
            .unwrap();
        let (branch, _) = d
            .create_path_branch(
                tube,
                PathBranchAnchor::Point(1),
                draft(&[(0., 0.), (0., 2.)], false),
            )
            .unwrap();
        let before = d.project();
        before.validate().unwrap();
        let history = d.history_counts();
        let mut edit = d.path(branch).unwrap().clone();
        edit.points[0].position.1 = 0.8;
        let error = d.update_path(edit).unwrap_err();
        assert!(
            error.contains("This bend is too tight for the tube"),
            "{error}"
        );
        assert!(d.project() == before);
        assert_eq!(d.history_counts(), history);
    }

    #[test]
    fn tube_radius_fit_preserves_draft_and_taper_and_still_checks_bends() {
        let path = draft(&[(-1., 0.), (0., 0.), (-0.9, 0.1)], false);
        let original = path.clone();
        let thickness = Thickness {
            mode: instances::ThicknessMode::Taper,
            start: 0.8,
            end: 1.4,
            ..Default::default()
        };
        let recipe = tube::recipe(1, 1, 0.3, thickness.clone());
        assert!(tube::check_bends(&path, &recipe).is_err());
        let fitted = tube::radius_fitted_to_bends(&path, recipe)
            .unwrap()
            .unwrap();
        assert!((tube::MIN_RADIUS..0.3).contains(&fitted));
        assert_eq!(path, original);
        let mut d = Document::default();
        let (id, _) = d
            .apply_tube(path, fitted, thickness.clone(), tube::Profile::Round)
            .unwrap();
        assert_eq!(d.tube_curves(id).unwrap().0, &thickness);
        assert_eq!(d.tube_radius(id), Some(fitted));
        assert_eq!(d.history_counts(), (1, 0));
    }

    #[test]
    fn tube_brush_rejects_unsafe_bend_and_welds_closed_seam() {
        let mut d = Document::default();
        let before = d.project();
        let path = draft(&[(-1., 0.), (0., 0.), (-0.9, 0.1)], false);
        assert!(
            d.apply_tube(path, 0.3, Thickness::default(), tube::Profile::Round)
                .is_err()
        );
        assert!(d.project() == before);
        assert_eq!(d.history_counts(), (0, 0));
        let loop_points: Vec<_> = (0..12)
            .map(|i| {
                let a = i as f32 * std::f32::consts::TAU / 12.;
                (a.cos(), a.sin())
            })
            .collect();
        let (_, set) = d
            .apply_tube(
                draft(&loop_points, true),
                0.07,
                Thickness::default(),
                tube::Profile::Round,
            )
            .unwrap();
        let mesh = &d.instance_placements().unwrap().meshes[&(set, 0)];
        closed_shell(mesh);
    }
}

mod curves;
pub(crate) use curves::TubeCurveEdit;

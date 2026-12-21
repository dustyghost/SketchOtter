//! Sculpt stroke boundaries, symmetry, and dab application.
use super::*;
use crate::sculpt::AdaptivePhase::{AfterDeformation, BeforeDeformation};

impl Document {
    pub(crate) fn begin_freehand_stroke(&mut self, kind: Kind) {
        if kind == Kind::Paint {
            // Paint owns its before-image from the first dab through release or Escape.
            self.end_edit();
        } else {
            self.begin_stroke();
        }
    }
    /// Start an ordinary stroke and capture its initial geometry once.
    /// Repeated calls during the stroke keep the same undo boundary.
    pub fn begin_stroke(&mut self) {
        self.begin_stroke_with_snapshot(true);
    }

    pub(super) fn begin_stroke_with_snapshot(&mut self, snapshot: bool) {
        self.end_edit();
        if !self.stroke_active {
            self.stroke_before = snapshot.then(|| self.geometry.clone());
            self.stroke_active = true;
            self.stroke_deformed = false;
            self.stroke_flatten_planes.clear();
            self.adaptive_budget = AdaptiveBudget::default();
        }
    }
    /// Finish pending paint, layer and Relax work and release provisional state.
    /// Returns whether the stroke recorded deformation or adaptive topology changes.
    /// A mask-only stroke can create undo history and still return false.
    /// Cancel reversible tools before calling this method to discard their drafts.
    pub fn end_stroke(&mut self) -> bool {
        self.finish_paint_stroke();
        let deformed = self.stroke_active && self.stroke_deformed;
        self.finish_native_layer_stroke();
        if let Some((_, settings)) = self.relax_stroke.take()
            && deformed
            && let Some(before) = self.stroke_before.take()
        {
            self.history
                .record_owned(before, "Relax stroke", Some(settings));
        }
        self.stroke_active = false;
        self.stroke_deformed = false;
        self.stroke_before = None;
        self.stroke_flatten_planes.clear();
        deformed
    }
    pub fn symmetry(&self) -> &Symmetry {
        &self.symmetry
    }
    /// Validate before changing symmetry. A changed setting finishes the active stroke
    /// and marks the project dirty without recording a separate mesh edit.
    pub fn set_symmetry(&mut self, symmetry: Symmetry) -> Result<(), String> {
        symmetry.validate()?;
        if self.symmetry != symmetry {
            self.end_stroke();
            self.symmetry = symmetry;
            self.dirty = true;
        }
        Ok(())
    }
    /// Apply a brush sample using the current symmetry settings.
    /// For ordinary sculpting the result signals deformation or topology changes.
    /// A false result can still mean the mask changed. Finish the stroke once after all samples.
    pub fn apply_dab(&mut self, brush: &Brush, dab: Dab) -> bool {
        self.apply_dab_stenciled(brush, dab, None)
    }
    pub(crate) fn apply_dab_stenciled(
        &mut self,
        brush: &Brush,
        dab: Dab,
        stencil: Option<&crate::sculpt::alpha::Projection>,
    ) -> bool {
        self.apply_dab_observing(brush, dab, stencil, &mut |_, _, _| {})
    }

    pub(super) fn apply_dab_observing(
        &mut self,
        brush: &Brush,
        dab: Dab,
        stencil: Option<&crate::sculpt::alpha::Projection>,
        observe: &mut impl FnMut(usize, crate::sculpt::Vec3, crate::sculpt::Vec3),
    ) -> bool {
        if !self.active_visible() || self.primitive().is_some() {
            return false;
        }
        if brush.kind == Kind::RestoreShape {
            return self.apply_restore_shape(brush, dab, stencil);
        }
        if self.native_layers().is_some() && !self.start_native_layer_dab(brush) {
            return false;
        }
        if stencil.is_some() && matches!(brush.kind, Kind::Grab | Kind::Snake | Kind::Detail) {
            return false;
        }
        if brush.kind == Kind::Paint {
            return self.apply_paint_dab(brush, dab, stencil);
        }
        if self.paint_stroke.is_some() {
            self.end_stroke();
        }
        if brush.kind == Kind::Relax {
            return self.apply_relax_dab(brush, dab, stencil).unwrap_or(false);
        }
        if self.relax_stroke.is_some() {
            self.end_stroke();
        }
        self.begin_stroke();
        let dabs = self.symmetry.dabs(dab);
        if brush.kind == Kind::Flatten && self.stroke_flatten_planes.is_empty() {
            // Capture before adaptive edits or the first deformation. Each
            // symmetry copy gets the initial surface patch on its own side.
            self.stroke_flatten_planes = self.geometry.mesh.surface_planes(&dabs);
        }
        let track_dense = self.track_display_regions();
        let settings = &self.geometry.settings.adaptive;
        let stencils = stencil.map_or_else(Vec::new, |s| s.copies(&self.symmetry));
        let region = crate::sculpt::AdaptiveRegion {
            dabs: &dabs,
            stencils: &stencils,
        };
        let mut before_topology = self.geometry.mesh.adapt_stenciled(
            brush,
            region,
            settings,
            &mut self.adaptive_budget,
            BeforeDeformation,
        );
        before_topology |= self
            .geometry
            .mesh
            .prepare_stenciled_stamp(brush, &dabs, &stencils, settings);
        let track = track_dense
            && !settings.enabled
            && !before_topology
            && matches!(brush.kind, Kind::Standard | Kind::Clay | Kind::Mask);
        let old_mask =
            (brush.kind == Kind::Mask && !track).then(|| self.geometry.mesh.mask.clone());
        let mut edits = regions::Edits::default();
        let deformed = self.geometry.mesh.stamp_observing_changes(
            brush,
            &dabs,
            &stencils,
            &self.stroke_flatten_planes,
            &mut |i, old, new| {
                if track {
                    regions::Edits::push(&mut edits.positions, i);
                }
                observe(i, old, new);
            },
            &mut |i| {
                if track {
                    regions::Edits::push(&mut edits.mask, i);
                }
            },
        );
        let mut after_dabs = dabs.clone();
        if brush.kind == Kind::Snake {
            for dab in &mut after_dabs {
                dab.center = dab.center + brush.snake_motion(*dab);
            }
        }
        let after_topology = self.geometry.mesh.adapt_stenciled(
            brush,
            crate::sculpt::AdaptiveRegion {
                dabs: &after_dabs,
                stencils: &stencils,
            },
            settings,
            &mut self.adaptive_budget,
            AfterDeformation,
        );
        self.stroke_deformed |= deformed || before_topology || after_topology;
        let mask_changed = !edits.mask.is_empty()
            || old_mask.is_some_and(|before| before != self.geometry.mesh.mask);
        if deformed || before_topology || after_topology || mask_changed {
            if self.layer_stroke_dirty_before.is_none()
                && let Some(before) = self.stroke_before.take()
            {
                let captured = self.stroke_edit_settings(brush, dab);
                self.history.record_owned(
                    before,
                    if settings.enabled {
                        "Adaptive brush stroke"
                    } else if brush.kind == Kind::Snake {
                        "Snake stroke"
                    } else {
                        match brush.effective_stroke_mode() {
                            crate::sculpt::StrokeMode::Freehand => "Brush stroke",
                            crate::sculpt::StrokeMode::Line => "Line stroke",
                            crate::sculpt::StrokeMode::DragRect => "Drag Rect stamp",
                            crate::sculpt::StrokeMode::DragDot => "Drag Dot stamp",
                        }
                    },
                    Some(captured),
                );
            }
            if self.layer_stroke_dirty_before.is_none() {
                self.dirty = true;
            }
            if track && !after_topology {
                self.display_changed_in(edits);
            } else {
                self.display_changed();
            }
        }
        deformed || before_topology || after_topology
    }

    pub(super) fn stroke_edit_settings(
        &self,
        brush: &Brush,
        dab: Dab,
    ) -> crate::diagnostics::EditSettings {
        let mut captured = self.capture_edit_settings();
        captured.active_brush = Some(brush.clone());
        captured.first_dab =
            Some(serde_json::json!({"pressure": dab.pressure, "invert": dab.invert}));
        captured
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    use crate::sculpt::{Primitive, PrimitiveKind, Vec3};

    fn patch() -> Mesh {
        let mut primitive = Primitive::for_kind(PrimitiveKind::Plane);
        primitive.divisions = [32, 32, 1];
        let mut mesh = primitive.mesh().unwrap();
        for p in &mut mesh.vertices {
            p.2 = 0.2 * p.0 + 0.025 * (p.0 * 20.).cos() * (p.1 * 20.).cos();
        }
        mesh
    }

    fn dab() -> Dab {
        Dab {
            center: Vec3(0., 0., 0.025),
            normal: Vec3(-0.2, 0., 1.).norm(),
            right: Vec3(1., 0., 0.),
            up: Vec3(0., 1., 0.),
            radius: 0.8,
            pressure: 1.,
            delta: Vec3::default(),
            invert: false,
        }
    }

    #[test]
    fn flatten_keeps_its_initial_plane_when_surface_hits_change_and_reverse() {
        let mesh = patch();
        let mut steady = Document::default();
        steady
            .replace_geometry(Geometry::new(mesh.clone()))
            .unwrap();
        let mut changing = Document::default();
        changing.replace_geometry(Geometry::new(mesh)).unwrap();
        let brush = Brush::new(Kind::Flatten);
        steady.apply_dab(&brush, dab());
        changing.apply_dab(&brush, dab());
        for step in 0..24 {
            let x = ((step % 8) as f32 - 3.5) * 0.04;
            let base = Dab {
                center: Vec3(x, 0., 0.),
                ..dab()
            };
            steady.apply_dab(&brush, base);
            changing.apply_dab(
                &brush,
                Dab {
                    center: Vec3(x, 0., if step % 2 == 0 { 0.04 } else { -0.04 }),
                    normal: Vec3(if step % 2 == 0 { 0.3 } else { -0.4 }, 0., 1.).norm(),
                    ..base
                },
            );
        }
        for (a, b) in steady.mesh().vertices.iter().zip(&changing.mesh().vertices) {
            assert!(
                (*a - *b).len() < 1e-6,
                "surface hits retargeted Flatten: {a:?} vs {b:?}"
            );
        }
    }

    #[test]
    fn flatten_converges_without_overshoot_and_preserves_protection_and_history() {
        let mut mesh = patch();
        for (p, mask) in mesh.vertices.iter().zip(&mut mesh.mask) {
            if p.0 < -0.35 {
                *mask = 1.;
            }
        }
        mesh.hidden_faces = mesh
            .triangles
            .iter()
            .map(|t| t.iter().any(|&i| mesh.vertices[i].1 > 0.4))
            .collect();
        let eligible = mesh.sculptable_vertices();
        let (center, normal) = mesh.surface_planes(&[dab()])[0];
        assert!(
            normal.dot(Vec3(-0.2, 0., 1.).norm()) > 0.995,
            "sample the inclined patch, not a world axis"
        );
        let mut doc = Document::default();
        doc.replace_geometry(Geometry::new(mesh.clone())).unwrap();
        let history = doc.history_counts();
        let brush = Brush {
            strength: 0.35,
            ..Brush::new(Kind::Flatten)
        };
        let error = |mesh: &Mesh| {
            mesh.vertices
                .iter()
                .enumerate()
                .filter(|(i, p)| {
                    eligible[*i] && mesh.mask[*i] == 0. && p.0.abs() < 0.3 && p.1.abs() < 0.3
                })
                .map(|(_, p)| (*p - center).dot(normal).powi(2))
                .sum::<f32>()
        };
        let initial_error = error(&mesh);
        let mut previous_error = initial_error;
        doc.apply_dab(&brush, dab());
        for step in 0..32 {
            doc.apply_dab(
                &brush,
                Dab {
                    center: Vec3(if step % 2 == 0 { -0.1 } else { 0.1 }, 0., 0.025),
                    ..dab()
                },
            );
            let (fixed_center, fixed_normal) = doc.stroke_flatten_planes[0];
            for (i, p) in doc.mesh().vertices.iter().enumerate() {
                if !eligible[i] || mesh.mask[i] == 1. {
                    assert_eq!(*p, mesh.vertices[i]);
                }
                let before = (mesh.vertices[i] - fixed_center).dot(fixed_normal);
                let after = (*p - fixed_center).dot(fixed_normal);
                assert!(before * after >= -1e-8, "Flatten crossed its target plane");
                assert!(after.abs() <= before.abs() + 1e-6);
            }
            let current_error = error(doc.mesh());
            assert!(current_error <= previous_error + 1e-6);
            previous_error = current_error;
        }
        assert!(previous_error < initial_error * 0.1);
        doc.end_stroke();
        assert_eq!(doc.history_counts().0, history.0 + 1);
        let result = doc.geometry_snapshot();
        doc.undo();
        assert_eq!(doc.mesh(), &mesh);
        doc.redo();
        assert_eq!(doc.geometry_snapshot(), result);
        let saved: Project =
            serde_json::from_str(&serde_json::to_string(&doc.project()).unwrap()).unwrap();
        assert_eq!(saved.mesh, *doc.mesh());
        let new_dab = Dab {
            center: Vec3(0.5, 0., 0.1),
            ..dab()
        };
        let expected_plane = doc.mesh().surface_planes(&[new_dab])[0];
        doc.apply_dab(&brush, new_dab);
        assert_eq!(
            doc.stroke_flatten_planes[0], expected_plane,
            "a new stroke must resample"
        );
    }

    #[test]
    fn flatten_pressure_inversion_and_symmetry_keep_their_meaning() {
        let mesh = patch();
        let brush = Brush::new(Kind::Flatten);
        let run = |pressure, invert, mirrored| {
            let mut doc = Document::default();
            doc.replace_geometry(Geometry::new(mesh.clone())).unwrap();
            doc.set_symmetry(Symmetry {
                enabled: mirrored,
                mirror: [false, true, false],
                ..Default::default()
            })
            .unwrap();
            doc.apply_dab(
                &brush,
                Dab {
                    pressure,
                    invert,
                    ..dab()
                },
            );
            doc.mesh().clone()
        };
        let full = run(1., false, false);
        let half = run(0.5, false, false);
        let inverse = run(1., true, false);
        let copies = run(1., false, true);
        for (i, p) in mesh.vertices.iter().enumerate() {
            let delta = full.vertices[i] - *p;
            assert!((half.vertices[i] - *p - delta * 0.5).len() < 1e-6);
            assert!((inverse.vertices[i] - *p + delta).len() < 1e-6);
            assert!((copies.vertices[i] - full.vertices[i]).len() < 1e-5);
        }
    }
}

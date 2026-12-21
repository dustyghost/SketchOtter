use super::*;
use crate::sculpt::cage::{Adjustment, Cage, Modifier, Stack};
use std::sync::Arc;

// Per-level positions, retained recipe and whether any vertex changed.
type FrameEvaluation = (Vec<Vec<crate::sculpt::Vec3>>, Option<Arc<Stack>>, bool);

fn signature(mesh: &Mesh, vertices: &[crate::sculpt::Vec3]) -> u64 {
    let mut hash = crate::sculpt::sculpt_layers::topology_key(mesh);
    for (p, w) in vertices.iter().zip(&mesh.mask) {
        for value in [p.0, p.1, p.2, *w] {
            hash = (hash ^ u64::from(value.to_bits())).wrapping_mul(0x100000001b3);
        }
    }
    hash
}
impl Document {
    fn cage_levels(&self) -> impl Iterator<Item = &Mesh> {
        let settings = self.mesh_settings();
        settings
            .lower
            .iter()
            .chain(std::iter::once(self.mesh()))
            .chain(settings.upper.iter().rev())
    }
    pub(crate) fn deformation_stack(&self) -> Stack {
        if let Some(s) = &self.mesh_settings().deformations
            && s.source.len() == self.mesh_settings().levels()
            && s.signature.len() == s.source.len()
            && s.edits.len() <= 64
            && s.edits.iter().all(Modifier::valid)
            && self.cage_levels().enumerate().all(|(i, m)| {
                s.source[i].len() == m.vertices.len() && signature(m, &m.vertices) == s.signature[i]
            })
        {
            return (**s).clone();
        }
        Stack {
            source: Arc::new(self.cage_levels().map(|m| m.vertices.clone()).collect()),
            edits: vec![],
            signature: vec![],
        }
    }
    pub(crate) fn apply_cage(
        &mut self,
        cage: Cage,
        edit: Adjustment,
        respect_mask: bool,
    ) -> Result<(), String> {
        let mut stack = self.deformation_stack();
        stack.edits.push(Modifier::quick(cage, edit, respect_mask));
        self.commit_deformations(stack, true, std::iter::empty())
    }
    pub(crate) fn commit_deformations(
        &mut self,
        stack: Stack,
        quick: bool,
        steps: impl Iterator<Item = Vec<Modifier>>,
    ) -> Result<(), String> {
        self.require_sculpt_mesh()?;
        if !self.active_visible() {
            return Err("Show the submodel to deform it".into());
        }
        if self.mesh_settings().sculpt_layers.is_some() {
            return Err("Bake sculpt layers before deforming".into());
        }
        // Validate the final result on every level before touching history or the model.
        let source = stack.source.clone();
        let (levels, retained, changed) = self.evaluate_frame(stack)?;
        if !changed
            && (quick
                || self.mesh_settings().deformations == retained
                || self.mesh_settings().deformations.is_none())
        {
            return Ok(());
        }
        self.end_stroke();
        self.end_edit();
        self.record_edit("Deform with frame");
        if changed {
            // Replay the active undo branch only. Store the last shape before each
            // distinct change, never a mesh per pointer event. Invalid drafts are
            // not valid undo targets even when later edits fixed the preview.
            let mut intermediate = false;
            for edits in steps {
                let draft = Stack {
                    source: source.clone(),
                    edits,
                    signature: vec![],
                };
                let Ok((positions, recipe, true)) = self.evaluate_frame(draft) else {
                    continue;
                };
                if intermediate {
                    self.record_edit("Deform with frame");
                }
                self.install_frame(positions, recipe);
                intermediate = true;
            }
            if intermediate
                && self
                    .cage_levels()
                    .zip(&levels)
                    .any(|(m, v)| m.vertices != *v)
            {
                self.record_edit("Deform with frame");
            }
        }
        self.install_frame(levels, retained);
        self.dirty = true;
        self.display_changed();
        Ok(())
    }

    fn evaluate_frame(&self, mut stack: Stack) -> Result<FrameEvaluation, String> {
        let mut changed = false;
        stack.signature.clear();
        let mut levels = Vec::new();
        for (i, m) in self.cage_levels().enumerate() {
            let vertices = stack.evaluate(i, &m.mask)?;
            changed |= vertices != m.vertices;
            stack.signature.push(signature(m, &vertices));
            levels.push(vertices);
        }
        let retained = (!stack.edits.is_empty()).then(|| Arc::new(stack));
        Ok((levels, retained, changed))
    }

    fn install_frame(
        &mut self,
        levels: Vec<Vec<crate::sculpt::Vec3>>,
        retained: Option<Arc<Stack>>,
    ) {
        let g = &mut self.geometry;
        for (mesh, vertices) in g
            .settings
            .lower
            .iter_mut()
            .chain(std::iter::once(&mut g.mesh))
            .chain(g.settings.upper.iter_mut().rev())
            .zip(levels)
        {
            mesh.vertices = vertices;
        }
        g.settings.deformations = retained;
    }
}
#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    use crate::sculpt::{Axis, Geometry, Mesh, Vec3};
    #[test]
    fn cage_edits_preserve_other_meshes_levels_masks_and_history() {
        let mut geometry = Geometry::new(Mesh::sphere());
        geometry.mesh.mask[0] = 1.;
        geometry.subdivide().unwrap();
        geometry.set_level(1).unwrap();
        let mut document = Document::default();
        document.replace_geometry(geometry).unwrap();
        document.duplicate_model(false).unwrap();
        let before = document.geometry_snapshot();
        let mut cage = Cage::fit(document.mesh()).unwrap();
        cage.rotation = Vec3(17., -26., 43.);
        for edit in [
            Adjustment::Pull(7, Vec3(0.4, 0., 0.)),
            Adjustment::Twist(Axis::Y, 1.),
            Adjustment::Bend(Axis::X, 0.6),
        ] {
            let count = document.history_counts().0;
            document.apply_cage(cage, edit, true).unwrap();
            let after = document.geometry_snapshot();
            assert_ne!(before.mesh.vertices, after.mesh.vertices);
            assert_eq!(before.mesh.vertices[0], after.mesh.vertices[0]);
            assert_ne!(
                before.settings.upper[0].vertices,
                after.settings.upper[0].vertices
            );
            assert_eq!(before.submodels, after.submodels);
            assert_eq!(count + 1, document.history_counts().0);
            let mut loaded = Document::default();
            loaded
                .replace_project(
                    serde_json::from_slice(&serde_json::to_vec(&document.project()).unwrap())
                        .unwrap(),
                    "frame.clay",
                )
                .unwrap();
            assert_eq!(loaded.geometry_snapshot(), after);
            document.undo();
            assert_eq!(document.geometry_snapshot(), before);
            document.redo();
            assert_eq!(document.geometry_snapshot(), after);
            document.undo();
        }
    }

    #[test]
    fn cage_apply_steps_through_each_changed_shape_and_preserves_redo() {
        let mut doc = Document::default();
        doc.replace_geometry(Geometry::new(Mesh::sphere())).unwrap();
        let before = doc.geometry_snapshot();
        let count = doc.history_counts().0;
        let mut stack = doc.deformation_stack();
        let c = Cage::fit(doc.mesh()).unwrap();
        let bend = |angle| Modifier::quick(c, Adjustment::Bend(Axis::Y, angle), false);
        let first = vec![bend(0.2)];
        let second = vec![bend(0.4)];
        let neutral = vec![bend(0.4), bend(0.)];
        stack.edits = vec![
            bend(0.4),
            Modifier::quick(c, Adjustment::Twist(Axis::X, 0.6), false),
        ];
        let mut bad = stack.clone();
        bad.edits[0].n = 0;
        assert!(
            doc.commit_deformations(bad, false, [first.clone()].into_iter())
                .is_err()
        );
        assert_eq!(before, doc.geometry_snapshot());
        doc.commit_deformations(
            stack,
            false,
            [vec![bend(0.)], first.clone(), second.clone(), neutral].into_iter(),
        )
        .unwrap();
        let after = doc.geometry_snapshot();
        assert_eq!(doc.history_counts().0, count + 3);
        for expected in [second, first] {
            doc.undo();
            assert_eq!(doc.deformation_stack().edits, expected);
            assert_ne!(doc.mesh(), &before.mesh);
        }
        doc.undo();
        assert_eq!(before, doc.geometry_snapshot());
        for _ in 0..3 {
            doc.redo();
        }
        assert_eq!(after, doc.geometry_snapshot());
    }

    #[test]
    fn cage_reopened_stack_replays_and_rejects_stale_sources() {
        let mut doc = Document::default();
        doc.replace_geometry(Geometry::new(Mesh::sphere())).unwrap();
        let original = doc.mesh().clone();
        let c = Cage::fit(&original).unwrap();
        doc.apply_cage(c, Adjustment::Twist(Axis::Y, 0.7), false)
            .unwrap();
        let twisted = doc.mesh().clone();
        doc.apply_cage(c, Adjustment::Bend(Axis::Y, 0.3), false)
            .unwrap();
        let project = serde_json::from_slice(&serde_json::to_vec(&doc.project()).unwrap()).unwrap();
        let mut reopened = Document::default();
        reopened.replace_project(project, "frame.clay").unwrap();
        let mut stack = reopened.deformation_stack();
        assert_eq!(stack.edits.len(), 2);
        stack.edits.pop();
        reopened
            .commit_deformations(stack, false, std::iter::empty())
            .unwrap();
        assert_eq!(reopened.mesh(), &twisted);
        reopened.geometry.mesh.vertices[0].0 += 1.;
        let new_stack = reopened.deformation_stack();
        assert!(new_stack.edits.is_empty());
        assert_eq!(new_stack.source[0], reopened.mesh().vertices);
        let mut invalid = new_stack;
        let mut m = Modifier::new(c, Axis::Y, false);
        m.n = 0;
        invalid.edits.push(m);
        let count = reopened.history_counts();
        assert!(
            reopened
                .commit_deformations(invalid, false, std::iter::empty())
                .is_err()
        );
        assert_eq!(count, reopened.history_counts());
    }
}

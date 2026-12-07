//! Branch interaction keeps the trunk unchanged until a branch is committed.
use super::*;
use crate::sculpt::paths::PathBranchAnchor;

impl PathEditor {
    pub(crate) fn begin_branch(&mut self, document: &Document) -> Result<(), String> {
        let trunk = self
            .draft
            .as_ref()
            .filter(|p| p.id != 0)
            .ok_or("Select a saved path to add a branch")?;
        if self.has_unfinished(document) || self.gesture_active() {
            return Err("Finish the current path edit before adding a branch".into());
        }
        if trunk.target != document.active_model_id() {
            return Err("Select the path's original submodel first".into());
        }
        if let Some(index) = self.selected {
            self.seed_branch(document, PathBranchAnchor::Point(index))
        } else {
            self.branch_pick = true;
            self.insert_on_path = false;
            self.extend_on_path = false;
            Ok(())
        }
    }

    pub(crate) fn cancel_branch(&mut self, document: &Document) -> bool {
        if let Some((trunk, _)) = self.branch_origin {
            if let Some(path) = document.path(trunk) {
                self.select(path.clone());
                self.tool = PathTool::Move;
            } else {
                self.clear_selection();
            }
            true
        } else {
            std::mem::take(&mut self.branch_pick)
        }
    }

    fn seed_branch(&mut self, document: &Document, anchor: PathBranchAnchor) -> Result<(), String> {
        let trunk = self
            .draft
            .as_ref()
            .filter(|p| p.id != 0)
            .ok_or("Select a saved path first")?;
        let (trunk_id, mode) = (trunk.id, trunk.mode);
        let point = match anchor {
            PathBranchAnchor::Point(index) => *trunk
                .points
                .get(index)
                .ok_or("Choose an existing junction point")?,
            PathBranchAnchor::Segment { point, .. } => point,
        };
        let mut branch = Self::new_draft(document, mode);
        branch.name = format!("Branch {}", document.paths().len() + 1);
        branch.points.push(point);
        branch.smoothing = 1.;
        branch.offset = trunk.offset;
        self.select(branch);
        self.branch_origin = Some((trunk_id, anchor));
        if self.brush.is_some() {
            self.brush = Some(if mode == PathMode::Surface {
                PathBrush::Surface
            } else {
                PathBrush::Free
            });
        }
        self.tool = PathTool::Add;
        Ok(())
    }

    pub(super) fn pick_branch(&mut self, document: &Document, scene: &Scene, pos: Pos2) {
        let anchor = self
            .nearest_point(scene, pos)
            .map(PathBranchAnchor::Point)
            .or_else(|| {
                self.tube_insertion(scene, pos)
                    .map(|(insert_at, point)| PathBranchAnchor::Segment { insert_at, point })
            });
        let result = anchor
            .ok_or_else(|| "Tap the selected path at a point or along a segment".to_owned())
            .and_then(|anchor| self.seed_branch(document, anchor));
        self.notice = Some(match result {
            Ok(()) => "Junction placed. Draw the branch away from this point.".into(),
            Err(error) => error,
        });
    }

    pub(super) fn start_branch_stroke(&mut self, scene: &Scene, pos: Pos2) {
        let Some(point) = self.point(scene, pos) else {
            self.notice = Some("Draw the surface branch on its original model.".into());
            return;
        };
        self.draw_before = self.draft.clone();
        if self
            .draft
            .as_ref()
            .and_then(|p| p.points.last())
            .is_none_or(|p| (p.position - point.position).len() > 1e-5)
        {
            self.add(point, None);
        }
        self.drawing = true;
        self.last_draw = Some(pos);
    }
}

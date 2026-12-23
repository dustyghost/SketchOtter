//! Private topology strokes. Keep or generate commits the drawing with the sculpt.
use super::{Color32, Document, PathPoint as Point, Pos2, Scene, Stroke, egui, faces_camera};
use crate::sculpt::manual::ink::{Curves, Graph, Recipe};

#[derive(Default, PartialEq, Clone, Copy)]
enum Tool {
    #[default]
    Draw,
    Straight,
    Trim,
    Move,
}
struct Drag {
    tool: Tool,
    path: Vec<Pos2>,
    anchor: Option<(usize, f32)>,
}
#[derive(Default)]
pub(crate) struct Draft {
    pub recipe: Recipe,
    pub generate: bool,
    pub keep: bool,
    pub stale: Option<String>,
    saved: Recipe,
    graph: Graph,
    revision: u64,
    components: Vec<usize>,
    drag: Option<Drag>,
    tool: Tool,
    undo: Vec<Recipe>,
    redo: Vec<Recipe>,
    error: Option<String>,
    discard: bool,
}
fn pick(scene: &Scene, p: Pos2) -> Option<Point> {
    scene
        .pick(p)
        .map(|(position, normal)| Point { position, normal })
}
fn visible(scene: &Scene, p: Point) -> bool {
    faces_camera(scene, &p) && scene.point_unoccluded(p.position)
}
fn closest(p: Pos2, a: Pos2, b: Pos2) -> (f32, f32) {
    let edge = b - a;
    let t = ((p - a).dot(edge) / edge.length_sq().max(1e-8)).clamp(0., 1.);
    (p.distance(a + edge * t), t)
}
fn sample(scene: &Scene, path: &[Pos2], components: &[usize]) -> Result<Vec<Point>, String> {
    let mut samples = vec![];
    let mut start = path[0];
    for &end in &path[1..] {
        let d = start.distance(end);
        if d < 6. && end != *path.last().unwrap() {
            continue;
        }
        let n = (d / 9.).ceil().max(1.) as usize;
        for i in 0..n {
            if samples.len() >= 2048 {
                return Err("Use a shorter stroke.".into());
            }
            samples.push(start.lerp(end, i as f32 / n as f32));
        }
        start = end;
    }
    samples.push(*path.last().unwrap());
    let mut result: Vec<Point> = vec![];
    let mut sheet = None;
    for p in samples {
        let Some(&id) = scene.pick_face(p).and_then(|i| components.get(i)) else {
            break;
        };
        if sheet.replace(id).is_some_and(|previous| previous != id) {
            return Err("Keep the stroke on one connected surface.".into());
        }
        let Some(next) = pick(scene, p) else { break };
        if let Some(prev) = result.last() {
            if (next.position - prev.position).len() * scene.scale_at(prev.position) > 38.
                || prev.normal.dot(next.normal) <= 0.
            {
                break;
            }
            if (next.position - prev.position).len() * scene.scale_at(prev.position) < 0.5 {
                continue;
            }
        }
        result.push(next);
    }
    if result.len() < 2 {
        return Err("Draw along the visible sculpt.".into());
    }
    Ok(result)
}
impl Draft {
    pub fn new(doc: &Document, recipe: Recipe) -> Self {
        let mut draft = Self {
            saved: doc
                .topology_drawing()
                .ok()
                .flatten()
                .cloned()
                .unwrap_or_default(),
            recipe,
            revision: doc.display_revision(),
            components: crate::sculpt::projection::visible_components(doc.mesh(), &|| false)
                .expect("component search cannot cancel"),
            ..Default::default()
        };
        draft.refresh();
        draft
    }
    pub fn changed(&self) -> bool {
        self.saved != self.recipe && (self.has_lines() || !self.saved.lines.is_empty())
    }
    pub fn current(&self, doc: &Document) -> bool {
        self.revision == doc.display_revision()
    }
    fn refresh(&mut self) {
        self.error = None;
        self.graph =
            Graph::trace(&self.recipe.lines, self.recipe.tolerance).unwrap_or_else(|error| {
                self.error = Some(error);
                Graph::default()
            });
        self.graph.hide(&self.recipe.holes);
    }
    pub fn has_lines(&self) -> bool {
        !self.recipe.lines.is_empty()
    }
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }
    pub fn can_undo(&self) -> bool {
        self.dragging() || !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn history(&mut self, redo: bool) -> bool {
        if self.drag.take().is_some() {
            return true;
        }
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        let Some(lines) = from.pop() else {
            return false;
        };
        to.push(std::mem::replace(&mut self.recipe, lines));
        self.refresh();
        true
    }
    pub fn report(&mut self, error: String) {
        self.error = Some(error)
    }
    pub fn mesh(&self, doc: &Document) -> Result<crate::sculpt::Mesh, String> {
        if self.revision != doc.display_revision() {
            return Err("The sculpt changed. Start a new topology draft.".into());
        }
        self.graph.build(doc.mesh(), self.recipe.thickness)
    }
    pub(super) fn controls(&mut self, ui: &mut egui::Ui, doc: &Document) -> bool {
        if let Some(reason) = &self.stale {
            ui.label(reason);
            let close = ui.button("Close").clicked();
            if ui
                .button("Start new drawing")
                .on_hover_text(
                    "Keep or create to replace the old drawing. Close to leave it unchanged.",
                )
                .clicked()
            {
                self.stale = None
            }
            return close;
        }
        let mut exit = false;
        ui.horizontal_wrapped(|ui| {
            ui.strong("Topology Brush");
            for (mode, name) in [
                (Tool::Draw, "Draw"),
                (Tool::Straight, "Straight"),
                (Tool::Trim, "Erase"),
                (Tool::Move, "Move"),
            ] {
                ui.selectable_value(&mut self.tool, mode, name);
            }
            if ui
                .add_enabled(self.can_undo(), egui::Button::new("Undo"))
                .clicked()
            {
                self.history(false);
            }
            if ui
                .add_enabled(self.can_redo(), egui::Button::new("Redo"))
                .clicked()
            {
                self.history(true);
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::DragValue::new(&mut self.recipe.thickness)
                    .speed(0.001)
                    .range(0.0..=100.)
                    .prefix("Thickness "),
            );
            let ready = !self.graph.faces.is_empty()
                && !self.dragging()
                && self.revision == doc.display_revision();
            self.generate |= ui
                .add_enabled(ready, egui::Button::new("Create submodel"))
                .clicked();
            self.keep |= ui
                .add_enabled(
                    !self.dragging() && self.current(doc) && self.changed(),
                    egui::Button::new("Keep strokes"),
                )
                .on_hover_text("Store this drawing on the sculpt, then save the project.")
                .clicked();
            if !self.recipe.holes.is_empty() && ui.button("Fill erased cells").clicked() {
                let mut recipe = self.recipe.clone();
                recipe.holes.clear();
                self.replace(recipe);
            }
            if ui.button("Close").clicked() {
                if self.changed() {
                    self.discard = true
                } else {
                    exit = true
                }
            }
            if self.discard {
                exit |= ui.button("Discard strokes").clicked();
                if ui.button("Keep drawing").clicked() {
                    self.discard = false
                }
            }
        });
        if let Some(error) = &self.error {
            ui.colored_label(ui.visuals().warn_fg_color, error);
        } else {
            ui.weak(match self.tool {
                Tool::Move => "Drag a crossing or a curve along the surface.",
                Tool::Trim => {
                    "Tap a green dot to remove its edges. Swipe across one span to erase it."
                }
                _ if self.graph.faces.is_empty() => {
                    "Cross strokes to enclose faces. Shift straightens. Alt erases."
                }
                _ => "Click the sculpt to create the mesh. Shift straightens. Alt erases.",
            });
        }
        exit
    }
    fn nearest(&self, scene: &Scene, pos: Pos2) -> Option<(usize, f32)> {
        let mut best = 12.;
        let mut anchor = None;
        for (i, line) in self.recipe.lines.iter().enumerate() {
            for (j, w) in line.windows(2).enumerate() {
                let (dist, t) = closest(
                    pos,
                    scene.project(w[0].position),
                    scene.project(w[1].position),
                );
                if dist < best && visible(scene, w[0]) {
                    best = dist;
                    anchor = Some((i, j as f32 + t))
                }
            }
        }
        anchor
    }
    pub(super) fn press(&mut self, scene: &Scene, pos: Pos2, m: egui::Modifiers) -> bool {
        if self.stale.is_some() {
            return false;
        }
        let Some(point) = pick(scene, pos) else {
            return false;
        };
        let sheet = scene
            .pick_face(pos)
            .and_then(|face| self.components.get(face))
            .copied();
        if self.has_lines() && self.recipe.sheet != sheet {
            self.report("Draw on the same connected surface as the first stroke.".into());
            return true;
        }
        if !self.has_lines() {
            self.recipe.sheet = sheet;
            self.recipe.tolerance = 3.5 / scene.scale_at(point.position).max(0.001)
        }
        let tool = if m.alt {
            Tool::Trim
        } else if m.shift {
            Tool::Straight
        } else {
            self.tool
        };
        self.drag = Some(Drag {
            tool,
            path: vec![pos],
            anchor: self.nearest(scene, pos),
        });
        self.discard = false;
        true
    }
    fn move_curve(&self, scene: &Scene, drag: &Drag) -> Result<Curves, String> {
        let (line, station) = drag.anchor.ok_or("Start on a curve or crossing.")?;
        let delta = *drag.path.last().unwrap() - drag.path[0];
        let mut lines = self.recipe.lines.clone();
        let cross = self
            .graph
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, p)| visible(scene, **p))
            .map(|(id, p)| (id, scene.project(p.position).distance(drag.path[0])))
            .filter(|(_, d)| *d < 12.)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id);
        for (i, curve) in lines.iter_mut().enumerate() {
            let marks = &self.graph.marks[i];
            let at = if let Some(id) = cross {
                let Some(&(u, _)) = marks.iter().find(|(_, k)| *k == id) else {
                    continue;
                };
                u
            } else if i == line {
                station
            } else {
                continue;
            };
            let mut left = at - 6.;
            let mut right = at + 6.;
            for &(u, _) in marks {
                if u < at {
                    left = left.max(u)
                } else if u > at {
                    right = right.min(u)
                }
            }
            for (k, p) in curve.iter_mut().enumerate() {
                let u = k as f32;
                let weight = if u < at {
                    (u - left) / (at - left)
                } else {
                    (right - u) / (right - at)
                };
                if weight > 0. {
                    if !visible(scene, *p) {
                        return Err("Rotate to see the entire area being moved.".into());
                    }
                    let start = scene.project(p.position);
                    let component = |pos| {
                        scene
                            .pick_face(pos)
                            .and_then(|i| self.components.get(i))
                            .copied()
                    };
                    let target = component(start).ok_or("Move a visible part of the stroke.")?;
                    let steps = ((delta.length() * weight / 4.).ceil() as usize).clamp(1, 512);
                    for step in 1..=steps {
                        let pos = start + delta * (weight * step as f32 / steps as f32);
                        let next = pick(scene, pos).ok_or("Keep the curve on the sculpt.")?;
                        if component(pos) != Some(target)
                            || next.normal.dot(p.normal) <= 0.
                            || (next.position - p.position).len() * scene.scale_at(p.position) > 24.
                        {
                            return Err("Keep the curve on one continuous surface.".into());
                        }
                        *p = next;
                    }
                }
            }
        }
        Ok(lines)
    }
    fn edit(&self, scene: &Scene, drag: &Drag) -> Result<Curves, String> {
        match drag.tool {
            Tool::Move => self.move_curve(scene, drag),
            Tool::Trim if drag.path.iter().all(|p| p.distance(drag.path[0]) < 4.) => {
                let node = self
                    .graph
                    .nodes
                    .iter()
                    .filter(|p| visible(scene, **p))
                    .map(|p| (*p, scene.project(p.position).distance(drag.path[0])))
                    .filter(|(_, d)| *d <= 8.)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .ok_or("Tap a green dot or swipe across a line.")?
                    .0;
                Ok(self
                    .graph
                    .trim(&self.recipe.lines, |a, b| a == node || b == node))
            }
            Tool::Trim => Ok(self.graph.trim(&self.recipe.lines, |a, b| {
                let (p, q) = (scene.project(a.position), scene.project(b.position));
                drag.path.windows(2).any(|w| {
                    let (u, v) = (w[0], w[1]);
                    let side = |x: Pos2, y: Pos2, z: Pos2| (y - x).rot90().dot(z - x);
                    (side(p, q, u) * side(p, q, v) < 0. && side(u, v, p) * side(u, v, q) < 0.
                        || closest(p, u, v).0 < 2.
                        || closest(u, p, q).0 < 2.
                        || closest(v, p, q).0 < 2.)
                        && visible(scene, a)
                        && visible(scene, b)
                })
            })),
            Tool::Draw | Tool::Straight => {
                let mut lines = self.recipe.lines.clone();
                let mut stroke = sample(scene, &drag.path, &self.components)?;
                let last = stroke.len() - 1;
                for k in [0, last] {
                    let pos = scene.project(stroke[k].position);
                    let sheet = |pos| {
                        scene
                            .pick_face(pos)
                            .and_then(|i| self.components.get(i))
                            .copied()
                    };
                    let Some(component) = sheet(pos) else {
                        continue;
                    };
                    let snap = lines
                        .iter()
                        .flat_map(|l| [l[0], *l.last().unwrap()])
                        .chain(self.graph.nodes.iter().copied())
                        .map(|p| (p, scene.project(p.position).distance(pos)))
                        .filter(|(p, d)| {
                            *d < 9.
                                && visible(scene, *p)
                                && p.normal.dot(stroke[k].normal) > 0.
                                && (p.position - stroke[k].position).len()
                                    * scene.scale_at(p.position)
                                    < 18.
                                && [0.25, 0.5, 0.75, 1.].into_iter().all(|fraction| {
                                    sheet(pos.lerp(scene.project(p.position), fraction))
                                        == Some(component)
                                })
                        })
                        .min_by(|a, b| a.1.total_cmp(&b.1));
                    if let Some((p, _)) = snap {
                        stroke[k] = p
                    } else if let Some((i, station)) = self.nearest(scene, pos) {
                        let line = &lines[i];
                        let j = (station.floor() as usize).min(line.len() - 2);
                        let a = scene.project(line[j].position);
                        let b = scene.project(line[j + 1].position);
                        let q = a.lerp(b, station - j as f32);
                        if pos.distance(q) < 9.
                            && sheet(q) == Some(component)
                            && let Some(hit) = pick(scene, q)
                            && hit.normal.dot(stroke[k].normal) > 0.
                            && (hit.position - stroke[k].position).len()
                                * scene.scale_at(hit.position)
                                < 18.
                        {
                            stroke[k] = hit
                        }
                    }
                }
                if stroke.first() == stroke.last()
                    || stroke.windows(2).any(|w| w[0].position == w[1].position)
                {
                    return Err("Draw a longer stroke between distinct points.".into());
                }
                // Repeated swipes over one span must not introduce sample-sized junctions.
                let near = |p: &Point, line: &Vec<Point>| {
                    line.windows(2).any(|w| {
                        let axis = w[1].position - w[0].position;
                        let delta = p.position - w[0].position;
                        let t = (delta.dot(axis) / axis.dot(axis).max(1e-16)).clamp(0., 1.);
                        (delta - axis * t).len() < self.recipe.tolerance * 0.4
                    })
                };
                if lines.iter().any(|line| {
                    stroke.iter().all(|p| near(p, line)) || line.iter().all(|p| near(p, &stroke))
                }) {
                    return Err(
                        "This stroke retraces an existing line. Extend it from its end.".into(),
                    );
                }
                // Resume a line at its end. A deliberate turn starts a corner.
                for line in &mut lines {
                    let reverse = line[0] == stroke[0];
                    if !reverse && line.last() != Some(&stroke[0]) {
                        continue;
                    }
                    let prev = if reverse {
                        line[1]
                    } else {
                        line[line.len() - 2]
                    };
                    let incoming = (stroke[0].position - prev.position).norm();
                    let outgoing = (stroke[1].position - stroke[0].position).norm();
                    if incoming.dot(outgoing) > 0.8 {
                        if reverse {
                            line.reverse()
                        }
                        line.extend_from_slice(&stroke[1..]);
                        return Ok(lines);
                    }
                }
                lines.push(stroke);
                Ok(lines)
            }
        }
    }

    fn preview(&self, scene: &Scene, drag: &Drag) -> Result<(Recipe, Graph), String> {
        let mut recipe = self.recipe.clone();
        recipe.lines = self.edit(scene, drag)?;
        let mut graph = Graph::trace(&recipe.lines, recipe.tolerance)?;
        if drag.tool == Tool::Trim {
            // Removing a diagonal must not immediately fill its former two triangles with a quad.
            recipe.holes = graph
                .faces
                .iter()
                .filter(|f| !self.graph.contains_face(&graph.key(f), recipe.tolerance))
                .map(|f| graph.key(f))
                .collect();
        } else if drag.tool == Tool::Move {
            // Movement may change node positions but must keep the order and incidence of crossings.
            let mut ids = vec![None; self.graph.nodes.len()];
            let conflict = "Moving here would change the crossings. Move a shorter distance.";
            if ids.len() != graph.nodes.len() {
                return Err(conflict.into());
            }
            for (before, after) in self.graph.marks.iter().zip(&graph.marks) {
                if before.len() != after.len() {
                    return Err(conflict.into());
                }
                for (&(_, old), &(_, new)) in before.iter().zip(after) {
                    if ids[old].replace(new).is_some_and(|id| id != new) {
                        return Err(conflict.into());
                    }
                }
            }
            for hole in &mut recipe.holes {
                for p in hole.iter_mut() {
                    let old = self
                        .graph
                        .nodes
                        .iter()
                        .position(|n| n.position == *p)
                        .ok_or(conflict)?;
                    *p = graph.nodes[ids[old].ok_or(conflict)?].position;
                }
                if !graph.contains_face(hole, 0.) {
                    return Err(conflict.into());
                }
            }
        } else {
            recipe.holes = graph
                .faces
                .iter()
                .map(|face| graph.key(face))
                .filter(|key| {
                    self.recipe.holes.iter().any(|h| {
                        h.len() == key.len()
                            && h.iter()
                                .all(|p| key.iter().any(|q| (*p - *q).len() <= recipe.tolerance))
                    })
                })
                .collect();
        }
        graph.hide(&recipe.holes);
        Ok((recipe, graph))
    }
    fn replace(&mut self, recipe: Recipe) {
        if self.undo.len() >= 32 {
            self.undo.remove(0);
        }
        self.undo.push(std::mem::replace(&mut self.recipe, recipe));
        self.redo.clear();
        self.refresh();
    }
    fn apply(&mut self, scene: &Scene, drag: &Drag) -> Result<(), String> {
        let (recipe, _) = self.preview(scene, drag)?;
        if recipe != self.recipe {
            self.replace(recipe)
        }
        Ok(())
    }
    pub(super) fn frame(
        &mut self,
        ui: &egui::Ui,
        scene: &Scene,
        painter: &egui::Painter,
        cancel: bool,
    ) {
        if cancel
            || ui.input(|i| !i.focused || i.pointer.secondary_down() || i.pointer.middle_down())
        {
            self.drag = None;
            self.generate = false;
        }
        let released = ui.input(|i| i.pointer.primary_released());
        if let Some(drag) = &mut self.drag {
            if let Some(p) = ui.input(|i| i.pointer.interact_pos()) {
                if drag.tool == Tool::Straight || drag.tool == Tool::Move {
                    drag.path.truncate(1)
                }
                if drag.path.last().unwrap().distance(p) > 1. && drag.path.len() < 4096 {
                    drag.path.push(p)
                }
            }
            if released {
                let drag = self.drag.take().unwrap();
                let tap = drag.path.iter().all(|p| p.distance(drag.path[0]) < 4.);
                if tap && drag.tool != Tool::Trim {
                    if matches!(drag.tool, Tool::Draw | Tool::Straight)
                        && !self.graph.faces.is_empty()
                    {
                        self.generate = true
                    }
                } else if let Err(error) = self.apply(scene, &drag) {
                    self.error = Some(error)
                }
                ui.ctx().request_repaint();
            } else if !ui.input(|i| i.pointer.primary_down()) {
                self.drag = None;
            }
        }
        let screen = |p: Point| scene.project(p.position);
        // Use the same crossing and trimming rules for the live preview and lift.
        let preview = self
            .drag
            .as_ref()
            .filter(|d| d.tool == Tool::Trim || d.path.len() > 1)
            .and_then(|d| self.preview(scene, d).ok());
        let (lines, graph) = preview
            .as_ref()
            .map_or((&self.recipe.lines, &self.graph), |(r, g)| (&r.lines, g));
        if self.drag.as_ref().is_some_and(|d| d.tool == Tool::Trim) {
            for face in &self.graph.faces {
                if !graph.contains_face(&self.graph.key(face), self.recipe.tolerance)
                    && face.iter().all(|&i| visible(scene, self.graph.nodes[i]))
                {
                    painter.add(egui::Shape::convex_polygon(
                        face.iter().map(|&i| screen(self.graph.nodes[i])).collect(),
                        Color32::from_rgba_unmultiplied(255, 50, 50, 75),
                        Stroke::new(2_f32, Color32::LIGHT_RED),
                    ));
                }
            }
        }
        if self.drag.is_none()
            && let Some(pos) = ui.input(|i| i.pointer.hover_pos())
            && let Some((i, station)) = self.nearest(scene, pos)
        {
            let line = &self.recipe.lines[i];
            let j = (station.floor() as usize).min(line.len() - 2);
            let q = screen(line[j]).lerp(screen(line[j + 1]), station - j as f32);
            if q.distance(pos) < 9. {
                let erase = self.tool == Tool::Trim || ui.input(|i| i.modifiers.alt);
                painter.circle_stroke(
                    q,
                    8.,
                    Stroke::new(
                        2_f32,
                        if erase {
                            Color32::LIGHT_RED
                        } else {
                            Color32::LIGHT_GREEN
                        },
                    ),
                );
            }
        }
        let showing: Vec<_> = graph
            .nodes
            .iter()
            .copied()
            .map(|p| visible(scene, p))
            .collect();
        for face in &graph.faces {
            if face.iter().all(|&k| showing[k]) {
                let color = if face.len() == 3 {
                    Color32::from_rgba_unmultiplied(255, 68, 78, 128)
                } else {
                    Color32::from_rgba_unmultiplied(255, 152, 30, 135)
                };
                let points = face.iter().map(|&k| screen(graph.nodes[k])).collect();
                painter.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
            }
        }
        for line in lines {
            let mut prev = None;
            for &p in line {
                let now = visible(scene, p).then(|| screen(p));
                if let (Some(a), Some(b)) = (prev, now) {
                    painter.line_segment([a, b], Stroke::new(3.5_f32, Color32::BLACK));
                    painter.line_segment(
                        [a, b],
                        Stroke::new(1.8_f32, Color32::from_rgb(98, 225, 255)),
                    );
                }
                prev = now;
            }
        }
        for (&node, show) in graph.nodes.iter().zip(showing) {
            if show {
                painter.circle(
                    screen(node),
                    4.,
                    Color32::from_rgb(99, 255, 107),
                    Stroke::new(1_f32, Color32::BLACK),
                );
            }
        }
        if let Some(drag) = &self.drag {
            let color = if drag.tool == Tool::Trim {
                Color32::LIGHT_RED
            } else {
                Color32::YELLOW
            };
            painter.add(egui::Shape::line(
                drag.path.clone(),
                Stroke::new(2_f32, color),
            ));
        }
    }
}

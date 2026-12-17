use super::*;
use crate::app::App;
use egui::{Event, Pos2, Rect};
struct Harness {
    app: App,
    ui: UiState,
    ctx: egui::Context,
    capture: crate::viewport::UiCapture,
    output: Option<egui::FullOutput>,
}
impl Harness {
    fn frame(&mut self, events: Vec<Event>) {
        if let Some(out) = self.output.take() {
            self.capture.render(&self.ctx, out);
        }
        self.output = Some(self.ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1200., 900.))),
                events,
                ..Default::default()
            },
            |ctx| {
                let mut commands = self.ui.uv_window(ctx, &self.app.document, &[]);
                if self.ui.modeling.active {
                    egui::Window::new("Modeling tools")
                        .default_width(450.)
                        .show(ctx, |ui| {
                            self.ui
                                .modeling_controls(ui, &self.app.document, &mut commands)
                        });
                }
                for command in commands {
                    self.app.dispatch(command, ctx);
                }
            },
        ));
        if std::env::var_os("CLAY_UV_DEBUG_CAPTURE").is_some() {
            let pixels = self
                .capture
                .render(&self.ctx, self.output.as_ref().unwrap().clone());
            self.capture
                .save(std::env::temp_dir().join("clay-uv-last.png"), &pixels);
        }
    }
    fn find_label(&self, label: &str) -> Option<Pos2> {
        self.output
            .as_ref()
            .unwrap()
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t)
                    if t.galley.text() == label
                        && s.clip_rect.contains(t.pos + t.galley.size() * 0.5) =>
                {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
    }
    fn label(&self, label: &str) -> Pos2 {
        self.find_label(label)
            .unwrap_or_else(|| panic!("Missing visible control: {label}"))
    }
    fn reach(&mut self, label: &str) -> Pos2 {
        for _ in 0..80 {
            if let Some(point) = self.find_label(label) {
                return point;
            }
            let x = if self.ui.uv.expanded { 1100. } else { 300. };
            self.frame(vec![
                Event::PointerMoved(Pos2::new(x, 500.)),
                Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(0., -100.),
                    modifiers: Default::default(),
                },
            ]);
            for _ in 0..8 {
                self.frame(vec![]);
            }
        }
        panic!("Unreachable control: {label}");
    }
    fn click(&mut self, label: &str) {
        let p = self.reach(label);
        self.tap(p);
        self.frame(vec![]);
        self.frame(vec![]);
    }
    fn tap(&mut self, p: Pos2) {
        self.frame(vec![Event::PointerMoved(p), button(p, true)]);
        self.frame(vec![button(p, false)]);
    }
    fn canvas(&self) -> Rect {
        self.output
            .as_ref()
            .unwrap()
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Rect(r)
                    if r.fill == Color32::from_gray(24) && r.rect.width() > 170. =>
                {
                    Some(r.rect)
                }
                _ => None,
            })
            .expect("UV canvas")
    }
    fn drag(&mut self, start: Pos2, end: Pos2, cancel: bool) {
        self.frame(vec![Event::PointerMoved(start), button(start, true)]);
        self.frame(vec![Event::PointerMoved(end)]);
        if cancel {
            self.frame(vec![Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }]);
        }
        self.frame(vec![button(end, false)]);
        self.frame(vec![]);
    }
}
fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    }
}
#[test]
#[ignore = "requires a Vulkan adapter for actual UI rendering"]
fn uv_island_controls_offscreen_review() {
    let mut h = Harness {
        app: App::default(),
        ui: UiState::default(),
        ctx: egui::Context::default(),
        capture: crate::viewport::UiCapture::new([1200, 900]),
        output: None,
    };
    h.ctx.style_mut(|s| s.animation_time = 0.);
    let mut p = crate::sculpt::Primitive::for_kind(crate::sculpt::PrimitiveKind::Plane);
    p.divisions = [4; 3];
    let mut mesh = p.mesh().unwrap();
    mesh.uv = mesh.unwrap_uv(true, 0.02, &|| false).unwrap();
    // Leave room to move and rotate the island without leaving the canvas.
    let faces = (0..mesh.triangles.len()).collect::<Vec<_>>();
    mesh.uv.transform(&faces, [0.; 2], 0.55, 0.).unwrap();
    h.app
        .document
        .replace_geometry(crate::sculpt::Geometry::new(mesh))
        .unwrap();
    h.ui.uv.open = true;
    h.frame(vec![]);
    h.frame(vec![]);
    let small = h.canvas();
    h.click("Expand editor");
    let big = h.canvas();
    assert!(big.width() > small.width());
    assert!(
        big.width() > 850. && big.top() < 25. && big.bottom() > 875.,
        "UV canvas fills the workspace height: {big:?}"
    );
    for label in [
        "Auto arrange all",
        "Arrange selected",
        "Move",
        "Apply transform",
        "Restore window",
    ] {
        let p = h.label(label);
        assert!(
            p.x > big.right() && p.x < 1200. && p.y < 900.,
            "{label} lives in the visible right sidebar: {p:?}"
        );
    }
    h.tap(big.center());
    h.frame(vec![]);
    assert!(!h.ui.uv.selected.is_empty());
    let before = h.app.document.mesh().uv.clone();
    for label in ["Arrange selected", "Auto arrange all"] {
        let history = h.app.document.history_counts().0;
        h.click(label);
        let coverage = h
            .app
            .document
            .mesh()
            .uv
            .corners
            .iter()
            .map(|t| crate::sculpt::uv::area(*t).abs() * 0.5)
            .sum::<f32>();
        assert!(coverage > 0.95, "{label} fills the available image");
        assert_eq!(h.app.document.history_counts().0, history + 1);
        assert_eq!(
            h.canvas(),
            big,
            "arranging does not change the viewport size"
        );
        if label == "Auto arrange all" {
            let output = h.output.take().unwrap();
            let pixels = h.capture.render(&h.ctx, output);
            h.capture.save(
                std::env::temp_dir().join("clay-uv-arranged-workspace.png"),
                &pixels,
            );
        }
        h.app.dispatch(Command::Undo, &h.ctx);
        h.frame(vec![]);
        h.frame(vec![]);
        assert_eq!(h.app.document.mesh().uv, before);
    }
    let history = h.app.document.history_counts().0;
    let start = interaction::pivot(&before, &h.ui.uv.selected, big).unwrap();
    h.drag(start, start + egui::vec2(24., -12.), false);
    assert_ne!(h.app.document.mesh().uv.corners, before.corners);
    assert_eq!(h.app.document.history_counts().0, history + 1);
    h.app.viewport.modeling.sync(&h.app.document);
    assert!(
        !h.app.viewport.modeling.selected.is_empty(),
        "UV edits retain the linked 3D selection"
    );
    h.app.dispatch(Command::Undo, &h.ctx);
    h.frame(vec![]);
    assert_eq!(h.app.document.mesh().uv, before);
    for (label, tool, delta) in [
        ("Rotate", interaction::Tool::Rotate, egui::vec2(-38., -38.)),
        ("Scale", interaction::Tool::Scale, egui::vec2(15., -15.)),
    ] {
        h.click(label);
        let center = interaction::pivot(&before, &h.ui.uv.selected, h.canvas()).unwrap();
        let start = interaction::handle(tool, center);
        h.drag(start, start + delta, false);
        assert_ne!(h.app.document.mesh().uv.corners, before.corners, "{label}");
        h.app.dispatch(Command::Undo, &h.ctx);
        h.frame(vec![]);
        assert_eq!(h.app.document.mesh().uv, before);
        h.drag(start, start + delta, true);
        assert_eq!(h.app.document.mesh().uv, before, "Escape cancels {label}");
    }
    h.click("Paint mask");
    let rect = h.canvas();
    assert_eq!(
        rect, big,
        "mask controls scroll without shrinking the UV canvas"
    );
    let q = before.corners[0][0];
    let point = egui::pos2(
        rect.left() + q[0] * rect.width(),
        rect.bottom() - q[1] * rect.height(),
    );
    h.drag(point, point + egui::vec2(4., 0.), true);
    assert_eq!(
        h.app.document.mesh().uv,
        before,
        "Escape cancels a mask stroke"
    );
    h.drag(point, point + egui::vec2(4., 0.), false);
    assert_eq!(h.app.document.mesh().uv.mask(0, 0), 1.);
    let masked = h.app.document.mesh().uv.clone();
    h.click("Move");
    let start = interaction::pivot(&masked, &h.ui.uv.selected, h.canvas()).unwrap();
    h.drag(start, start + egui::vec2(25., 15.), false);
    assert_eq!(h.app.document.mesh().uv.corners[0][0], q);
    assert_ne!(h.app.document.mesh().uv.corners, masked.corners);
    let output = h.output.take().unwrap();
    let pixels = h.capture.render(&h.ctx, output);
    h.capture.save(
        std::env::temp_dir().join("clay-uv-expanded-controls.png"),
        &pixels,
    );
    h.frame(vec![]);
    h.click("Clear UV mask");
    assert!(!h.app.document.mesh().uv.has_mask());
    let before_remove = h.app.document.geometry_snapshot();
    h.click("Remove islands");
    assert!(h.app.document.mesh().uv.islands().is_empty());
    assert_eq!(
        h.app.document.mesh().triangles,
        before_remove.mesh.triangles
    );
    h.app.dispatch(Command::Undo, &h.ctx);
    h.frame(vec![]);
    assert_eq!(h.app.document.geometry_snapshot(), before_remove);
    h.click("Paint & images");
    let create = h.reach("Create and assign image");
    assert_eq!(h.canvas(), big, "image controls stay in the sidebar too");
    assert!(create.x > big.right());
    h.click("Create and assign image");
    h.app.finish_texture_exchange_for_test(&h.ctx);
    h.frame(vec![]);
    assert_eq!(h.app.document.mesh().uv.textures.len(), 1);
    assert_eq!(h.canvas(), big);
    h.click("UVs");
    h.click("Restore window");
    assert!(!h.ui.uv.expanded);
    assert!(h.canvas().width() < big.width());
    h.ui.uv.open = false;
    h.ui.modeling.active = true;
    h.ui.modeling.mode = crate::viewport::ComponentMode::Edge;
    h.ui.modeling.count = 1;
    let edge = h
        .app
        .document
        .mesh()
        .polygon_edges()
        .into_iter()
        .find(|e| !h.app.document.mesh().uv.seams.contains(e))
        .unwrap();
    h.app.viewport.modeling.selected =
        std::collections::BTreeSet::from([crate::viewport::Component::Edge(edge)]);
    h.frame(vec![]);
    h.frame(vec![]);
    h.click("Mark UV seams");
    assert!(h.app.document.mesh().uv.seams.contains(&edge));
    h.click("Clear UV seams");
    assert!(!h.app.document.mesh().uv.seams.contains(&edge));
    h.app.dispatch(Command::Undo, &h.ctx);
    assert!(h.app.document.mesh().uv.seams.contains(&edge));
    h.click("Paint away selection");
    assert!(h.ui.modeling.erase_radius > 0.);
}

#[test]
#[ignore = "requires Vulkan; clicks detailed paint capture in compact and expanded layouts"]
fn subdivision_paint_capture_controls_offscreen_review() {
    for expanded in [false, true] {
        let mut h = Harness {
            app: App::default(),
            ui: UiState::default(),
            ctx: egui::Context::default(),
            capture: crate::viewport::UiCapture::new([1200, 900]),
            output: None,
        };
        h.ctx.style_mut(|s| s.animation_time = 0.);
        let mut p = crate::sculpt::Primitive::for_kind(crate::sculpt::PrimitiveKind::Plane);
        p.divisions = [2; 3];
        let mut mesh = p.mesh().unwrap();
        mesh.uv = mesh.unwrap_uv(true, 0.02, &|| false).unwrap();
        mesh.materials =
            vec![crate::sculpt::Material::from_srgb([0., 0., 1.], 0.5, 0.); mesh.vertices.len()];
        let mut g = crate::sculpt::Geometry::new(mesh);
        for _ in 0..3 {
            g.subdivide().unwrap();
        }
        let prefix = g.settings.lower.last().unwrap().vertices.len();
        for m in &mut g.mesh.materials[prefix..] {
            m.base_color = [1., 0., 0.];
        }
        g.mesh.uv = Default::default();
        for low in g.settings.lower.iter_mut().skip(1) {
            low.uv = Default::default();
        }
        h.app.document.replace_geometry(g).unwrap();
        h.ui.uv.open = true;
        h.ui.uv.page = TexturePage::Paint;
        h.ui.uv.expanded = expanded;
        h.ui.uv.size = 128;
        h.ui.uv.precision = crate::sculpt::texture::Precision::Float32;
        h.frame(vec![]);
        h.frame(vec![]);
        h.reach("Paint source: active subdivision level 4");
        h.reach("UV layout: level 1");
        let point = h.reach("Capture vertex colour");
        let output = h.output.take().unwrap();
        let pixels = h.capture.render(&h.ctx, output);
        h.capture.save(
            std::env::temp_dir().join(format!("paint-level-capture-{expanded}-before.png")),
            &pixels,
        );
        h.frame(vec![]);
        h.tap(point);
        h.frame(vec![]);
        h.app.finish_texture_exchange_for_test(&h.ctx);
        assert!(
            h.app.document.mesh().uv.current(h.app.document.mesh()),
            "capture did not produce the expected mapped image"
        );
        assert_eq!(
            h.app.document.mesh().uv.textures.len(),
            1,
            "capture did not produce the expected mapped image"
        );
        h.frame(vec![]);
        h.frame(vec![]);
        if !expanded {
            h.reach("Assigned image / UV preview");
        }
        let output = h.output.take().unwrap();
        let pixels = h.capture.render(&h.ctx, output);
        h.capture.save(
            std::env::temp_dir().join(format!("paint-level-capture-{expanded}-after.png")),
            &pixels,
        );
        h.frame(vec![]);
        for _ in 0..3 {
            h.frame(vec![
                Event::PointerMoved(Pos2::new(if expanded { 1100. } else { 300. }, 500.)),
                Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(0., 2000.),
                    modifiers: Default::default(),
                },
            ]);
            for _ in 0..8 {
                h.frame(vec![]);
            }
        }
        h.click("Copy image to vertex paint");
        h.click("Apply image to vertices");
        h.app.finish_texture_exchange_for_test(&h.ctx);
        assert!(
            h.app.document.mesh().uv.textures.is_empty(),
            "image overlay removed after vertex transfer"
        );
        assert!(
            h.app
                .document
                .mesh()
                .materials
                .iter()
                .any(|m| m.base_color[0] > 0.5)
        );
        h.frame(vec![]);
        h.frame(vec![]);
        let output = h.output.take().unwrap();
        let pixels = h.capture.render(&h.ctx, output);
        h.capture.save(
            std::env::temp_dir().join(format!("paint-level-capture-{expanded}-vertices.png")),
            &pixels,
        );
    }
}

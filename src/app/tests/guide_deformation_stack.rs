use super::*;
use crate::sculpt::{Geometry, Vec3, cage::Cage};
#[test]
#[ignore = "requires Vulkan to compare viewport shading"]
fn flat_shading_viewport_toggle() {
    let directory = std::env::var("CLAY_GUIDE_PREVIEW")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir().join("clay-flat-shading"));
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1280, 900]);
    g.interactive = true;
    g.app
        .ui
        .preferences
        .dock_menu(BuiltinMenu::View, Dock::Right);
    g.app
        .document
        .replace_geometry(crate::app::tests::deformation_stack::boolean_fixture())
        .unwrap();
    g.app.document.set_boolean_resolution(48).unwrap();
    g.app.camera.zoom = 0.73;
    g.app.camera.yaw = 0.35;
    g.app.camera.pitch = 0.22;
    g.app.camera.pan = egui::vec2(78., 0.);
    let revision = g.app.document.display_revision();
    let history = g.app.document.history_counts();
    assert!(!g.app.ui.flat_shading);

    fn pixels(g: &mut Guide) -> Vec<u8> {
        // The docked View panel lays out its field-of-view control on the next frame.
        g.frame(vec![egui::Event::PointerGone]);
        let (rect, image) = g.frame(vec![]);
        let mut viewport = Vec::new();
        for y in rect.top().ceil() as usize..rect.bottom() as usize {
            let start = (y * g.size[0] as usize + rect.left().ceil() as usize) * 4;
            viewport.extend_from_slice(&image[start..start + (rect.width().floor() as usize) * 4]);
        }
        viewport
    }
    fn visibly_different(a: &[u8], b: &[u8]) -> bool {
        a.iter().zip(b).filter(|(a, b)| a.abs_diff(**b) > 3).count() > 100
    }
    g.frame(vec![]);
    let sources = pixels(&mut g);
    click_guide_label(&mut g, "Flat shading");
    assert!(g.app.ui.flat_shading);
    assert!(visibly_different(&sources, &pixels(&mut g)));
    g.app.dispatch(Command::Action(Action::FlatShading), &g.ctx);
    assert_eq!(sources, pixels(&mut g));

    g.app.dispatch(Command::ToggleBooleanResult, &g.ctx);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while g.app.boolean.result().is_none() {
        g.frame(vec![]);
        assert!(std::time::Instant::now() < deadline);
    }
    let cached = g.app.viewport.boolean_display.clone().unwrap();
    let smooth = pixels(&mut g);
    g.save("flat-shading-off");
    click_guide_label(&mut g, "Flat shading");
    let flat = pixels(&mut g);
    g.save("flat-shading-on");
    assert!(visibly_different(&smooth, &flat));
    click_guide_label(&mut g, "Flat shading");
    assert_eq!(smooth, pixels(&mut g));
    assert!(std::sync::Arc::ptr_eq(
        &cached,
        g.app.viewport.boolean_display.as_ref().unwrap()
    ));
    assert_eq!(g.app.document.display_revision(), revision);
    assert_eq!(g.app.document.history_counts(), history);

    // A fully creased reference independently supplies one face normal per triangle.
    let mut reference = g.app.boolean.result().unwrap().clone();
    reference.creases = reference.polygon_edges().into_iter().collect();
    reference.creases.sort_unstable();
    g.app
        .viewport
        .set_boolean_result(&g.app.document, &reference);
    fn assert_face_lighting(expected: &[u8], actual: &[u8]) {
        let max_error = expected
            .iter()
            .zip(actual)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap();
        assert!(
            max_error <= 2,
            "flat shading differs from face normals by {max_error}"
        );
    }
    assert_face_lighting(&pixels(&mut g), &flat);
    g.app.camera.perspective = true;
    let reference_perspective = pixels(&mut g);
    g.app.viewport.boolean_display = Some(cached);
    g.app.dispatch(Command::Action(Action::FlatShading), &g.ctx);
    assert_face_lighting(&reference_perspective, &pixels(&mut g));
}

#[test]
#[ignore = "Vulkan interaction and visual review of deformation and Boolean tools"]
fn deformation_stack_offscreen_review() {
    let directory = std::path::PathBuf::from(
        std::env::var("CLAY_GUIDE_PREVIEW")
            .unwrap_or_else(|_| "/tmp/clay-deformation-stack".into()),
    );
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1280, 900]);
    g.interactive = true;
    g.panel(Tool::Submodels, Dock::Right);
    let mesh = Primitive {
        size: Vec3(0.85, 2.0, 0.62),
        divisions: [4, 16, 4],
        ..Default::default()
    }
    .mesh()
    .unwrap();
    g.app
        .document
        .replace_geometry(Geometry::new(mesh.clone()))
        .unwrap();
    g.app.camera.yaw = 0.48;
    g.app.camera.pitch = 0.16;
    g.app.camera.zoom = 0.73;
    let count = g.app.document.history_counts().0;
    click_guide_label(&mut g, "Deformation frame");
    assert_eq!(g.app.document.history_counts().0, count);
    let rect = g.frame(vec![]).0;
    let cage = Cage::fit(&mesh).unwrap();
    let c = cage.corner(5);
    let (r, u, _) = g.app.camera.basis();
    let corner =
        rect.center() + egui::vec2(c.dot(r), -c.dot(u)) * g.app.camera.scale_at(rect.size(), c);
    for (i, handle, file, delta) in [
        (0, "", "01-pull", egui::vec2(75., -25.)),
        (1, "B", "02-bend", egui::vec2(94., 0.)),
        (2, "T", "03-twist", egui::vec2(105., 0.)),
    ] {
        g.frame(vec![]);
        let p = if i == 0 {
            corner
        } else {
            g.text_positions
                .iter()
                .find(|(text, _)| text == handle)
                .unwrap()
                .1
        };
        g.frame(vec![egui::Event::PointerMoved(p), primary_event(p, true)]);
        let end = p + delta;
        g.frame(vec![egui::Event::PointerMoved(end)]);
        assert!(g.app.viewport.cage_previewing());
        assert_eq!(g.app.document.mesh(), &mesh);
        g.save(file);
        if i == 0 {
            g.frame(vec![crate::app::tests::deformation_stack::key_escape()]);
            g.frame(vec![primary_event(end, false)]);
            assert_eq!(g.app.document.history_counts().0, count);
            g.frame(vec![egui::Event::PointerMoved(p), primary_event(p, true)]);
            g.frame(vec![egui::Event::PointerMoved(end)]);
        }
        g.frame(vec![primary_event(end, false)]);
        assert_ne!(g.app.document.mesh(), &mesh);
        g.app.dispatch(Command::Undo, &g.ctx);
        assert_eq!(g.app.document.mesh(), &mesh);
    }
    click_guide_label(&mut g, "Done");
    g.app
        .document
        .replace_geometry(crate::app::tests::deformation_stack::boolean_fixture())
        .unwrap();
    g.app.document.set_boolean_resolution(48).unwrap();
    g.app.camera.yaw = 0.35;
    g.app.camera.pitch = 0.22;
    g.app.camera.pan = egui::vec2(78., 0.);
    click_guide_label(&mut g, "Boolean result");
    fn settle(g: &mut Guide) {
        g.frame(vec![]);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while g.app.boolean.result().is_none() {
            g.frame(vec![]);
            assert!(
                std::time::Instant::now() < deadline,
                "{}",
                g.app.ui.boolean_notice
            );
        }
    }
    for resolution in [24, 96, 48] {
        g.app.document.set_boolean_resolution(resolution).unwrap();
        settle(&mut g);
        g.save(&format!("boolean-resolution-{resolution}"));
    }
    g.save("04-boolean-preview");
    let unmodified = g.app.document.geometry_snapshot();
    let undo = g.app.document.history_counts();
    click_guide_label(&mut g, "Boolean result");
    assert!(!g.app.ui.boolean_enabled);
    g.save("06-boolean-operands");
    click_guide_label(&mut g, "Boolean result");
    settle(&mut g);
    assert_eq!(g.app.document.geometry_snapshot(), unmodified);
    assert_eq!(g.app.document.history_counts(), undo);
    g.app.dispatch(Command::SelectSubmodel(2), &g.ctx);
    click_guide_label(&mut g, "Subtract");
    click_guide_label(&mut g, "Intersect");
    assert_eq!(g.app.document.active_model_index(), 2);
    assert_eq!(
        g.app.document.model(0).unwrap().metadata.boolean_role,
        crate::sculpt::BooleanRole::Intersect
    );
    settle(&mut g);
    g.save("07-boolean-intersect");
    click_guide_label(&mut g, "Intersect");
    click_guide_label(&mut g, "Subtract");
    settle(&mut g);
    let before = g.app.document.geometry_snapshot();
    click_guide_label(&mut g, "Bake result");
    assert_eq!(g.app.document.model_count(), 4);
    g.save("05-boolean-bake");
    g.app.dispatch(Command::Undo, &g.ctx);
    assert_eq!(g.app.document.geometry_snapshot(), before);
}

#[test]
#[ignore = "requires Vulkan to click the Boolean method and inspect the preview"]
fn surface_boolean_method_offscreen_review() {
    let directory = std::env::var_os("CLAY_GUIDE_PREVIEW")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("clay-surface-boolean"));
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1280, 900]);
    g.interactive = true;
    g.panel(Tool::Submodels, Dock::Right);
    g.app
        .document
        .replace_geometry(crate::app::tests::deformation_stack::boolean_fixture())
        .unwrap();
    g.app.camera.zoom = 0.73;
    g.app.camera.yaw = 0.35;
    g.app.camera.pitch = 0.22;
    click_guide_label(&mut g, "Boolean result");
    click_guide_label(&mut g, "Voxel");
    click_guide_label(&mut g, "Preserve surfaces");
    assert_eq!(
        g.app.document.boolean_method(),
        crate::sculpt::BooleanMethod::Surface
    );
    for (name, role) in [
        ("01-bore", "Subtract"),
        ("02-intersection", "Intersect"),
        ("03-union", "Add"),
    ] {
        if role != "Subtract" {
            let previous = g
                .app
                .document
                .model(0)
                .unwrap()
                .metadata
                .boolean_role
                .label();
            click_guide_label(&mut g, previous);
            // Lower rows also say Add. Select the item painted in the open popup.
            g.frame(vec![]);
            let point = g
                .text_positions
                .iter()
                .rev()
                .find(|(text, _)| text == role)
                .unwrap()
                .1;
            g.frame(vec![
                egui::Event::PointerMoved(point),
                primary_event(point, true),
            ]);
            g.frame(vec![primary_event(point, false), egui::Event::PointerGone]);
        }
        assert_eq!(
            g.app
                .document
                .model(0)
                .unwrap()
                .metadata
                .boolean_role
                .label(),
            role
        );
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        loop {
            g.frame(vec![]);
            if g.app.ui.boolean_ready {
                break;
            }
            assert!(
                g.app.ui.boolean_notice.contains("Updating")
                    && std::time::Instant::now() < deadline,
                "{}",
                g.app.ui.boolean_notice
            );
        }
        g.save(name);
    }
    let stack = g.app.document.geometry_snapshot();
    click_guide_label(&mut g, "Bake result");
    assert_eq!(g.app.document.model_count(), 4);
    g.app.dispatch(Command::Undo, &g.ctx);
    assert_eq!(g.app.document.geometry_snapshot(), stack);
}

#[test]
#[ignore = "Vulkan modifier editor interaction and rendered layout"]
fn cage_editor_offscreen() {
    let dir = std::env::temp_dir().join("sketchotter-cage-review");
    std::fs::create_dir_all(&dir).unwrap();
    let mut g = Guide::new(&dir, [1280, 900]);
    g.interactive = true;
    g.panel(Tool::Submodels, Dock::Right);
    let mesh = Primitive {
        size: Vec3(0.8, 1.8, 0.7),
        divisions: [4, 16, 4],
        ..Default::default()
    }
    .mesh()
    .unwrap();
    g.app
        .document
        .replace_geometry(Geometry::new(mesh.clone()))
        .unwrap();
    g.app.camera.zoom = 0.63;
    click_guide_label(&mut g, "Deformation frame");
    g.save("quick");
    g.frame(vec![]);
    click_guide_label(&mut g, "Bend");
    fn drag(g: &mut Guide, from: Pos2, to: Pos2, expected: &str) {
        let label = expected.split_once(" ·").unwrap().0;
        g.frame(vec![egui::Event::PointerMoved(from)]);
        assert!(
            g.text_positions.iter().any(|(s, _)| s.starts_with(label)),
            "Missing {label} at {from:?}"
        );
        g.frame(vec![primary_event(from, true)]);
        g.frame(vec![egui::Event::PointerMoved(to)]);
        g.frame(vec![]);
        assert!(
            g.text_positions.iter().any(|(s, _)| s == expected),
            "Missing {expected}, saw {:?}",
            g.text_positions
                .iter()
                .filter(|(s, _)| s.contains(" · "))
                .collect::<Vec<_>>()
        );
        g.frame(vec![primary_event(to, false)]);
        g.frame(vec![egui::Event::PointerGone]);
    }
    g.app.camera.perspective = false;
    let rect = g.frame(vec![]).0;
    let scale = g.app.camera.scale_at(rect.size(), Vec3::default());
    let centre = rect.center();
    let base = centre + egui::vec2(0., 0.9 * scale);
    let top = centre - egui::vec2(0., 0.9 * scale);
    let width = 0.4 * scale;
    g.save("editor");
    drag(
        &mut g,
        base + egui::vec2(53., 0.),
        base - egui::vec2(0., 53.),
        "Bend · 90.0°",
    );
    assert!(g.text_positions.iter().any(|(s, _)| s == "Bend · 90.0°"));
    click_guide_label(&mut g, "Reset");
    click_guide_label(&mut g, "Pose");
    drag(
        &mut g,
        centre,
        centre + egui::vec2(0., 0.45 * scale),
        "Joint · 25.0%",
    );
    g.save("joint");
    click_guide_label(&mut g, "Reset");
    drag(
        &mut g,
        centre,
        centre - egui::vec2(0., 0.45 * scale),
        "Joint · 75.0%",
    );
    click_guide_label(&mut g, "Shear");
    let shear = top + egui::vec2(35., 0.);
    drag(
        &mut g,
        shear,
        shear - egui::vec2(0.5 * scale, 0.),
        "Shear · -0.5",
    );
    click_guide_label(&mut g, "Flare");
    drag(
        &mut g,
        top + egui::vec2(width, 0.),
        top + egui::vec2(0.75 * width, 0.),
        "Flare · -25.0%",
    );
    click_guide_label(&mut g, "Bulge");
    drag(
        &mut g,
        centre + egui::vec2(width, 0.),
        centre + egui::vec2(1.25 * width, 0.),
        "Bulge · 25.0%",
    );
    g.save("bulge");
    click_guide_label(&mut g, "Curve");
    drag(
        &mut g,
        base,
        base + egui::vec2(0.25 * scale, 0.),
        "1 · X +0.25  Y +0.00  Z +0.00",
    );
    g.save("curve");
    click_guide_label(&mut g, "Lattice");
    let corner = base - egui::vec2(width, 0.);
    drag(
        &mut g,
        corner,
        corner + egui::vec2(0.25 * scale, 0.),
        "1 · X +0.25  Y +0.00  Z +0.00",
    );
    click_guide_label(&mut g, "3³");
    g.save("lattice");
    click_guide_label(&mut g, "Reset");
    click_guide_label(&mut g, "Taper");
    let offset = egui::vec2(width + 40., 0.);
    drag(
        &mut g,
        base - offset,
        base - offset - egui::vec2(0., 0.18 * scale),
        "Start · 10.0%",
    );
    drag(
        &mut g,
        top - offset,
        top - offset + egui::vec2(0., 0.18 * scale),
        "End · 90.0%",
    );
    let fade = base - offset - egui::vec2(22., 0.18 * scale);
    drag(
        &mut g,
        fade,
        fade - egui::vec2(0., 0.36 * scale),
        "Falloff · 25.0%",
    );
    click_guide_label(&mut g, "Apply");
    let stack = g.app.document.deformation_stack();
    // A zero-amount edit must not create history or a recipe.
    assert!(stack.edits.is_empty());
    assert_eq!(&mesh, g.app.document.mesh());
    g.frame(vec![]);
    click_guide_label(&mut g, "Taper");
    drag(
        &mut g,
        top + egui::vec2(width, 0.),
        top + egui::vec2(1.5 * width, 0.),
        "Taper · 50.0%",
    );
    let count = g.app.document.history_counts();
    g.app.viewport.start_pen_contact(&mut g.app.document);
    g.app.ui.preferences.keep_inactive_levels = true;
    g.frame(vec![]);
    assert!(g.app.viewport.editing_modifiers());
    click_guide_label(&mut g, "Rendered view");
    assert!(g.app.ui.render_scene.enabled);
    click_guide_label(&mut g, "Rendered view");
    g.frame(vec![]);
    assert!(g.text_positions.iter().any(|(s, _)| s == "Taper · 50.0%"));
    for _ in 0..2 {
        g.app.dispatch(Command::ToggleXray(None), &g.ctx);
        g.frame(vec![]);
        assert!(g.app.viewport.editing_modifiers());
        assert!(g.text_positions.iter().any(|(s, _)| s == "Taper · 50.0%"));
    }
    g.app.dispatch(Command::Action(Action::Undo), &g.ctx);
    g.frame(vec![]);
    assert!(g.text_positions.iter().any(|(s, _)| s == "Taper · 0.0%"));
    g.app.dispatch(Command::Action(Action::Redo), &g.ctx);
    g.frame(vec![]);
    assert!(g.text_positions.iter().any(|(s, _)| s == "Taper · 50.0%"));
    assert_eq!(count, g.app.document.history_counts());
    g.save("taper");
    drag(
        &mut g,
        top + egui::vec2(1.5 * width, 0.),
        top + egui::vec2(1.25 * width, 0.),
        "Taper · 25.0%",
    );
    assert_eq!(&mesh, g.app.document.mesh());
    click_guide_label(&mut g, "Apply");
    assert_eq!(g.app.document.history_counts().0, count.0 + 2);
    let applied = g.app.document.geometry_snapshot();
    g.app.dispatch(Command::Action(Action::Undo), &g.ctx);
    assert!((g.app.document.deformation_stack().edits[0].amount - 50.).abs() < 0.1);
    g.app.dispatch(Command::Action(Action::Undo), &g.ctx);
    assert_eq!(g.app.document.mesh(), &mesh);
    for _ in 0..2 {
        g.app.dispatch(Command::Action(Action::Redo), &g.ctx);
    }
    assert_eq!(g.app.document.geometry_snapshot(), applied);
    assert_ne!(&mesh, g.app.document.mesh());
    let stack = g.app.document.deformation_stack();
    assert!((stack.edits[0].amount - 25.).abs() < 0.1);
    g.app.camera.perspective = true;
    g.frame(vec![]);
    let history = g.app.document.history_counts();
    click_guide_label(&mut g, "Bend");
    click_guide_label(&mut g, "Apply");
    assert_eq!(history, g.app.document.history_counts());
    assert_eq!(g.app.document.deformation_stack().edits.len(), 1);
    click_guide_label(&mut g, "Resume Taper");
    g.frame(vec![]);
    click_guide_label(&mut g, "Stretch");
    let tip = top - egui::vec2(0., 23.);
    drag(
        &mut g,
        tip,
        tip - egui::vec2(0., 0.18 * scale),
        "Stretch · 10.0%",
    );
    assert!(g.text_positions.iter().any(|(s, _)| s == "Stretch · 10.0%"));
    click_guide_label(&mut g, "Twist");
    drag(
        &mut g,
        top + egui::vec2(53., 0.),
        top + egui::vec2(0., 53.),
        "Twist · -90.0°",
    );
    assert!(g.text_positions.iter().any(|(s, _)| s == "Twist · -90.0°"));
    g.app.camera.pitch = std::f32::consts::FRAC_PI_2;
    g.frame(vec![]);
    // Looking up the Y axis, the negative end is nearer and projects wider.
    let w = width * g.app.camera.scale_at(rect.size(), Vec3(0., -0.9, 0.)) / scale;
    let rail = centre - egui::vec2(w + 40., -75.);
    drag(&mut g, rail, rail - egui::vec2(0., 15.), "Start · 10.0%");
    drag(
        &mut g,
        rail - egui::vec2(22., 15.),
        rail - egui::vec2(22., 42.),
        "Falloff · 20.0%",
    );
    drag(
        &mut g,
        centre + egui::vec2(0., 60.),
        centre,
        "Origin · 44.4%",
    );
    click_guide_label(&mut g, "Add");
    click_guide_label(&mut g, "Earlier");
    click_guide_label(&mut g, "Later");
    click_guide_label(&mut g, "Remove");
    click_guide_label(&mut g, "Undo edit");
    g.frame(vec![]);
    assert!(g.text_positions.iter().any(|(s, _)| s == "2 · Bend"));
    click_guide_label(&mut g, "Redo edit");
    g.frame(vec![]);
    assert!(!g.text_positions.iter().any(|(s, _)| s == "2 · Bend"));
    click_guide_label(&mut g, "Remove");
    click_guide_label(&mut g, "Cancel");
    assert_ne!(&mesh, g.app.document.mesh());
}

#[test]
#[ignore = "Vulkan modifier controls in a short viewport"]
fn cage_editor_short_window() {
    let dir = std::env::temp_dir().join("sketchotter-cage-review");
    std::fs::create_dir_all(&dir).unwrap();
    let mut g = Guide::new(&dir, [960, 600]);
    g.interactive = true;
    g.app
        .document
        .replace_geometry(Geometry::new(crate::sculpt::Mesh::sphere()))
        .unwrap();
    g.app
        .dispatch(Command::Action(Action::UniversalTransform), &g.ctx);
    g.frame(vec![]);
    click_guide_label(&mut g, "Deformation frame");
    g.frame(vec![]);
    g.save("direct");
    let before = g.app.document.mesh().clone();
    let z = g
        .text_positions
        .iter()
        .find(|(label, _)| label.starts_with("Z ") && label.ends_with('°'))
        .unwrap()
        .1;
    g.frame(vec![egui::Event::PointerMoved(z), primary_event(z, true)]);
    let to = z + egui::vec2(60., 0.);
    g.frame(vec![egui::Event::PointerMoved(to)]);
    g.frame(vec![primary_event(to, false), egui::Event::PointerGone]);
    assert!(g.app.ui.cage_rotation.2.abs() > 1.);
    assert_eq!(g.app.document.mesh(), &before);
    g.save("rotated");
    click_guide_label(&mut g, "Zero angles");
    assert_eq!(g.app.ui.cage_rotation, Vec3::default());
    click_guide_label(&mut g, "Bend");
    let rect = g.frame(vec![]).0;
    g.save("compact");
    let low = Cage::fit(g.app.document.mesh()).unwrap().low.1;
    let pivot = rect.center()
        - egui::vec2(
            0.,
            low * g.app.camera.scale_at(rect.size(), Vec3::default()),
        );
    let handle = pivot + egui::vec2(53., 0.);
    let to = pivot - egui::vec2(0., 53.);
    g.frame(vec![
        egui::Event::PointerMoved(handle),
        primary_event(handle, true),
    ]);
    g.frame(vec![egui::Event::PointerMoved(to)]);
    g.frame(vec![primary_event(to, false)]);
    g.frame(vec![egui::Event::PointerGone]);
    assert!(
        g.visible_text_positions
            .iter()
            .any(|(s, _)| s == "Bend · 90.0°")
    );
    g.save("compact-bend");
    for label in ["Apply", "Cancel", "Reset", "Undo edit", "Redo edit"] {
        assert!(
            g.visible_text_positions.iter().any(|(s, _)| s == label),
            "missing {label}"
        );
    }
    click_guide_label(&mut g, "Cancel");
    assert!(!g.app.viewport.editing_modifiers());
}

#[test]
#[ignore = "requires Vulkan for the View panel"]
fn inactive_subdivision_preference() {
    use crate::sculpt::{Primitive, PrimitiveKind, Transform};
    let dir = std::env::temp_dir().join("inactive-subdivision");
    std::fs::create_dir_all(&dir).unwrap();
    let mut g = Guide::new(&dir, [1280, 900]);
    g.interactive = true;
    g.app
        .ui
        .preferences
        .dock_menu(BuiltinMenu::View, Dock::Right);
    let mut geometry = Geometry::new(Primitive::for_kind(PrimitiveKind::Cube).mesh().unwrap());
    let low = geometry.mesh.triangles.len();
    geometry.subdivide().unwrap();
    let high = geometry.mesh.triangles.len();
    let doc = &mut g.app.document;
    doc.replace_geometry(geometry).unwrap();
    doc.duplicate_model(false).unwrap();
    doc.apply_transform(
        Transform {
            translation: Vec3(2.5, 0., 0.),
            ..Default::default()
        },
        false,
    )
    .unwrap();
    doc.end_stroke();
    doc.select_submodel(0).unwrap();
    let history = doc.history_counts();
    g.app.camera.zoom = 0.5;
    g.app.camera.pan = egui::vec2(-150., 0.);
    g.app.ui.wire = true;
    g.frame(vec![]);
    let count = |g: &Guide| {
        let doc = &g.app.document;
        doc.model(1)
            .unwrap()
            .display_mesh(doc.show_current_level(1))
            .triangles
            .len()
    };
    assert_eq!(count(&g), low);
    click_guide_label(&mut g, "Keep inactive subdivision levels");
    g.save("current");
    assert_eq!(count(&g), high);
    let saved = serde_json::to_string(&g.app.ui.preferences).unwrap();
    assert!(
        serde_json::from_str::<crate::preferences::Preferences>(&saved)
            .unwrap()
            .keep_inactive_levels
    );
    click_guide_label(&mut g, "Keep inactive subdivision levels");
    g.frame(vec![]);
    assert_eq!(count(&g), low);
    assert_eq!(g.app.document.history_counts(), history);
    assert_eq!(g.app.document.model(1).unwrap().settings.level(), 2);
}

#[test]
#[ignore = "requires Vulkan for the submodel selector"]
fn inline_submodel_rename() {
    let dir = std::env::temp_dir().join("submodel-rename");
    std::fs::create_dir_all(&dir).unwrap();
    let mut g = Guide::new(&dir, [1320, 960]);
    g.interactive = true;
    g.panel(Tool::Submodels, Dock::Right);
    let before = g.app.document.geometry_snapshot();
    click_sidebar_label(&mut g, "Rename");
    g.frame(vec![]);
    g.frame(vec![egui::Event::Text("Left ear".into())]);
    g.save("editing");
    click_sidebar_label(&mut g, "Cancel");
    assert_eq!(g.app.document.geometry_snapshot(), before);
    click_sidebar_label(&mut g, "Rename");
    g.frame(vec![]);
    g.frame(vec![egui::Event::Text("Right ear".into())]);
    click_sidebar_label(&mut g, "Apply");
    assert_eq!(g.app.document.model(0).unwrap().name, "Right ear");
    g.app.dispatch(Command::Undo, &g.ctx);
    assert_eq!(g.app.document.geometry_snapshot(), before);
}

#[test]
#[ignore = "requires Vulkan to inspect the rendered viewport"]
fn rendered_viewport_toggle() {
    use crate::sculpt::{Primitive, PrimitiveKind};
    let dir = std::env::temp_dir().join("rendered-viewport");
    std::fs::create_dir_all(&dir).unwrap();
    let mut g = Guide::new(&dir, [1280, 900]);
    g.interactive = true;
    g.app
        .document
        .replace_geometry(Geometry::new(
            Primitive::for_kind(PrimitiveKind::Cube).mesh().unwrap(),
        ))
        .unwrap();
    g.app.ui.wire = true;
    g.app.camera.zoom = 0.72;
    let before = g.app.document.geometry_snapshot();
    let history = g.app.document.history_counts();
    g.frame(vec![]);
    click_guide_label(&mut g, "Rendered view");
    assert!(g.app.ui.render_scene.enabled);
    let camera = g.app.camera;
    let (area, _) = g.frame(vec![]);
    let start = area.center();
    let end = start + egui::vec2(94., 53.);
    g.frame(vec![
        egui::Event::PointerMoved(start),
        primary_event(start, true),
    ]);
    g.frame(vec![egui::Event::PointerMoved(end)]);
    g.frame(vec![primary_event(end, false)]);
    assert_ne!(camera.basis(), g.app.camera.basis());
    let rotated = g.app.camera;
    g.save("rendered");
    assert!(!g.app.ui.render_scene.options.wire);
    click_guide_label(&mut g, "Show wireframe");
    assert!(g.app.ui.render_scene.options.wire);
    g.app.dispatch(Command::Action(Action::Wireframe), &g.ctx);
    assert!(!g.app.ui.render_scene.options.wire);
    click_guide_label(&mut g, "Rendered view");
    g.frame(vec![]);
    assert!(!g.app.ui.render_scene.enabled);
    assert!(g.app.ui.wire);
    assert_eq!(g.app.camera, rotated);
    assert_eq!(g.app.document.geometry_snapshot(), before);
    assert_eq!(g.app.document.history_counts(), history);
    g.save("editing");
}

//! Manual end-to-end check using a saved project with closed surface paths.
use super::*;

#[test]
#[ignore = "requires CLAY_REVIEW_PROJECT and a software or hardware GPU"]
fn closed_loop_project_review() {
    let file = std::env::var("CLAY_REVIEW_PROJECT").unwrap();
    let out = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&out).unwrap();
    let rounded = std::env::var_os("CLAY_ROUNDED").is_some();
    let automatic = std::env::var_os("CLAY_AUTOMATIC").is_some();
    let mut g = Guide::new(&out, if automatic { [1050, 735] } else { [1500, 1000] });
    g.interactive = true;
    g.toolbar = false;
    g.app
        .document
        .replace_project(crate::persistence::load_project(&file).unwrap(), &file)
        .unwrap();
    g.app.camera.yaw = 0.;
    g.app.camera.pitch = 0.;
    g.app.camera.pan = Vec2::new(145., 0.);
    g.app.camera.zoom = 1.04;
    if g.app.document.mesh().triangles.len() < 100 {
        g.app.camera.zoom = 0.76;
        g.app.camera.yaw = 0.45;
        g.app.camera.pitch = 0.4;
    }
    let before = g.app.document.project();
    let ids: Vec<_> = g
        .app
        .document
        .paths()
        .iter()
        .filter(|p| p.closed && p.target == g.app.document.active_model_id())
        .map(|p| p.id)
        .collect();
    let groups = std::env::var_os("CLAY_GROUP_RIMS").is_some();
    if groups {
        g.app.camera.yaw = if ids.is_empty() { -0.75 } else { -1.30 };
        g.app.camera.pitch = if ids.is_empty() { 0.23 } else { 0.70 };
        g.app.camera.zoom = 0.87;
    }
    assert!(groups || !ids.is_empty());
    g.app.dispatch(Command::OpenRetopology, &g.ctx);
    g.app.ui.projection.layout.target = std::env::var("CLAY_LOOP_TARGET").unwrap().parse().unwrap();
    g.frame(vec![]);
    g.frame(vec![]);
    let combined = std::env::var_os("CLAY_LOOP_SHARP").is_some();
    if !combined {
        click_guide_label(&mut g, "Protect sharp bends");
    }
    assert_eq!(g.app.ui.projection.layout.preserve_sharp, combined);
    assert_eq!(
        g.app.ui.projection.layout.symmetry_axis,
        crate::sculpt::retopology::model_axis(g.app.document.symmetry())
    );
    if groups && !ids.is_empty() {
        assert_eq!(g.app.ui.projection.group_loops().count(), 0);
        click_guide_label(&mut g, "Select all");
        click_guide_label(&mut g, "Guide group boundaries");
        assert_eq!(g.app.ui.projection.group_loops().count(), 1);
        assert_eq!(g.app.ui.projection.flow_paths, ids);
    } else if groups {
        assert_eq!(g.app.ui.projection.group_loops().count(), 1);
        click_guide_label(&mut g, "Guide group boundaries");
        assert_eq!(g.app.ui.projection.group_loops().count(), 0);
        if std::env::var_os("CLAY_GROUP_OFF").is_none() {
            click_guide_label(&mut g, "Guide group boundaries");
            assert_eq!(g.app.ui.projection.group_loops().count(), 1);
        }
    } else {
        click_guide_label(&mut g, "Select all");
    }
    assert!(g.app.ui.projection.layout.closed_loops);
    if let Ok(duplicate) = std::env::var("CLAY_DUPLICATE") {
        assert_eq!(g.app.ui.projection.flow_paths.len(), ids.len() - 1);
        g.frame(vec![]);
        assert!(g.text_positions.iter().any(|(s, _)| s.contains(&duplicate)));
        let selected = g.app.ui.projection.flow_paths.clone();
        let density = g.app.ui.projection.layout.density;
        click_guide_label(&mut g, "Direction");
        g.save("blocked");
        assert!(
            g.text_positions
                .iter()
                .any(|(s, _)| s.contains("crosses the mirror plane"))
        );
        click_guide_label(&mut g, "Preview layout");
        assert!(!g.app.ui.projection.busy);
        click_guide_label(&mut g, "Loop");
        click_guide_label(&mut g, "Automatic");
        assert!(g.app.ui.projection.flow_paths.is_empty());
        assert_eq!(g.app.ui.projection.layout.density, 0.);
        assert!(g.app.ui.projection.density_paint.is_none());
        click_guide_label(&mut g, "Guided");
        assert_eq!(g.app.ui.projection.flow_paths, selected);
        assert_eq!(g.app.ui.projection.layout.density, density);
        assert!(g.app.ui.projection.direction_ids().is_empty());
    }
    if automatic {
        click_guide_label(&mut g, "Automatic");
    }
    assert_eq!(g.app.ui.projection.layout.rounded, rounded);
    if !combined {
        g.app.ui.projection.layout.flow = 0.;
    }
    g.save("controls");
    click_guide_label(&mut g, "Preview layout");
    assert!(g.app.ui.projection.busy, "{}", g.app.ui.status);
    let start = std::time::Instant::now();
    while g.app.ui.projection.busy {
        g.app.poll_projection();
        assert!(start.elapsed().as_secs() < 130);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let draft = g
        .app
        .projection
        .draft
        .as_ref()
        .unwrap_or_else(|| panic!("{} {:?}", g.app.ui.status, g.app.ui.projection.error));
    let mesh = draft.mesh.clone();
    mesh.validate_closed().unwrap();
    assert_eq!(mesh.triangles.len(), 2 * mesh.quads.len());
    if rounded {
        assert!(mesh.quads.len() <= g.app.ui.projection.layout.target * 3 / 2);
        if g.app.ui.projection.layout.symmetry_axis == Some(crate::sculpt::Axis::X)
            && g.app.ui.projection.layout.symmetry_center.0 == 0.
        {
            let positions: std::collections::BTreeMap<_, _> = mesh
                .vertices
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    (
                        (
                            if p.0 == 0. { 0 } else { p.0.to_bits() },
                            p.1.to_bits(),
                            p.2.to_bits(),
                        ),
                        i,
                    )
                })
                .collect();
            assert_eq!(positions.len(), mesh.vertices.len());
            let partners: Vec<_> = mesh
                .vertices
                .iter()
                .map(|p| {
                    positions[&(
                        if p.0 == 0. { 0 } else { (-p.0).to_bits() },
                        p.1.to_bits(),
                        p.2.to_bits(),
                    )]
                })
                .collect();
            let faces: std::collections::BTreeSet<_> = mesh
                .quads
                .iter()
                .map(|&f| {
                    let mut k = f;
                    k.sort();
                    k
                })
                .collect();
            assert!(mesh.quads.iter().all(|&f| {
                let mut k = f.map(|i| partners[i]);
                k.sort();
                faces.contains(&k)
            }));
        }
    } else {
        assert!(mesh.quads.len() <= g.app.ui.projection.layout.target);
    }
    assert!(before == g.app.document.project());
    eprintln!("{} quads in {:?}", mesh.quads.len(), start.elapsed());
    g.app.ui.wire = true;
    g.save("preview");
    if groups && std::env::var_os("CLAY_GROUP_OFF").is_none() {
        click_guide_label(&mut g, "Hide path overlay");
        g.save("wire");
        assert!(g.app.viewport.session.retopology_guides.is_none());
    }
    click_guide_label(&mut g, "Apply as new model");
    assert_eq!(g.app.document.undo_label(), Some("Guided retopology"));
    assert!(g.app.document.mesh() == mesh.as_ref());
    for id in ids {
        let p = g.app.document.path(id).unwrap();
        assert!(p.closed && !p.is_stale(&mesh));
    }
    let saved = g.app.document.project();
    let path = out.join("applied.clay");
    let path = path.to_str().unwrap();
    crate::persistence::save_project(path, &saved).unwrap();
    assert!(crate::persistence::load_project(path).unwrap() == saved);
    g.app.document.undo();
    assert!(g.app.document.project() == before);
    g.app.document.redo();
    assert!(g.app.document.project() == saved);
}

#[test]
#[ignore = "requires CLAY_REVIEW_PROJECT and a GPU"]
fn surface_circle_review() {
    let file = std::env::var("CLAY_REVIEW_PROJECT").unwrap();
    let out = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&out).unwrap();
    let mut g = Guide::new(&out, [1280, 870]);
    g.interactive = true;
    g.toolbar = false;
    g.app
        .document
        .replace_project(crate::persistence::load_project(&file).unwrap(), &file)
        .unwrap();
    let param = |key, default| {
        std::env::var(key)
            .ok()
            .and_then(|s| s.parse::<f32>().ok())
            .unwrap_or(default)
    };
    g.app.camera.yaw = param("CLAY_YAW", -2.21);
    g.app.camera.pitch = 0.;
    g.app.camera.zoom = 1.1;
    g.app.dispatch(
        Command::Path(crate::command::PathCommand::ActivateBrush),
        &g.ctx,
    );
    g.app.viewport.paths.panel = false;
    g.save("start");
    let rect = g.frame(vec![]).0;
    let center = rect.center() + Vec2::new(param("CLAY_X", 5.), param("CLAY_Y", 55.));
    click_guide_label(&mut g, "Draw circle");
    let drag = |g: &mut Guide, start: Pos2, end: Pos2| {
        g.frame(vec![
            egui::Event::PointerMoved(start),
            primary_event(start, true),
        ]);
        g.frame(vec![egui::Event::PointerMoved(end)]);
        g.frame(vec![primary_event(end, false), egui::Event::PointerGone]);
    };
    g.frame(vec![]);
    drag(
        &mut g,
        center,
        center + Vec2::new(param("CLAY_RADIUS", 133.), 0.),
    );
    g.save("circle");
    click_guide_label(&mut g, "Move whole");
    g.save("move");
    if std::env::var_os("CLAY_SHAPE").is_some() {
        let gizmo = |g: &mut Guide| {
            g.frame(vec![]);
            g.ctx
                .data(|d| {
                    d.get_temp::<(Pos2, Vec<(String, Pos2)>)>(egui::Id::new(
                        "whole_path_transform_controls",
                    ))
                })
                .unwrap()
                .0
        };
        click_guide_label(&mut g, "Resize");
        let pivot = gizmo(&mut g);
        let original = g.app.viewport.paths.draft.clone().unwrap();
        drag(&mut g, pivot + Vec2::X * 100., pivot + Vec2::X * 122.);
        let oval = g.app.viewport.paths.draft.clone().unwrap();
        assert_ne!(oval.points, original.points);
        g.save("oval");
        click_guide_label(&mut g, "Rotate");
        let pivot = gizmo(&mut g);
        drag(
            &mut g,
            pivot + Vec2::X * 100.,
            pivot + Vec2::angled(-0.5) * 100.,
        );
        let turned = g.app.viewport.paths.draft.clone().unwrap();
        assert_ne!(turned.points, oval.points);
        g.save("turned");
        click_guide_label(&mut g, "Smooth path");
        g.save("smooth");
        click_guide_label(&mut g, "Keep smoothing");
        assert_ne!(
            turned.points,
            g.app.viewport.paths.draft.as_ref().unwrap().points
        );
    }
    click_guide_label(&mut g, "Save & guide");
    g.save("guided");
    assert!(g.app.ui.projection.open, "{}", g.app.ui.status);
    assert_eq!(g.app.ui.projection.flow_paths.len(), 1);
    if std::env::var_os("CLAY_SHAPE").is_none() {
        if let Ok(target) = std::env::var("CLAY_LOOP_TARGET") {
            g.app.ui.projection.layout.target = target.parse().unwrap();
        }
        click_guide_label(&mut g, "Preview layout");
        let start = std::time::Instant::now();
        while g.app.ui.projection.busy {
            g.app.poll_projection();
            assert!(start.elapsed().as_secs() < 130);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        g.app.ui.wire = true;
        g.save("preview");
        let draft = g
            .app
            .projection
            .draft
            .as_ref()
            .unwrap_or_else(|| panic!("{} {:?}", g.app.ui.status, g.app.ui.projection.error));
        draft.mesh.validate_closed().unwrap();
        eprintln!("{} quads", draft.mesh.quads.len());
    }
}

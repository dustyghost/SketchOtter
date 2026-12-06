use super::*;

#[test]
#[ignore = "requires Vulkan; exercises immediate construction and one-step Undo/Redo"]
fn manual_topology_offscreen_review() {
    use crate::{sculpt::Geometry, viewport::Component};
    let directory =
        std::env::var("CLAY_GUIDE_PREVIEW").unwrap_or_else(|_| "/tmp/clay-topology-review".into());
    let directory = std::path::Path::new(&directory);
    std::fs::create_dir_all(directory).unwrap();
    let mut g = Guide::new(directory, [1100, 1000]);
    g.interactive = true;
    g.app.ui.wire = true;
    g.panel(Tool::Mesh, Dock::Right);
    let mut primitive = Primitive::for_kind(PrimitiveKind::Cube);
    primitive.divisions = [1; 3];
    g.app
        .document
        .replace_geometry(Geometry::new(primitive.mesh().unwrap()))
        .unwrap();
    g.app.camera.yaw = 0.;
    g.app.camera.pitch = 0.;
    g.app.camera.zoom = 0.65;
    g.frame(vec![]);
    click_guide_modeling_checkbox(&mut g);
    let rect = g.frame(vec![]).0;
    let center = rect.center();
    g.frame(vec![
        egui::Event::PointerMoved(center),
        primary_event(center, true),
    ]);
    g.frame(vec![primary_event(center, false)]);
    let face = g.app.viewport.modeling.selected_faces()[0];
    let vertices = g.app.document.mesh().polygons()[face].vertices.clone();
    let corners: Vec<_> = vertices
        .iter()
        .map(|&v| g.app.document.mesh().vertices[v])
        .collect();
    reach_sidebar_control(&mut g, "Topology");
    click_guide_label(&mut g, "Topology");
    reach_sidebar_control(&mut g, "Delete faces");
    let original = g.app.document.geometry_snapshot();
    let history = g.app.document.history_counts().0;
    click_guide_label(&mut g, "Delete faces");
    let open = g.app.document.geometry_snapshot();
    assert_eq!(open.mesh.quads.len(), original.mesh.quads.len() - 1);
    assert_eq!(g.app.document.history_counts().0, history + 1);
    click_guide_label(&mut g, "Undo");
    assert_eq!(g.app.document.geometry_snapshot(), original);
    click_guide_label(&mut g, "Redo");
    assert_eq!(g.app.document.geometry_snapshot(), open);
    g.app.camera.yaw = 0.3;
    g.app.camera.pitch = -0.15;
    reach_sidebar_control(&mut g, "Vertex");
    click_guide_label(&mut g, "Vertex");
    reach_sidebar_control(&mut g, "Add");
    click_guide_label(&mut g, "Add");
    for p in &corners {
        // Orbit to expose each adjoining wall: back-facing surfaces do not
        // provide a visible pick target through the open front of the cube.
        g.app.camera.yaw = p.0.signum() * 0.3;
        g.app.camera.pitch = -p.1.signum() * 0.15;
        let rect = g.frame(vec![]).0;
        let scale = rect.width().min(rect.height()) * 0.35 * g.app.camera.zoom;
        let (right, up, _) = g.app.camera.basis();
        let at = rect.center() + Vec2::new(p.dot(right), -p.dot(up)) * scale;
        g.frame(vec![egui::Event::PointerMoved(at), primary_event(at, true)]);
        g.frame(vec![primary_event(at, false)]);
    }
    g.app.camera.yaw = 0.3;
    g.app.camera.pitch = -0.15;
    g.save("boundary-vertices-selected");
    assert_eq!(
        g.app.viewport.modeling.selected.len(),
        4,
        "{:?}",
        g.app.viewport.modeling.selected
    );
    reach_sidebar_control(&mut g, "Create face");
    let history = g.app.document.history_counts().0;
    click_guide_label(&mut g, "Create face");
    let capped = g.app.document.geometry_snapshot();
    assert_eq!(capped.mesh.quads.len(), open.mesh.quads.len() + 1);
    assert_eq!(g.app.document.history_counts().0, history + 1);
    assert!(g.app.viewport.modeling.preview().is_none());
    g.save("create-face-applied");
    click_guide_label(&mut g, "Undo");
    assert_eq!(g.app.document.geometry_snapshot(), open);
    click_guide_label(&mut g, "Redo");
    assert_eq!(g.app.document.geometry_snapshot(), capped);
    // The cap's opposite corners become a diagonal in one click.
    let q = *g.app.document.mesh().quads.last().unwrap();
    g.app.viewport.modeling.sync(&g.app.document);
    g.app.viewport.modeling.selected = [Component::Vertex(q[0]), Component::Vertex(q[2])].into();
    reach_sidebar_control(&mut g, "Connect vertices");
    let history = g.app.document.history_counts().0;
    click_guide_label(&mut g, "Connect vertices");
    let connected = g.app.document.geometry_snapshot();
    assert_eq!(connected.mesh.quads.len(), capped.mesh.quads.len() - 1);
    assert_eq!(g.app.document.history_counts().0, history + 1);
    assert!(g.app.viewport.modeling.preview().is_none());
    g.save("connect-vertices-applied");
    click_guide_label(&mut g, "Undo");
    assert_eq!(g.app.document.geometry_snapshot(), capped);
    click_guide_label(&mut g, "Redo");
    assert_eq!(g.app.document.geometry_snapshot(), connected);
    click_guide_label(&mut g, "Undo");
    click_guide_label(&mut g, "Undo");
    assert_eq!(g.app.document.geometry_snapshot(), open);
    reach_sidebar_control(&mut g, "Edge");
    click_guide_label(&mut g, "Edge");
    g.app.viewport.modeling.sync(&g.app.document);
    g.app.viewport.modeling.selected = (0..4)
        .map(|i| {
            let a = q[i];
            let b = q[(i + 1) % 4];
            Component::Edge([a.min(b), a.max(b)])
        })
        .collect();
    reach_sidebar_control(&mut g, "Fill boundary");
    let history = g.app.document.history_counts().0;
    click_guide_label(&mut g, "Fill boundary");
    let filled = g.app.document.geometry_snapshot();
    assert_eq!(filled.mesh.quads.len(), open.mesh.quads.len() + 1);
    assert_eq!(g.app.document.history_counts().0, history + 1);
    assert!(g.app.viewport.modeling.preview().is_none());
    click_guide_label(&mut g, "Undo");
    assert_eq!(g.app.document.geometry_snapshot(), open);
    click_guide_label(&mut g, "Redo");
    assert_eq!(g.app.document.geometry_snapshot(), filled);
    let saved = serde_json::to_vec(&g.app.document.project()).unwrap();
    let restored: crate::sculpt::Project = serde_json::from_slice(&saved).unwrap();
    restored.validate().unwrap();
    assert_eq!(restored.mesh, filled.mesh);

    click_guide_label(&mut g, "Undo");
    g.app.viewport.modeling.sync(&g.app.document);
    g.app.viewport.modeling.selected = (0..4)
        .map(|i| {
            let a = q[i];
            let b = q[(i + 1) % 4];
            Component::Edge([a.min(b), a.max(b)])
        })
        .collect();
    let history = g.app.document.history_counts();
    reach_sidebar_control(&mut g, "Basic");
    click_guide_label(&mut g, "Basic");
    click_guide_label(&mut g, "Adaptive");
    g.app.ui.modeling.cap_options.spacing = 35;
    reach_sidebar_control(&mut g, "Preview boundary fill");
    click_guide_label(&mut g, "Preview boundary fill");
    let preview = g.app.viewport.modeling.preview().unwrap().clone();
    assert!(preview.vertices.len() > open.mesh.vertices.len());
    assert_eq!(g.app.document.history_counts(), history);
    g.save("adaptive-boundary-cap-preview");
    reach_sidebar_control(&mut g, "Apply boundary fill");
    click_guide_label(&mut g, "Apply boundary fill");
    assert_eq!(g.app.document.mesh(), &preview);
    assert_eq!(g.app.document.history_counts().0, history.0 + 1);
    click_guide_label(&mut g, "Undo");
    assert_eq!(g.app.document.geometry_snapshot(), open);
}

#[test]
#[ignore = "requires Vulkan; exercises chain bridging and face-region controls"]
fn topology_regions_offscreen_review() {
    use crate::app::tests::regions::fixture;
    use crate::sculpt::Geometry;
    let directory =
        std::env::var("CLAY_GUIDE_PREVIEW").unwrap_or_else(|_| "/tmp/clay-regions-review".into());
    let directory = std::path::Path::new(&directory);
    std::fs::create_dir_all(directory).unwrap();
    let mut g = Guide::new(directory, [1100, 1000]);
    g.interactive = true;
    g.app.ui.wire = true;
    g.panel(Tool::Mesh, Dock::Right);
    g.app
        .document
        .replace_geometry(Geometry::new(fixture(true)))
        .unwrap();
    g.app.camera.yaw = 0.;
    g.app.camera.pitch = 0.;
    g.app.camera.zoom = 0.55;
    g.frame(vec![]);
    click_guide_modeling_checkbox(&mut g);
    reach_sidebar_control(&mut g, "Edge");
    click_guide_label(&mut g, "Edge");
    reach_sidebar_control(&mut g, "Add");
    click_guide_label(&mut g, "Add");
    // Select the two inner border edges with actual viewport clicks.
    for x in [-1., 1.] {
        let rect = g.frame(vec![]).0;
        let scale = rect.width().min(rect.height()) * 0.35 * g.app.camera.zoom;
        let point = rect.center() + Vec2::new(x * scale, 0.);
        g.frame(vec![
            egui::Event::PointerMoved(point),
            primary_event(point, true),
        ]);
        g.frame(vec![primary_event(point, false), egui::Event::PointerGone]);
    }
    assert_eq!(g.app.viewport.modeling.selected.len(), 2);
    reach_sidebar_control(&mut g, "Topology");
    click_guide_label(&mut g, "Topology");
    g.app.ui.modeling.bridge_segments = 3;
    reach_sidebar_control(&mut g, "Bridge partial chains");
    let original = g.app.document.geometry_snapshot();
    let count = g.app.document.history_counts().0;
    click_guide_label(&mut g, "Bridge partial chains");
    let bridge = g.app.document.mesh().clone();
    assert_eq!(bridge.quads.len(), 5, "{}", g.app.ui.status);
    assert_eq!(g.app.document.history_counts().0, count + 1);
    assert!(g.app.viewport.modeling.preview().is_none());
    g.save("partial-chain-bridge-applied");
    click_guide_label(&mut g, "Undo");
    assert_eq!(g.app.document.geometry_snapshot(), original);
    click_guide_label(&mut g, "Redo");
    assert_eq!(g.app.document.mesh(), &bridge);
    // A flat triangle fan becomes one quad, with face selection via the pen path.
    g.app
        .document
        .replace_geometry(Geometry::new(fixture(false)))
        .unwrap();
    reach_sidebar_control(&mut g, "Face");
    click_guide_label(&mut g, "Face");
    reach_sidebar_control(&mut g, "Add");
    click_guide_label(&mut g, "Add");
    for (x, y) in [(0., -0.6), (0.6, 0.), (0., 0.6), (-0.6, 0.)] {
        let rect = g.frame(vec![]).0;
        let scale = rect.width().min(rect.height()) * 0.35 * g.app.camera.zoom;
        let point = rect.center() + Vec2::new(x * scale, -y * scale);
        g.frame(vec![
            egui::Event::PointerMoved(point),
            primary_event(point, true),
        ]);
        g.frame(vec![primary_event(point, false), egui::Event::PointerGone]);
    }
    assert_eq!(g.app.viewport.modeling.selected.len(), 4);
    reach_sidebar_control(&mut g, "Dissolve face region");
    g.save("face-region-selected");
    click_guide_label(&mut g, "Dissolve face region");
    let dissolved = g.app.document.mesh().clone();
    assert_eq!(dissolved.quads.len(), 1, "{}", g.app.ui.status);
    assert!(g.app.viewport.modeling.preview().is_none());
    g.save("face-region-dissolve-applied");
    click_guide_label(&mut g, "Undo");
    // Re-select the connected fan, then reverse its complete orientation.
    g.app.viewport.modeling.sync(&g.app.document);
    g.app.viewport.modeling.selected = (0..4).map(crate::viewport::Component::Face).collect();
    reach_sidebar_control(&mut g, "Flip face orientation");
    click_guide_label(&mut g, "Flip face orientation");
    let flipped = g.app.document.mesh().clone();
    assert_eq!(flipped.triangles[0], [0, 4, 1], "{}", g.app.ui.status);
    assert!(g.app.viewport.modeling.preview().is_none());
    g.app.camera.yaw = std::f32::consts::PI;
    g.save("face-region-flipped-back-view");
    click_guide_label(&mut g, "Undo");
    assert_eq!(g.app.document.mesh(), &fixture(false));
}

#[test]
#[ignore = "requires Vulkan; compares grid caps on flat and curved rims"]
fn boundary_grid_offscreen_review() {
    use crate::sculpt::{CapStrategy, Geometry, Mesh, Vec3};
    use crate::viewport::{Component, ComponentMode};
    let directory = std::env::var("CLAY_GUIDE_PREVIEW")
        .unwrap_or_else(|_| "/tmp/sketchotter-grid-review".into());
    let directory = std::path::Path::new(&directory);
    std::fs::create_dir_all(directory).unwrap();
    let outline = [
        [-1.5, -1.],
        [-0.5, -1.],
        [0.5, -1.],
        [1.5, -1.],
        [1.5, 0.],
        [1.5, 1.],
        [0.5, 1.],
        [-0.5, 1.],
        [-1.5, 1.],
        [-1.5, 0.],
    ];
    let count = outline.len();
    for curved in [false, true] {
        let mut g = Guide::new(directory, [1100, 1000]);
        g.interactive = true;
        g.panel(Tool::Mesh, Dock::Right);
        let vertices = [true, false]
            .into_iter()
            .flat_map(|rim| {
                outline.into_iter().map(move |[x, y]| {
                    let z = if !rim {
                        -0.65
                    } else if curved {
                        0.045 * (2.25 - x * x)
                    } else {
                        0.
                    };
                    Vec3(x, y, z)
                })
            })
            .collect();
        let quads: Vec<_> = (0..count)
            .map(|i| {
                let j = (i + 1) % count;
                [j, i, i + count, j + count]
            })
            .collect();
        let triangles = quads
            .iter()
            .flat_map(|&[a, b, c, d]| [[a, b, c], [a, c, d]])
            .collect();
        let mesh = Mesh {
            vertices,
            quads,
            triangles,
            mask: vec![0.; 2 * count],
            ..Default::default()
        };
        g.app
            .document
            .replace_geometry(Geometry::new(mesh))
            .unwrap();
        g.app.camera.yaw = 0.3;
        g.app.camera.pitch = -0.23;
        g.app.camera.zoom = 0.64;
        g.app.dispatch(Command::ModelingMode(true), &g.ctx);
        g.app
            .dispatch(Command::ModelingComponent(ComponentMode::Edge), &g.ctx);
        g.app.ui.wire = true;
        g.app.ui.wire_triangles = false;
        g.app.viewport.modeling.selected = (0..count)
            .map(|i| {
                let j = (i + 1) % count;
                Component::Edge([i.min(j), i.max(j)])
            })
            .collect();
        reach_sidebar_control(&mut g, "Basic");
        click_guide_label(&mut g, "Basic");
        click_guide_label(&mut g, "Grid Fill");
        assert_eq!(g.app.ui.modeling.cap_options.strategy, CapStrategy::Grid);
        let before = g.app.document.geometry_snapshot();
        let history = g.app.document.history_counts();
        click_guide_label(&mut g, "Preview boundary fill");
        let preview = g
            .app
            .viewport
            .modeling
            .preview()
            .unwrap_or_else(|| {
                panic!(
                    "Grid preview failed on curved={curved}: {}",
                    g.app.ui.status
                )
            })
            .clone();
        assert_eq!(preview.quads.len() - before.mesh.quads.len(), 6);
        assert_eq!(g.app.document.history_counts(), history);
        g.save(if curved {
            "grid-fill-curved-rim"
        } else {
            "grid-fill-rectangular-rim"
        });
        click_guide_label(&mut g, "Show opening");
        assert!(g.app.viewport.modeling.preview().is_none());
        assert_eq!(g.app.document.mesh(), &before.mesh);
        if curved {
            g.save("grid-fill-curved-opening");
        }
        click_guide_label(&mut g, "Show cap");
        assert_eq!(g.app.viewport.modeling.preview(), Some(&preview));
        click_guide_label(&mut g, "Apply boundary fill");
        assert_eq!(g.app.document.mesh(), &preview);
        assert_eq!(g.app.document.history_counts().0, history.0 + 1);
        click_guide_label(&mut g, "Undo");
        assert_eq!(g.app.document.geometry_snapshot(), before);
    }
}

#[test]
#[ignore = "manual Vulkan review of Sculpt hole sealing through artist controls"]
fn sculpt_seal_holes_offscreen_review() {
    use crate::sculpt::{
        Geometry,
        repair::tests::{curved, top_only},
    };
    let directory = std::env::var("CLAY_GUIDE_PREVIEW")
        .unwrap_or_else(|_| "/tmp/sketchotter-seal-review".into());
    let directory = std::path::Path::new(&directory);
    std::fs::create_dir_all(directory).unwrap();
    let mut g = Guide::new(directory, [1250, 1050]);
    g.interactive = true;
    g.panel(Tool::Mesh, Dock::Right);
    g.app
        .document
        .replace_geometry(Geometry::new(curved()))
        .unwrap();
    g.app.camera.yaw = 0.25;
    g.app.camera.pitch = -0.25;
    g.app.camera.zoom = 0.52;
    g.frame(vec![]);
    reach_sidebar_control(&mut g, "Seal holes");
    click_guide_label(&mut g, "Seal holes");
    assert!(!g.app.ui.modeling.active);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    loop {
        g.frame(vec![]);
        if g.text_positions
            .iter()
            .any(|(t, _)| t == "Choose openings, then Preview repairs.")
        {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "detection did not finish: {}",
            g.app.ui.status
        );
    }
    g.save("sculpt-seal-detected-rims");
    let rims = crate::sculpt::fusion::boundaries(g.app.document.mesh()).unwrap();
    let includes = top_only(g.app.document.mesh(), &rims);
    for (index, rim) in rims.iter().enumerate() {
        if !includes[index] {
            click_guide_label(
                &mut g,
                &format!(
                    "Hole {} · {} edges · perimeter {:.3} model units",
                    index + 1,
                    rim.vertices.len(),
                    rim.perimeter
                ),
            );
        }
    }
    click_guide_label(&mut g, "Quad-oriented");
    click_guide_label(&mut g, "Adaptive triangles");
    let original = g.app.document.geometry_snapshot();
    let history = g.app.document.history_counts();
    click_guide_label(&mut g, "Preview repairs");
    loop {
        g.frame(vec![]);
        if g.app.viewport.session.projection_preview.is_some() {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "preview did not finish: {:?}",
            g.text_positions
        );
    }
    let preview = g
        .app
        .viewport
        .session
        .projection_preview
        .as_ref()
        .unwrap()
        .as_ref()
        .clone();
    assert_eq!(
        crate::sculpt::fusion::boundaries(&preview).unwrap().len(),
        1
    );
    g.save("sculpt-seal-curved-shaded");
    g.app.ui.wire = true;
    g.app.ui.wire_triangles = true;
    g.save("sculpt-seal-curved-wireframe");
    click_guide_label(&mut g, "Show original openings");
    assert!(g.app.viewport.session.projection_preview.is_none());
    assert_eq!(g.app.document.geometry_snapshot(), original);
    click_guide_label(&mut g, "Show original openings");
    click_guide_label(&mut g, "Apply accepted repairs");
    assert_eq!(g.app.document.mesh(), &preview);
    assert_eq!(g.app.document.history_counts().0, history.0 + 1);
    g.save("sculpt-seal-applied");
    click_guide_label(&mut g, "Undo");
    assert_eq!(g.app.document.geometry_snapshot(), original);
    click_guide_label(&mut g, "Redo");
    for kind in [crate::sculpt::Kind::Inflate, crate::sculpt::Kind::Smooth] {
        g.app.ui.selected = g
            .app
            .document
            .brushes()
            .iter()
            .position(|b| b.kind == kind)
            .unwrap();
        let mut brush = g.app.document.brushes()[g.app.ui.selected].clone();
        brush.radius = 65.;
        brush.strength = 0.15;
        g.app
            .document
            .update_brush(g.app.ui.selected, brush)
            .unwrap();
        let rect = g.frame(vec![]).0;
        let scale = rect.width().min(rect.height()) * 0.35 * g.app.camera.zoom;
        let (right, up, _) = g.app.camera.basis();
        let p = crate::sculpt::Vec3(0., -0.9, 0.32);
        let at = rect.center() + Vec2::new(p.dot(right), -p.dot(up)) * scale;
        let before = g.app.document.mesh().clone();
        g.stroke(at - Vec2::new(25., 0.), at + Vec2::new(25., 0.));
        assert_ne!(
            g.app.document.mesh(),
            &before,
            "brush should cross the repaired seam"
        );
        crate::sculpt::fusion::validate_surface(g.app.document.mesh()).unwrap();
        g.app.ui.wire = false;
        g.save(if kind == crate::sculpt::Kind::Inflate {
            "sculpt-seal-brushed"
        } else {
            "sculpt-seal-smoothed"
        });
    }
}

#[test]
#[ignore = "manual Vulkan review of Sculpt quad repair and explicit odd-rim mixed output"]
fn sculpt_quad_holes_offscreen_review() {
    use crate::sculpt::{
        Geometry,
        repair::tests::{even_curved, odd_curved, top_only},
    };
    let directory = std::env::var("CLAY_GUIDE_PREVIEW")
        .unwrap_or_else(|_| "/tmp/sketchotter-sculpt-quads-review".into());
    let directory = std::path::Path::new(&directory);
    std::fs::create_dir_all(directory).unwrap();
    for (name, mesh, mixed) in [("even", even_curved(), false), ("odd", odd_curved(), true)] {
        let mut g = Guide::new(directory, [1250, 1050]);
        g.interactive = true;
        g.panel(Tool::Mesh, Dock::Right);
        g.app
            .document
            .replace_geometry(Geometry::new(mesh))
            .unwrap();
        g.app.camera.yaw = 0.25;
        g.app.camera.pitch = -0.23;
        g.app.camera.zoom = 0.48;
        g.frame(vec![]);
        reach_sidebar_control(&mut g, "Seal holes");
        click_guide_label(&mut g, "Seal holes");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        loop {
            g.frame(vec![]);
            if g.text_positions
                .iter()
                .any(|(t, _)| t == "Choose openings, then Preview repairs.")
            {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "detection timed out");
        }
        let rims = crate::sculpt::fusion::boundaries(g.app.document.mesh()).unwrap();
        let included = top_only(g.app.document.mesh(), &rims);
        for (index, rim) in rims.iter().enumerate() {
            if !included[index] {
                click_guide_label(
                    &mut g,
                    &format!(
                        "Hole {} · {} edges · perimeter {:.3} model units",
                        index + 1,
                        rim.vertices.len(),
                        rim.perimeter
                    ),
                );
            }
        }
        assert!(g.text_positions.iter().any(|(t, _)| t == "Quad-oriented"));
        let original = g.app.document.geometry_snapshot();
        let history = g.app.document.history_counts();
        click_guide_label(&mut g, "Preview repairs");
        loop {
            g.frame(vec![]);
            if g.app.viewport.session.projection_preview.is_some() {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "quad preview failed: {:?}",
                g.text_positions
            );
        }
        let preview = g
            .app
            .viewport
            .session
            .projection_preview
            .as_ref()
            .unwrap()
            .as_ref()
            .clone();
        let quads = preview.quads.len() - original.mesh.quads.len();
        let triangles = preview.triangles.len() - original.mesh.triangles.len() - 2 * quads;
        assert!(quads > 0);
        assert_eq!(triangles > 0, mixed);
        assert!(
            g.text_positions
                .iter()
                .any(|(t, _)| t.contains(&format!("{quads} quads · {triangles} triangles"))),
            "{:?}",
            g.text_positions
        );
        if mixed {
            assert!(
                g.text_positions
                    .iter()
                    .any(|(t, _)| t.contains("Mixed patch"))
            );
        }
        assert_eq!(
            crate::sculpt::fusion::boundaries(&preview).unwrap().len(),
            1
        );
        assert_eq!(g.app.document.geometry_snapshot(), original);
        g.save(&format!("sculpt-quad-{name}-shaded"));
        g.app.ui.wire = true;
        g.app.ui.wire_triangles = false;
        g.save(&format!("sculpt-quad-{name}-wireframe"));
        click_guide_label(&mut g, "Show original openings");
        assert!(g.app.viewport.session.projection_preview.is_none());
        click_guide_label(&mut g, "Show original openings");
        click_guide_label(&mut g, "Apply accepted repairs");
        assert_eq!(g.app.document.mesh(), &preview);
        assert_eq!(g.app.document.history_counts().0, history.0 + 1);
        click_guide_label(&mut g, "Undo");
        assert_eq!(g.app.document.geometry_snapshot(), original);
        click_guide_label(&mut g, "Redo");
        assert_eq!(g.app.document.mesh(), &preview);
    }
}

#[test]
#[ignore = "manual dense-rim Sculpt workflow; optional copied CLAY_DENSE_REPAIR_PROJECT"]
fn dense_quad_holes_offscreen_review() {
    use crate::sculpt::Geometry;
    let directory = std::env::var("CLAY_GUIDE_PREVIEW")
        .unwrap_or_else(|_| "/tmp/sketchotter-dense-ui-review".into());
    let directory = std::path::Path::new(&directory);
    std::fs::create_dir_all(directory).unwrap();
    let mut g = Guide::new(directory, [1250, 1000]);
    g.interactive = true;
    g.panel(Tool::Mesh, Dock::Right);
    if let Ok(path) = std::env::var("CLAY_DENSE_REPAIR_PROJECT") {
        g.app
            .document
            .replace_project(crate::persistence::load_project(&path).unwrap(), &path)
            .unwrap();
    } else {
        g.app
            .document
            .replace_geometry(Geometry::new(crate::sculpt::repair::tests::trimmed_sphere(
                112,
            )))
            .unwrap();
    }
    g.app.camera.yaw = 1.425;
    g.app.camera.pitch = 0.9;
    g.app.camera.zoom = 0.8;
    g.app.camera.pan = Vec2::new(140., 0.);
    g.frame(vec![]);
    reach_sidebar_control(&mut g, "Seal holes");
    click_guide_label(&mut g, "Seal holes");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(180);
    loop {
        g.frame_with_readback(vec![], false);
        if g.text_positions
            .iter()
            .any(|(t, _)| t == "Choose openings, then Preview repairs.")
        {
            break;
        }
        assert!(std::time::Instant::now() < deadline);
    }
    let rims = crate::sculpt::fusion::boundaries(g.app.document.mesh()).unwrap();
    assert_eq!(rims.len(), 1);
    assert!(rims[0].vertices.len() > 128);
    assert!(
        g.text_positions.iter().any(|(t, _)| t == "Quad-oriented"),
        "Sculpt must open with Quads selected"
    );
    let adaptive = std::env::var_os("CLAY_DENSE_REVIEW_ADAPTIVE").is_some();
    if adaptive {
        click_guide_label(&mut g, "Quad-oriented");
        click_guide_label(&mut g, "Adaptive triangles");
    }
    let original = g.app.document.geometry_snapshot();
    let history = g.app.document.history_counts();
    let start = std::time::Instant::now();
    click_guide_label(&mut g, "Preview repairs");
    let mut frames = 0;
    loop {
        g.frame_with_readback(vec![], false);
        frames += 1;
        if g.app.viewport.session.projection_preview.is_some() {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "{:?}",
            g.text_positions
        );
    }
    eprintln!(
        "Dense native UI path: {} rim edges, preview ready after {:?}, {} interactive render frames",
        rims[0].vertices.len(),
        start.elapsed(),
        frames
    );
    let preview = g
        .app
        .viewport
        .session
        .projection_preview
        .as_ref()
        .unwrap()
        .as_ref()
        .clone();
    let quads = preview.quads.len() - original.mesh.quads.len();
    let triangles = preview.triangles.len() - original.mesh.triangles.len() - 2 * quads;
    eprintln!("Dense UI output: {quads} logical quads, {triangles} standalone triangles");
    if adaptive {
        assert_eq!(quads, 0);
        assert!(triangles > 0);
    } else {
        assert!(quads >= triangles);
    }
    if !adaptive {
        assert!(
            g.text_positions
                .iter()
                .any(|(t, _)| t.contains("Dense fixed-rim layout"))
        );
    }
    assert_eq!(g.app.document.geometry_snapshot(), original);
    assert_eq!(g.app.document.history_counts(), history);
    g.save(if adaptive {
        "dense-adaptive-shaded"
    } else {
        "dense-quad-shaded"
    });
    g.app.ui.wire = true;
    g.app.ui.wire_triangles = false;
    g.save(if adaptive {
        "dense-adaptive-wireframe"
    } else {
        "dense-quad-wireframe"
    });
    click_guide_label(&mut g, "Show original openings");
    assert!(g.app.viewport.session.projection_preview.is_none());
    click_guide_label(&mut g, "Show original openings");
    click_guide_label(&mut g, "Apply accepted repairs");
    assert_eq!(g.app.document.mesh(), &preview);
    assert_eq!(g.app.document.history_counts().0, history.0 + 1);
    click_guide_label(&mut g, "Undo");
    assert_eq!(g.app.document.geometry_snapshot(), original);
    click_guide_label(&mut g, "Redo");
    assert_eq!(g.app.document.mesh(), &preview);
    g.app.document.mesh().validate_closed().unwrap();
}

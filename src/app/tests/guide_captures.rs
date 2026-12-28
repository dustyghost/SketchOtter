//! Purpose-built documentation scenes, rendered with the real app controls.
#[path = "array_layers.rs"]
mod array_layers;
#[path = "attached_array_capture.rs"]
mod attached_array_capture;
#[path = "bevel_capture.rs"]
mod bevel_capture;
#[path = "cameras_capture.rs"]
mod cameras_capture;
#[path = "closed_loop_capture.rs"]
mod closed_loop_capture;
#[path = "guide_deformation_stack.rs"]
mod deformation_stack_review;
#[path = "detached_capture.rs"]
mod detached_capture;
#[path = "fusion_review.rs"]
mod fusion_review;
#[path = "grouped_path_capture.rs"]
mod grouped_path_capture;
#[path = "modeling_notes_capture.rs"]
mod modeling_notes_capture;
#[path = "move_snap_capture.rs"]
mod move_snap_capture;
#[path = "object_kits.rs"]
mod object_kits;
#[path = "panels_capture.rs"]
mod panels_capture;
#[path = "path_assembly.rs"]
mod path_assembly;
#[path = "precision_capture.rs"]
mod precision_capture;
#[path = "region_selection_capture.rs"]
mod region_selection_capture;
#[path = "surface_array_capture.rs"]
mod surface_array_capture;
#[path = "topology_capture.rs"]
mod topology_capture;
use super::*;
use crate::{
    preferences::{BuiltinMenu, Dock, Tool},
    sculpt::{AdaptiveSettings, Primitive, PrimitiveKind, Symmetry},
    viewport::UiCapture,
};

struct Guide {
    app: App,
    ctx: egui::Context,
    capture: UiCapture,
    size: [i32; 2],
    time: f64,
    toolbar: bool,
    viewport: bool,
    interactive: bool,
    modifiers: egui::Modifiers,
    directory: std::path::PathBuf,
    text_positions: Vec<(String, Pos2)>,
    visible_text_positions: Vec<(String, Pos2)>,
}

#[test]
#[ignore = "manual viewport timing; requires Vulkan and a saved CLAY_REVIEW_PROJECT"]
fn topology_viewport_timing_offscreen_review() {
    use crate::sculpt::{QuadRemeshAlgorithm, Topology};
    use std::time::{Duration, Instant};

    let source = std::env::var("CLAY_REVIEW_PROJECT").unwrap();
    let directory = std::path::PathBuf::from(std::env::var_os("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let project = crate::persistence::load_project(&source).unwrap();
    let mut target = None;
    for guided in [false, true] {
        let mut g = Guide::new(&directory, [800, 600]);
        g.toolbar = false;
        g.app
            .document
            .replace_project(project.clone(), &source)
            .unwrap();
        let method = if guided {
            g.app.dispatch(Command::OpenRetopology, &g.ctx);
            g.app.ui.projection.layout.target = target.expect("Optimised Quads output count");
            "integer-grid"
        } else {
            g.app.dispatch(Command::SetDynamicMesh(true), &g.ctx);
            g.app
                .dispatch(Command::SetRemeshTopology(Topology::Quads), &g.ctx);
            g.app.dispatch(
                Command::SetQuadRemeshAlgorithm(QuadRemeshAlgorithm::Optimized),
                &g.ctx,
            );
            "optimised-quads"
        };
        g.app.camera.yaw = 0.35;
        g.app.camera.pitch = 0.12;
        g.app.ui.wire = true;
        let frame = |g: &mut Guide| {
            let start = Instant::now();
            g.app.camera.yaw += 0.002;
            g.app.poll_mesh_job();
            g.frame_with_readback(vec![], false);
            start.elapsed()
        };
        for _ in 0..5 {
            frame(&mut g);
        }
        let mut idle: Vec<_> = (0..20).map(|_| frame(&mut g)).collect();
        let start = Instant::now();
        let command = if guided {
            Command::PreviewProjection
        } else {
            Command::Remesh
        };
        g.app.dispatch(command, &g.ctx);
        let dispatch = start.elapsed();
        let mut busy = Vec::new();
        while g.app.mesh_job.is_some() || g.app.ui.projection.busy {
            busy.push(frame(&mut g));
            assert!(
                start.elapsed() < Duration::from_secs(180),
                "{method} timed out"
            );
        }
        let job_time = start.elapsed();
        assert!(!busy.is_empty(), "{method} did not start");
        g.app.camera.yaw = 0.35;
        let polygons = if guided {
            let report = g
                .app
                .ui
                .projection
                .report
                .as_ref()
                .expect("Guided retopology report");
            assert!(report.can_apply(), "{}", g.app.ui.status);
            let draft = g
                .app
                .projection
                .draft
                .as_ref()
                .expect("Guided retopology preview");
            let polygons = draft.mesh.quads.len();
            g.app.dispatch(Command::ApplyProjection, &g.ctx);
            polygons
        } else {
            let quads = g.app.document.mesh().quads.len();
            assert!(quads > 0, "{}", g.app.ui.status);
            target = Some(quads);
            quads
        };
        g.save(method);
        let summarize = |samples: &mut [Duration]| {
            samples.sort_unstable();
            let at =
                |p: usize| samples[(samples.len() * p).div_ceil(100) - 1].as_secs_f64() * 1_000.;
            (at(50), at(95), at(100))
        };
        eprintln!(
            "{method} quads={polygons} dispatch_ms={:.2} job_ms={:.2} frames={} idle_p50_p95_max_ms={:?} busy_p50_p95_max_ms={:?}",
            dispatch.as_secs_f64() * 1_000.,
            job_time.as_secs_f64() * 1_000.,
            busy.len(),
            summarize(&mut idle),
            summarize(&mut busy),
        );
    }
}

#[test]
#[ignore = "whole-sculpt native app workflow; requires Vulkan, CLAY_GUIDE_PREVIEW and CLAY_RETOPO_SOURCE"]
fn native_retopology_whole_sculpt_offscreen_review() {
    let directory = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let source = std::env::var("CLAY_RETOPO_SOURCE").unwrap();
    let project = crate::persistence::load_project(&source).unwrap();
    let mut g = Guide::new(&directory, [1300, 1000]);
    g.toolbar = false;
    g.interactive = true;
    g.app.document.replace_project(project, &source).unwrap();
    let before = g.app.document.project();
    g.app.camera.yaw = 0.;
    g.app.camera.pitch = 0.;
    g.app.camera.zoom = 0.23;
    g.app.camera.pan = Vec2::new(200., 0.);
    g.app.ui.wire = false;
    g.app.dispatch(Command::OpenRetopology, &g.ctx);
    if let Ok(target) = std::env::var("CLAY_RETOPO_TARGET") {
        g.app.ui.projection.layout.target = target.parse().unwrap();
    }
    let symmetry = std::env::var("CLAY_RETOPO_SYMMETRY").ok();
    let centreline = std::env::var_os("CLAY_RETOPO_CENTRELINE").is_some();
    g.app.ui.projection.layout.symmetry_centreline = centreline;
    g.app.ui.projection.layout.symmetry_axis = None;
    if let Some(side) = symmetry.as_deref() {
        // Retain the historical symmetry comparison tool, outside the product UI.
        g.app.ui.projection.layout.method = crate::sculpt::retopology::Method::SurfaceField;
        g.app.ui.projection.layout.preserve_sharp = false;
        g.app.ui.projection.layout.symmetry_axis = Some(crate::sculpt::Axis::X);
        g.app.ui.projection.layout.symmetry_source = match side {
            "original" => crate::sculpt::retopology::SymmetrySource::Original,
            "+" => crate::sculpt::retopology::SymmetrySource::Positive,
            "-" => crate::sculpt::retopology::SymmetrySource::Negative,
            _ => panic!("Use original, +, or - for CLAY_RETOPO_SYMMETRY"),
        };
    }
    eprintln!("App target {}", g.app.ui.projection.layout.target);
    g.save("whole-source");
    click_guide_label(&mut g, "Preview layout");
    let start = std::time::Instant::now();
    while g.app.ui.projection.busy {
        g.app.poll_projection();
        assert!(start.elapsed().as_secs() < 150, "retopology timed out");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(
        g.app
            .ui
            .projection
            .report
            .as_ref()
            .is_some_and(|r| r.can_apply()),
        "{}",
        g.app.ui.status
    );
    eprintln!(
        "App preview {:.3}s: {}",
        start.elapsed().as_secs_f64(),
        g.app.ui.status
    );
    assert!(g.app.document.project() == before);
    g.save("whole-preview-front");
    g.app.camera.yaw = 0.5;
    g.app.camera.pitch = 0.15;
    g.save("whole-preview-quarter");
    click_guide_label(&mut g, "Apply as new model");
    assert_eq!(g.app.document.model_count(), before.submodels.len() + 2);
    assert_eq!(g.app.document.model(1).unwrap().mesh, &before.mesh);
    let mesh = g.app.document.mesh();
    mesh.validate_closed().unwrap();
    if symmetry.is_some() {
        assert_eq!(mesh.triangles.len(), mesh.quads.len() * 2);
        let offset = before.symmetry.center.0;
        assert_eq!(
            mesh.quads.iter().any(|q| {
                q.iter().any(|&i| mesh.vertices[i].0 > offset)
                    && q.iter().any(|&i| mesh.vertices[i].0 < offset)
            }),
            !centreline
        );
        if centreline {
            assert!(mesh.vertices.iter().any(|v| v.0 == offset));
        }
    }
    let after = g.app.document.project();
    crate::persistence::save_project(
        &directory
            .join("integrated-retopology.clay")
            .to_string_lossy(),
        &after,
    )
    .unwrap();
    g.app.dispatch(Command::Undo, &g.ctx);
    assert!(g.app.document.project() == before);
    g.app.dispatch(Command::Redo, &g.ctx);
    assert!(g.app.document.project() == after);
}

#[test]
#[ignore = "native retopology painting and multi-path UI; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn native_retopology_controls_offscreen_review() {
    use crate::sculpt::{Geometry, paths::PathMode, retopology::tests::fixture};
    let directory = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1200, 1400]);
    g.toolbar = false;
    g.interactive = true;
    let (mesh, path) = fixture(true);
    g.app
        .document
        .replace_geometry(Geometry::new(mesh))
        .unwrap();
    for name in ["Guide A", "Guide B"] {
        g.app
            .document
            .create_path(
                name.into(),
                PathMode::Surface,
                path.points.clone(),
                false,
                0.,
            )
            .unwrap();
    }
    g.app.camera.pan = Vec2::new(210., 0.);
    g.app.camera.yaw = 0.;
    g.app.camera.pitch = 0.;
    g.app.camera.zoom = 0.6;
    g.app.ui.wire = false;
    g.app.dispatch(Command::OpenRetopology, &g.ctx);
    g.app.ui.projection.layout.target = 300;
    g.app.ui.projection.density_radius = 80.;
    g.app.ui.projection.density_brush_strength = 1.;
    g.save("native-controls");
    click_guide_label(&mut g, "Guide A");
    click_guide_label(&mut g, "Guide B");
    assert_eq!(g.app.ui.projection.flow_paths.len(), 2);
    let (rect, pixels) = g.frame(vec![]);
    assert!(
        pixels
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .filter(|(i, p)| {
                let x = (*i % g.size[0] as usize) as f32;
                let y = (*i / g.size[0] as usize) as f32;
                rect.contains(Pos2::new(x, y))
                    && x > rect.center().x
                    && p[0] > 235
                    && p[1] > 165
                    && p[1] < 205
                    && p[2] < 110
            })
            .count()
            > 100,
        "selected guides render on the model before Preview"
    );
    g.save("selected-guides-before-preview");
    let before = g.app.document.project();
    click_guide_label(&mut g, "More detail");
    assert_eq!(
        g.app.ui.projection.density_paint,
        Some(crate::sculpt::retopology::DensityPaint::More)
    );
    let rect = g.frame(vec![]).0;
    let point = rect.center() + g.app.camera.pan;
    g.stroke(point, point + Vec2::new(0., 20.));
    assert!(
        g.app
            .document
            .mesh()
            .retopology_detail()
            .iter()
            .any(|w| *w > 0.1)
    );
    assert_eq!(g.app.document.mesh().mask, before.mesh.mask);
    assert_eq!(g.app.document.mesh().vertices, before.mesh.vertices);
    g.save("native-density-more");
    let painted = g.app.document.project();
    g.app.dispatch(Command::Undo, &g.ctx);
    assert!(g.app.document.project() == before, "{}", g.app.ui.status);
    g.app.dispatch(Command::Redo, &g.ctx);
    assert!(g.app.document.project() == painted, "{}", g.app.ui.status);
    let held = point + Vec2::new(65., 0.);
    g.frame(vec![
        egui::Event::PointerMoved(held),
        primary_event(held, true),
    ]);
    g.frame(vec![egui::Event::PointerMoved(held + Vec2::new(0., 20.))]);
    assert!(g.app.document.project() != painted);
    g.app.dispatch(Command::Undo, &g.ctx);
    g.frame(vec![egui::Event::PointerMoved(held + Vec2::new(0., 40.))]);
    g.frame(vec![primary_event(held, false), egui::Event::PointerGone]);
    assert!(
        g.app.document.project() == painted,
        "Undo must latch until release"
    );
    click_guide_label(&mut g, "Less detail");
    g.stroke(point, point + Vec2::new(0., 20.));
    assert!(
        g.app
            .document
            .mesh()
            .retopology_detail()
            .iter()
            .any(|w| *w < -0.1)
    );
    g.save("native-density-less");
    let strength = g
        .app
        .document
        .mesh()
        .retopology_detail()
        .iter()
        .map(|v| v.abs())
        .sum::<f32>();
    click_guide_label(&mut g, "Erase");
    g.stroke(point, point + Vec2::new(0., 20.));
    assert!(
        g.app
            .document
            .mesh()
            .retopology_detail()
            .iter()
            .map(|v| v.abs())
            .sum::<f32>()
            < strength
    );
    g.save("native-density-automatic");
    click_guide_label(&mut g, "Inspect");
    click_guide_label(&mut g, "Preview layout");
    assert!(g.app.ui.projection.busy);
    click_guide_label(&mut g, "Cancel");
    assert!(!g.app.ui.projection.busy);
    assert!(g.app.projection.draft.is_none());
    assert_eq!(g.app.document.model_count(), 1);
    assert_eq!(g.app.document.mesh().vertices, before.mesh.vertices);
    g.app.dispatch(Command::OpenRetopology, &g.ctx);
    g.app.ui.projection.layout.target = 300;
    click_guide_label(&mut g, "Preview layout");
    super::projection::finish_projection(&mut g.app);
    assert!(
        g.app
            .ui
            .projection
            .report
            .as_ref()
            .is_some_and(|r| r.can_apply()),
        "{}",
        g.app.ui.status
    );
    g.save("native-preview");
    let painted = g.app.document.project();
    assert_eq!(
        g.app.ui.projection.layout.method,
        crate::sculpt::retopology::Method::IntegerGrid
    );
    assert!(g.app.ui.projection.layout.preserve_sharp);
    assert_eq!(g.app.ui.projection.layout.symmetry_axis, None);
    g.save("integer-grid-controls");
    click_guide_label(&mut g, "Protect sharp bends");
    assert!(!g.app.ui.projection.layout.preserve_sharp);
    assert!(g.app.projection.draft.is_none());
    assert!(g.app.ui.projection.report.is_none());
    assert!(g.app.document.project() == painted);
    click_guide_label(&mut g, "Preview layout");
    super::projection::finish_projection(&mut g.app);
    assert!(g.app.projection.draft.is_some(), "{}", g.app.ui.status);
    click_guide_label(&mut g, "Apply as new model");
    assert_eq!(g.app.document.model_count(), 2);
    g.app.document.mesh().validate_closed().unwrap();
    g.app.dispatch(Command::Undo, &g.ctx);
    assert!(g.app.document.project() == painted);
}

#[test]
#[ignore = "mesh fusion controls and visual review; requires Vulkan"]
fn local_fusion_controls_offscreen_review() {
    use crate::sculpt::{Geometry, Primitive, PrimitiveKind, Submodel, Vec3};
    let directory = std::env::var("CLAY_GUIDE_PREVIEW")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir().join("clay-local-fusion"));
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1200, 900]);
    g.interactive = true;
    let (fixture, _) = super::fusion::setup_fusion();
    g.app.document = fixture.document;
    g.app.camera.pitch = -0.7;
    g.app.camera.yaw = 0.45;
    g.app.camera.zoom = 0.65;
    g.app.camera.pan = Vec2::new(100., 0.);
    let before = g.app.document.geometry_snapshot();
    g.app.dispatch(Command::Action(Action::JoinMeshes), &g.ctx);
    super::fusion::finish_fusion(&mut g.app);
    g.save("01-open-ends-before");
    for (side, index) in [(0, 1), (1, 0)] {
        if side == 1 {
            click_guide_label(&mut g, "Second source");
        }
        let rect = g.frame(vec![]).0;
        let mesh = g.app.document.model(side).unwrap().mesh;
        let loops = crate::sculpt::fusion::boundaries(mesh).unwrap();
        let (right, up, view) = g.app.camera.basis();
        let p = loops[index]
            .vertices
            .iter()
            .map(|&i| mesh.vertices[i])
            .max_by(|a, b| a.dot(view).total_cmp(&b.dot(view)))
            .unwrap();
        let point = rect.center()
            + g.app.camera.pan
            + Vec2::new(p.dot(right), -p.dot(up)) * g.app.camera.scale_at(rect.size(), p);
        g.frame(vec![
            egui::Event::PointerMoved(point),
            primary_event(point, true),
        ]);
        g.frame(vec![primary_event(point, false)]);
        g.frame(vec![]);
        assert_eq!(g.app.ui.fusion.selected[side], Some(index));
    }
    click_guide_label(&mut g, "Preview join");
    super::fusion::finish_fusion(&mut g.app);
    assert!(g.app.ui.fusion.ready, "{}", g.app.ui.fusion.notice);
    assert_eq!(g.app.document.geometry_snapshot(), before);
    g.save("02-open-ends-preview");
    g.app.ui.wire = true;
    g.save("03-open-ends-wire");
    g.app.ui.wire = false;
    click_guide_label(&mut g, "Apply join");
    assert_eq!(g.app.document.model_count(), 3);
    assert!(!g.app.ui.fusion.open);
    g.app.dispatch(Command::Undo, &g.ctx);
    assert_eq!(g.app.document.geometry_snapshot(), before);
    g.app.dispatch(Command::Redo, &g.ctx);
    g.save("04-open-ends-applied");

    let mut a = Primitive::for_kind(PrimitiveKind::UvSphere).mesh().unwrap();
    let mut b = a.clone();
    for p in &mut a.vertices {
        *p = *p + Vec3(-0.3, 0., 0.);
    }
    for p in &mut b.vertices {
        *p = *p + Vec3(0.3, 0.03, 0.02);
    }
    let mut geometry = Geometry::new(a);
    geometry.submodels.push(Submodel {
        name: "Second sphere".into(),
        metadata: Default::default(),
        mesh: b,
        mesh_settings: Default::default(),
    });
    g.app.document.replace_geometry(geometry).unwrap();
    g.app.camera.pitch = 0.15;
    g.app.camera.yaw = 0.3;
    g.app.camera.zoom = 1.;
    g.app.dispatch(Command::OpenFusion, &g.ctx);
    super::fusion::finish_fusion(&mut g.app);
    click_guide_label(&mut g, "Intersections");
    click_guide_label(&mut g, "Preview join");
    super::fusion::finish_fusion(&mut g.app);
    assert!(g.app.ui.fusion.ready, "{}", g.app.ui.fusion.notice);
    g.save("05-intersection-preview");
    g.app.ui.wire = true;
    g.save("06-intersection-wire");
    click_guide_label(&mut g, "Apply join");
    g.app.document.mesh().validate_closed().unwrap();
    assert_eq!(g.app.document.model_count(), 3);
    g.app.ui.wire = false;
    g.save("07-intersection-applied");
    drop(g);
    let mut g = Guide::new(&directory, [640, 480]);
    g.interactive = true;
    let (fixture, _) = super::fusion::setup_fusion();
    g.app.document = fixture.document;
    g.app.dispatch(Command::OpenFusion, &g.ctx);
    super::fusion::finish_fusion(&mut g.app);
    g.save("08-small-window-controls");
    click_guide_label(&mut g, "Intersections");
    click_guide_label(&mut g, "Preview join");
    super::fusion::finish_fusion(&mut g.app);
    assert!(g.app.ui.fusion.notice_is_error);
    g.save("09-small-window-join-error");
    // The shared feedback panel has a heading and a separate diagnostic.
    // Both must fit above the actions without scrolling the settings body.
    let visible = |label: &str| {
        g.visible_text_positions
            .iter()
            .find(|(text, _)| text == label)
            .unwrap_or_else(|| panic!("The join feedback/control should be visible: {label}"))
            .1
    };
    let heading = visible("Operation failed");
    let notice = visible(&g.app.ui.fusion.notice);
    let preview = visible("Preview join");
    assert!(heading.y < notice.y && notice.y < preview.y && preview.y < 480.);
    click_guide_label(&mut g, "Cancel join");
    assert!(!g.app.ui.fusion.open);
}

#[test]
#[ignore = "reusable model control interaction and visual capture; requires Vulkan"]
fn reusable_models_offscreen_review() {
    use crate::{
        command::InstanceCommand as C,
        sculpt::{
            Geometry, Vec3,
            instances::*,
            paths::{PathMode, PathPoint},
        },
    };
    let directory = std::path::PathBuf::from(
        std::env::var("CLAY_GUIDE_PREVIEW").unwrap_or_else(|_| "/tmp/clay-reusable-models".into()),
    );
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1280, 900]);
    g.interactive = true;
    g.panel(Tool::Submodels, Dock::Right);
    let mut cube = Primitive::for_kind(PrimitiveKind::Cube);
    cube.divisions = [1; 3];
    let mut mesh = cube.mesh().unwrap();
    for p in &mut mesh.vertices {
        *p = *p * 0.12;
    }
    g.app
        .document
        .replace_geometry(Geometry::new(mesh))
        .unwrap();
    g.app
        .dispatch(Command::Instances(C::NewLegacyArray), &g.ctx);
    let mut set = g.app.ui.instances.editor.clone().unwrap();
    if let Layout::Array(a) = &mut set.layout {
        a.kind = ArrayKind::Radial;
        a.count = 12;
        a.radius = 1.15;
        a.center = Vec3::default();
    }
    g.app.ui.instances.editor = Some(set.clone());
    g.app
        .dispatch(Command::Instances(C::Preview(Box::new(set))), &g.ctx);
    g.save("01-array-preview");
    assert!(
        g.text_positions
            .iter()
            .any(|(s, _)| s == "Editing · Array #1 · 12 visible copies")
    );
    click_guide_label(&mut g, "Apply instances");
    assert!(
        !g.app.document.instance_preview_active(),
        "{}",
        g.app.ui.status
    );
    assert_eq!(g.app.document.instance_placements().unwrap().len(), 12);
    let mut hidden = g.app.document.instances().sets[0].clone();
    let mut adjustment = Adjustment::new(0);
    adjustment.visible = false;
    hidden.adjustments.push(adjustment);
    g.app.document.preview_instance_set(hidden).unwrap();
    g.app.document.apply_instance_preview().unwrap();
    assert_eq!(g.app.document.instance_placements().unwrap().len(), 11);
    click_guide_label(&mut g, "Copies");
    click_guide_label(&mut g, "Copy 1 (hidden)");
    assert_eq!(g.app.document.selected_instance, Some((1, 0)));
    click_guide_label(&mut g, "Edit selected copy…");
    g.frame(vec![]);
    assert!(
        g.text_positions
            .iter()
            .any(|(s, _)| s == "Editing · Array #1 · Copy 1 · Hidden")
    );
    reach_sidebar_control(&mut g, "Show this copy");
    click_guide_label(&mut g, "Show this copy");
    g.save("edit-one-placement");
    assert!(
        g.text_positions
            .iter()
            .any(|(s, _)| s == "Editing · Array #1 · Copy 1")
    );
    assert!(!g.text_positions.iter().any(|(s, _)| s == "Add layer"));
    reach_sidebar_control(&mut g, "Apply placement");
    click_guide_label(&mut g, "Apply placement");
    assert_eq!(g.app.document.instance_placements().unwrap().len(), 12);
    g.save("02-linked-array");
    assert!(
        g.text_positions
            .iter()
            .any(|(s, _)| s == "Selected · Array #1 · Copy 1")
    );
    click_guide_label(&mut g, "Edit selected copy…");
    g.frame(vec![]);
    let before = g.app.document.instance_placements().unwrap();
    let x = g
        .text_positions
        .iter()
        .find(|(s, _)| s.starts_with("X "))
        .unwrap()
        .1;
    let end = x - Vec2::new(16., 0.);
    g.frame(vec![egui::Event::PointerMoved(x), primary_event(x, true)]);
    g.frame(vec![egui::Event::PointerMoved(end)]);
    g.frame(vec![egui::Event::PointerMoved(end - Vec2::new(6., 0.))]);
    g.frame(vec![primary_event(end, false)]);
    let moved = g.app.document.instance_placements().unwrap();
    assert_ne!(
        moved[0], before[0],
        "Move X previews the selected placement"
    );
    assert_eq!(moved[1..], before[1..]);
    click_guide_label(&mut g, "Cancel preview");
    assert_eq!(g.app.document.instance_placements().unwrap(), before);
    click_guide_label(&mut g, "Edit array…");
    g.save("edit-whole-array");
    assert!(
        g.text_positions
            .iter()
            .any(|(s, _)| s == "Editing · Array #1 · 12 visible copies")
    );
    click_guide_label(&mut g, "Cancel preview");
    g.app.dispatch(Command::Instances(C::Remove(1)), &g.ctx);
    g.app
        .document
        .create_path(
            "Curved border".into(),
            PathMode::Free,
            vec![
                PathPoint {
                    position: Vec3(-1.1, -0.5, 0.),
                    normal: Vec3(0., 0., 1.),
                },
                PathPoint {
                    position: Vec3(-0.3, 0.7, 0.),
                    normal: Vec3(0., 0., 1.),
                },
                PathPoint {
                    position: Vec3(0.6, 0.6, 0.),
                    normal: Vec3(0., 0., 1.),
                },
                PathPoint {
                    position: Vec3(1.2, -0.3, 0.),
                    normal: Vec3(0., 0., 1.),
                },
            ],
            false,
            0.8,
        )
        .unwrap();
    g.app.dispatch(Command::Instances(C::NewPathParts), &g.ctx);
    g.save("03-path-preview");
    click_guide_label(&mut g, "Apply instances");
    assert!(!g.app.document.instance_preview_active());
    g.save("04-path-assembly");
    g.app.dispatch(Command::Instances(C::Remove(1)), &g.ctx);
    g.panel(Tool::Brush, Dock::Left);
    g.app
        .dispatch(Command::Instances(C::CreateBrush("Studs".into())), &g.ctx);
    g.app.dispatch(
        Command::Instances(C::Capture("Square stud".into(), Vec3(0., 0., -0.12), 0, 2)),
        &g.ctx,
    );
    let mut geometry = g.app.document.geometry_snapshot();
    geometry.mesh = crate::sculpt::Mesh::starting_sphere();
    g.app.document.replace_geometry(geometry).unwrap();
    g.app.ui.instances.brush.scale = 0.8;
    g.app.ui.instances.brush.spacing = 0.3;
    g.app
        .dispatch(Command::Instances(C::ChooseBrush(1)), &g.ctx);
    let (rect, _) = g.frame(vec![]);
    let before = g.app.document.history_counts().0;
    g.stroke(
        rect.center() - egui::vec2(150., 0.),
        rect.center() + egui::vec2(150., 0.),
    );
    assert_eq!(
        g.app.document.history_counts().0,
        before + 1,
        "{}",
        g.app.ui.status
    );
    assert!(g.app.document.instance_placements().unwrap().len() > 3);
    g.save("05-object-stroke");
    g.app.ui.select_brush(0, &g.app.document);
    g.frame(vec![]);
    g.app.document.undo();
    assert!(g.app.document.instances().sets.is_empty());
    g.app.document.redo();
    g.app.document.project().validate().unwrap();
}

#[test]
#[ignore = "manual reset-view capture; requires Vulkan and optionally CLAY_OBJ_REVIEW"]
fn reset_view_manual_capture() {
    let directory = std::path::PathBuf::from(
        std::env::var("CLAY_GUIDE_PREVIEW").unwrap_or_else(|_| "/tmp/clay-reset-view".into()),
    );
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1200, 900]);
    g.interactive = true;
    g.panel(Tool::Library, Dock::Left);
    let mut mesh = if let Ok(path) = std::env::var("CLAY_OBJ_REVIEW") {
        crate::persistence::load_obj(&path).unwrap()
    } else {
        let mut mesh = Primitive::for_kind(PrimitiveKind::UvSphere).mesh().unwrap();
        for point in &mut mesh.vertices {
            *point = *point * 4.;
        }
        mesh
    };
    // Exercise centering as well as fitting without modifying the source file.
    for point in &mut mesh.vertices {
        *point = *point + crate::sculpt::Vec3(2., -1., 0.);
    }
    g.app
        .document
        .replace_geometry(crate::sculpt::Geometry::new(mesh))
        .unwrap();
    g.save("before-reset");
    click_guide_label(&mut g, "Reset view");
    g.save("after-reset");
}

#[test]
#[ignore = "quad remesh/adaptive controls and visual review; requires Vulkan"]
fn quad_topology_controls_offscreen_review() {
    use crate::sculpt::{Brush, Dab, Geometry, Kind, Mesh, Topology, Vec3};
    let directory = std::env::var("CLAY_GUIDE_PREVIEW")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir().join("clay-quad-topology"));
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1200, 1000]);
    g.interactive = true;
    g.panel(Tool::Mesh, Dock::Right);
    g.app.ui.preferences.right_width = 350.;
    g.app.camera.yaw = 0.35;
    g.app.camera.pitch = -0.2;
    g.save("source");
    click_guide_label(&mut g, "Dynamic mesh");
    assert!(g.app.document.mesh_settings().dynamic);
    g.frame(vec![]);
    assert!(!g.text_positions.iter().any(|(text, _)| {
        [
            "Remesh after each stroke",
            "Surface nets",
            "Relaxed quads",
            "Voxel skin",
            "Project to original surface",
        ]
        .contains(&text.as_str())
    }));
    g.save("manual-remesh-controls");
    assert_eq!(
        g.app.document.mesh_settings().remesh_topology,
        Topology::Quads
    );
    g.app.dispatch(Command::SetRemeshResolution(24), &g.ctx);
    click_guide_label(&mut g, "Remesh now");
    finish_mesh_job(&mut g.app);
    assert_eq!(
        g.app.document.mesh().quads.len() * 2,
        g.app.document.mesh().triangles.len(),
        "{}",
        g.app.ui.status
    );
    let quad = g.app.document.geometry_snapshot();
    g.save("quad-remesh-solid");
    g.app.ui.wire = true;
    g.save("quad-remesh-wire");
    assert!(quad.mesh.polygons().iter().all(|p| p.vertices.len() == 4));
    g.app.dispatch(Command::ModelingMode(true), &g.ctx);
    g.app.dispatch(
        Command::ModelingComponent(crate::viewport::ComponentMode::Face),
        &g.ctx,
    );
    let center = g.frame(vec![]).0.center() + Vec2::new(11., 7.);
    g.frame(vec![
        egui::Event::PointerMoved(center),
        primary_event(center, true),
    ]);
    g.frame(vec![primary_event(center, false), egui::Event::PointerGone]);
    let selected = g.app.viewport.modeling.selected_faces();
    assert!(!selected.is_empty());
    assert!(
        selected
            .iter()
            .all(|&f| g.app.document.mesh().polygons()[f].vertices.len() == 4)
    );
    g.save("quad-remesh-face-selection");
    g.app.dispatch(Command::ModelingMode(false), &g.ctx);
    assert_eq!(
        g.app.document.mesh_settings().quad_remesh_algorithm,
        crate::sculpt::QuadRemeshAlgorithm::Fast
    );
    g.save("fast-quad-controls");
    let before_algorithm = g.app.document.geometry_snapshot();
    click_guide_label(&mut g, "Optimized quads");
    assert_eq!(
        g.app.document.mesh_settings().quad_remesh_algorithm,
        crate::sculpt::QuadRemeshAlgorithm::Optimized
    );
    let optimized_settings = g.app.document.geometry_snapshot();
    g.app.dispatch(Command::Undo, &g.ctx);
    assert_eq!(g.app.document.geometry_snapshot(), before_algorithm);
    g.app.dispatch(Command::Redo, &g.ctx);
    assert_eq!(g.app.document.geometry_snapshot(), optimized_settings);
    let saved = serde_json::to_vec(&g.app.document.project()).unwrap();
    g.app
        .document
        .replace_project(
            serde_json::from_slice(&saved).unwrap(),
            "optimized-quads.clay",
        )
        .unwrap();
    assert_eq!(g.app.document.geometry_snapshot(), optimized_settings);
    g.save("optimized-quad-controls");
    click_guide_label(&mut g, "Remesh now");
    finish_mesh_job_with_timeout(&mut g.app, std::time::Duration::from_secs(60));
    g.app.document.mesh().require_adaptive_quads().unwrap();
    g.app.dispatch(Command::Undo, &g.ctx);
    assert_eq!(g.app.document.geometry_snapshot(), optimized_settings);
    click_guide_label(&mut g, "Fast quads");
    assert_eq!(
        g.app.document.mesh_settings().quad_remesh_algorithm,
        crate::sculpt::QuadRemeshAlgorithm::Fast
    );
    click_guide_label(&mut g, "Triangles");
    assert_eq!(
        g.app.document.mesh_settings().remesh_topology,
        Topology::Triangles
    );
    let before = g.app.document.geometry_snapshot();
    click_guide_label(&mut g, "Remesh now");
    finish_mesh_job(&mut g.app);
    assert!(g.app.document.mesh().quads.is_empty());
    g.save("triangle-remesh-wire");
    g.app.dispatch(Command::Undo, &g.ctx);
    assert_eq!(g.app.document.geometry_snapshot(), before);
    g.app.dispatch(Command::Redo, &g.ctx);
    assert!(g.app.document.mesh().quads.is_empty());
    // Exercise the explicit unsupported-input path without modifying geometry.
    click_guide_label(&mut g, "Adaptive sculpt");
    let before = g.app.document.geometry_snapshot();
    click_guide_label(&mut g, "Quads");
    assert_eq!(g.app.document.geometry_snapshot(), before);
    assert!(g.app.ui.status.contains("all-quad"));

    let mut mesh = Mesh::sphere();
    for (p, w) in mesh.vertices.iter().zip(&mut mesh.mask) {
        if p.0 < -0.1 {
            *w = 0.5;
        }
    }
    g.app
        .document
        .replace_geometry(Geometry::new(mesh))
        .unwrap();
    click_guide_label(&mut g, "Adaptive sculpt");
    click_guide_label(&mut g, "Quads");
    click_guide_label(&mut g, "Adapt only unmasked areas");
    assert!(g.app.document.mesh_settings().adaptive.unmasked_only);
    assert_eq!(
        g.app.document.mesh_settings().adaptive.topology,
        Topology::Quads
    );
    let before = g.app.document.geometry_snapshot();
    let mut settings = before.settings.adaptive.clone();
    settings.detail = 3.;
    settings.simplify = false;
    g.app.document.set_adaptive(settings).unwrap();
    let mut brush = Brush::new(Kind::Clay);
    brush.radius = 100.;
    brush.strength = 0.2;
    let (right, up, view) = g.app.camera.basis();
    for i in 0..12 {
        let x = 0.05 + (i as f32) * 0.035;
        let center = right * x + view * (1. - x * x).sqrt();
        g.app.document.begin_sculpt_frame();
        g.app.document.apply_dab(
            &brush,
            Dab {
                center,
                normal: center.norm(),
                right,
                up,
                radius: 0.35,
                pressure: 1.,
                delta: Vec3::default(),
                invert: false,
            },
        );
    }
    g.app.document.end_stroke();
    assert!(g.app.document.mesh().vertices.len() > before.mesh.vertices.len());
    assert_eq!(
        g.app.document.mesh().quads.len() * 2,
        g.app.document.mesh().triangles.len()
    );
    g.app.document.mesh().validate_closed().unwrap();
    g.save("adaptive-quads-mask-wire");
    g.app.ui.wire = false;
    g.save("adaptive-quads-mask-solid");
    let after = g.app.document.geometry_snapshot();
    g.app.dispatch(Command::Undo, &g.ctx);
    assert_eq!(g.app.document.mesh(), &before.mesh);
    g.app.dispatch(Command::Redo, &g.ctx);
    assert_eq!(g.app.document.geometry_snapshot(), after);
    let saved = serde_json::to_vec(&g.app.document.project()).unwrap();
    std::fs::write(directory.join("adaptive-quads.clay"), &saved).unwrap();
    let project = serde_json::from_slice(&saved).unwrap();
    g.app
        .document
        .replace_project(project, "adaptive-quads.clay")
        .unwrap();
    assert_eq!(g.app.document.geometry_snapshot(), after);
}

#[test]
#[ignore = "renders and resizes brush sidebars; requires Vulkan"]
fn brush_sidebar_resize_offscreen_review() {
    let directory = std::env::temp_dir().join("clay-brush-sidebar-resize");
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1200, 900]);
    g.interactive = true;
    g.panel(Tool::Library, Dock::Left);
    g.app.ui.preferences.left_width = 600.;
    let menu = g
        .app
        .ui
        .preferences
        .menus
        .iter_mut()
        .find(|m| m.items.iter().any(|i| i.action == Some(Action::BrushSize)))
        .unwrap();
    menu.columns = 4;
    menu.placement = crate::preferences::Placement::LeftPanel;
    menu.expanded = true;
    let menu_id = menu.id;
    g.app
        .ui
        .preferences
        .sidebar_order
        .insert(0, crate::preferences::SidebarSection::Custom(menu_id));
    g.save("wide-before-resize");
    assert!(
        g.app.ui.preferences.left_width <= 601.,
        "content expanded beyond the painted sidebar: {}",
        g.app.ui.preferences.left_width
    );
    for width in [340., 220., 180., 500.] {
        let start = Pos2::new(g.app.ui.preferences.left_width - 1., 450.);
        let end = Pos2::new(width, 450.);
        g.frame(vec![
            egui::Event::PointerMoved(start),
            primary_event(start, true),
        ]);
        g.frame(vec![egui::Event::PointerMoved(end)]);
        g.frame(vec![primary_event(end, false)]);
        g.save(&format!("width-{width}"));
        assert!(
            (g.app.ui.preferences.left_width - width).abs() <= 2.,
            "sidebar should follow resize to {width}, got {}",
            g.app.ui.preferences.left_width
        );
        for label in ["Size", "Inner radius", "Strength", "Freehand"] {
            let pos = g
                .text_positions
                .iter()
                .find_map(|(text, pos)| (text == label).then_some(*pos))
                .unwrap_or_else(|| panic!("missing {label}"));
            assert!(
                pos.x < width - 6.,
                "{label} clipped outside sidebar: {pos:?}"
            );
        }
    }
}

#[test]
#[ignore = "visibility selection visual review; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn visibility_selection_offscreen_review() {
    use crate::preferences::{VisibilitySettings, VisibilityShape};
    let directory = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1000, 850]);
    g.interactive = true;
    g.app.ui.preferences.visibility_selection = VisibilitySettings {
        shape: VisibilityShape::Line,
        hide: true,
        flip: false,
    };
    g.app.dispatch(
        Command::SelectTool(Some(g.app.ui.preferences.visibility_selection.tool())),
        &g.ctx,
    );
    let rect = g.frame(vec![]).0;
    let start = Pos2::new(rect.center().x, rect.top() + 50.);
    let end = Pos2::new(rect.center().x + 60., rect.bottom() - 40.);
    g.frame(vec![
        egui::Event::PointerMoved(start),
        primary_event(start, true),
    ]);
    g.frame(vec![egui::Event::PointerMoved(end)]);
    g.save("visibility-line-preview");
    g.frame(vec![primary_event(end, false)]);
    assert!(g.app.document.mesh().hidden_face_count() > 0);
    g.save("visibility-line-result");
    g.app.document.show_all_faces().unwrap();
    g.app.ui.preferences.visibility_selection.shape = VisibilityShape::Path;
    g.app.dispatch(
        Command::SelectTool(Some(g.app.ui.preferences.visibility_selection.tool())),
        &g.ctx,
    );
    g.frame(vec![]);
    for pos in [
        Pos2::new(380., 350.),
        Pos2::new(620., 350.),
        Pos2::new(680., 620.),
        Pos2::new(350., 650.),
    ] {
        g.frame(vec![
            egui::Event::PointerMoved(pos),
            primary_event(pos, true),
        ]);
        g.frame(vec![primary_event(pos, false)]);
    }
    g.save("visibility-path-preview");
    g.app
        .dispatch(Command::Action(Action::ApplyVisibilityPath), &g.ctx);
    g.frame(vec![]);
    assert!(g.app.document.mesh().hidden_face_count() > 0);
    g.save("visibility-path-result");
    g.app.viewport.destroy_renderer();
    for size in [[1000, 850], [640, 480]] {
        let mut g = Guide::new(&directory, size);
        g.app
            .dispatch(Command::Action(Action::SelectVisibilityLine), &g.ctx);
        g.frame(vec![]);
        g.app
            .dispatch(Command::Action(Action::MaskVisibilityMenu), &g.ctx);
        g.app.ui.viewport_menu.position = Some(Pos2::new(size[0] as f32 - 5., size[1] as f32 - 5.));
        g.save(&format!("visibility-menu-{}", size[0]));
        assert!(g.text_positions.iter().any(|(t, _)| t == "Closed path"));
        assert!(
            g.text_positions
                .iter()
                .any(|(t, _)| t == "Flip side / region")
        );
        g.app.viewport.destroy_renderer();
    }
}

#[test]
#[ignore = "Flatten stroke visual review; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn flatten_stroke_offscreen_review() {
    use crate::sculpt::{Geometry, Kind};
    let directory = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1000, 900]);
    let mut cube = Primitive::for_kind(PrimitiveKind::Cube);
    cube.divisions = [40, 40, 2];
    let mut mesh = cube.mesh().unwrap();
    for p in &mut mesh.vertices {
        if p.2 > 0.9 && p.0.abs() < 0.95 && p.1.abs() < 0.95 {
            p.2 += 0.055 * (p.0 * 16.).cos() * (p.1 * 16.).cos();
        }
    }
    g.app
        .document
        .replace_geometry(Geometry::new(mesh))
        .unwrap();
    g.app.ui.selected = g
        .app
        .document
        .brushes()
        .iter()
        .position(|b| b.kind == Kind::Flatten)
        .unwrap();
    let mut brush = g.app.document.brushes()[g.app.ui.selected].clone();
    brush.radius = 170.;
    brush.strength = 0.4;
    brush.spacing = 0.12;
    g.app
        .document
        .update_brush(g.app.ui.selected, brush)
        .unwrap();
    g.panel(Tool::Brush, Dock::Right);
    g.app.camera.yaw = 0.35;
    g.app.camera.pitch = -0.25;
    g.save("flatten-before");
    let before = g.app.document.geometry_snapshot();
    let history = g.app.document.history_counts();
    g.app.camera.yaw = 0.;
    g.app.camera.pitch = 0.;
    let (rect, _) = g.frame(vec![]);
    let start = rect.center();
    g.frame(vec![
        egui::Event::PointerMoved(start),
        primary_event(start, true),
    ]);
    let mut end = start;
    for step in 1..=72 {
        end = start + Vec2::new(90. * (step as f32 * std::f32::consts::PI / 12.).sin(), 0.);
        g.frame(vec![egui::Event::PointerMoved(end)]);
    }
    g.frame(vec![primary_event(end, false), egui::Event::PointerGone]);
    let after = g.app.document.geometry_snapshot();
    assert_ne!(before, after);
    after.mesh.validate_closed().unwrap();
    assert_eq!(g.app.document.history_counts().0, history.0 + 1);
    g.app.camera.yaw = 0.35;
    g.app.camera.pitch = -0.25;
    g.save("flatten-after");
    g.app.document.undo();
    assert_eq!(g.app.document.geometry_snapshot(), before);
    g.app.document.redo();
    assert_eq!(g.app.document.geometry_snapshot(), after);
    g.app.viewport.destroy_renderer();
}

#[test]
#[ignore = "renders adaptive Reactor rings drag stamp; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn reactor_ring_stamp_offscreen_review() {
    let directory = std::path::PathBuf::from(
        std::env::var("CLAY_GUIDE_PREVIEW").expect("Set CLAY_GUIDE_PREVIEW"),
    );
    std::fs::create_dir_all(&directory).unwrap();
    for (name, offset, radius, rotation, subtract, surface_cursor) in [
        (
            "reactor-original",
            Vec2::new(-0.0591254, -0.07994466),
            298.28677,
            59.30068_f32,
            false,
            false,
        ),
        (
            "reactor-latest",
            Vec2::new(-0.18910993, -0.22439388),
            252.10057,
            55.801712_f32,
            false,
            false,
        ),
        (
            "reactor-subtract",
            Vec2::new(-0.18910993, -0.22439388),
            252.10057,
            55.801712_f32,
            true,
            false,
        ),
        (
            "reactor-surface",
            Vec2::new(-0.18910993, -0.22439388),
            252.10057,
            55.801712_f32,
            false,
            true,
        ),
    ] {
        let mut g = Guide::new(&directory, [1000, 1000]);
        g.toolbar = false;
        g.app.camera.zoom = 0.875;
        g.app
            .document
            .set_symmetry(Symmetry {
                enabled: false,
                ..Default::default()
            })
            .unwrap();
        g.app
            .document
            .set_adaptive(AdaptiveSettings {
                enabled: true,
                ..Default::default()
            })
            .unwrap();
        let mut brush = g.app.document.brushes()[0].clone();
        brush.stroke_mode = crate::sculpt::StrokeMode::DragRect;
        brush.subtract = subtract;
        brush.surface_cursor = surface_cursor;
        brush.alpha = crate::sculpt::alpha::builtins()
            .iter()
            .find(|a| a.name == "Reactor rings")
            .unwrap()
            .image
            .clone();
        g.app.document.update_brush(0, brush).unwrap();
        let before = g.app.document.geometry_snapshot();
        let (rect, _) = g.frame(vec![]);
        let scale = rect.width().min(rect.height()) * 0.35 * g.app.camera.zoom;
        let start = rect.center() + offset * scale;
        let angle = rotation.to_radians();
        let end = start + Vec2::new(angle.cos(), angle.sin()) * radius;
        g.frame(vec![
            egui::Event::PointerMoved(start),
            primary_event(start, true),
        ]);
        g.frame(vec![egui::Event::PointerMoved(end)]);
        g.save(&format!("{name}-moving"));
        if std::env::var_os("CLAY_GUIDE_MOVING_ONLY").is_some() {
            continue;
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while g.app.viewport.stamp_preview_pending() {
            assert!(
                std::time::Instant::now() < deadline,
                "stamp preview did not finish"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
            g.frame(vec![]);
        }
        g.save(&format!("{name}-preview"));
        assert_eq!(g.app.document.geometry_snapshot(), before);
        g.frame(vec![primary_event(end, false), egui::Event::PointerGone]);
        assert!(g.app.document.mesh().vertices.len() > 10_000);
        assert_ne!(
            &g.app.document.mesh().vertices[..before.mesh.vertices.len()],
            &before.mesh.vertices,
            "release must apply relief, not only refine the surface"
        );
        g.app.document.mesh().validate_closed().unwrap();
        g.save(&format!("{name}-committed"));
        g.app.camera.pitch = -0.35;
        g.save(&format!("{name}-angled"));
        let after = g.app.document.geometry_snapshot();
        g.app.document.undo();
        assert_eq!(g.app.document.geometry_snapshot(), before);
        g.app.document.redo();
        assert_eq!(g.app.document.geometry_snapshot(), after);
    }
}

#[test]
#[ignore = "local project review; requires Vulkan, CLAY_REVIEW_PROJECT and CLAY_GUIDE_PREVIEW"]
fn project_file_offscreen_review() {
    let path = std::env::var("CLAY_REVIEW_PROJECT").expect("Set CLAY_REVIEW_PROJECT");
    let directory = std::path::PathBuf::from(
        std::env::var("CLAY_GUIDE_PREVIEW").expect("Set CLAY_GUIDE_PREVIEW"),
    );
    std::fs::create_dir_all(&directory).unwrap();
    let project = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    let mut g = Guide::new(&directory, [1000, 1000]);
    g.toolbar = false;
    g.app.document.replace_project(project, &path).unwrap();
    if let Ok(manifest) = std::env::var("CLAY_REVIEW_MANIFEST") {
        let manifest: serde_json::Value =
            serde_json::from_slice(&std::fs::read(manifest).unwrap()).unwrap();
        let view = &manifest["current_settings"]["view_input"];
        g.app.ui.wire = view["wireframe"].as_bool().unwrap_or(false);
        g.app.ui.flat_shading = view["flat_shading"].as_bool().unwrap_or(false);
        g.app.ui.show_polygroups = view["show_polygroups"].as_bool().unwrap_or(false);
        let camera = &view["camera"];
        let value = |key: &str| camera[key].as_f64().unwrap() as f32;
        g.app.camera.yaw = value("yaw");
        g.app.camera.pitch = value("pitch");
        g.app.camera.zoom = value("zoom");
        g.app.camera.pan = Vec2::new(
            camera["pan"][0].as_f64().unwrap() as f32,
            camera["pan"][1].as_f64().unwrap() as f32,
        );
        g.app.camera.perspective = camera["perspective"].as_bool().unwrap();
        g.app.camera.field_of_view = value("field_of_view");
        g.app.camera.perspective_radius = value("perspective_radius");
    }
    if let Ok(zoom) = std::env::var("CLAY_REVIEW_ZOOM") {
        g.app.camera.zoom = zoom.parse().expect("CLAY_REVIEW_ZOOM must be a number");
    }
    if let Ok(pan) = std::env::var("CLAY_REVIEW_PAN") {
        let pan: Vec<f32> = pan
            .split(',')
            .map(|value| value.parse().expect("Invalid review pan"))
            .collect();
        assert_eq!(pan.len(), 2, "Review pan must be x,y");
        g.app.camera.pan = Vec2::new(pan[0], pan[1]);
    }
    g.save("project-review");
    g.app.ui.wire = false;
    g.save("project-shaded");
    if let Ok(center) = std::env::var("CLAY_REVIEW_SMOOTH_CENTER") {
        use crate::sculpt::{Brush, Dab, Kind, Mesh, Vec3};
        let components = |mesh: &Mesh| {
            let mut edges = std::collections::HashMap::<(usize, usize), Vec<usize>>::new();
            for (fi, &[a, b, c]) in mesh.triangles.iter().enumerate() {
                for (a, b) in [(a, b), (b, c), (c, a)] {
                    edges.entry((a.min(b), a.max(b))).or_default().push(fi);
                }
            }
            let mut neighbors = vec![Vec::new(); mesh.triangles.len()];
            for faces in edges.values() {
                for &a in faces {
                    neighbors[a].extend(faces.iter().copied().filter(|&b| b != a));
                }
            }
            let mut seen = vec![false; neighbors.len()];
            let mut count = 0;
            for root in 0..seen.len() {
                if seen[root] {
                    continue;
                }
                count += 1;
                seen[root] = true;
                let mut pending = vec![root];
                while let Some(face) = pending.pop() {
                    for &next in &neighbors[face] {
                        if !seen[next] {
                            seen[next] = true;
                            pending.push(next);
                        }
                    }
                }
            }
            count
        };
        let center: Vec<f32> = center
            .split(',')
            .map(|value| value.parse().expect("Invalid Smooth review center"))
            .collect();
        assert_eq!(center.len(), 3, "Smooth review center must be x,y,z");
        let repeats = std::env::var("CLAY_REVIEW_SMOOTH_REPEATS").map_or(1, |value| {
            value.parse().expect("Invalid Smooth review repeats")
        });
        let before = g.app.document.geometry_snapshot();
        let mut brush = Brush::new(Kind::Smooth);
        brush.radius = 60.;
        for stroke in 0..repeats {
            let started = std::time::Instant::now();
            g.app.document.apply_dab(
                &brush,
                Dab {
                    center: Vec3(center[0], center[1], center[2]),
                    normal: Vec3(0., 0., 1.),
                    right: Vec3(1., 0., 0.),
                    up: Vec3(0., 1., 0.),
                    radius: 0.5,
                    pressure: 1.,
                    delta: Vec3::default(),
                    invert: false,
                },
            );
            g.app.document.end_stroke();
            eprintln!(
                "Adaptive Smooth review stroke {}/{}: {:?}",
                stroke + 1,
                repeats,
                started.elapsed()
            );
        }
        let after = g.app.document.geometry_snapshot();
        eprintln!(
            "Adaptive Smooth review: {} -> {} vertices; closed: {:?}",
            before.mesh.vertices.len(),
            after.mesh.vertices.len(),
            after.mesh.validate_closed()
        );
        eprintln!(
            "Adaptive Smooth review: {} -> {} edge-connected components",
            components(&before.mesh),
            components(&after.mesh)
        );
        after.mesh.validate_closed().unwrap();
        if let Ok(expected) = std::env::var("CLAY_REVIEW_EXPECT_COMPONENTS") {
            assert_eq!(components(&after.mesh), expected.parse::<usize>().unwrap());
        }
        g.save("project-adaptive-smooth-topology");
    }
}

#[test]
#[ignore = "renders Polish cleanup; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn polish_brush_offscreen_review() {
    use crate::sculpt::{Brush, Dab, Geometry, Kind, Vec3};
    let directory = std::env::var("CLAY_GUIDE_PREVIEW").expect("Set CLAY_GUIDE_PREVIEW");
    let directory = std::path::Path::new(&directory);
    std::fs::create_dir_all(directory).unwrap();
    let mut g = Guide::new(directory, [1200, 900]);
    g.panel(Tool::Brush, Dock::Right);
    g.panel(Tool::Library, Dock::Left);
    let mut primitive = Primitive::for_kind(PrimitiveKind::Cube);
    primitive.divisions = [40, 40, 2];
    let mut mesh = primitive.mesh().unwrap();
    for p in &mut mesh.vertices {
        if p.2 > 0.9 && p.0.abs() < 0.95 && p.1.abs() < 0.95 {
            p.2 += 0.035 * (p.0 * 20.).cos() * (p.1 * 20.).cos();
        }
    }
    g.app
        .document
        .replace_geometry(Geometry::new(mesh))
        .unwrap();
    g.app.ui.selected = g
        .app
        .document
        .brushes()
        .iter()
        .position(|b| b.kind == Kind::Polish)
        .unwrap();
    g.app.camera.yaw = 0.35;
    g.app.camera.pitch = -0.2;
    g.app.camera.zoom = 0.7;
    g.save("polish-before");
    let before = g.app.document.geometry_snapshot();
    for _ in 0..20 {
        g.app.document.apply_dab(
            &Brush::new(Kind::Polish),
            Dab {
                center: Vec3(0., 0., 1.),
                normal: Vec3(0., 0., 1.),
                right: Vec3(1., 0., 0.),
                up: Vec3(0., 1., 0.),
                radius: 1.8,
                pressure: 1.,
                delta: Vec3::default(),
                invert: false,
            },
        );
    }
    g.app.document.end_stroke();
    g.app.document.mesh().validate_closed().unwrap();
    assert_ne!(g.app.document.geometry_snapshot(), before);
    g.save("polish-after");
    g.app.document.undo();
    assert_eq!(g.app.document.geometry_snapshot(), before);
}

#[test]
#[ignore = "smooth/decimate review; requires Vulkan, CLAY_GUIDE_PREVIEW; optional CLAY_REVIEW_PROJECT"]
fn smooth_decimate_offscreen_review() {
    use crate::sculpt::{Brush, Dab, Geometry, Kind, Mesh, Vec3};
    let directory = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1000, 1000]);
    g.toolbar = false;
    let exported = std::env::var("CLAY_REVIEW_PROJECT").ok();
    if let Some(path) = &exported {
        g.app
            .document
            .replace_project(
                serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap(),
                path,
            )
            .unwrap();
        g.app.camera.yaw = 0.184723;
        g.app.camera.pitch = 2.6622775;
        if let Ok(manifest) = std::env::var("CLAY_REVIEW_MANIFEST") {
            let manifest: serde_json::Value =
                serde_json::from_slice(&std::fs::read(manifest).unwrap()).unwrap();
            let view = &manifest["current_settings"]["view_input"];
            g.app.ui.wire = view["wireframe"].as_bool().unwrap_or(false);
            g.app.ui.flat_shading = view["flat_shading"].as_bool().unwrap_or(false);
            g.app.ui.show_polygroups = view["show_polygroups"].as_bool().unwrap_or(false);
            let camera = &view["camera"];
            g.app.camera.yaw = camera["yaw"].as_f64().unwrap() as f32;
            g.app.camera.pitch = camera["pitch"].as_f64().unwrap() as f32;
        }
    } else {
        let mut mesh = Mesh::sphere().subdivide().unwrap();
        let pull = Brush::new(Kind::Snake);
        let mut d = Dab {
            center: Vec3(0., 0., 1.),
            normal: Vec3(0., 0., 1.),
            right: Vec3(1., 0., 0.),
            up: Vec3(0., 1., 0.),
            radius: 0.4,
            pressure: 1.,
            delta: Vec3(0., 0., 0.012),
            invert: false,
        };
        for _ in 0..12 {
            mesh.stamp(&pull, d);
            d.center = d.center + pull.snake_motion(d);
        }
        g.app
            .document
            .replace_geometry(Geometry::new(mesh))
            .unwrap();
        g.app.camera.yaw = 0.45;
        g.app.camera.pitch = -0.25;
    }
    if let Ok(zoom) = std::env::var("CLAY_REVIEW_ZOOM") {
        g.app.camera.zoom = zoom.parse().expect("CLAY_REVIEW_ZOOM must be a number");
    }
    let mut settings = g.app.document.mesh_settings().adaptive.clone();
    settings.enabled = true;
    g.app.document.set_adaptive(settings).unwrap();
    let before = g.app.document.geometry_snapshot();
    g.save("cleanup-before");
    let (right, up, view) = g.app.camera.basis();
    let sweep: [f32; 3] =
        std::env::var("CLAY_REVIEW_SWEEP").map_or([-0.52, -0.25, 0.35], |value| {
            value
                .split(',')
                .map(|v| v.parse().unwrap())
                .collect::<Vec<_>>()
                .try_into()
                .expect("CLAY_REVIEW_SWEEP needs x,y_start,y_end")
        });
    let review_center = std::env::var("CLAY_REVIEW_CENTER").ok().map(|value| {
        let values: Vec<_> = value
            .split(',')
            .map(|v| v.parse::<f32>().unwrap())
            .collect();
        Vec3(values[0], values[1], values[2])
    });
    let review_normals = review_center
        .as_ref()
        .map(|_| g.app.document.mesh().normals());
    let review_radius = std::env::var("CLAY_REVIEW_RADIUS")
        .map_or(0.18, |value| value.parse().expect("invalid review radius"));
    let dabs: Vec<_> = (0..36)
        .map(|i| {
            let (center, normal, radius, right, up) = if let Some(center) = review_center {
                let (index, _) = g
                    .app
                    .document
                    .mesh()
                    .vertices
                    .iter()
                    .enumerate()
                    .map(|(i, p)| (i, (*p - center).len()))
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .unwrap();
                let normal = review_normals.as_ref().unwrap()[index];
                let axis = if normal.2.abs() < 0.9 {
                    Vec3(0., 0., 1.)
                } else {
                    Vec3(0., 1., 0.)
                };
                let right = axis.cross(normal).norm();
                let up = normal.cross(right).norm();
                (center, normal, review_radius, right, up)
            } else if exported.is_some() {
                let x = sweep[0];
                let y = sweep[1] + (i % 12) as f32 / 11. * (sweep[2] - sweep[1]);
                let p = right * x + up * y + view * (1. - x * x - y * y).sqrt();
                (p, view, 0.24, right, up)
            } else {
                (Vec3(0., 0., 1.), Vec3(0., 0., 1.), 0.65, right, up)
            };
            Dab {
                center,
                normal,
                radius,
                right,
                up,
                pressure: 1.,
                delta: Vec3::default(),
                invert: false,
            }
        })
        .collect();
    let opposed = |mesh: &Mesh| {
        let mut edges = std::collections::HashMap::new();
        let mut count = 0;
        for &[a, b, c] in &mesh.triangles {
            let normal = (mesh.vertices[b] - mesh.vertices[a])
                .cross(mesh.vertices[c] - mesh.vertices[a])
                .norm();
            for (a, b) in [(a, b), (b, c), (c, a)] {
                if let Some(other) = edges.insert((a.min(b), a.max(b)), normal) {
                    count += usize::from(normal.dot(other) < -1e-5);
                }
            }
        }
        count
    };
    let mut previous_folds = opposed(g.app.document.mesh());
    let mut decimate_changed_geometry = false;
    let quality = |[a, b, c]: [Vec3; 3]| {
        let ab = b - a;
        let ac = c - a;
        let bc = c - b;
        2. * 3f32.sqrt() * ab.cross(ac).len() / (ab.dot(ab) + ac.dot(ac) + bc.dot(bc))
    };
    let before_quality: Vec<_> = before
        .mesh
        .triangles
        .iter()
        .map(|t| quality(t.map(|i| before.mesh.vertices[i])))
        .collect();
    for kind in [Kind::Smooth, Kind::Decimate] {
        let before_operation = g.app.document.geometry_snapshot();
        let mut brush = Brush::new(kind);
        brush.radius = if exported.is_some() { 84. } else { 100. };
        if let Ok(strength) = std::env::var("CLAY_REVIEW_STRENGTH") {
            brush.strength = strength.parse().unwrap();
        }
        let start = std::time::Instant::now();
        for &dab in &dabs {
            g.app.document.begin_sculpt_frame();
            g.app.document.apply_dab(&brush, dab);
        }
        g.app.document.end_stroke();
        eprintln!(
            "{kind:?}: 36 dabs in {:?}, {} vertices",
            start.elapsed(),
            g.app.document.mesh().vertices.len()
        );
        let name = if kind == Kind::Smooth {
            "cleanup-smoothed"
        } else {
            "cleanup-decimated"
        };
        g.save(name);
        std::fs::write(
            directory.join(format!("{name}.clay")),
            serde_json::to_vec(&g.app.document.project()).unwrap(),
        )
        .unwrap();
        g.app.document.mesh().validate_closed().unwrap();
        if kind == Kind::Decimate {
            decimate_changed_geometry = g.app.document.geometry_snapshot() != before_operation;
        }
        let folds = opposed(g.app.document.mesh());
        eprintln!("{kind:?}: opposed neighbors {previous_folds} -> {folds}");
        assert!(
            folds <= previous_folds,
            "cleanup must not introduce extra opposing face pairs"
        );
        previous_folds = folds;
        if kind == Kind::Smooth {
            assert!(g.app.document.mesh().triangles.len() <= before.mesh.triangles.len());
            assert!(g.app.document.mesh().vertices.len() <= before.mesh.vertices.len());
            assert_ne!(g.app.document.mesh().vertices, before.mesh.vertices);
            if exported.is_none() {
                assert!(g.app.document.mesh().vertices.len() < before.mesh.vertices.len());
            }
            if g.app.document.mesh().triangles == before.mesh.triangles {
                for (t, q) in g.app.document.mesh().triangles.iter().zip(&before_quality) {
                    assert!(
                        quality(t.map(|i| g.app.document.mesh().vertices[i]))
                            >= q.min(0.02) * 0.999,
                        "Smooth must respect the collapse floor and protect existing degeneracies"
                    );
                }
            }
        } else {
            assert!(g.app.document.mesh().vertices.len() <= before.mesh.vertices.len());
            if exported.is_none() {
                assert!(g.app.document.mesh().vertices.len() < before.mesh.vertices.len());
            }
        }
    }
    if decimate_changed_geometry {
        g.app.document.undo();
    }
    g.app.document.undo();
    assert_eq!(g.app.document.geometry_snapshot(), before);
    // Inspect the actual controls, including a legacy project's missing preset.
    g.panel(Tool::Mesh, Dock::Right);
    g.panel(Tool::Brush, Dock::Left);
    g.interactive = true;
    g.save("cleanup-controls");
    click_guide_label(&mut g, "Decimate brush");
    assert_eq!(
        g.app.document.brushes()[g.app.ui.selected].kind,
        Kind::Decimate
    );
    g.save("cleanup-decimate-controls");
}
impl Guide {
    fn new(directory: &std::path::Path, size: [i32; 2]) -> Self {
        let mut capture = UiCapture::new(size);
        let mut app = App::default();
        app.viewport.initialize_renderer(&capture.state).unwrap();
        for panel in &mut app.ui.preferences.panels {
            panel.dock = Dock::Hidden;
        }
        let ctx = egui::Context::default();
        ctx.style_mut(|style| style.animation_time = 0.);
        // Install the app's theme even for panel-only captures.
        let output = ctx.run(Default::default(), |ctx| {
            let _ = app.ui.toolbar(ctx, &app.document, &app.camera);
        });
        capture.render(&ctx, output);
        Self {
            app,
            ctx,
            capture,
            size,
            time: 0.,
            toolbar: true,
            viewport: true,
            interactive: false,
            modifiers: egui::Modifiers::NONE,
            directory: directory.into(),
            text_positions: Vec::new(),
            visible_text_positions: Vec::new(),
        }
    }
    fn panel(&mut self, tool: Tool, dock: Dock) {
        let panel = self
            .app
            .ui
            .preferences
            .panels
            .iter_mut()
            .find(|p| p.tool == tool)
            .unwrap();
        panel.dock = dock;
        panel.open = true;
        if self.size[0] < 960 && matches!(dock, Dock::Left | Dock::Right) {
            // Explicit panel fixtures make the same choice as the Panels menu.
            self.app.ui.narrow_panel = Some(dock);
        }
    }
    fn frame(&mut self, events: Vec<egui::Event>) -> (egui::Rect, Vec<u8>) {
        self.frame_with_readback(events, true)
    }
    fn frame_with_readback(
        &mut self,
        events: Vec<egui::Event>,
        readback: bool,
    ) -> (egui::Rect, Vec<u8>) {
        self.app.poll_fusion();
        self.app.poll_projection();
        self.time += 0.1;
        let mut rect = egui::Rect::NOTHING;
        let mut commands = Vec::new();
        let output = self.ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    Vec2::new(self.size[0] as f32, self.size[1] as f32),
                )),
                time: Some(self.time),
                modifiers: self.modifiers,
                events,
                ..Default::default()
            },
            |ctx| {
                if self.toolbar {
                    commands.extend(
                        self.app
                            .ui
                            .toolbar(ctx, &self.app.document, &self.app.camera),
                    );
                }
                if self.app.ui.customization.popup_menu.is_some() {
                    commands.extend(self.app.ui.custom_surfaces(ctx, &self.app.document));
                } else {
                    self.app.ui.customization.popup_blocks_viewport = false;
                }
                commands.extend(self.app.show_brush_panel(ctx, "Guide", 1.));
                // Match workspace_ui: commit toolbar/sidebar commands before
                // the viewport consumes tool transitions in this frame.
                if self.interactive {
                    for command in commands.drain(..) {
                        self.app.dispatch(command, ctx);
                    }
                }
                egui::CentralPanel::default().show(ctx, |ui| {
                    rect = ui.available_rect_before_wrap();
                    if self.viewport {
                        self.app.show_viewport(ui);
                    }
                });
                self.app.show_recovery(ctx);
                commands.extend(self.app.ui.project_file_dialog(ctx));
                commands.extend(self.app.ui.alpha_popup(ctx));
                commands.extend(self.app.ui.projection_window(
                    ctx,
                    &self.app.document,
                    &self.app.camera,
                ));
                commands.extend(self.app.ui.fusion_window(ctx, &self.app.document));
            },
        );
        fn collect_text(shape: &egui::Shape, out: &mut Vec<(String, Pos2)>) {
            match shape {
                egui::Shape::Text(text) => out.push((
                    text.galley.text().to_owned(),
                    text.pos + text.galley.size() * 0.5,
                )),
                egui::Shape::Vec(shapes) => {
                    for shape in shapes {
                        collect_text(shape, out);
                    }
                }
                _ => {}
            }
        }
        self.text_positions.clear();
        self.visible_text_positions.clear();
        for shape in &output.shapes {
            let mut text = Vec::new();
            collect_text(&shape.shape, &mut text);
            self.visible_text_positions.extend(
                text.iter()
                    .filter(|(_, point)| {
                        shape.clip_rect.contains(*point) && self.ctx.content_rect().contains(*point)
                    })
                    .cloned(),
            );
            self.text_positions.extend(text);
        }
        let rgba = if readback {
            self.capture.render(&self.ctx, output)
        } else {
            self.capture.render_without_readback(&self.ctx, output);
            Vec::new()
        };
        if self.interactive {
            for command in commands {
                self.app.dispatch(command, &self.ctx);
            }
        }
        (rect, rgba)
    }
    fn save(&mut self, name: &str) {
        if std::env::var_os("CLAY_GUIDE_SKIP_IMAGES").is_some() {
            // Keep layout, command dispatch, GPU preparation and frame timing.
            // Only the unused pixel copies and PNG encoding are optional.
            for _ in 0..3 {
                self.frame_with_readback(vec![], false);
            }
            return;
        }
        for _ in 0..2 {
            self.frame(vec![]);
        }
        let (_, rgba) = self.frame(vec![]);
        self.capture
            .save(self.directory.join(format!("{name}.png")), &rgba);
    }
    fn stroke(&mut self, start: Pos2, end: Pos2) {
        self.frame(vec![
            egui::Event::PointerMoved(start),
            primary_event(start, true),
        ]);
        for i in 1..=24 {
            self.frame(vec![egui::Event::PointerMoved(
                start.lerp(end, i as f32 / 24.),
            )]);
        }
        self.frame(vec![primary_event(end, false), egui::Event::PointerGone]);
    }
}
impl Drop for Guide {
    fn drop(&mut self) {
        self.app.viewport.destroy_renderer();
    }
}

#[test]
#[ignore = "renders documentation screenshots; requires Vulkan and CLAY_GUIDE_PREVIEW directory"]
fn guide_workflows_offscreen_preview() {
    let Ok(directory) = std::env::var("CLAY_GUIDE_PREVIEW") else {
        return;
    };
    let directory = std::path::Path::new(&directory);
    std::fs::create_dir_all(directory).unwrap();

    {
        let mut g = Guide::new(directory, [1000, 720]);
        g.app
            .ui
            .preferences
            .dock_menu(BuiltinMenu::Transform, Dock::Left);
        g.app
            .ui
            .preferences
            .pin_menu(BuiltinMenu::Mask, [660., 150.]);
        g.app.dispatch(
            Command::TransformMode(crate::viewport::TransformMode::World),
            &g.ctx,
        );
        g.save("menu-placement");
    }
    {
        let mut g = Guide::new(directory, [540, 470]);
        g.toolbar = false;
        g.viewport = false;
        let recovery_directory = crate::recovery::tests::Directory::new();
        g.app.initialize_recovery(recovery_directory.0.clone());
        g.app.document.initialize_primitive().unwrap();
        g.app.save_recovery(&g.ctx);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while g.app.recovery.as_ref().unwrap().busy {
            g.app.tick_recovery(&g.ctx);
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(
            crate::recovery::entries(&recovery_directory.0)
                .unwrap()
                .len(),
            1
        );
        g.app.open_recovery();
        g.save("recovery-dialog");
    }
    {
        let mut g = Guide::new(directory, [1000, 800]);
        g.panel(Tool::Submodels, Dock::Right);
        g.app.ui.obj_path = format!("{}/docs/examples/pyramid.obj", env!("CARGO_MANIFEST_DIR"));
        g.app.dispatch(Command::Action(Action::ImportObj), &g.ctx);
        g.app.dispatch(
            Command::AcceptProjectFile(crate::command::FileAcceptance::Choose),
            &g.ctx,
        );
        finish_mesh_job(&mut g.app);
        assert_eq!(g.app.document.model_count(), 2);
        g.app.ui.obj_path = "docs/examples/pyramid.obj".into();
        g.app
            .document
            .set_model_metadata(
                0,
                "Sphere".into(),
                crate::sculpt::ModelMetadata {
                    visible: false,
                    ..Default::default()
                },
            )
            .unwrap();
        g.app.camera.yaw = 0.5;
        g.app.camera.pitch = -0.25;
        g.app.ui.wire = true;
        g.save("obj-import");
    }

    // A compact panel pair makes the reset's actual changes readable.
    {
        let mut g = Guide::new(directory, [330, 740]);
        g.toolbar = false;
        g.viewport = false;
        g.panel(Tool::Brush, Dock::Right);
        g.app.dispatch(Command::DuplicateBrush(0), &g.ctx);
        let index = g.app.ui.selected;
        let mut brush = g.app.document.brushes()[index].clone();
        brush.name = "Fold study".into();
        brush.radius = 95.;
        brush.strength = 0.65;
        brush.spacing = 0.3;
        brush.stabilize = true;
        g.app.document.update_brush(index, brush).unwrap();
        g.save("brush-reset-before");
        g.app
            .dispatch(Command::Action(Action::ResetBrushSettings), &g.ctx);
        assert_eq!(g.app.document.brushes()[index].name, "Fold study");
        assert_eq!(g.app.document.brushes()[index].radius, 60.);
        g.save("brush-reset-after");
    }
    {
        let mut g = Guide::new(directory, [1000, 800]);
        g.panel(Tool::Library, Dock::Left);
        let mut brush = g.app.document.brushes()[0].clone();
        brush.strength = 0.5;
        g.app.document.update_brush(0, brush).unwrap();
        g.save("first-sculpt-before");
        let (rect, _) = g.frame(vec![]);
        let start = rect.center() + Vec2::new(-70., -90.);
        let before = g.app.document.geometry_snapshot();
        g.stroke(start, start + Vec2::new(20., 150.));
        assert_ne!(g.app.document.geometry_snapshot(), before);
        g.save("first-sculpt-after");
        g.app.dispatch(Command::Undo, &g.ctx);
        assert_eq!(g.app.document.geometry_snapshot(), before);
        g.panel(Tool::Library, Dock::Hidden);
        g.app
            .ui
            .preferences
            .dock_menu(BuiltinMenu::Symmetry, Dock::Left);
        g.app.dispatch(
            Command::SetSymmetry(Symmetry {
                enabled: true,
                ..Default::default()
            }),
            &g.ctx,
        );
        let (rect, _) = g.frame(vec![]);
        let start = rect.center() + Vec2::new(-90., -70.);
        g.stroke(start, start + Vec2::new(0., 140.));
        g.save("symmetry-stroke");
    }
    {
        let mut g = Guide::new(directory, [900, 700]);
        g.panel(Tool::Mesh, Dock::Right);
        g.app.dispatch(
            Command::SetAdaptive(AdaptiveSettings {
                enabled: true,
                ..Default::default()
            }),
            &g.ctx,
        );
        g.app.ui.wire = true;
        g.save("adaptive-settings");
    }
    {
        let mut g = Guide::new(directory, [950, 700]);
        g.app.document.initialize_primitive().unwrap();
        let mut cube = Primitive::for_kind(PrimitiveKind::Cube);
        cube.divisions = [2; 3];
        cube.size = crate::sculpt::Vec3(1.4, 0.8, 1.);
        g.app.document.update_primitive(cube).unwrap();
        g.app.document.end_primitive_edit();
        g.app
            .ui
            .preferences
            .dock_menu(BuiltinMenu::Primitive, Dock::Right);
        g.app.ui.narrow_panel = Some(Dock::Right);
        g.app.camera.yaw = 0.5;
        g.app.camera.pitch = -0.3;
        g.app.ui.wire = true;
        g.save("primitive-cube");
    }
    {
        let mut g = Guide::new(directory, [1100, 700]);
        g.app
            .ui
            .preferences
            .dock_menu(BuiltinMenu::Slice, Dock::Left);
        g.app.ui.slice_options.mode = crate::sculpt::SliceMode::Trim;
        g.app.dispatch(Command::SliceTool(true), &g.ctx);
        let (rect, _) = g.frame(vec![]);
        let start = rect.center() + Vec2::new(25., -220.);
        let end = rect.center() + Vec2::new(25., 220.);
        g.frame(vec![
            egui::Event::PointerMoved(start),
            primary_event(start, true),
        ]);
        g.frame(vec![egui::Event::PointerMoved(end)]);
        g.save("slice-trim-preview");
        g.frame(vec![primary_event(end, false), egui::Event::PointerGone]);
        finish_mesh_job(&mut g.app);
        assert!(g.app.document.can_undo());
        g.app.document.mesh().validate_closed().unwrap();
        g.app.dispatch(Command::SliceTool(false), &g.ctx);
        g.app.camera.yaw = 0.6;
        g.app.camera.pitch = -0.2;
        g.app.ui.show_polygroups = true;
        g.save("slice-trim-result");
    }
    // A simple ellipsoid supplies clear, repeatable front/side studies.
    {
        let mut g = Guide::new(directory, [1100, 760]);
        let mut study = Primitive::for_kind(PrimitiveKind::UvSphere);
        study.size = crate::sculpt::Vec3(1.4, 2., 0.8);
        let study = study.mesh().unwrap();
        for (name, yaw, center) in [
            ("Front study", 0., [0.18, 0.3]),
            ("Side study", std::f32::consts::FRAC_PI_2, [0.18, 0.75]),
        ] {
            let icon = crate::brush_icon::capture(
                &study,
                &crate::camera::Camera {
                    yaw,
                    ..Default::default()
                },
            )
            .unwrap();
            let path = directory.join(format!("{}.png", name.replace(' ', "-").to_lowercase()));
            image::save_buffer(
                &path,
                &icon.rgba,
                icon.size as u32,
                icon.size as u32,
                image::ColorType::Rgba8,
            )
            .unwrap();
            let mut reference = crate::reference::ReferenceImage::load(&path).unwrap();
            reference.name = name.into();
            reference.placement.center = center;
            reference.placement.width = 0.28;
            reference.placement.locked = name == "Side study";
            reference.placement.opacity = if name == "Side study" { 0.7 } else { 1. };
            let placement = reference.placement;
            g.app.document.add_reference(reference).unwrap();
            let index = g.app.document.references().len() - 1;
            g.app.document.place_reference(index, placement).unwrap();
        }
        g.app
            .document
            .replace_geometry(crate::sculpt::Geometry::new(study))
            .unwrap();
        g.app
            .ui
            .preferences
            .dock_menu(BuiltinMenu::References, Dock::Right);
        g.app.ui.selected_reference = 1;
        g.app.ui.arrange_references = true;
        g.app.camera.yaw = 0.4;
        g.app.camera.set_zoom(0.6);
        g.app.camera.pan = Vec2::new(110., 0.);
        g.save("reference-images");
    }
}

#[test]
#[ignore = "renders mirror documentation screenshots; requires Vulkan and CLAY_GUIDE_PREVIEW directory"]
fn mirror_guide_offscreen_preview() {
    let Ok(directory) = std::env::var("CLAY_GUIDE_PREVIEW") else {
        return;
    };
    let directory = std::path::Path::new(&directory);
    std::fs::create_dir_all(directory).unwrap();
    let mut g = Guide::new(directory, [1100, 850]);
    g.app
        .ui
        .preferences
        .dock_menu(BuiltinMenu::Symmetry, Dock::Left);
    let mut brush = g.app.document.brushes()[0].clone();
    brush.radius = 80.;
    brush.strength = 0.65;
    g.app.document.update_brush(0, brush).unwrap();
    let (rect, _) = g.frame(vec![]);
    let start = rect.center() + Vec2::new(-110., -110.);
    g.stroke(start, start + Vec2::new(15., 200.));
    g.save("mirror-before");
    let before = g.app.document.geometry_snapshot();
    g.app.dispatch(
        Command::Action(Action::Mirror(crate::sculpt::Axis::X, false)),
        &g.ctx,
    );
    finish_mesh_job(&mut g.app);
    assert_ne!(
        g.app.document.geometry_snapshot(),
        before,
        "{}",
        g.app.ui.status
    );
    g.app.document.mesh().validate_closed().unwrap();
    assert_eq!(g.app.document.undo_label(), Some("Mirror one side"));
    g.save("mirror-after");
    g.app.dispatch(Command::Undo, &g.ctx);
    assert_eq!(g.app.document.geometry_snapshot(), before);
}

#[test]
#[ignore = "renders edge tool documentation; requires Vulkan and CLAY_GUIDE_PREVIEW directory"]
fn edge_tools_offscreen_preview() {
    use crate::sculpt::{BorderTarget, Geometry};
    let Ok(directory) = std::env::var("CLAY_GUIDE_PREVIEW") else {
        return;
    };
    let directory = std::path::Path::new(&directory);
    std::fs::create_dir_all(directory).unwrap();
    {
        let mut g = Guide::new(directory, [1200, 1000]);
        g.toolbar = false; // Keep the loop controls visible beside the hole.
        g.panel(Tool::Mesh, Dock::Right);
        g.app.ui.edges.selecting = true;
        g.app.ui.wire = true;
        let mut primitive = Primitive::for_kind(PrimitiveKind::Grid);
        primitive.divisions = [6, 6, 1];
        let mut mesh = primitive.mesh().unwrap();
        for (i, p) in mesh.vertices.iter().enumerate() {
            mesh.mask[i] = if p.0.abs() < 0.4 && p.1.abs() < 0.4 {
                1.
            } else {
                0.
            };
        }
        let mut mesh = mesh.delete_masked().unwrap().unwrap();
        mesh.mask.fill(0.);
        g.app
            .document
            .replace_geometry(Geometry::new(mesh))
            .unwrap();
        g.app.ui.edges.target = BorderTarget::Holes;
        g.app.ui.edges.loops = 2;
        g.app.ui.edges.width = 0.3;
        open_edge_controls(&mut g);
        click_sidebar_label(&mut g, "Support loops");
        reach_sidebar_control(&mut g, "Add support loops");
        g.save("edge-loops-before");
        g.app
            .dispatch(Command::Action(Action::AddSupportLoops), &g.ctx);
        finish_mesh_job(&mut g.app);
        assert_eq!(
            g.app.document.undo_label(),
            Some("Add support loops"),
            "{}",
            g.app.ui.status
        );
        g.save("edge-loops-after");
    }
    for crease in [false, true] {
        let mut g = Guide::new(directory, [1200, 1000]);
        g.panel(Tool::Mesh, Dock::Right);
        g.app.ui.edges.selecting = true;
        g.app.ui.wire = true;
        g.app.camera.zoom = 0.7;
        g.app.camera.yaw = 0.5;
        g.app.camera.pitch = -0.3;
        let mut p = Primitive::for_kind(PrimitiveKind::Cube);
        p.divisions = [1; 3];
        let mut mesh = p.mesh().unwrap();
        if crease {
            mesh.creases = mesh.polygon_edges();
        }
        g.app
            .document
            .replace_geometry(Geometry::new(mesh))
            .unwrap();
        g.app.ui.preferences.smooth_divide = true;
        for _ in 0..2 {
            g.app
                .dispatch(Command::Action(Action::SmoothSubdivide), &g.ctx);
            finish_mesh_job(&mut g.app);
            assert_eq!(
                g.app.document.undo_label(),
                Some("Divide mesh"),
                "{}",
                g.app.ui.status
            );
        }
        open_edge_controls(&mut g);
        reach_sidebar_control(&mut g, "Remove crease");
        g.save(if crease {
            "crease-smooth-after"
        } else {
            "crease-smooth-before"
        });
        if crease {
            g.app
                .dispatch(Command::Action(Action::SelectCreases), &g.ctx);
            assert!(!g.app.ui.edges.selected.is_empty());
            g.save("crease-selection");
            // Check real hover, keyboard-focus, and disabled help rendering.
            hover_guide_label(&mut g, "Remove crease");
            assert!(
                g.text_positions
                    .iter()
                    .any(|(text, _)| text.contains("Remove sharp-edge marks"))
            );
            g.save("edge-help");
            g.frame(vec![egui::Event::PointerGone]);
            // Tab through the Mesh panel without unrelated toolbar controls.
            g.toolbar = false;
            reach_sidebar_control(&mut g, "Edge selection");
            let mut focused_help = false;
            for _ in 0..40 {
                g.frame(vec![
                    slice_key(egui::Key::Tab, true),
                    slice_key(egui::Key::Tab, false),
                ]);
                g.frame(vec![]);
                if g.text_positions
                    .iter()
                    .any(|(text, _)| text.contains("Turn edge picking on or off"))
                {
                    focused_help = true;
                    break;
                }
            }
            assert!(focused_help, "Keyboard focus exposes edge-selection help");
            g.save("edge-focus-help");
            if let Some(id) = g.ctx.memory(|m| m.focused()) {
                g.ctx.memory_mut(|m| m.surrender_focus(id));
            }
            g.app.ui.mesh_busy = true;
            reach_sidebar_control(&mut g, "Divide");
            hover_guide_label(&mut g, "Divide");
            assert!(
                g.text_positions
                    .iter()
                    .any(|(text, _)| text.contains("Wait for the mesh operation"))
            );
            g.save("edge-disabled-help");
        }
    }
    {
        let mut g = Guide::new(directory, [1200, 1000]);
        g.panel(Tool::Submodels, Dock::Right);
        g.app.ui.wire = true;
        g.app.camera.yaw = 0.35;
        g.app.camera.pitch = -0.4;
        let mut geometry = Geometry::new(Primitive::for_kind(PrimitiveKind::Plane).mesh().unwrap());
        geometry.scene.active_metadata = crate::sculpt::ModelMetadata {
            temporary_thickness: 0.35,
            thickness_loops: 2,
            thickness_crease: true,
            ..Default::default()
        };
        g.app.document.replace_geometry(geometry).unwrap();
        reach_sidebar_control(&mut g, "Apply Thickness modifier");
        g.save("thickness-modifier");
    }
}

fn open_edge_controls(g: &mut Guide) {
    click_sidebar_label(g, "Edges and creases");
}

// Component options can resize the sidebar. Project onto the front of the
// orthographic fixture only after the new controls have settled.
fn front_view_target(g: &mut Guide, x: f32) -> (Pos2, f32) {
    g.frame(vec![]);
    let rect = g.frame(vec![]).0;
    let scale = g.app.camera.scale_at(rect.size(), Default::default());
    (rect.center() + Vec2::new(x * scale, 0.), scale)
}

fn click_guide_modeling_checkbox(g: &mut Guide) {
    g.frame(vec![]);
    // The Mesh panel is painted after the top-bar Modeling menu.
    let point = g
        .text_positions
        .iter()
        .rev()
        .find(|(text, _)| text == "Modeling")
        .expect("Mesh panel Modeling checkbox is visible")
        .1;
    g.frame(vec![
        egui::Event::PointerMoved(point),
        primary_event(point, true),
    ]);
    g.frame(vec![primary_event(point, false), egui::Event::PointerGone]);
}

// Only click a control inside the sidebar clip. Short labels such as
// "Edge" can also appear in the toolbar or a viewport overlay.
fn click_sidebar_label(g: &mut Guide, label: &str) {
    let point = reach_sidebar_control(g, label);
    g.frame(vec![
        egui::Event::PointerMoved(point),
        primary_event(point, true),
    ]);
    g.frame(vec![primary_event(point, false), egui::Event::PointerGone]);
}

fn guide_label_position(g: &mut Guide, label: &str) -> Pos2 {
    g.frame(vec![]);
    g.text_positions
        .iter()
        .find(|(text, _)| text == label)
        .unwrap_or_else(|| panic!("{label} is visible"))
        .1
}

fn click_guide_label(g: &mut Guide, label: &str) {
    let point = guide_label_position(g, label);
    g.frame(vec![
        egui::Event::PointerMoved(point),
        primary_event(point, true),
    ]);
    g.frame(vec![primary_event(point, false), egui::Event::PointerGone]);
}

/// Scroll real menu content into view before clicking. Text emitted outside a
/// ScrollArea's clip is not an accessible control, even if its galley exists.
fn click_viewport_menu_label(g: &mut Guide, label: &str) {
    for _ in 0..16 {
        g.frame(vec![]);
        let rect = g.app.ui.viewport_menu.rect.expect("viewport menu is open");
        if let Some((_, point)) = g
            .visible_text_positions
            .iter()
            .rev()
            .find(|(text, point)| text == label && rect.contains(*point))
        {
            let point = *point;
            g.frame(vec![
                egui::Event::PointerMoved(point),
                primary_event(point, true),
            ]);
            g.frame(vec![primary_event(point, false), egui::Event::PointerGone]);
            return;
        }
        g.frame(vec![
            egui::Event::PointerMoved(rect.center()),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0., -60.),
                modifiers: egui::Modifiers::NONE,
            },
        ]);
    }
    panic!("Viewport menu control not reachable: {label}");
}

#[test]
#[ignore = "renders project file dialogs; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn project_file_dialog_offscreen_review() {
    let directory = std::env::var("CLAY_GUIDE_PREVIEW").expect("Set CLAY_GUIDE_PREVIEW");
    let directory = std::path::Path::new(&directory);
    let projects = directory.join("projects");
    std::fs::create_dir_all(projects.join("Studies")).unwrap();
    let file = projects.join("Sculpt study.clay");
    persistence::save_project(&file.to_string_lossy(), &Document::default().project()).unwrap();
    let mut g = Guide::new(directory, [1200, 900]);
    g.interactive = true;
    g.app.ui.path = file.to_string_lossy().into();
    let before = g.app.document.geometry_snapshot();
    click_guide_label(&mut g, "Open");
    assert!(g.app.ui.file_picker.is_some());
    g.save("project-open-dialog");
    click_guide_label(&mut g, "Cancel");
    assert!(g.app.ui.file_picker.is_none());
    click_guide_label(&mut g, "Project");
    click_guide_label(&mut g, "Save as…");
    assert!(
        matches!(g.app.ui.file_picker.as_ref().unwrap().operation, crate::command::FileOperation::Project(op) if op.is_save())
    );
    g.save("project-save-dialog");
    click_guide_label(&mut g, "Save project");
    assert!(g.app.ui.file_picker.as_ref().unwrap().overwrite.is_some());
    g.save("project-overwrite-dialog");
    click_guide_label(&mut g, "Cancel");
    assert!(g.app.ui.file_picker.is_none());
    assert_eq!(g.app.document.geometry_snapshot(), before);
}

#[test]
#[ignore = "renders asset file pickers; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn asset_file_dialog_offscreen_review() {
    let directory = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    let images = directory.join("Images");
    std::fs::create_dir_all(images.join("Studies")).unwrap();
    let path = images.join("Front study.png");
    image::RgbImage::from_fn(32, 32, |x, y| {
        image::Rgb([(x * 8) as u8, (y * 8) as u8, 120])
    })
    .save(&path)
    .unwrap();
    std::fs::write(images.join("notes.txt"), "Not an image").unwrap();
    for size in [[1200, 900], [760, 560]] {
        let mut g = Guide::new(&directory, size);
        g.interactive = true;
        g.app
            .ui
            .preferences
            .dock_menu(BuiltinMenu::References, Dock::Right);
        g.app.ui.narrow_panel = Some(Dock::Right);
        g.app.ui.reference_path = images.to_string_lossy().into();
        click_guide_label(&mut g, "Add image…");
        assert_eq!(
            g.app.ui.file_picker.as_ref().unwrap().operation,
            crate::command::FileOperation::Import(crate::command::AssetKind::Reference)
        );
        g.save(&format!("reference-picker-{}", size[0]));
        assert!(!g.text_positions.iter().any(|(text, _)| text == "notes.txt"));
        // Exercise selection and acceptance with actual pointer events.
        click_guide_label(&mut g, "Front study.png");
        g.frame(vec![]);
        let point = g
            .text_positions
            .iter()
            .rev()
            .find(|(text, _)| text == "Add reference image")
            .unwrap()
            .1;
        g.frame(vec![
            egui::Event::PointerMoved(point),
            primary_event(point, true),
        ]);
        g.frame(vec![primary_event(point, false), egui::Event::PointerGone]);
        assert!(g.app.ui.file_picker.is_none());
        assert_eq!(g.app.document.references().len(), 1);
        assert!(g.app.ui.arrange_references);
        g.save(&format!("reference-imported-{}", size[0]));
    }
    let mut g = Guide::new(&directory, [1200, 900]);
    g.interactive = true;
    g.panel(Tool::Alpha, Dock::Right);
    g.app.ui.alpha_path = images.to_string_lossy().into();
    let before = g.app.document.project();
    click_guide_label(&mut g, "Import image");
    g.save("alpha-import-expanded");
    // Toolbar wrapping can leave the expanded importer below the sidebar fold.
    // Reach the button through the actual sidebar scroll instead of assuming it
    // remains visible at a fixed window height.
    for _ in 0..12 {
        g.frame(vec![]);
        if g.text_positions.iter().any(|(text, point)| {
            text == "Choose image…" && point.y > 0. && point.y < g.size[1] as f32 - 20.
        }) {
            break;
        }
        g.frame(vec![
            egui::Event::PointerMoved(Pos2::new(g.size[0] as f32 - 120., g.size[1] as f32 - 40.)),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0., -100.),
                modifiers: egui::Modifiers::NONE,
            },
        ]);
        g.frame(vec![egui::Event::PointerGone]);
    }
    g.save("alpha-import-controls");
    click_guide_label(&mut g, "Choose image…");
    g.save("alpha-picker");
    click_guide_label(&mut g, "Front study.png");
    g.frame(vec![]);
    let point = g
        .text_positions
        .iter()
        .rev()
        .find(|(text, _)| text == "Preview alpha image")
        .unwrap()
        .1;
    g.frame(vec![
        egui::Event::PointerMoved(point),
        primary_event(point, true),
    ]);
    g.frame(vec![primary_event(point, false), egui::Event::PointerGone]);
    assert!(g.app.ui.file_picker.is_none());
    assert!(g.app.ui.alphas.draft.is_some());
    assert!(g.app.document.project() == before);
    g.save("alpha-import-preview");
}

fn hover_guide_label(g: &mut Guide, label: &str) {
    g.frame(vec![]);
    let point = g
        .text_positions
        .iter()
        .find(|(text, _)| text == label)
        .unwrap_or_else(|| panic!("{label} is visible"))
        .1;
    g.frame(vec![egui::Event::PointerMoved(point)]);
    for _ in 0..12 {
        g.frame(vec![]);
    }
}

#[test]
#[ignore = "interactive rendered walkthrough; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn edge_workflow_offscreen_review() {
    use crate::sculpt::{BorderTarget, Geometry, PrimitiveKind};
    let Ok(directory) = std::env::var("CLAY_GUIDE_PREVIEW") else {
        return;
    };
    let directory = std::path::Path::new(&directory);
    std::fs::create_dir_all(directory).unwrap();
    let mut g = Guide::new(directory, [1400, 1600]);
    g.interactive = true;
    g.panel(Tool::Mesh, Dock::Right);
    g.app.ui.preferences.right_width = 400.;
    g.app
        .document
        .replace_geometry(Geometry::new(
            Primitive::for_kind(PrimitiveKind::Plane).mesh().unwrap(),
        ))
        .unwrap();
    open_edge_controls(&mut g);
    let before = g.app.document.geometry_snapshot();
    click_guide_label(&mut g, "Select target borders");
    assert!(g.app.ui.edges.selecting);
    assert_eq!(g.app.ui.edges.selected.len(), 4);
    // Navigate from empty space across the surface while keeping the selection.
    let (rect, _) = g.frame(vec![]);
    let start = rect.min + Vec2::splat(60.);
    g.frame(vec![
        egui::Event::PointerMoved(start),
        primary_event(start, true),
    ]);
    g.frame(vec![egui::Event::PointerMoved(rect.center())]);
    g.frame(vec![
        primary_event(rect.center(), false),
        egui::Event::PointerGone,
    ]);
    assert_ne!(g.app.camera.yaw, 0.);
    assert_eq!(g.app.ui.edges.selected.len(), 4);
    assert_eq!(g.app.document.geometry_snapshot(), before);
    click_guide_label(&mut g, "Add crease");
    finish_mesh_job(&mut g.app);
    assert_eq!(g.app.document.mesh().creases.len(), 4);
    click_guide_label(&mut g, "Edge selection");
    assert!(!g.app.ui.edges.selecting);
    click_guide_label(&mut g, "Select creases");
    assert!(
        g.app.ui.edges.selecting,
        "Selecting creases must switch from sculpting to picking"
    );
    click_guide_label(&mut g, "Expand loop");
    click_guide_label(&mut g, "Remove crease");
    finish_mesh_job(&mut g.app);
    assert!(g.app.document.mesh().creases.is_empty());
    click_guide_label(&mut g, "Undo");
    assert_eq!(g.app.document.mesh().creases.len(), 4);
    click_guide_label(&mut g, "Divide");
    finish_mesh_job(&mut g.app);
    assert_eq!(g.app.document.mesh_settings().levels(), 2);
    let stack = g.app.document.geometry_snapshot();
    g.app.ui.preferences.smooth_divide = true;
    click_guide_label(&mut g, "Divide");
    finish_mesh_job(&mut g.app);
    assert_eq!(g.app.document.mesh_settings().levels(), 3);
    click_guide_label(&mut g, "Undo");
    assert_eq!(g.app.document.geometry_snapshot(), stack);
    g.save("subdivision-review");

    // Select each scope through the actual dropdown and insert loops using its button.
    for target in [
        BorderTarget::Holes,
        BorderTarget::Masked,
        BorderTarget::VisibleGroups,
    ] {
        let mut p = Primitive::for_kind(PrimitiveKind::Grid);
        p.divisions = [6, 6, 1];
        let mut mesh = p.mesh().unwrap();
        for (i, point) in mesh.vertices.iter().enumerate() {
            mesh.mask[i] = if point.0.abs() < 0.4 && point.1.abs() < 0.4 {
                1.
            } else {
                0.
            };
        }
        if target == BorderTarget::Holes {
            mesh = mesh.delete_masked().unwrap().unwrap();
        }
        if target == BorderTarget::VisibleGroups {
            mesh.create_vertex_group("Center".into(), 0.5, false)
                .unwrap();
        }
        g.app
            .document
            .replace_geometry(Geometry::new(mesh))
            .unwrap();
        g.frame(vec![]);
        let current_target = g.app.ui.edges.target.label();
        click_guide_label(&mut g, current_target);
        click_guide_label(&mut g, target.label());
        if target == BorderTarget::Holes {
            click_guide_label(&mut g, "Support loops");
        }
        let before = g.app.document.geometry_snapshot();
        click_guide_label(&mut g, "Add support loops");
        finish_mesh_job(&mut g.app);
        assert!(
            g.app.document.mesh().vertices.len() > before.mesh.vertices.len(),
            "{}: {}",
            target.label(),
            g.app.ui.status
        );
        click_guide_label(&mut g, "Undo");
        assert_eq!(g.app.document.geometry_snapshot(), before);
    }

    g.app
        .document
        .replace_geometry(Geometry::new(
            Primitive::for_kind(PrimitiveKind::Plane).mesh().unwrap(),
        ))
        .unwrap();
    g.panel(Tool::Mesh, Dock::Hidden);
    g.panel(Tool::Submodels, Dock::Right);
    click_guide_label(&mut g, "Thickness modifier");
    click_guide_label(&mut g, "Crease rim edges");
    // Rim loop count is covered by the preview/apply equality regression too.
    let source = g.app.document.geometry_snapshot();
    let expected = source
        .mesh
        .solidify_with_metadata(&source.scene.active_metadata)
        .unwrap();
    assert!(!expected.creases.is_empty());
    click_guide_label(&mut g, "Apply Thickness modifier");
    assert_eq!(*g.app.document.mesh(), expected);
    click_guide_label(&mut g, "Undo");
    assert_eq!(g.app.document.geometry_snapshot(), source);
    g.save("thickness-review");
}

#[test]
#[ignore = "interactive modeling walkthrough; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn modeling_workflow_offscreen_review() {
    use crate::sculpt::Geometry;
    let directory = std::env::var("CLAY_GUIDE_PREVIEW").expect("Set CLAY_GUIDE_PREVIEW");
    let directory = std::path::Path::new(&directory);
    std::fs::create_dir_all(directory).unwrap();
    let mut g = Guide::new(directory, [1100, 1100]);
    g.interactive = true;
    g.panel(Tool::Mesh, Dock::Right);
    let mut primitive = Primitive::for_kind(PrimitiveKind::Cube);
    primitive.divisions = [3; 3];
    g.app
        .document
        .replace_geometry(Geometry::new(primitive.mesh().unwrap()))
        .unwrap();
    g.app.camera.yaw = 0.;
    g.app.camera.pitch = 0.;
    g.app.camera.zoom = 0.65;
    g.frame(vec![]);
    click_guide_modeling_checkbox(&mut g);
    assert!(g.app.ui.modeling.active);
    let (rect, _) = g.frame(vec![]);
    let center = rect.center();
    g.frame(vec![
        egui::Event::PointerMoved(center),
        primary_event(center, true),
    ]);
    g.frame(vec![primary_event(center, false)]);
    assert_eq!(g.app.ui.modeling.count, 1);
    click_sidebar_label(&mut g, "Selection to vertex group");
    click_sidebar_label(&mut g, "Create group from selection");
    assert_eq!(g.app.document.mesh().vertex_groups.len(), 1);
    g.save("modeling-selection");
    click_sidebar_label(&mut g, "Selection to vertex group");
    click_sidebar_label(&mut g, "Extrude");
    let before = g.app.document.geometry_snapshot();
    let history = g.app.document.history_counts();
    g.app.camera.yaw = 0.2;
    g.app.camera.pitch = -0.15;
    g.frame(vec![
        egui::Event::PointerMoved(center),
        primary_event(center, true),
    ]);
    g.frame(vec![egui::Event::PointerMoved(
        center + Vec2::new(0., -70.),
    )]);
    assert!(g.app.viewport.modeling.preview().is_some());
    assert_eq!(g.app.document.geometry_snapshot(), before);
    g.save("modeling-extrusion-preview");
    g.frame(vec![slice_key(egui::Key::Escape, true)]);
    g.frame(vec![
        primary_event(center, false),
        slice_key(egui::Key::Escape, false),
    ]);
    assert_eq!(g.app.document.history_counts(), history);
    g.app.camera.yaw = 0.;
    g.app.camera.pitch = 0.;
    let distance = rect.width().min(rect.height()) * 0.35 * g.app.camera.zoom * 2.;
    g.stroke(center, center + Vec2::new(0., distance));
    assert_eq!(
        g.app.document.undo_label(),
        Some("Extrude tunnel"),
        "{}",
        g.app.ui.status
    );
    g.app.document.mesh().validate_closed().unwrap();
    assert_eq!(g.app.document.history_counts().0, history.0 + 1);
    // Small turn exposes the thickness of the tunnel walls.
    g.app.camera.yaw = 0.2;
    g.app.camera.pitch = -0.15;
    g.save("modeling-tunnel");
    click_guide_label(&mut g, "Undo");
    assert_eq!(g.app.document.geometry_snapshot(), before);
    assert!(g.app.ui.modeling.active);
    g.app.camera.yaw = 0.;
    g.app.camera.pitch = 0.;
    click_sidebar_label(&mut g, "Edge");
    click_sidebar_label(&mut g, "Loop cut");
    let (edge, _) = front_view_target(&mut g, 1. / 3.);
    g.frame(vec![egui::Event::PointerMoved(edge)]);
    g.save("modeling-loop-preview");
    assert_eq!(g.app.document.geometry_snapshot(), before);
    g.frame(vec![primary_event(edge, true)]);
    g.frame(vec![primary_event(edge, false)]);
    assert!(
        g.app.document.mesh().vertices.len() > before.mesh.vertices.len(),
        "{}",
        g.app.ui.status
    );
    assert_eq!(g.app.document.undo_label(), Some("Insert edge loops"));
    let single_count = g.app.document.mesh().vertices.len() - before.mesh.vertices.len();
    click_guide_label(&mut g, "Undo");
    click_sidebar_label(&mut g, "+");
    click_sidebar_label(&mut g, "+");
    assert_eq!(g.app.ui.modeling.loop_count, 3);
    let (edge, _) = front_view_target(&mut g, 1. / 3.);
    g.frame(vec![
        egui::Event::PointerMoved(edge),
        primary_event(edge, true),
    ]);
    let slid = edge + Vec2::new(0., 10.);
    g.frame(vec![egui::Event::PointerMoved(slid)]);
    assert!(g.app.viewport.modeling.dragging());
    g.save("modeling-loop-drag");
    assert_eq!(g.app.document.geometry_snapshot(), before);
    g.frame(vec![primary_event(slid, false)]);
    assert_eq!(
        g.app.document.mesh().vertices.len() - before.mesh.vertices.len(),
        single_count * 3
    );
    assert_eq!(g.app.document.history_counts().0, history.0 + 1);
    click_guide_label(&mut g, "Undo");
    assert_eq!(g.app.document.geometry_snapshot(), before);
}

#[test]
#[ignore = "boundary/adjacent tunnel walkthrough; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn modeling_boundary_join_offscreen_review() {
    let directory = std::env::var("CLAY_GUIDE_PREVIEW").expect("Set CLAY_GUIDE_PREVIEW");
    let directory = std::path::Path::new(&directory);
    std::fs::create_dir_all(directory).unwrap();
    let mut g = Guide::new(directory, [1100, 900]);
    g.interactive = true;
    g.panel(Tool::Mesh, Dock::Right);
    let mut primitive = Primitive::for_kind(PrimitiveKind::Cube);
    primitive.divisions = [4; 3];
    let mut mesh = primitive.mesh().unwrap();
    for v in &mut mesh.vertices {
        v.2 *= 0.1;
    }
    g.app
        .document
        .replace_geometry(crate::sculpt::Geometry::new(mesh))
        .unwrap();
    g.app.camera.yaw = 0.;
    g.app.camera.pitch = 0.;
    g.app.camera.zoom = 0.65;
    click_guide_modeling_checkbox(&mut g);
    click_guide_label(&mut g, "Extrude");
    let before = g.app.document.geometry_snapshot();
    let history = g.app.document.history_counts();
    let (rect, _) = g.frame(vec![]);
    let scale = rect.width().min(rect.height()) * 0.35 * g.app.camera.zoom;
    // Adjacent holes, followed by a notch reaching the outside bottom edge.
    for (x, y) in [(0.25, 0.25), (-0.25, 0.25), (0.25, -0.75)] {
        let start = rect.center() + Vec2::new(x * scale, -y * scale);
        g.stroke(start, start + Vec2::new(0., 0.21 * scale));
        assert_eq!(
            g.app.document.undo_label(),
            Some("Extrude tunnel"),
            "{}",
            g.app.ui.status
        );
        g.app.document.mesh().validate_closed().unwrap();
    }
    assert_eq!(g.app.document.history_counts().0, history.0 + 3);
    g.app.camera.yaw = 0.35;
    g.app.camera.pitch = -0.2;
    g.save("modeling-boundary-join");
    let after = g.app.document.geometry_snapshot();
    for _ in 0..3 {
        g.app.dispatch(Command::Undo, &g.ctx);
    }
    assert_eq!(g.app.document.geometry_snapshot(), before);
    for _ in 0..3 {
        g.app.dispatch(Command::Redo, &g.ctx);
    }
    assert_eq!(g.app.document.geometry_snapshot(), after);
    g.app.document.project().validate().unwrap();
}

#[test]
#[ignore = "selection painting and loops walkthrough; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn modeling_selection_offscreen_review() {
    let directory = std::env::var("CLAY_GUIDE_PREVIEW").expect("Set CLAY_GUIDE_PREVIEW");
    let directory = std::path::Path::new(&directory);
    std::fs::create_dir_all(directory).unwrap();
    let mut g = Guide::new(directory, [1100, 1000]);
    g.interactive = true;
    g.panel(Tool::Mesh, Dock::Right);
    let mut primitive = Primitive::for_kind(PrimitiveKind::Grid);
    primitive.divisions = [5, 5, 1];
    g.app
        .document
        .replace_geometry(crate::sculpt::Geometry::new(primitive.mesh().unwrap()))
        .unwrap();
    g.app.camera.yaw = 0.;
    g.app.camera.pitch = 0.;
    g.app.camera.zoom = 0.7;
    click_guide_modeling_checkbox(&mut g);
    let before = g.app.document.geometry_snapshot();
    let history = g.app.document.history_counts();
    let (rect, _) = g.frame(vec![]);
    let scale = rect.width().min(rect.height()) * 0.35 * g.app.camera.zoom;
    let p = |x: f32, y: f32| rect.center() + Vec2::new(x * scale, -y * scale);
    g.stroke(p(-0.8, 0.), p(0.8, 0.));
    assert_eq!(g.app.ui.modeling.count, 5);
    g.save("modeling-paint-selection");
    click_sidebar_label(&mut g, "Loop");
    g.frame(vec![egui::Event::PointerMoved(p(0., 0.18))]);
    g.save("modeling-face-loop");
    g.frame(vec![primary_event(p(0., 0.18), true)]);
    g.frame(vec![primary_event(p(0., 0.18), false)]);
    assert_eq!(g.app.ui.modeling.count, 5);
    click_sidebar_label(&mut g, "Edge");
    // Mode switches can convert the current face selection to edges.
    g.app.dispatch(Command::ClearModelSelection, &g.ctx);
    click_sidebar_label(&mut g, "Parallel edges");
    let (edge, _) = front_view_target(&mut g, 0.2);
    g.frame(vec![egui::Event::PointerMoved(edge)]);
    g.frame(vec![primary_event(edge, true)]);
    g.frame(vec![primary_event(edge, false)]);
    assert_eq!(g.app.ui.modeling.count, 6);
    g.save("modeling-edge-ring");
    g.app.dispatch(Command::ClearModelSelection, &g.ctx);
    click_sidebar_label(&mut g, "Loop");
    let (edge, _) = front_view_target(&mut g, 0.2);
    g.frame(vec![egui::Event::PointerMoved(edge)]);
    g.frame(vec![primary_event(edge, true)]);
    g.frame(vec![primary_event(edge, false)]);
    assert_eq!(g.app.ui.modeling.count, 5);
    g.save("modeling-edge-loop");
    assert_eq!(g.app.document.geometry_snapshot(), before);
    assert_eq!(g.app.document.history_counts(), history);
}

#[test]
#[ignore = "symmetric selection, extrusion and dissolve walkthrough; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn modeling_symmetry_dissolve_offscreen_review() {
    let directory = std::env::var("CLAY_GUIDE_PREVIEW").expect("Set CLAY_GUIDE_PREVIEW");
    let directory = std::path::Path::new(&directory);
    std::fs::create_dir_all(directory).unwrap();
    let mut g = Guide::new(directory, [1100, 1050]);
    g.interactive = true;
    g.panel(Tool::Mesh, Dock::Right);
    let mut primitive = Primitive::for_kind(PrimitiveKind::Grid);
    primitive.divisions = [5, 5, 1];
    g.app
        .document
        .replace_geometry(crate::sculpt::Geometry::new(primitive.mesh().unwrap()))
        .unwrap();
    g.app.camera.yaw = 0.;
    g.app.camera.pitch = 0.;
    g.app.camera.zoom = 0.65;
    click_guide_modeling_checkbox(&mut g);
    g.app.dispatch(
        Command::SetSymmetry(Symmetry {
            enabled: true,
            ..Default::default()
        }),
        &g.ctx,
    );
    assert!(g.app.document.symmetry().enabled);
    let (rect, _) = g.frame(vec![]);
    let scale = rect.width().min(rect.height()) * 0.35 * g.app.camera.zoom;
    let p = |x: f32, y: f32| rect.center() + Vec2::new(x * scale, -y * scale);
    g.frame(vec![
        egui::Event::PointerMoved(p(0.4, 0.)),
        primary_event(p(0.4, 0.), true),
    ]);
    g.frame(vec![primary_event(p(0.4, 0.), false)]);
    assert_eq!(g.app.ui.modeling.count, 2);
    g.save("modeling-symmetry-selection");
    click_sidebar_label(&mut g, "Extrude");
    let before = g.app.document.geometry_snapshot();
    let history = g.app.document.history_counts();
    g.frame(vec![
        egui::Event::PointerMoved(p(0.4, 0.)),
        primary_event(p(0.4, 0.), true),
    ]);
    let end = p(0.4, 0.) + Vec2::new(0., -50.);
    g.frame(vec![egui::Event::PointerMoved(end)]);
    let preview = g.app.viewport.modeling.preview().expect("mirrored preview");
    assert_eq!(preview.quads.len(), before.mesh.quads.len() + 8);
    crate::sculpt::ModelingSymmetry::new(preview, g.app.document.symmetry()).unwrap();
    assert_eq!(g.app.document.geometry_snapshot(), before);
    g.frame(vec![primary_event(end, false)]);
    assert_eq!(g.app.document.history_counts().0, history.0 + 1);
    g.app.camera.yaw = 0.25;
    g.app.camera.pitch = -0.2;
    g.save("modeling-symmetry-extrude");
    click_guide_label(&mut g, "Undo");
    g.app.camera.yaw = 0.;
    g.app.camera.pitch = 0.;
    assert_eq!(g.app.document.geometry_snapshot(), before);
    click_sidebar_label(&mut g, "Edge");
    // Mode switches can convert the current face selection to edges.
    g.app.dispatch(Command::ClearModelSelection, &g.ctx);
    click_sidebar_label(&mut g, "Loop");
    let (edge, _) = front_view_target(&mut g, 0.2);
    g.frame(vec![egui::Event::PointerMoved(edge)]);
    g.frame(vec![primary_event(edge, true)]);
    g.frame(vec![primary_event(edge, false)]);
    assert_eq!(g.app.ui.modeling.count, 10);
    g.frame(vec![egui::Event::PointerMoved(
        rect.left_top() + Vec2::new(5., 5.),
    )]);
    g.save("modeling-dissolve-before");
    click_sidebar_label(&mut g, "Topology");
    click_sidebar_label(&mut g, "Delete loop (keep surface)");
    assert_eq!(
        (
            g.app.document.mesh().vertices.len(),
            g.app.document.mesh().quads.len()
        ),
        (24, 15),
        "{}",
        g.app.ui.status
    );
    assert_eq!(g.app.document.history_counts().0, history.0 + 1);
    g.save("modeling-dissolve-after");
    click_guide_label(&mut g, "Undo");
    assert_eq!(g.app.document.geometry_snapshot(), before);
}

#[test]
#[ignore = "integrated pen construction, presets and smooth preview; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn modeling_milestones_offscreen_review() {
    let directory = std::env::var("CLAY_GUIDE_PREVIEW").expect("Set CLAY_GUIDE_PREVIEW");
    let directory = std::path::Path::new(&directory);
    std::fs::create_dir_all(directory).unwrap();
    let mut g = Guide::new(directory, [1200, 1250]);
    g.interactive = true;
    g.panel(Tool::Mesh, Dock::Right);
    let mut primitive = Primitive::for_kind(PrimitiveKind::Cube);
    primitive.divisions = [3; 3];
    g.app
        .document
        .replace_geometry(crate::sculpt::Geometry::new(primitive.mesh().unwrap()))
        .unwrap();
    g.app.camera.yaw = 0.;
    g.app.camera.pitch = 0.;
    g.app.camera.zoom = 0.65;
    click_guide_modeling_checkbox(&mut g);
    g.app.dispatch(
        Command::SetSymmetry(Symmetry {
            enabled: true,
            ..Default::default()
        }),
        &g.ctx,
    );
    assert!(g.app.document.symmetry().enabled);
    let (rect, _) = g.frame(vec![]);
    let scale = rect.width().min(rect.height()) * 0.35 * g.app.camera.zoom;
    let start = rect.center() + Vec2::new(scale * 2. / 3., 0.);
    g.frame(vec![
        egui::Event::PointerMoved(start),
        primary_event(start, true),
    ]);
    g.frame(vec![primary_event(start, false)]);
    assert_eq!(g.app.ui.modeling.count, 2);
    click_sidebar_label(&mut g, "Inset");
    let (start, scale) = front_view_target(&mut g, 2. / 3.);
    g.stroke(start, start + Vec2::new(0., -scale * 0.08));
    assert_eq!(g.app.viewport.modeling.selected.len(), 2);
    assert!(
        (g.app.ui.modeling.amount - 0.08).abs() < 1e-4,
        "amount {}: {}",
        g.app.ui.modeling.amount,
        g.app.ui.status
    );
    g.save("modeling-milestone-inset");
    let repeat_target = start + Vec2::new(0., -scale * 2. / 3.);
    let faces = g.app.document.mesh().quads.len();
    let history = g.app.document.history_counts().0;
    g.frame(vec![
        egui::Event::PointerMoved(repeat_target),
        primary_event(repeat_target, true),
    ]);
    g.frame(vec![primary_event(repeat_target, false)]);
    assert_eq!(g.app.document.mesh().quads.len(), faces + 8);
    assert_eq!(g.app.document.history_counts().0, history + 1);
    assert!(
        (g.app.ui.modeling.amount - 0.08).abs() < 1e-4,
        "amount {}: {}",
        g.app.ui.modeling.amount,
        g.app.ui.status
    );
    g.save("modeling-tap-repeat");
    click_sidebar_label(&mut g, "Tool presets");
    click_sidebar_label(&mut g, "Preset name");
    g.frame(vec![egui::Event::Text("Measured inset".into())]);
    click_sidebar_label(&mut g, "Save tool preset");
    assert_eq!(g.app.ui.preferences.modeling_presets.len(), 1);
    click_sidebar_label(&mut g, "Tool presets");
    click_sidebar_label(&mut g, "Extrude");
    let (start, scale) = front_view_target(&mut g, 2. / 3.);
    g.stroke(start, start + Vec2::new(0., -scale * 0.2));
    g.frame(vec![]);
    assert_eq!(g.app.viewport.modeling.selected.len(), 2);
    crate::sculpt::ModelingSymmetry::new(g.app.document.mesh(), g.app.document.symmetry()).unwrap();
    click_sidebar_label(&mut g, "Scale");
    g.stroke(start, start + Vec2::new(0., -15.));
    let cage = g.app.document.geometry_snapshot();
    let history = g.app.document.history_counts();
    click_sidebar_label(&mut g, "Smooth preview");
    g.frame(vec![]);
    assert_eq!(g.app.document.geometry_snapshot(), cage);
    assert_eq!(g.app.document.history_counts(), history);
    assert!(g.app.viewport.modeling.preview().unwrap().quads.len() > cage.mesh.quads.len());
    g.app.camera.yaw = 0.35;
    g.app.camera.pitch = -0.2;
    g.save("modeling-milestone-smooth");
    click_sidebar_label(&mut g, "Tool presets");
    click_sidebar_label(&mut g, "Use Measured inset");
    assert_eq!(g.app.ui.modeling.tool, crate::viewport::ModelTool::Inset);
    assert!(
        (g.app.ui.modeling.amount - 0.08).abs() < 1e-4,
        "amount {}: {}",
        g.app.ui.modeling.amount,
        g.app.ui.status
    );
    assert_eq!(g.app.document.geometry_snapshot(), cage);
    g.save("modeling-milestone-preset");
}

#[test]
#[ignore = "renders exact face group assignment; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn modeling_face_group_gap_offscreen_review() {
    let directory = std::env::var("CLAY_GUIDE_PREVIEW").expect("Set CLAY_GUIDE_PREVIEW");
    let directory = std::path::Path::new(&directory);
    std::fs::create_dir_all(directory).unwrap();
    let mut g = Guide::new(directory, [1200, 1100]);
    g.interactive = true;
    g.panel(Tool::Mesh, Dock::Right);
    let mut primitive = Primitive::for_kind(PrimitiveKind::Cube);
    primitive.divisions = [3, 5, 1];
    g.app
        .document
        .replace_geometry(crate::sculpt::Geometry::new(primitive.mesh().unwrap()))
        .unwrap();
    g.app.camera.yaw = 0.;
    g.app.camera.pitch = 0.;
    g.app.camera.zoom = 0.65;
    click_guide_modeling_checkbox(&mut g);
    g.app.dispatch(
        Command::SetSymmetry(Symmetry {
            enabled: true,
            ..Default::default()
        }),
        &g.ctx,
    );
    assert!(g.app.document.symmetry().enabled);
    let (rect, _) = g.frame(vec![]);
    let scale = rect.width().min(rect.height()) * 0.35 * g.app.camera.zoom;
    let start = rect.center() + Vec2::new(scale * 2. / 3., -scale * 0.8);
    let end = rect.center() + Vec2::new(scale * 2. / 3., scale * 0.8);
    g.stroke(start, end);
    let selected: std::collections::BTreeSet<_> = g
        .app
        .viewport
        .modeling
        .selected_faces()
        .into_iter()
        .collect();
    assert_eq!(selected.len(), 10);
    click_sidebar_label(&mut g, "Selection to vertex group");
    click_sidebar_label(&mut g, "Create group from selection");
    assert_eq!(g.app.document.mesh().vertex_groups.len(), 1);
    for (face, polygon) in g.app.document.mesh().polygons().iter().enumerate() {
        assert_eq!(polygon.group, usize::from(selected.contains(&face)));
    }
    g.app.ui.show_polygroups = true;
    g.app.camera.yaw = 0.2;
    g.app.camera.pitch = -0.1;
    g.save("modeling-face-group-gap");
}

#[test]
#[ignore = "renders edge, point and face construction; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn modeling_component_construction_offscreen_review() {
    let directory = std::env::var("CLAY_GUIDE_PREVIEW").expect("Set CLAY_GUIDE_PREVIEW");
    let directory = std::path::Path::new(&directory);
    std::fs::create_dir_all(directory).unwrap();
    let mut g = Guide::new(directory, [1200, 1200]);
    g.interactive = true;
    g.panel(Tool::Mesh, Dock::Right);
    let mut primitive = Primitive::for_kind(PrimitiveKind::Cube);
    primitive.divisions = [4; 3];
    let mesh = primitive.mesh().unwrap();
    g.app
        .document
        .replace_geometry(crate::sculpt::Geometry::new(mesh.clone()))
        .unwrap();
    g.app.camera.yaw = 0.;
    g.app.camera.pitch = 0.;
    g.app.camera.zoom = 0.65;
    click_guide_modeling_checkbox(&mut g);
    g.app.dispatch(
        Command::SetSymmetry(Symmetry {
            enabled: true,
            ..Default::default()
        }),
        &g.ctx,
    );
    assert!(g.app.document.symmetry().enabled);
    click_sidebar_label(&mut g, "Vertex");
    click_sidebar_label(&mut g, "Split point");
    let (rect, _) = g.frame(vec![]);
    let scale = rect.width().min(rect.height()) * 0.35 * g.app.camera.zoom;
    let point = rect.center() + Vec2::new(scale * 0.5, -scale * 0.5);
    click_sidebar_label(&mut g, "Crease ring");
    g.stroke(point, point + Vec2::new(0., -scale * 0.1));
    g.app.document.mesh().validate_closed().unwrap();
    assert_ne!(g.app.document.mesh(), &mesh);
    crate::sculpt::ModelingSymmetry::new(g.app.document.mesh(), g.app.document.symmetry()).unwrap();
    g.app.camera.yaw = 0.2;
    g.app.camera.pitch = -0.1;
    g.save("modeling-point-split");
    g.app.camera.yaw = 0.;
    g.app.camera.pitch = 0.;
    click_sidebar_label(&mut g, "Face");
    click_sidebar_label(&mut g, "Extrude");
    let split = g.app.document.mesh().clone();
    g.stroke(point, point + Vec2::new(0., -scale * 0.35));
    assert_ne!(g.app.document.mesh(), &split);
    g.app.document.mesh().validate_closed().unwrap();
    g.app.camera.yaw = 0.3;
    g.app.camera.pitch = -0.2;
    g.save("modeling-point-tube");
    g.app
        .document
        .replace_geometry(crate::sculpt::Geometry::new(mesh.clone()))
        .unwrap();
    g.app.camera.yaw = 0.;
    g.app.camera.pitch = 0.;
    click_sidebar_label(&mut g, "Edge");
    click_sidebar_label(&mut g, "Extrude edge");
    let point = rect.center() + Vec2::new(scale * 0.75, -scale * 0.5 + 2.);
    g.frame(vec![
        egui::Event::PointerMoved(point),
        primary_event(point, true),
    ]);
    g.frame(vec![egui::Event::PointerMoved(
        point + Vec2::new(0., -scale * 0.15),
    )]);
    assert_eq!(g.app.document.mesh(), &mesh);
    assert_ne!(g.app.viewport.modeling.preview().unwrap(), &mesh);
    g.app.camera.yaw = 0.35;
    g.app.camera.pitch = -0.25;
    g.save("modeling-edge-construction-preview");
    g.frame(vec![primary_event(point, false)]);
    g.app.document.mesh().validate_closed().unwrap();
    g.app
        .document
        .replace_geometry(crate::sculpt::Geometry::new(mesh.clone()))
        .unwrap();
    click_sidebar_label(&mut g, "Face");
    click_sidebar_label(&mut g, "Split face");
    g.app.camera.yaw = 0.;
    g.app.camera.pitch = 0.;
    let point = rect.center() + Vec2::new(scale * 0.75, -scale * 0.75);
    g.frame(vec![
        egui::Event::PointerMoved(point),
        primary_event(point, true),
    ]);
    g.frame(vec![primary_event(point, false)]);
    assert_ne!(g.app.document.mesh(), &mesh);
    g.app.document.mesh().validate_closed().unwrap();
    g.save("modeling-face-split");
}

#[test]
#[ignore = "renders component gizmos and modeling initialization; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn modeling_transform_gizmo_offscreen_review() {
    let directory = std::env::var("CLAY_GUIDE_PREVIEW").expect("Set CLAY_GUIDE_PREVIEW");
    let directory = std::path::Path::new(&directory);
    std::fs::create_dir_all(directory).unwrap();
    let mut g = Guide::new(directory, [1200, 1150]);
    g.interactive = true;
    g.panel(Tool::Mesh, Dock::Right);
    let before = g.app.document.geometry_snapshot();
    click_guide_label(&mut g, "New mesh…");
    assert_eq!(g.app.document.geometry_snapshot(), before);
    g.save("modeling-new-mesh-warning");
    click_guide_label(&mut g, "Replace and start modeling");
    assert!(g.app.ui.modeling.active);
    g.app.document.require_modeling().unwrap();
    g.app.camera.yaw = 0.;
    g.app.camera.pitch = 0.;
    g.app.camera.zoom = 0.65;
    let (rect, _) = g.frame(vec![]);
    g.stroke(rect.center(), rect.center());
    assert_eq!(g.app.viewport.modeling.selected.len(), 1);
    click_guide_label(&mut g, "Move");
    click_guide_label(&mut g, "Gizmo");
    let before = g.app.document.geometry_snapshot();
    g.stroke(
        rect.center() + Vec2::new(85., 0.),
        rect.center() + Vec2::new(110., 0.),
    );
    assert_ne!(g.app.document.geometry_snapshot(), before);
    g.app.camera.yaw = 0.35;
    g.app.camera.pitch = -0.25;
    g.save("modeling-move-gizmo");
    click_guide_label(&mut g, "Scale");
    g.save("modeling-scale-gizmo");
    click_guide_label(&mut g, "Rotate");
    g.save("modeling-rotate-gizmo");
    click_guide_label(&mut g, "Free");
    assert_eq!(
        g.app.ui.modeling.interaction,
        crate::viewport::ModelInteraction::Free
    );
}

#[test]
#[ignore = "renders the cell cut and fuse previews; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn modeling_cut_and_fuse_offscreen_review() {
    let directory = std::env::var("CLAY_GUIDE_PREVIEW").unwrap();
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(std::path::Path::new(&directory), [1280, 1000]);
    g.interactive = true;
    g.panel(Tool::Mesh, Dock::Right);
    let mut primitive = Primitive::for_kind(PrimitiveKind::Cube);
    primitive.divisions = [3; 3];
    let mut mesh = primitive.mesh().unwrap();
    for v in &mut mesh.vertices {
        v.2 *= 0.55;
    }
    g.app
        .document
        .replace_geometry(crate::sculpt::Geometry::new(mesh))
        .unwrap();
    g.app.camera.yaw = 0.55;
    g.app.camera.pitch = -0.35;
    g.app.camera.zoom = 0.9;
    click_guide_modeling_checkbox(&mut g);
    click_sidebar_label(&mut g, "Cut one cell");
    let (rect, _) = g.frame(vec![]);
    let (right, up, _) = g.app.camera.basis();
    let project = |p: crate::sculpt::Vec3| {
        rect.center() + Vec2::new(p.dot(right), -p.dot(up)) * g.app.camera.scale_at(rect.size(), p)
    };
    let center = project(crate::sculpt::Vec3(0., 0., 0.55));
    let boundary = project(crate::sculpt::Vec3(2. / 3., 0., 0.55));
    let before = g.app.document.geometry_snapshot();
    g.frame(vec![
        egui::Event::PointerMoved(center),
        primary_event(center, true),
    ]);
    g.save("modeling-cut-one-cell-preview");
    let cut = g.app.viewport.modeling.preview().unwrap().clone();
    assert_eq!(g.app.document.geometry_snapshot(), before);
    g.frame(vec![primary_event(center, false)]);
    assert_eq!(g.app.document.mesh(), &cut);
    click_guide_label(&mut g, "Undo");
    assert_eq!(g.app.document.geometry_snapshot(), before);
    click_sidebar_label(&mut g, "Select");
    g.frame(vec![
        egui::Event::PointerMoved(boundary),
        primary_event(boundary, true),
    ]);
    g.frame(vec![primary_event(boundary, false)]);
    click_sidebar_label(&mut g, "Extrude and fuse");
    g.app.ui.modeling.join = true;
    g.app.ui.modeling.amount = -1.2;
    click_sidebar_label(&mut g, "Preview");
    g.save("modeling-fuse-contact-preview");
    let overlay = g.app.viewport.modeling.fuse_contact_preview().unwrap();
    assert_eq!((overlay.targets.len(), overlay.walls.len()), (1, 3));
    let preview = g.app.viewport.modeling.preview().unwrap().clone();
    assert_eq!(g.app.document.geometry_snapshot(), before);
    click_sidebar_label(&mut g, "Apply amount");
    assert_eq!(g.app.document.mesh(), &preview);
}

#[test]
#[ignore = "renders connected region fusion; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn modeling_region_fuse_offscreen_review() {
    let directory = std::env::var("CLAY_GUIDE_PREVIEW").expect("Set CLAY_GUIDE_PREVIEW");
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(std::path::Path::new(&directory), [1200, 1050]);
    g.interactive = true;
    g.panel(Tool::Mesh, Dock::Right);
    for (divisions, xs, name) in [
        ([4, 4, 1], [-0.25, 0.25], "modeling-region-fuse"),
        ([6, 4, 1], [-0.5, 0.5], "modeling-separate-fuse"),
    ] {
        let mut primitive = Primitive::for_kind(PrimitiveKind::Cube);
        primitive.divisions = divisions;
        let mut mesh = primitive.mesh().unwrap();
        for p in &mut mesh.vertices {
            p.2 *= 0.15;
        }
        g.app
            .document
            .replace_geometry(crate::sculpt::Geometry::new(mesh))
            .unwrap();
        g.app.camera.yaw = 0.;
        g.app.camera.pitch = 0.;
        g.app.camera.zoom = 0.8;
        if !g.app.ui.modeling.active {
            click_guide_modeling_checkbox(&mut g);
        }
        click_sidebar_label(&mut g, "Select");
        g.app.ui.modeling.change = crate::viewport::SelectionChange::Replace;
        let (rect, _) = g.frame(vec![]);
        let scale = rect.width().min(rect.height()) * 0.35 * g.app.camera.zoom;
        for x in xs {
            let point = rect.center() + Vec2::new(x * scale, 0.25 * scale);
            g.frame(vec![
                egui::Event::PointerMoved(point),
                primary_event(point, true),
            ]);
            g.frame(vec![primary_event(point, false)]);
            g.app.ui.modeling.change = crate::viewport::SelectionChange::Add;
        }
        assert_eq!(g.app.viewport.modeling.selected.len(), 2);
        click_sidebar_label(&mut g, "Extrude and fuse");
        g.app.ui.modeling.join = true;
        g.app.ui.modeling.amount = -0.8;
        g.app.camera.yaw = 0.4;
        g.app.camera.pitch = -0.2;
        g.save(&format!("{name}-selection"));
        let before = g.app.document.geometry_snapshot();
        let history = g.app.document.history_counts();
        click_sidebar_label(&mut g, "Apply amount");
        g.app.document.mesh().validate_closed().unwrap();
        g.save(&format!("{name}-result"));
        assert!((g.app.ui.modeling.amount + 0.3).abs() < 1e-5);
        assert_eq!(g.app.document.history_counts().0, history.0 + 1);
        click_guide_label(&mut g, "Undo");
        assert_eq!(g.app.document.geometry_snapshot(), before);
    }
}

#[test]
#[ignore = "renders projection controls; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn detail_projection_offscreen_review() {
    let directory = std::env::var("CLAY_GUIDE_PREVIEW").expect("Set CLAY_GUIDE_PREVIEW");
    let directory = std::path::Path::new(&directory);
    std::fs::create_dir_all(directory).unwrap();
    let mut g = Guide::new(directory, [1200, 850]);
    g.interactive = true;
    let mut source = crate::sculpt::Mesh::sphere();
    for p in &mut source.vertices {
        *p = *p * (1. + 0.07 * (p.0 * 12.).cos() * (p.1 * 12.).cos());
    }
    g.app
        .document
        .replace_geometry(crate::sculpt::Geometry::new(source))
        .unwrap();
    g.app.dispatch(Command::KeepProjectionReference, &g.ctx);
    g.app.dispatch(Command::SetDynamicMesh(true), &g.ctx);
    g.app.dispatch(Command::SetRemeshResolution(24), &g.ctx);
    g.app.dispatch(Command::Remesh, &g.ctx);
    finish_mesh_job(&mut g.app);
    g.app.camera.zoom = 0.85;
    g.app.camera.pan = Vec2::new(200., 0.);
    let before = g.app.document.geometry_snapshot();
    g.app.document.mark_saved("projection-review.clay");
    g.app.dispatch(Command::OpenProjection, &g.ctx);
    g.app.ui.projection.options.max_distance = 0.2;
    g.save("detail-projection-before");
    click_guide_label(&mut g, "Use model below");
    click_guide_label(&mut g, "Preview projection");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while g.app.ui.projection.busy {
        g.app.poll_projection();
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(g.app.ui.projection.report.as_ref().unwrap().can_apply());
    let preview = g.app.projection.draft.as_ref().unwrap().mesh.clone();
    assert_eq!(g.app.document.geometry_snapshot(), before);
    assert!(!g.app.document.is_dirty());
    g.save("detail-projection-preview");
    click_guide_label(&mut g, "Cancel");
    assert!(!g.app.ui.projection.open);
    assert_eq!(g.app.document.geometry_snapshot(), before);
    g.app.dispatch(Command::OpenProjection, &g.ctx);
    click_guide_label(&mut g, "Preview projection");
    while g.app.ui.projection.busy {
        g.app.poll_projection();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    click_guide_label(&mut g, "Apply projection");
    assert_eq!(g.app.document.mesh(), preview.as_ref());
    assert_eq!(g.app.document.undo_label(), Some("Project details"));
    g.app.dispatch(Command::Undo, &g.ctx);
    assert_eq!(g.app.document.geometry_snapshot(), before);
    g.app.dispatch(Command::Redo, &g.ctx);
    assert_eq!(g.app.document.mesh(), preview.as_ref());
}

#[test]
#[ignore = "renders submodel deletion; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn delete_submodel_offscreen_review() {
    let directory = std::env::var("CLAY_GUIDE_PREVIEW").expect("Set CLAY_GUIDE_PREVIEW");
    let directory = std::path::Path::new(&directory);
    std::fs::create_dir_all(directory).unwrap();
    let mut g = Guide::new(directory, [1320, 960]);
    g.interactive = true;
    g.panel(Tool::Submodels, Dock::Right);
    g.app.dispatch(Command::KeepProjectionReference, &g.ctx);
    g.app.dispatch(Command::SelectSubmodel(1), &g.ctx);
    let before = g.app.document.geometry_snapshot();
    let counts = g.app.document.history_counts();
    reach_sidebar_control(&mut g, "Delete submodel");
    g.save("submodel-delete");
    click_sidebar_label(&mut g, "Delete submodel");
    g.save("submodel-delete-confirmation");
    click_guide_label(&mut g, "Cancel");
    assert_eq!(g.app.document.geometry_snapshot(), before);
    click_sidebar_label(&mut g, "Delete submodel");
    click_guide_label(&mut g, "Confirm delete");
    assert_eq!(g.app.document.model_count(), 1);
    assert_eq!(g.app.document.history_counts().0, counts.0 + 1);
    assert_eq!(g.app.document.undo_label(), Some("Delete submodel"));
    let after = g.app.document.geometry_snapshot();
    g.app.dispatch(Command::Undo, &g.ctx);
    assert_eq!(g.app.document.geometry_snapshot(), before);
    g.app.dispatch(Command::Redo, &g.ctx);
    assert_eq!(g.app.document.geometry_snapshot(), after);
    click_sidebar_label(&mut g, "Delete submodel");
    click_guide_label(&mut g, "Confirm delete");
    assert_eq!(g.app.document.model_count(), 1);
    assert!(g.app.document.mesh().vertices.is_empty());
    g.save("submodel-delete-empty");
    g.app.dispatch(Command::Undo, &g.ctx);
    assert_eq!(g.app.document.geometry_snapshot(), after);
}

#[test]
#[ignore = "renders alpha library and stencil workflows; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn alpha_library_stencil_offscreen_review() {
    use crate::sculpt::{
        Alpha, Geometry,
        alpha::{Asset, Stencil},
    };
    let directory = std::env::var("CLAY_GUIDE_PREVIEW").expect("Set CLAY_GUIDE_PREVIEW");
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(std::path::Path::new(&directory), [1300, 1000]);
    g.interactive = true;
    g.panel(Tool::Alpha, Dock::Right);
    let mut primitive = Primitive::for_kind(PrimitiveKind::Plane);
    primitive.divisions = [128, 128, 1];
    g.app
        .document
        .replace_geometry(Geometry::new(primitive.mesh().unwrap()))
        .unwrap();
    // Built-ins also exist in projects with no saved library assets.
    assert!(g.app.document.alphas().is_empty());
    for (name, alpha) in [
        ("Hard", Alpha::Hard),
        ("Square", Alpha::Square),
        ("Soft", Alpha::Soft),
    ] {
        g.app.document.mark_saved("alpha-builtins.clay");
        let previous = g.app.document.brushes()[0].alpha.clone();
        click_guide_label(&mut g, name);
        assert_eq!(g.app.document.brushes()[0].alpha, previous);
        assert!(!g.app.document.is_dirty());
        click_guide_label(&mut g, "Use on brush");
        assert_eq!(g.app.document.brushes()[0].alpha, alpha);
        click_guide_label(&mut g, "Place stencil");
        assert_eq!(g.app.document.stencil().unwrap().asset.image, alpha);
        // Allow the new floating Area to finish its initial sizing pass before
        // locating a label that also appears in the sidebar.
        g.frame(vec![]);
        g.frame(vec![]);
        g.frame(vec![]);
        click_guide_label(&mut g, "Remove stencil");
        assert!(g.app.document.stencil().is_none());
    }
    click_guide_label(&mut g, "Duplicate alpha");
    assert!(g.app.ui.alphas.draft.is_some());
    click_guide_label(&mut g, "Save alpha");
    assert_eq!(g.app.document.alphas()[0].name, "Soft copy");
    click_guide_label(&mut g, "Remove alpha");
    assert!(g.app.document.alphas().is_empty());
    let image = Alpha::Image {
        width: 128,
        height: 128,
        pixels: (0..128 * 128)
            .map(|i| {
                let x = (i % 128) as f32 / 127. * 2. - 1.;
                let y = (i / 128) as f32 / 127. * 2. - 1.;
                if x.abs() < 0.72 && y.abs() < 0.72 {
                    ((x * 12.).sin() * 2.).clamp(0., 1.)
                } else {
                    0.
                }
            })
            .collect::<Vec<_>>()
            .into(),
    };
    let asset = Asset {
        name: "Carved stripes".into(),
        category: "Relief".into(),
        image,
    };
    g.app.document.save_alpha(None, asset.clone()).unwrap();
    g.app.ui.alphas.selected = Some(crate::ui::alphas::Selection::Project(0));
    g.save("alpha-library");
    click_guide_label(&mut g, "Edit alpha");
    assert!(g.app.ui.alphas.draft.is_some());
    g.save("alpha-editor");
    click_guide_label(&mut g, "Cancel");
    assert!(g.app.ui.alphas.draft.is_none());
    click_guide_label(&mut g, "Use on brush");
    assert_eq!(g.app.document.brushes()[0].alpha, asset.image);
    // Use a soft brush to brush through the placed pattern, rather than stamp it twice.
    g.app.document.set_alpha(0, Alpha::Soft).unwrap();
    let mut stencil = Stencil::new(asset);
    stencil.rotation = 20.;
    g.app.dispatch(Command::SetStencil(Some(stencil)), &g.ctx);
    click_guide_label(&mut g, "Stencil placement");
    g.save("alpha-view-stencil");
    let (rect, _) = g.frame(vec![]);
    g.app.dispatch(Command::AttachStencil, &g.ctx);
    g.frame(vec![
        egui::Event::PointerMoved(rect.center()),
        primary_event(rect.center(), true),
    ]);
    g.frame(vec![primary_event(rect.center(), false)]);
    assert!(g.app.document.stencil().unwrap().surface.is_some());
    let before = g.app.document.geometry_snapshot();
    g.stroke(
        rect.center() + Vec2::new(-140., 0.),
        rect.center() + Vec2::new(140., 0.),
    );
    assert!(g.app.document.geometry_snapshot() != before);
    let mut stencil = g.app.document.stencil().unwrap().clone();
    stencil.opacity = 0.;
    g.app.dispatch(Command::SetStencil(Some(stencil)), &g.ctx);
    g.save("alpha-sculpt-through");
    let mut stencil = g.app.document.stencil().unwrap().clone();
    stencil.opacity = 0.3;
    g.app.dispatch(Command::SetStencil(Some(stencil)), &g.ctx);
    g.app.camera.yaw = 0.45;
    g.app.camera.pitch = -0.25;
    g.save("alpha-surface-stencil");
    let geometry = g.app.document.geometry_snapshot();
    let alphas = g.app.document.alphas().to_vec();
    let brush_alpha = g.app.document.brushes()[0].alpha.clone();
    click_guide_label(&mut g, "Remove stencil");
    assert!(g.app.document.stencil().is_none());
    assert_eq!(g.app.document.geometry_snapshot(), geometry);
    assert_eq!(g.app.document.alphas(), alphas);
    assert_eq!(g.app.document.brushes()[0].alpha, brush_alpha);
    // A coarse closed surface must gain real geometry beneath a built-in stencil.
    let mut cube = Primitive::for_kind(PrimitiveKind::Cube);
    cube.divisions = [10, 10, 10];
    g.app
        .document
        .replace_geometry(Geometry::new(cube.mesh().unwrap()))
        .unwrap();
    g.app
        .document
        .set_adaptive(AdaptiveSettings {
            enabled: true,
            detail: 4.,
            simplify: true,
            ..Default::default()
        })
        .unwrap();
    g.app.camera = Default::default();
    let mut brush = g.app.document.brushes()[0].clone();
    brush.stroke_mode = crate::sculpt::StrokeMode::DragRect;
    brush.alpha = Alpha::Soft;
    brush.inner_radius = 0.7;
    brush.strength = 0.15;
    g.app.document.update_brush(0, brush).unwrap();
    click_guide_label(&mut g, "Nature's curve");
    click_guide_label(&mut g, "Place stencil");
    g.app.ui.wire = true;
    g.app.ui.wire_triangles = true;
    let before = g.app.document.geometry_snapshot();
    let (rect, _) = g.frame(vec![]);
    g.save("alpha-adaptive-before");
    let start = rect.center();
    let end = start + Vec2::new(270., 0.);
    g.frame(vec![
        egui::Event::PointerMoved(start),
        primary_event(start, true),
    ]);
    g.frame(vec![egui::Event::PointerMoved(end)]);
    assert!(
        g.app.document.geometry_snapshot() == before,
        "stamp preview stays private"
    );
    g.frame(vec![primary_event(end, false), egui::Event::PointerGone]);
    assert!(g.app.document.mesh().vertices.len() > before.mesh.vertices.len());
    assert!(g.app.document.mesh().vertices.iter().any(|p| p.2 > 1.01));
    let mut stencil = g.app.document.stencil().unwrap().clone();
    stencil.opacity = 0.;
    g.app.dispatch(Command::SetStencil(Some(stencil)), &g.ctx);
    g.save("alpha-adaptive-wire");
    g.app.ui.wire = false;
    g.app.camera.yaw = 0.3;
    g.app.camera.pitch = -0.2;
    g.save("alpha-adaptive-spiral");
    g.app.document.undo();
    assert!(g.app.document.geometry_snapshot() == before);
    click_guide_label(&mut g, "Remove stencil");
    g.app.camera = Default::default();
    click_guide_label(&mut g, "Weathered bricks");
    click_guide_label(&mut g, "Place stencil");
    review_stencil_controls(&mut g);
}

#[test]
#[ignore = "renders on-canvas stencil controls; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn stencil_controls_offscreen_review() {
    let directory = std::env::var("CLAY_GUIDE_PREVIEW").expect("Set CLAY_GUIDE_PREVIEW");
    std::fs::create_dir_all(&directory).unwrap();
    // A short sidebar overflows, reproducing the parent scrollbar obstruction.
    let mut g = Guide::new(std::path::Path::new(&directory), [1300, 860]);
    g.interactive = true;
    let cube = Primitive::for_kind(PrimitiveKind::Cube);
    g.app
        .document
        .replace_geometry(crate::sculpt::Geometry::new(cube.mesh().unwrap()))
        .unwrap();
    g.app
        .document
        .set_stencil(Some(crate::sculpt::alpha::Stencil::new(
            crate::sculpt::alpha::builtins()[7].clone(),
        )))
        .unwrap();
    review_stencil_controls(&mut g);
    g.panel(Tool::Alpha, Dock::Right);
    g.app.ui.alphas.selected = Some(crate::ui::alphas::Selection::Builtin(7));
    click_guide_label(&mut g, "Place stencil");
    g.save("alpha-library-expanded");
    let handle = g
        .text_positions
        .iter()
        .find(|(text, _)| text == "Drag to resize library")
        .unwrap()
        .1;
    let geometry = g.app.document.geometry_snapshot();
    // Wake the parent's floating scrollbar before reaching for the handle.
    g.frame(vec![egui::Event::PointerMoved(Pos2::new(1294., handle.y))]);
    g.frame(vec![
        egui::Event::PointerMoved(handle),
        primary_event(handle, true),
    ]);
    let end = handle + Vec2::new(0., 70.);
    g.frame(vec![egui::Event::PointerMoved(end)]);
    g.frame(vec![primary_event(end, false)]);
    g.frame(vec![]);
    let resized = g
        .text_positions
        .iter()
        .find(|(text, _)| text == "Drag to resize library")
        .unwrap()
        .1;
    assert!(
        (resized.y - handle.y - 70.).abs() < 2.,
        "the centered handle resizes despite the parent scrollbar"
    );
    assert!(g.app.document.geometry_snapshot() == geometry);
    g.save("alpha-library-resized");
}

#[test]
#[ignore = "renders a crowded sidebar resize; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn alpha_library_crowded_sidebar_offscreen_review() {
    let directory = std::env::var("CLAY_GUIDE_PREVIEW").expect("Set CLAY_GUIDE_PREVIEW");
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(std::path::Path::new(&directory), [1300, 860]);
    g.panel(Tool::Brush, Dock::Right);
    g.panel(Tool::Alpha, Dock::Right);
    g.app.ui.alphas.selected = Some(crate::ui::alphas::Selection::Builtin(7));
    let handle = |g: &Guide| {
        g.text_positions
            .iter()
            .find_map(|(text, pos)| (text == "Drag to resize library").then_some(*pos))
    };
    // Scroll the preceding brush controls out of view, keeping room below the handle.
    for _ in 0..40 {
        g.frame(vec![]);
        if handle(&g).is_some_and(|pos| (200. ..720.).contains(&pos.y)) {
            break;
        }
        let sidebar_margin = 1300. - g.app.ui.preferences.right_width + 12.;
        g.frame(vec![
            egui::Event::PointerMoved(Pos2::new(sidebar_margin, 500.)),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0., -60.),
                modifiers: egui::Modifiers::NONE,
            },
        ]);
    }
    g.save("alpha-library-crowded-before");
    let start = handle(&g).expect("visible library resize handle");
    assert!((200. ..720.).contains(&start.y));
    g.frame(vec![
        egui::Event::PointerMoved(start),
        primary_event(start, true),
    ]);
    let end = start + Vec2::new(0., 70.);
    for step in 1..=10 {
        g.frame(vec![egui::Event::PointerMoved(
            start.lerp(end, step as f32 / 10.),
        )]);
    }
    g.frame(vec![primary_event(end, false)]);
    g.save("alpha-library-crowded-after");
    let resized = handle(&g).unwrap();
    assert!(
        (resized.y - start.y - 70.).abs() < 2.,
        "the library must grow below the brush panel: {start:?} -> {resized:?}"
    );
}

fn review_stencil_controls(g: &mut Guide) {
    let before = g.app.document.geometry_snapshot();
    g.panel(Tool::Alpha, Dock::Hidden);
    let (rect, _) = g.frame(vec![]);
    g.frame(vec![]);
    let unit = rect.width().min(rect.height());
    let start = rect.center() - Vec2::new(0., unit * 0.25 + 19.);
    let end = start + Vec2::new(60., 30.);
    g.frame(vec![
        egui::Event::PointerMoved(start),
        primary_event(start, true),
    ]);
    g.frame(vec![egui::Event::PointerMoved(end)]);
    g.frame(vec![primary_event(end, false)]);
    assert!((g.app.document.stencil().unwrap().position[0] - 60. / unit).abs() < 1e-5);
    g.save("alpha-stencil-controls");
    click_guide_label(g, "Reset placement");
    assert_eq!(g.app.document.stencil().unwrap().position, [0.; 2]);
    click_guide_label(g, "Stencil enabled");
    assert!(!g.app.document.stencil().unwrap().enabled);
    click_guide_label(g, "Remove stencil");
    assert!(g.app.document.stencil().is_none());
    assert!(g.app.document.geometry_snapshot() == before);
}

#[test]
#[ignore = "renders viewport function menus; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn viewport_context_menu_offscreen_review() {
    let directory = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    for size in [[1100, 800], [640, 480]] {
        let mut g = Guide::new(&directory, size);
        g.interactive = true;
        g.app
            .document
            .replace_geometry(crate::sculpt::Geometry::new(
                Primitive::for_kind(PrimitiveKind::Cube).mesh().unwrap(),
            ))
            .unwrap();
        g.app.dispatch(Command::ModelingMode(true), &g.ctx);
        g.frame(vec![]);
        let history = g.app.document.history_counts();
        let before = g.app.document.geometry_snapshot();
        // The quick popup uses its configurable keyboard route; the toolbar's
        // labelled Modeling menu provides the same modelling controls directly.
        let shortcut = g
            .app
            .ui
            .preferences
            .shortcut(&Action::ViewportContextMenu)
            .unwrap()
            .clone();
        let _ = g.ctx.run(
            egui::RawInput {
                events: vec![egui::Event::Key {
                    key: egui::Key::from_name(&shortcut.key).unwrap(),
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers {
                        ctrl: shortcut.ctrl,
                        shift: shortcut.shift,
                        alt: shortcut.alt,
                        mac_cmd: shortcut.command,
                        command: shortcut.command || shortcut.ctrl,
                    },
                }],
                ..Default::default()
            },
            |ctx| g.app.shortcuts(ctx),
        );
        assert!(g.app.ui.viewport_menu.context.is_some());
        g.app.ui.viewport_menu.position =
            Some(egui::pos2(size[0] as f32 - 10., size[1] as f32 - 10.));
        g.save(&format!("viewport-menu-{}", size[0]));
        click_guide_label(&mut g, "Edge");
        assert_eq!(g.app.ui.modeling.mode, crate::viewport::ComponentMode::Edge);
        assert!(g.app.ui.viewport_menu.context.is_some());
        click_guide_label(&mut g, "Parallel edges");
        assert_eq!(g.app.ui.modeling.span, crate::viewport::SelectionSpan::Ring);
        assert!(g.app.ui.viewport_menu.context.is_some());
        g.save(&format!("viewport-menu-edge-{}", size[0]));
        click_guide_label(&mut g, "Vertex");
        assert_eq!(
            g.app.ui.modeling.mode,
            crate::viewport::ComponentMode::Vertex
        );
        click_guide_label(&mut g, "Connected");
        assert_eq!(
            g.app.ui.modeling.span,
            crate::viewport::SelectionSpan::Connected
        );
        click_guide_label(&mut g, "Face");
        assert_eq!(g.app.ui.modeling.mode, crate::viewport::ComponentMode::Face);
        assert_eq!(g.app.ui.viewport_menu.selected, 0);
        // Up from the first selector wraps to the last function and reveals it,
        // including when the small-window menu needs to scroll.
        for pressed in [true, false] {
            g.frame(vec![egui::Event::Key {
                key: egui::Key::ArrowUp,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }]);
        }
        g.save(&format!("viewport-menu-keyboard-{}", size[0]));
        let point = g
            .text_positions
            .iter()
            .find(|(text, _)| text == "Split face")
            .expect("last Modeling function remains available")
            .1;
        assert!(point.y > 0. && point.y < size[1] as f32 - 10.);
        click_guide_label(&mut g, "Split face");
        assert_eq!(
            g.app.ui.modeling.tool,
            crate::viewport::ModelTool::FaceSplit
        );
        assert!(g.app.ui.viewport_menu.context.is_none());
        click_guide_label(&mut g, "Modeling");
        g.save(&format!("modeling-bar-menu-{}", size[0]));
        let pin = g
            .ctx
            .data(|d| d.get_temp::<egui::Rect>(egui::Id::new(("icon_button", "Pin menu open"))))
            .unwrap()
            .center();
        g.frame(vec![
            egui::Event::PointerMoved(pin),
            primary_event(pin, true),
        ]);
        g.frame(vec![primary_event(pin, false), egui::Event::PointerGone]);
        g.save(&format!("modeling-pinned-{}", size[0]));
        assert_eq!(
            g.app.ui.preferences.pinned_menus[0].menu,
            BuiltinMenu::Modeling
        );
        let unpin = g
            .ctx
            .data(|d| d.get_temp::<egui::Rect>(egui::Id::new(("icon_button", "Unpin menu"))))
            .unwrap()
            .center();
        assert!(unpin.y >= 0. && unpin.y < size[1] as f32);
        g.frame(vec![
            egui::Event::PointerMoved(unpin),
            primary_event(unpin, true),
        ]);
        g.frame(vec![primary_event(unpin, false), egui::Event::PointerGone]);
        assert!(g.app.ui.preferences.pinned_menus.is_empty());
        for dock in [Dock::Left, Dock::Right] {
            g.app.dispatch(
                Command::ModelingComponent(crate::viewport::ComponentMode::Face),
                &g.ctx,
            );
            g.app.ui.preferences.dock_menu(BuiltinMenu::Modeling, dock);
            g.app.ui.narrow_panel = Some(dock);
            g.frame(vec![]);
            click_guide_label(&mut g, "Edge");
            g.save(&format!("modeling-docked-{dock:?}-top-{}", size[0]));
            for _ in 0..8 {
                if g.text_positions
                    .iter()
                    .any(|(text, point)| text == "Parallel edges" && point.y < size[1] as f32 - 20.)
                {
                    break;
                }
                let x = if dock == Dock::Left {
                    120.
                } else {
                    size[0] as f32 - 120.
                };
                g.frame(vec![
                    egui::Event::PointerMoved(Pos2::new(x, size[1] as f32 - 40.)),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: Vec2::new(0., -60.),
                        modifiers: egui::Modifiers::NONE,
                    },
                ]);
                g.frame(vec![egui::Event::PointerGone]);
            }
            click_guide_label(&mut g, "Parallel edges");
            assert_eq!(g.app.ui.modeling.span, crate::viewport::SelectionSpan::Ring);
            g.save(&format!("modeling-docked-{dock:?}-{}", size[0]));
        }
        g.app.ui.preferences.undock_menu(BuiltinMenu::Modeling);
        g.app.ui.preferences.selection_mode = preferences::SelectionMode::Mask;
        g.app
            .dispatch(Command::Action(Action::MaskVisibilityMenu), &g.ctx);
        g.save(&format!("quick-mask-{}", size[0]));
        assert!(
            g.text_positions
                .iter()
                .any(|(t, _)| t.starts_with("Surface brush"))
        );
        click_viewport_menu_label(&mut g, "Visibility");
        g.save(&format!("quick-visibility-{}", size[0]));
        assert_eq!(
            g.app.ui.viewport_menu.context,
            Some(crate::ui::context_menu::ViewportMenuContext::Visibility)
        );
        g.app.ui.viewport_menu.context = None;
        for components in [true, false] {
            g.app.dispatch(Command::ModelingMode(components), &g.ctx);
            g.app
                .dispatch(Command::Action(Action::TransformMenu), &g.ctx);
            g.save(&format!("quick-transform-{components}-{}", size[0]));
            let label = if components {
                "Selected components"
            } else {
                "Active object"
            };
            assert!(g.text_positions.iter().any(|(t, _)| t == label));
            g.app.ui.viewport_menu.context = None;
        }
        assert_eq!(g.app.document.geometry_snapshot(), before);
        assert_eq!(g.app.document.history_counts(), history);
        g.app.viewport.destroy_renderer();
    }
}

#[test]
#[ignore = "universal transform visual review; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn universal_transform_offscreen_review() {
    let directory = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    for size in [[1100, 800], [640, 480]] {
        let mut g = Guide::new(&directory, size);
        g.interactive = true;
        g.app.camera.yaw = 0.55;
        g.app.camera.pitch = 0.35;
        g.app
            .dispatch(Command::Action(Action::UniversalTransform), &g.ctx);
        let rect = g.frame(vec![]).0;
        let before = g.app.document.geometry_snapshot();
        let history = g.app.document.history_counts();
        g.save(&format!("universal-oblique-{}", size[0]));
        let start = rect.center();
        let end = start + Vec2::new(20., 10.);
        g.frame(vec![
            egui::Event::PointerMoved(start),
            primary_event(start, true),
        ]);
        assert!(g.app.viewport.session.gesture == Some(Gesture::Transform));
        g.frame(vec![egui::Event::PointerMoved(end)]);
        g.frame(vec![primary_event(end, false)]);
        g.save(&format!("universal-pivot-moved-{}", size[0]));
        assert_eq!(g.app.document.geometry_snapshot(), before);
        assert_eq!(g.app.document.history_counts(), history);
        g.app.camera.yaw = 0.;
        g.app.camera.pitch = 0.;
        g.app.dispatch(Command::ResetTransformPivot, &g.ctx);
        g.save(&format!("universal-front-{}", size[0]));
        g.app
            .dispatch(Command::Action(Action::UniversalTransform), &g.ctx);
        assert_eq!(
            g.app.ui.transform_mode,
            crate::viewport::TransformMode::Sculpt
        );
        g.app.viewport.destroy_renderer();
    }
}

#[test]
#[ignore = "shared selection visual review; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn shared_selection_offscreen_review() {
    fn click_tab(g: &mut Guide, label: &str) {
        g.frame(vec![]);
        let point = g
            .text_positions
            .iter()
            .rev()
            .find(|(text, _)| text == label)
            .unwrap()
            .1;
        g.frame(vec![
            egui::Event::PointerMoved(point),
            primary_event(point, true),
        ]);
        g.frame(vec![primary_event(point, false)]);
    }
    let directory = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1100, 800]);
    g.interactive = true;
    g.panel(Tool::Library, Dock::Left);
    let rect = g.frame(vec![]).0;
    let before = g.app.document.geometry_snapshot();
    let selected = g.app.ui.selected;
    g.modifiers = egui::Modifiers::CTRL | egui::Modifiers::SHIFT;
    g.frame(vec![egui::Event::PointerMoved(rect.center())]);
    g.app.open_quick_menu(&g.ctx, Action::MaskVisibilityMenu);
    g.save("shared-selection-menu");
    assert!(g.text_positions.iter().any(|(t, _)| t == "Clear mask"));
    assert!(g.text_positions.iter().any(|(t, _)| t == "Show all"));
    click_tab(&mut g, "Mask");
    g.save("shared-selection-mask-menu");
    assert!(g.text_positions.iter().any(|(t, _)| t == "Clear mask"));
    assert!(g.text_positions.iter().any(|(t, _)| t == "Show all"));
    g.app.ui.viewport_menu.context = None;
    g.frame(vec![egui::Event::PointerMoved(rect.center())]);
    g.save("shared-selection-mask");
    assert!(g.app.ui.mask_active);
    assert!(
        g.app
            .ui
            .highlighted_brush_index(&g.app.document, &g.ctx)
            .is_none()
    );
    let mask = g
        .app
        .ui
        .preferences
        .mask_preset
        .brush_index(&g.app.document)
        .unwrap();
    assert!(
        g.text_positions
            .iter()
            .any(|(t, _)| t == &g.app.document.brushes()[mask].name)
    );
    assert!(!g.text_positions.iter().any(|(t, _)| t == "Selection"));
    g.app.open_quick_menu(&g.ctx, Action::MaskVisibilityMenu);
    g.frame(vec![]);
    click_tab(&mut g, "Visibility");
    g.app.ui.viewport_menu.context = None;
    g.frame(vec![egui::Event::PointerMoved(rect.center())]);
    g.save("shared-selection-visibility");
    assert!(!g.app.ui.mask_active);
    assert!(g.app.temporary_visibility_active(&g.ctx));
    assert!(
        g.app
            .ui
            .highlighted_brush_index(&g.app.document, &g.ctx)
            .is_none()
    );
    let mask = g
        .app
        .ui
        .preferences
        .mask_preset
        .brush_index(&g.app.document)
        .unwrap();
    assert!(
        g.text_positions
            .iter()
            .any(|(t, _)| t == &g.app.document.brushes()[mask].name)
    );
    assert!(!g.text_positions.iter().any(|(t, _)| t == "Selection"));
    g.modifiers = egui::Modifiers::NONE;
    g.save("shared-selection-released");
    assert!(!g.app.ui.selection_brush_active());
    assert_eq!(
        g.app.ui.highlighted_brush_index(&g.app.document, &g.ctx),
        Some(selected)
    );
    assert_eq!(g.app.document.geometry_snapshot(), before);
    g.app.viewport.destroy_renderer();
}

#[test]
#[ignore = "mesh refinement interactive review; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn mesh_refinement_offscreen_review() {
    use crate::sculpt::Geometry;
    use crate::viewport::ModelTool;
    let directory = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1200, 850]);
    g.interactive = true;
    g.app
        .document
        .replace_geometry(Geometry::new(crate::sculpt::relaxation_fixture()))
        .unwrap();
    g.app.camera.yaw = 0.22;
    g.app.camera.pitch = -0.3;
    g.app.camera.zoom = 0.8;
    g.save("relaxation-shaded-before");
    g.app.ui.wire = true;
    g.save("relaxation-wire-before");
    let before = g.app.document.geometry_snapshot();
    g.app.dispatch(Command::Action(Action::RelaxMesh), &g.ctx);
    g.app.ui.projection.relaxation_options.iterations = 10;
    g.app.camera.pan = Vec2::new(210., 0.);
    assert!(g.app.ui.projection.open, "{}", g.app.ui.status);
    g.save("relaxation-controls-before");
    click_guide_label(&mut g, "Preview relaxation");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while g.app.ui.projection.busy {
        g.app.poll_projection();
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(
        g.app.ui.projection.report.as_ref().unwrap().can_apply(),
        "{}",
        g.app.ui.status
    );
    assert_eq!(g.app.document.geometry_snapshot(), before);
    let preview = &g.app.projection.draft.as_ref().unwrap().mesh;
    let volume = |mesh: &crate::sculpt::Mesh| {
        mesh.triangles
            .iter()
            .map(|t| mesh.vertices[t[0]].dot(mesh.vertices[t[1]].cross(mesh.vertices[t[2]])) / 6.)
            .sum::<f32>()
    };
    let aspect = |mesh: &crate::sculpt::Mesh| {
        let values: Vec<_> = mesh
            .quads
            .iter()
            .filter(|q| q.iter().all(|&i| mesh.vertices[i].2 > 0.6))
            .map(|q| {
                let lengths: Vec<_> = (0..4)
                    .map(|i| (mesh.vertices[q[i]] - mesh.vertices[q[(i + 1) % 4]]).len())
                    .collect();
                lengths.iter().copied().fold(0., f32::max)
                    / lengths.iter().copied().fold(f32::INFINITY, f32::min)
            })
            .collect();
        values.iter().sum::<f32>() / values.len() as f32
    };
    let report = format!(
        "{}\nVertices: {} -> {}\nTriangles: {} -> {}\nMean front-quad edge aspect: {:.6} -> {:.6}\nVolume: {:.6} -> {:.6}\n",
        g.app.ui.projection.report.as_ref().unwrap().summary(),
        before.mesh.vertices.len(),
        preview.vertices.len(),
        before.mesh.triangles.len(),
        preview.triangles.len(),
        aspect(&before.mesh),
        aspect(preview),
        volume(&before.mesh),
        volume(preview)
    );
    std::fs::write(directory.join("relaxation-measurements.txt"), report).unwrap();
    g.save("relaxation-controls-preview");
    click_guide_label(&mut g, "Apply relaxation");
    assert_eq!(g.app.document.undo_label(), Some("Relax mesh"));
    g.app.camera.pan = Vec2::ZERO;
    g.save("relaxation-wire-after");
    g.app.ui.wire = false;
    g.save("relaxation-shaded-after");
    let after = g.app.document.geometry_snapshot();
    g.app.dispatch(Command::Undo, &g.ctx);
    assert_eq!(g.app.document.geometry_snapshot(), before);
    g.app.dispatch(Command::Redo, &g.ctx);
    assert_eq!(g.app.document.geometry_snapshot(), after);
    g.app.dispatch(Command::OpenRelaxation, &g.ctx);
    g.frame(vec![slice_key(egui::Key::Escape, true)]);
    g.frame(vec![slice_key(egui::Key::Escape, false)]);
    assert!(!g.app.ui.projection.open);
    assert_eq!(g.app.document.geometry_snapshot(), after);
    drop(g);

    let mut g = Guide::new(&directory, [1100, 1120]);
    g.interactive = true;
    let mut p = Primitive::for_kind(PrimitiveKind::Cube);
    p.divisions = [4; 3];
    g.app
        .document
        .replace_geometry(Geometry::new(p.mesh().unwrap()))
        .unwrap();
    g.app.camera.yaw = 0.;
    g.app.camera.pitch = 0.;
    g.app.ui.wire = true;
    g.app.dispatch(Command::ModelingMode(true), &g.ctx);
    g.app.dispatch(
        Command::Action(Action::ModelTool(ModelTool::PointSplit)),
        &g.ctx,
    );
    g.app
        .ui
        .preferences
        .dock_menu(BuiltinMenu::Modeling, Dock::Right);
    g.app.ui.modeling.construction.crease = true;
    reach_sidebar_control(&mut g, "Double ring sides (4 to 8)");
    g.save("split-point-controls");
    click_guide_label(&mut g, "Double ring sides (4 to 8)");
    assert!(g.app.ui.modeling.construction.double_ring);
    let rect = g.frame(vec![]).0;
    let start = rect.center();
    let before = g.app.document.geometry_snapshot();
    g.frame(vec![
        egui::Event::PointerMoved(start),
        primary_event(start, true),
    ]);
    g.frame(vec![egui::Event::PointerMoved(start + Vec2::new(0., -14.))]);
    g.save("split-point-octagon-preview");
    assert_eq!(g.app.document.geometry_snapshot(), before);
    g.frame(vec![primary_event(start + Vec2::new(0., -14.), false)]);
    assert_eq!(
        g.app.document.mesh().creases.len(),
        8,
        "{}",
        g.app.ui.status
    );
    g.save("split-point-octagon-result");
    g.app.dispatch(Command::Undo, &g.ctx);
    assert_eq!(g.app.document.geometry_snapshot(), before);
    drop(g);
    let mut g = Guide::new(&directory, [640, 480]);
    g.interactive = true;
    g.app.dispatch(Command::OpenRelaxation, &g.ctx);
    g.save("relaxation-small-top");
    g.frame(vec![
        egui::Event::PointerMoved(Pos2::new(250., 300.)),
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: Vec2::new(0., -900.),
            modifiers: Default::default(),
        },
    ]);
    g.save("relaxation-small-bottom");
    click_guide_label(&mut g, "Cancel");
    assert!(!g.app.ui.projection.open);
}

#[test]
#[ignore = "manual Inflate/Relax visual review; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn inflate_relaxation_manual_capture() {
    use crate::sculpt::Geometry;
    let directory = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1000, 850]);
    g.toolbar = false;
    g.app
        .document
        .replace_geometry(Geometry::new(crate::sculpt::inflated_relaxation_fixture()))
        .unwrap();
    g.app.camera.yaw = 0.45;
    g.app.camera.pitch = -0.3;
    g.app.camera.zoom = 0.8;
    g.save("inflate-relaxation-shaded-before");
    g.app.ui.wire = true;
    g.save("inflate-relaxation-wire-before");
    let mesh = g.app.document.mesh();
    let (out, report) = mesh
        .relax_mesh(
            mesh,
            crate::sculpt::RelaxationOptions {
                strength: 1.,
                iterations: 30,
                max_deviation: 0.01,
            },
            &|| false,
        )
        .unwrap();
    std::fs::write(
        directory.join("inflate-relaxation-measurements.txt"),
        report.summary(),
    )
    .unwrap();
    g.app.document.replace_geometry(Geometry::new(out)).unwrap();
    g.save("inflate-relaxation-wire-after");
    g.app.ui.wire = false;
    g.save("inflate-relaxation-shaded-after");
    drop(g);
}

#[test]
#[ignore = "manual Relax brush visual review; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn relax_brush_manual_capture() {
    use crate::sculpt::{Brush, Dab, Geometry, Kind, Vec3};
    let directory = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1000, 850]);
    g.toolbar = false;
    g.app
        .document
        .replace_geometry(Geometry::new(crate::sculpt::inflated_relaxation_fixture()))
        .unwrap();
    g.app.camera.yaw = 0.45;
    g.app.camera.pitch = -0.3;
    g.app.camera.zoom = 0.8;
    g.app.ui.selected = g
        .app
        .document
        .brushes()
        .iter()
        .position(|b| b.kind == Kind::Relax)
        .unwrap();
    g.save("relax-brush-shaded-before");
    g.app.ui.wire = true;
    g.save("relax-brush-wire-before");
    let mut brush = Brush::new(Kind::Relax);
    brush.strength = 1.;
    brush.relax_tolerance = 0.01;
    for _ in 0..3 {
        for _ in 0..12 {
            g.app.document.apply_dab(
                &brush,
                Dab {
                    center: Vec3(0., 0., 1.1),
                    normal: Vec3(0., 0., 1.),
                    right: Vec3(1., 0., 0.),
                    up: Vec3(0., 1., 0.),
                    radius: 1.5,
                    pressure: 1.,
                    delta: Vec3::default(),
                    invert: false,
                },
            );
        }
        g.app.document.end_stroke();
    }
    g.save("relax-brush-wire-after");
    g.app.ui.wire = false;
    g.save("relax-brush-shaded-after");
    g.app
        .document
        .update_brush(g.app.ui.selected, brush)
        .unwrap();
    g.panel(Tool::Brush, Dock::Right);
    g.save("relax-brush-controls");
    g.app.viewport.destroy_renderer();
}

#[test]
#[ignore = "manual studio comparison; requires Vulkan, CLAY_GUIDE_PREVIEW and optional CLAY_REVIEW_PROJECT/CLAY_REVIEW_LIGHTING"]
fn studio_defaults_manual_capture() {
    let directory = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [900, 900]);
    g.toolbar = false;
    g.save("default-material-sphere");
    if let Ok(path) = std::env::var("CLAY_REVIEW_PROJECT") {
        let project = crate::persistence::load_project(&path).unwrap();
        g.app.document.replace_project(project, &path).unwrap();
    }
    let reference = std::env::var("CLAY_REVIEW_LIGHTING")
        .ok()
        .map(|path| crate::persistence::read_json::<crate::lighting::Lighting>(&path).unwrap());
    for (view, yaw, pitch) in [("front", 0., 0.), ("quarter", 0.84, 0.56)] {
        g.app.camera.yaw = yaw;
        g.app.camera.pitch = pitch;
        if let Some(reference) = &reference {
            g.app.ui.preferences.lighting = reference.clone();
            g.save(&format!("studio-reference-{view}"));
        }
        g.app.ui.preferences.lighting = Default::default();
        g.save(&format!("studio-default-{view}"));
    }
    g.app.viewport.destroy_renderer();
}

#[test]
#[ignore = "manual material gallery and paint controls; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn material_examples_manual_capture() {
    use crate::sculpt::Material;
    let directory = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(
        directory.join("materials.json"),
        serde_json::to_string_pretty(&Material::examples()).unwrap(),
    )
    .unwrap();
    let mut g = Guide::new(&directory, [1200, 1400]);
    g.interactive = true;
    g.app.ui.show_polygroups = true;
    g.app
        .dispatch(Command::Action(Action::NewBrush("Paint".into())), &g.ctx);
    g.app.camera.yaw = 0.;
    g.app.camera.pitch = 0.;
    assert!(!g.app.ui.show_polygroups);
    g.app
        .ui
        .preferences
        .dock_menu(BuiltinMenu::Materials, Dock::Right);
    reach_sidebar_control(&mut g, "Drag to resize materials");
    g.frame(vec![]);
    let handle = g
        .text_positions
        .iter()
        .find(|(text, _)| text == "Drag to resize materials")
        .unwrap()
        .1;
    g.frame(vec![
        egui::Event::PointerMoved(handle),
        primary_event(handle, true),
    ]);
    let end = handle + Vec2::new(0., 240.);
    g.frame(vec![egui::Event::PointerMoved(end)]);
    g.frame(vec![primary_event(end, false)]);
    for (index, (name, material)) in Material::examples().into_iter().enumerate() {
        click_sidebar_label(&mut g, name);
        let brush = g.app.document.brushes()[g.app.ui.selected].clone();
        g.app.dispatch(Command::FillAllMaterial(brush), &g.ctx);
        assert!(
            (0..g.app.document.mesh().vertices.len())
                .all(|i| g.app.document.mesh().material(i) == material.with_link(index as u64 + 1)),
            "{name}: brush {:?}, sample {:?}",
            g.app.document.brushes()[g.app.ui.selected].material,
            g.app.document.mesh().material(0)
        );
        g.save(&format!("material-{index}"));
    }
    // Verify a real pointer stroke paints only its footprint and leaves geometry fixed.
    let before = g.app.document.geometry_snapshot();
    // Contrast the local stroke with the teal Default clay assigned last.
    click_sidebar_label(&mut g, "Red plastic");
    let mut brush = g.app.document.brushes()[g.app.ui.selected].clone();
    brush.radius = 65.;
    g.app
        .document
        .update_brush(g.app.ui.selected, brush)
        .unwrap();
    let rect = g.frame(vec![]).0;
    let point = rect.center();
    g.frame(vec![
        egui::Event::PointerMoved(point),
        primary_event(point, true),
    ]);
    g.frame(vec![egui::Event::PointerMoved(point + Vec2::new(60., 30.))]);
    g.frame(vec![
        primary_event(point + Vec2::new(60., 30.), false),
        egui::Event::PointerGone,
    ]);
    assert_ne!(g.app.document.mesh().materials, before.mesh.materials);
    assert_eq!(g.app.document.mesh().vertices, before.mesh.vertices);
    g.save("material-painted-stroke");
    g.app.dispatch(Command::Undo, &g.ctx);
    assert_eq!(g.app.document.geometry_snapshot(), before);
}

/// Reveal a control through the outer sidebar, including after a previous action
/// left the artist scrolled to a different part of the workspace.
fn reach_sidebar_control(g: &mut Guide, label: &str) -> Pos2 {
    let viewport_top = g.frame(vec![]).0.top();
    let visible = |g: &Guide| {
        g.visible_text_positions.iter().rev().find_map(|(text, p)| {
            (text == label
                && p.x >= g.size[0] as f32 - g.app.ui.preferences.right_width
                && p.y > viewport_top + 4.
                && p.y < g.ctx.content_rect().bottom() - 8.)
                .then_some(*p)
        })
    };
    g.frame(vec![]);
    if let Some(point) = visible(g) {
        return point;
    }
    let margin = g.size[0] as f32 - g.app.ui.preferences.right_width + 12.;
    g.frame(vec![
        egui::Event::PointerMoved(Pos2::new(margin, 500.)),
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: Vec2::new(0., 10000.),
            modifiers: Default::default(),
        },
    ]);
    for _ in 0..45 {
        g.frame(vec![]);
        if let Some(point) = visible(g) {
            return point;
        }
        let margin = g.size[0] as f32 - g.app.ui.preferences.right_width + 12.;
        g.frame(vec![
            egui::Event::PointerMoved(Pos2::new(margin, 500.)),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0., -200.),
                modifiers: Default::default(),
            },
        ]);
    }
    g.save("sidebar-control-unreachable");
    panic!(
        "Sidebar control {label} must be reachable; captured sidebar-control-unreachable.png. Visible text: {:?}",
        g.text_positions
    );
}
fn click_paint_control(g: &mut Guide, label: &str) {
    reach_sidebar_control(g, label);
    click_guide_label(g, label);
}

#[test]
#[ignore = "requires Vulkan; checks the Paint palette picker and captures its placement"]
fn paint_palette_picker_offscreen_review() {
    let directory = std::env::temp_dir().join("clay-paint-palette");
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1200, 900]);
    g.interactive = true;
    g.app
        .dispatch(Command::AddBrush(crate::sculpt::Kind::Paint), &g.ctx);
    g.panel(Tool::Brush, Dock::Right);
    let mut brush = g.app.document.brushes()[g.app.ui.selected].clone();
    brush.material.base_color = g.app.ui.preferences.materials.palette[0];
    brush.texture_colour = Some([2., 1., 0.5]);
    g.app
        .document
        .update_brush(g.app.ui.selected, brush.clone())
        .unwrap();
    let palette = g.app.ui.preferences.materials.palette.clone();
    let geometry = g.app.document.geometry_snapshot();

    click_paint_control(&mut g, "+ Colour");
    g.save("paint-palette-picker");
    assert!(egui::Popup::is_any_open(&g.ctx));
    assert!(
        g.text_positions
            .iter()
            .any(|(text, _)| text == "Add palette colour")
    );
    assert_eq!(g.app.ui.preferences.materials.palette, palette);
    click_guide_label(&mut g, "Cancel");
    assert!(!egui::Popup::is_any_open(&g.ctx));
    assert!(g.app.document.brushes()[g.app.ui.selected] == brush);

    // An existing colour still opens the picker, without adding a duplicate.
    click_paint_control(&mut g, "+ Colour");
    click_guide_label(&mut g, "Add colour");
    assert!(!egui::Popup::is_any_open(&g.ctx));
    assert_eq!(g.app.ui.preferences.materials.palette, palette);
    assert_eq!(
        g.app.document.brushes()[g.app.ui.selected].texture_colour,
        None
    );

    click_paint_control(&mut g, "+ Colour");
    g.frame(vec![]);
    // Click the centre of the saturation/value square below the RGB controls.
    let title = g
        .text_positions
        .iter()
        .find(|(text, _)| text == "Add palette colour")
        .unwrap()
        .1;
    let point = title + Vec2::new(0., 140.);
    g.frame(vec![
        egui::Event::PointerMoved(point),
        primary_event(point, true),
    ]);
    g.frame(vec![primary_event(point, false)]);
    assert!(
        egui::Popup::is_any_open(&g.ctx),
        "Editing must keep the picker open"
    );
    assert_eq!(g.app.ui.preferences.materials.palette, palette);
    click_guide_label(&mut g, "Add colour");
    assert!(!egui::Popup::is_any_open(&g.ctx));
    let colour = g.app.document.brushes()[g.app.ui.selected]
        .material
        .base_color;
    assert_ne!(colour, brush.material.base_color);
    assert_eq!(
        g.app.ui.preferences.materials.palette.len(),
        palette.len() + 1
    );
    assert_eq!(g.app.ui.preferences.materials.palette.last(), Some(&colour));
    assert_eq!(g.app.document.geometry_snapshot(), geometry);
    g.save("paint-palette-added");
}

#[test]
#[ignore = "requires Vulkan; clicks project material, copy, palette, sampler, layers and explicit library save"]
fn material_controls_offscreen_review() {
    use crate::sculpt::{Kind, Material};
    let directory = std::env::var("CLAY_GUIDE_PREVIEW")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir().join("clay-material-controls"));
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1200, 1000]);
    g.interactive = true;
    g.app.ui.show_polygroups = true;
    g.app.dispatch(Command::AddBrush(Kind::Paint), &g.ctx);
    assert!(!g.app.ui.show_polygroups);
    g.app.camera.yaw = 0.;
    g.app.camera.pitch = 0.;
    g.panel(Tool::Brush, Dock::Hidden);
    g.app
        .ui
        .preferences
        .dock_menu(BuiltinMenu::Materials, Dock::Right);
    g.frame(vec![]);
    reach_sidebar_control(&mut g, "Drag to resize materials");
    let handle = |g: &Guide| {
        g.text_positions
            .iter()
            .find_map(|(text, pos)| (text == "Drag to resize materials").then_some(*pos))
            .unwrap()
    };
    let geometry = g.app.document.geometry_snapshot();
    let material = g.app.document.brushes()[g.app.ui.selected].material.clone();
    // Exercise both resize directions, then expose three rows of regular presets.
    for delta in [72., -72., 88.] {
        let start = handle(&g);
        g.frame(vec![
            egui::Event::PointerMoved(start),
            primary_event(start, true),
        ]);
        let end = start + Vec2::new(0., delta);
        g.frame(vec![egui::Event::PointerMoved(end)]);
        g.frame(vec![primary_event(end, false)]);
        g.frame(vec![]);
        assert!(
            (handle(&g).y - start.y - delta).abs() < 2.,
            "Library height follows drag distance: start {}, end {}, delta {delta}",
            start.y,
            handle(&g).y
        );
    }
    assert_eq!(g.app.document.geometry_snapshot(), geometry);
    assert_eq!(
        g.app.document.brushes()[g.app.ui.selected].material,
        material
    );
    g.panel(Tool::Brush, Dock::Right);
    click_paint_control(&mut g, "Copper");
    let before = g.app.document.geometry_snapshot();
    let (rect, pixels_before) = g.frame(vec![egui::Event::PointerGone]);
    let point = rect.center();
    g.frame(vec![
        egui::Event::PointerMoved(point),
        primary_event(point, true),
    ]);
    g.frame(vec![primary_event(point, false)]);
    let pixels_after = g.frame(vec![]).1;
    assert!(
        pixels_before
            .as_chunks::<4>()
            .0
            .iter()
            .zip(pixels_after.as_chunks::<4>().0.iter())
            .filter(|(a, b)| a[..3].iter().zip(&b[..3]).any(|(a, b)| a.abs_diff(*b) > 8))
            .count()
            > 500
    );
    assert_eq!(g.app.document.mesh().vertices, before.mesh.vertices);
    g.app.dispatch(Command::Undo, &g.ctx);
    assert_eq!(g.app.document.geometry_snapshot(), before);
    click_paint_control(&mut g, "Fill all vertices");
    assert!(
        g.app
            .document
            .mesh()
            .materials
            .iter()
            .all(|m| *m == Material::examples()[4].1.with_link(5))
    );
    click_paint_control(&mut g, "Edit shared project material");
    click_paint_control(&mut g, "Copy material");
    assert!(
        g.app.ui.preferences.materials.copies.is_empty(),
        "Project copy does not publish to personal library"
    );
    let copy = g.app.document.brushes()[g.app.ui.selected]
        .material
        .primary_asset()
        .unwrap();
    assert_ne!(copy, 5);
    assert!(
        g.app
            .document
            .materials()
            .iter()
            .any(|asset| asset.id == copy)
    );
    click_paint_control(&mut g, "Save to personal library");
    assert_eq!(g.app.ui.preferences.materials.copies.len(), 1);
    click_paint_control(&mut g, "+ Colour");
    click_guide_label(&mut g, "Add colour");
    assert!(
        g.app
            .ui
            .preferences
            .materials
            .palette
            .contains(&Material::examples()[4].1.base_color)
    );
    click_paint_control(&mut g, "Red plastic");
    assert_eq!(
        g.app.document.brushes()[g.app.ui.selected]
            .material
            .primary_asset(),
        Some(6)
    );
    click_paint_control(&mut g, "Sample colour");
    let before_sample = g.app.document.geometry_snapshot();
    let before_input = g.app.document.brushes()[g.app.ui.selected].material.clone();
    let before_definitions = g.app.document.materials().to_vec();
    let history = g.app.document.history_counts();
    let point = g.frame(vec![]).0.center();
    g.frame(vec![
        egui::Event::PointerMoved(point),
        primary_event(point, true),
    ]);
    g.frame(vec![primary_event(point, false)]);
    assert!(!g.app.ui.materials.sampling);
    assert_eq!(
        g.app.document.brushes()[g.app.ui.selected]
            .material
            .primary_asset(),
        before_input.primary_asset(),
        "Colour sampling preserves the selected material"
    );
    let mut sampled_surface = g.app.document.brushes()[g.app.ui.selected]
        .material
        .unlinked();
    sampled_surface.base_color = before_input.base_color;
    assert_eq!(sampled_surface, before_input.unlinked());
    assert_eq!(g.app.document.materials(), before_definitions);
    for (a, b) in g.app.document.brushes()[g.app.ui.selected]
        .material
        .base_color
        .into_iter()
        .zip(Material::examples()[4].1.base_color)
    {
        assert!((a - b).abs() < 1e-6);
    }
    assert_eq!(g.app.document.geometry_snapshot(), before_sample);
    assert_eq!(g.app.document.history_counts(), history);
    g.save("material-controls");
    // Shared layer edits update existing users, and Undo restores both parts.
    click_paint_control(&mut g, "Red plastic");
    assert_eq!(
        g.app.document.brushes()[g.app.ui.selected]
            .material
            .primary_asset(),
        Some(6)
    );
    click_paint_control(&mut g, "Fill all vertices");
    let before_layers = g.app.document.mesh().material(0);
    click_paint_control(&mut g, "Material layers");
    click_paint_control(&mut g, "Add layer");
    g.frame(vec![]);
    assert_eq!(g.app.document.mesh().material(0).layers[0].weight, 0.5);
    assert_eq!(
        g.app.ui.preferences.materials.values[5],
        Material::examples()[5].1
    );
    click_paint_control(&mut g, "Layer 1");
    g.save("material-layers");
    g.app.document.end_edit();
    let with_layer = g.app.document.geometry_snapshot();
    click_paint_control(&mut g, "Remove layer");
    g.frame(vec![]);
    assert_eq!(g.app.document.mesh().material(0), before_layers);
    assert!(!g.text_positions.iter().any(|(text, _)| text == "Layer 1"));
    g.app.dispatch(Command::Undo, &g.ctx);
    assert_eq!(g.app.document.geometry_snapshot(), with_layer);
    click_paint_control(&mut g, "Reset material");
    g.frame(vec![]);
    assert_eq!(g.app.document.mesh().material(0), before_layers);
    g.save("material-reset");
    g.app.dispatch(Command::Undo, &g.ctx);
    assert_eq!(g.app.document.geometry_snapshot(), with_layer);
    click_paint_control(&mut g, "Remove from project");
    g.frame(vec![]);
    assert!(!g.app.document.materials().iter().any(|a| a.id == 6));
    assert!(!g.app.ui.preferences.materials.hidden_builtins.contains(&6));
    assert_eq!(
        g.app.document.mesh().material(0).values(),
        with_layer.mesh.material(0).values()
    );
    assert!(g.app.document.mesh().material(0).links.is_empty());
    g.app.dispatch(Command::Undo, &g.ctx);
    assert_eq!(g.app.document.geometry_snapshot(), with_layer);
    // Undo restores project users; the brush remains deliberately detached after removal.
    click_paint_control(&mut g, "Red plastic");
    click_paint_control(&mut g, "Hide personal library preset");
    assert!(g.app.ui.preferences.materials.hidden_builtins.contains(&6));
    assert!(g.app.document.materials().iter().any(|a| a.id == 6));
    click_paint_control(&mut g, "Restore built-in materials");
    assert!(g.app.ui.preferences.materials.hidden_builtins.is_empty());
    click_guide_label(&mut g, "Project");
    click_guide_label(&mut g, "Export");
    click_guide_label(&mut g, "PLY…");
    assert_eq!(
        g.app.ui.file_picker.as_ref().unwrap().operation,
        crate::command::FileOperation::Export(
            crate::persistence::material_export::ExportFormat::Ply
        )
    );
    g.save("material-export-picker");
    g.app.dispatch(Command::CancelProjectFile, &g.ctx);
}

#[test]
#[ignore = "requires Vulkan; moves viewport lights through real controls and checks rendered changes"]
fn viewport_lighting_offscreen_review() {
    use crate::{
        lighting::{LightKind, Lighting},
        sculpt::{Brush, Kind, Material},
    };
    let directory = std::env::var("CLAY_GUIDE_PREVIEW")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir().join("clay-lighting-review"));
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1200, 1000]);
    g.interactive = true;
    let mut brush = Brush::new(Kind::Paint);
    brush.material = Material::examples()[4].1.clone();
    g.app.document.fill_all_material(&brush).unwrap();
    g.app
        .ui
        .preferences
        .dock_menu(BuiltinMenu::View, Dock::Right);
    click_guide_label(&mut g, "Lighting");
    g.frame(vec![]);
    // Rename using the actual text field, then toggle the same saved light.
    let name = g
        .text_positions
        .iter()
        .find(|(text, _)| text == "Light name")
        .unwrap()
        .1
        + Vec2::new(0., 25.);
    g.frame(vec![
        egui::Event::PointerMoved(name),
        primary_event(name, true),
    ]);
    g.frame(vec![primary_event(name, false)]);
    g.frame(vec![
        egui::Event::Key {
            key: egui::Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        },
        egui::Event::Text("Studio key".into()),
    ]);
    g.frame(vec![egui::Event::Key {
        key: egui::Key::A,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    }]);
    assert_eq!(g.app.ui.preferences.lighting.lights[0].name, "Studio key");
    let named = g.app.ui.preferences.lighting.lights[0].clone();
    click_guide_label(&mut g, "Light on");
    assert!(!g.app.ui.preferences.lighting.lights[0].enabled);
    g.frame(vec![]);
    assert!(
        g.text_positions
            .iter()
            .any(|(text, _)| text == "Studio key (off)")
    );
    g.save("lighting-named-off");
    click_guide_label(&mut g, "Light on");
    assert_eq!(g.app.ui.preferences.lighting.lights[0], named);
    let (rect, before_pixels) = g.frame(vec![egui::Event::PointerGone]);
    let before = g.app.document.geometry_snapshot();
    let history = g.app.document.history_counts();
    let start = g
        .text_positions
        .iter()
        .find(|(s, _)| s == "Drag to move light")
        .unwrap()
        .1;
    g.frame(vec![
        egui::Event::PointerMoved(start),
        primary_event(start, true),
    ]);
    let end = start + Vec2::new(90., 30.);
    g.frame(vec![egui::Event::PointerMoved(end)]);
    g.frame(vec![primary_event(end, false), egui::Event::PointerGone]);
    let (_, after_pixels) = g.frame(vec![]);
    let changed = (rect.top() as usize..rect.bottom() as usize)
        .flat_map(|y| {
            (rect.left() as usize..rect.right() as usize).map(move |x| ((999 - y) * 1200 + x) * 4)
        })
        .filter(|&i| {
            before_pixels[i..i + 3]
                .iter()
                .zip(&after_pixels[i..i + 3])
                .any(|(a, b)| a.abs_diff(*b) > 12)
        })
        .count();
    assert!(changed > 500, "Moving the light changes the rendered model");
    assert!(
        (g.app.ui.preferences.lighting.lights[0].azimuth
            - Lighting::default().lights[0].azimuth
            - 54.)
            .abs()
            < 1.
    );
    reach_sidebar_control(&mut g, "Point light");
    click_guide_label(&mut g, "Point light");
    assert_eq!(
        g.app.ui.preferences.lighting.lights[0].kind,
        LightKind::Point
    );
    g.save("lighting-point");
    reach_sidebar_control(&mut g, "Reset studio lighting");
    click_guide_label(&mut g, "Reset studio lighting");
    assert_eq!(g.app.ui.preferences.lighting, Lighting::default());
    assert_eq!(g.app.document.geometry_snapshot(), before);
    assert_eq!(g.app.document.history_counts(), history);
    g.save("lighting-studio");
    assert!(!g.app.ui.preferences.lighting.show_controls);
    assert!(
        !g.text_positions
            .iter()
            .any(|(text, _)| text == "Drag light")
    );
    reach_sidebar_control(&mut g, "Show light controls");
    click_guide_label(&mut g, "Show light controls");
    g.frame(vec![]);
    let on = g
        .text_positions
        .iter()
        .filter(|(text, _)| text == "Light on")
        .min_by(|a, b| a.1.x.total_cmp(&b.1.x))
        .unwrap()
        .1;
    g.frame(vec![egui::Event::PointerMoved(on), primary_event(on, true)]);
    g.frame(vec![primary_event(on, false)]);
    assert!(!g.app.ui.preferences.lighting.lights[0].enabled);
    g.frame(vec![egui::Event::PointerMoved(on), primary_event(on, true)]);
    g.frame(vec![primary_event(on, false)]);
    assert!(g.app.ui.preferences.lighting.lights[0].enabled);
    // The viewport widget moves a world-space light in screen directions, while
    // retaining its pointer even after dragging out over the model.
    g.app.camera.yaw = 0.8;
    g.app.camera.pitch = -0.4;
    g.app.ui.preferences.lighting.lights[0].camera_relative = false;
    let camera = g.app.camera;
    let lighting = g.app.ui.preferences.lighting.clone();
    let (_, widget_before) = g.frame(vec![]);
    let pad = |g: &Guide| {
        g.text_positions
            .iter()
            .find(|(text, _)| text == "Drag light")
            .unwrap()
            .1
            - Vec2::new(0., 48.)
    };
    let start = pad(&g);
    g.frame(vec![
        egui::Event::PointerMoved(start),
        primary_event(start, true),
    ]);
    let end = start + Vec2::new(-95., 20.);
    g.frame(vec![egui::Event::PointerMoved(end)]);
    g.frame(vec![primary_event(end, false), egui::Event::PointerGone]);
    let (_, widget_after) = g.frame(vec![]);
    assert_ne!(
        g.app.ui.preferences.lighting.lights[0].azimuth,
        lighting.lights[0].azimuth
    );
    let changed = ((rect.center().y - 100.) as usize..(rect.center().y + 100.) as usize)
        .flat_map(|y| {
            ((rect.center().x - 100.) as usize..(rect.center().x + 100.) as usize)
                .map(move |x| ((999 - y) * 1200 + x) * 4)
        })
        .filter(|&i| {
            widget_before[i..i + 3]
                .iter()
                .zip(&widget_after[i..i + 3])
                .any(|(a, b)| a.abs_diff(*b) > 12)
        })
        .count();
    assert!(
        changed > 500,
        "The light widget changes model pixels, not just the overlay"
    );
    assert_eq!(
        (
            g.app.camera.yaw,
            g.app.camera.pitch,
            g.app.camera.zoom,
            g.app.camera.pan
        ),
        (camera.yaw, camera.pitch, camera.zoom, camera.pan)
    );
    let lighting = g.app.ui.preferences.lighting.clone();
    let start = pad(&g);
    g.frame(vec![
        egui::Event::PointerMoved(start),
        primary_event(start, true),
    ]);
    g.frame(vec![egui::Event::PointerMoved(
        start + Vec2::new(40., -10.),
    )]);
    assert_ne!(g.app.ui.preferences.lighting, lighting);
    g.frame(vec![slice_key(egui::Key::Escape, true)]);
    assert_eq!(g.app.ui.preferences.lighting, lighting);
    g.frame(vec![
        slice_key(egui::Key::Escape, false),
        egui::Event::PointerMoved(rect.center()),
        primary_event(rect.center(), false),
    ]);
    click_guide_label(&mut g, "Point");
    assert_eq!(
        g.app.ui.preferences.lighting.lights[0].kind,
        LightKind::Point
    );
    g.frame(vec![]);
    g.save("lighting-point-widget");
    let distance = g.app.ui.preferences.lighting.lights[0].distance;
    let start = g
        .text_positions
        .iter()
        .find(|(text, _)| text == "Distance")
        .unwrap()
        .1
        + Vec2::new(20., 23.);
    g.frame(vec![
        egui::Event::PointerMoved(start),
        primary_event(start, true),
    ]);
    let end = start + Vec2::new(35., 0.);
    g.frame(vec![egui::Event::PointerMoved(end)]);
    g.frame(vec![primary_event(end, false), egui::Event::PointerGone]);
    assert_ne!(g.app.ui.preferences.lighting.lights[0].distance, distance);
    let (right, up, view) = camera.basis();
    let side = g.app.ui.preferences.lighting.lights[0]
        .vector(right, up, view)
        .dot(view);
    click_guide_label(
        &mut g,
        if side > 0. {
            "Move to back"
        } else {
            "Move to front"
        },
    );
    let flipped = g.app.ui.preferences.lighting.lights[0]
        .vector(right, up, view)
        .dot(view);
    assert!((flipped + side).abs() < 1e-4);
    assert_eq!(g.app.document.geometry_snapshot(), before);
    assert_eq!(g.app.document.history_counts(), history);
    assert_eq!(
        (
            g.app.camera.yaw,
            g.app.camera.pitch,
            g.app.camera.zoom,
            g.app.camera.pan
        ),
        (camera.yaw, camera.pitch, camera.zoom, camera.pan)
    );
    g.save("lighting-viewport-widget");
    click_guide_label(&mut g, "Light");
    g.frame(vec![]);
    assert!(
        !g.text_positions
            .iter()
            .any(|(text, _)| text == "Drag light")
    );
    g.save("lighting-widget-collapsed");
    click_guide_label(&mut g, "Close light controls");
    g.frame(vec![]);
    assert!(!g.app.ui.preferences.lighting.show_controls);
    assert!(
        !g.text_positions
            .iter()
            .any(|(text, _)| text == "Close light controls")
    );
    // Exercise adding/removing lights from a single-light rig.
    g.app.ui.preferences.lighting.lights.truncate(1);
    let first = g.app.ui.preferences.lighting.lights[0].clone();
    reach_sidebar_control(&mut g, "Add light");
    click_guide_label(&mut g, "Add light");
    assert_eq!(g.app.ui.preferences.lighting.lights.len(), 2);
    assert_eq!(g.app.ui.preferences.lighting.selected, 1);
    reach_sidebar_control(&mut g, "Point light");
    click_guide_label(&mut g, "Point light");
    assert_eq!(g.app.ui.preferences.lighting.lights[0], first);
    assert_eq!(
        g.app.ui.preferences.lighting.lights[1].kind,
        LightKind::Point
    );
    let second = g.app.ui.preferences.lighting.lights[1].clone();
    reach_sidebar_control(&mut g, "Show light controls");
    click_guide_label(&mut g, "Show light controls");
    click_guide_label(&mut g, "Light"); // Reopen the collapsed orbit controls.
    g.save("lighting-multiple-lights");
    click_guide_label(&mut g, "Light 1");
    click_guide_label(&mut g, "Key");
    assert_eq!(g.app.ui.preferences.lighting.selected, 0);
    g.frame(vec![]);
    let start = pad(&g);
    g.frame(vec![
        egui::Event::PointerMoved(start),
        primary_event(start, true),
    ]);
    let end = start + Vec2::new(30., 20.);
    g.frame(vec![egui::Event::PointerMoved(end)]);
    g.frame(vec![primary_event(end, false)]);
    assert_ne!(g.app.ui.preferences.lighting.lights[0], first);
    assert_eq!(g.app.ui.preferences.lighting.lights[1], second);
    reach_sidebar_control(&mut g, "Remove light");
    click_guide_label(&mut g, "Remove light");
    assert_eq!(g.app.ui.preferences.lighting.lights, vec![second]);
    assert_eq!(g.app.ui.preferences.lighting.selected, 0);
    reach_sidebar_control(&mut g, "Remove light");
    click_guide_label(&mut g, "Remove light");
    assert!(g.app.ui.preferences.lighting.lights.is_empty());
    g.save("lighting-ambient-only");
    reach_sidebar_control(&mut g, "Reset studio lighting");
    click_guide_label(&mut g, "Reset studio lighting");
    click_guide_label(&mut g, "Close light controls");
    assert_eq!(g.app.ui.preferences.lighting, Lighting::default());
    assert_eq!(g.app.document.geometry_snapshot(), before);
    assert_eq!(g.app.document.history_counts(), history);
    g.app.dispatch(
        Command::BrowseExport(crate::persistence::material_export::ExportFormat::Blender),
        &g.ctx,
    );
    g.frame(vec![]);
    assert!(!g.app.ui.file_picker.as_ref().unwrap().include_lights);
    click_guide_label(&mut g, "Include viewport lights");
    assert!(g.app.ui.file_picker.as_ref().unwrap().include_lights);
    g.save("lighting-blender-export-option");
    g.app.dispatch(Command::CancelProjectFile, &g.ctx);
    g.app.dispatch(
        Command::BrowseExport(crate::persistence::material_export::ExportFormat::Ply),
        &g.ctx,
    );
    g.frame(vec![]);
    assert!(
        !g.text_positions
            .iter()
            .any(|(text, _)| text == "Include viewport lights")
    );
    g.app.dispatch(Command::CancelProjectFile, &g.ctx);
}

#[test]
#[ignore = "requires Vulkan; checks OpenUSD and FBX export menu controls"]
fn interchange_export_controls_offscreen_review() {
    use crate::persistence::material_export::ExportFormat;
    let directory = std::path::PathBuf::from("/tmp/clay-interchange-ui");
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1200, 900]);
    g.interactive = true;
    g.frame(vec![]);
    for (format, label, capture) in [
        (ExportFormat::OpenUsd, "OpenUSD…", "openusd-picker"),
        (ExportFormat::Fbx, "FBX…", "fbx-picker"),
    ] {
        click_guide_label(&mut g, "Project");
        click_guide_label(&mut g, "Export");
        click_guide_label(&mut g, label);
        assert_eq!(
            g.app.ui.file_picker.as_ref().unwrap().operation,
            crate::command::FileOperation::Export(format)
        );
        g.frame(vec![]);
        g.save(capture);
        click_guide_label(&mut g, "Cancel");
        assert!(g.app.ui.file_picker.is_none());
    }
}

#[test]
#[ignore = "requires Vulkan; paints stationary airbrush/spray and clicks paint mode controls"]
fn paint_modes_offscreen_review() {
    use crate::{
        app::textures::TextureCommand as T,
        sculpt::{
            Geometry, PaintMode,
            texture::{Channel, Precision},
        },
    };
    let directory = std::path::PathBuf::from("/tmp/clay-paint-modes");
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1400, 1000]);
    g.interactive = true;
    g.app.camera.yaw = 0.;
    g.app.camera.pitch = 0.;
    let mut mesh = Primitive::for_kind(PrimitiveKind::Plane).mesh().unwrap();
    mesh.uv = mesh.unwrap_uv(true, 0.02, &|| false).unwrap();
    g.app
        .document
        .replace_geometry(Geometry::new(mesh))
        .unwrap();
    g.app
        .texture_command(T::CreateAndPaint(Channel::Color, 256, Precision::U16))
        .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while g.app.texture_exchange.is_some() {
        assert!(
            std::time::Instant::now() < deadline,
            "Initial texture capture completes"
        );
        g.app.poll_texture_exchange(&g.ctx);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(g.app.document.texture_paint, Some(Channel::Color));

    g.panel(Tool::Brush, Dock::Right);
    let mut brush = g.app.document.brushes()[g.app.ui.selected].clone();
    brush.material = crate::sculpt::Material::from_srgb([0.95, 0.03, 0.02], 0.5, 0.);
    brush.radius = 130.;
    brush.strength = 0.7;
    brush.paint_effect.dot_size = 0.07;
    g.app
        .dispatch(Command::UpdateBrush(g.app.ui.selected, brush), &g.ctx);
    g.save("paint-target-controls");
    for (mode, label, name) in [
        (PaintMode::Airbrush, "Airbrush", "airbrush"),
        (PaintMode::Spray, "Spray dots", "spray"),
    ] {
        click_paint_control(
            &mut g,
            if mode == PaintMode::Airbrush {
                "Regular stroke"
            } else {
                "Airbrush"
            },
        );
        click_guide_label(&mut g, label);
        assert_eq!(
            g.app.document.brushes()[g.app.ui.selected]
                .paint_effect
                .mode,
            mode
        );
        reach_sidebar_control(&mut g, "Flow / second");
        assert!(g.text_positions.iter().any(|(t, _)| t == "Flow / second"));
        if mode == PaintMode::Spray {
            for label in ["Dot density", "Dot size"] {
                reach_sidebar_control(&mut g, label);
                assert!(g.text_positions.iter().any(|(t, _)| t == label));
            }
        }
        g.save(&format!("{name}-controls"));
        let rect = g.frame(vec![]).0;
        let point = rect.center();
        let before = g.app.document.mesh().uv.textures[0].pixels.clone();
        g.frame(vec![
            egui::Event::PointerMoved(point),
            primary_event(point, true),
        ]);
        let first = g.app.document.mesh().uv.textures[0].pixels.clone();
        for _ in 0..5 {
            g.frame(vec![]);
        }
        assert_ne!(g.app.document.mesh().uv.textures[0].pixels, first);
        g.frame(vec![primary_event(point, false)]);
        g.save(&format!("{name}-painted"));
        crate::persistence::texture::save(
            &directory.join(format!("{name}-image.png")),
            &g.app.document.mesh().uv.textures[0],
        )
        .unwrap();
        assert_ne!(g.app.document.mesh().uv.textures[0].pixels, before);
        g.app.dispatch(Command::Undo, &g.ctx);
        assert_eq!(g.app.document.mesh().uv.textures[0].pixels, before);
    }
}

#[test]
#[ignore = "requires Vulkan; clicks texture target, inspection and sampler without changing shared materials"]
fn paint_target_scope_inspection_offscreen_review() {
    use crate::{
        app::textures::TextureCommand as T,
        sculpt::{
            Geometry, Kind, Material,
            texture::{Channel, Precision, Texture},
        },
        viewport::InspectionMode,
    };
    let directory = std::path::PathBuf::from("/tmp/clay-paint-workspace");
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1400, 1000]);
    g.interactive = true;
    g.app.camera.yaw = 0.;
    g.app.camera.pitch = 0.;
    let mut mesh = Primitive::for_kind(PrimitiveKind::Plane).mesh().unwrap();
    mesh.uv = mesh.unwrap_uv(true, 0.02, &|| false).unwrap();
    g.app
        .document
        .replace_geometry(Geometry::new(mesh))
        .unwrap();
    g.app.document.duplicate_model(false).unwrap();
    let untextured = 1 - g.app.document.active_model_index();
    let other = g.app.document.model(untextured).unwrap();
    let name = other.name.to_owned();
    let mut metadata = other.metadata.clone();
    metadata.visible = false;
    g.app
        .document
        .set_model_metadata(untextured, name, metadata)
        .unwrap();
    let colour = Material::from_srgb([0.8, 0.1, 0.25], 0.75, 0.2);
    g.app
        .document
        .assign_texture(
            Texture::new_with_precision(Channel::Color, 256, &colour, Precision::Float32).unwrap(),
        )
        .unwrap();
    g.app
        .document
        .assign_texture(Texture::new(Channel::Roughness, 32, &colour).unwrap())
        .unwrap();
    g.app
        .document
        .assign_texture(
            Texture::new_with_precision(Channel::Metallic, 16, &colour, Precision::Float32)
                .unwrap(),
        )
        .unwrap();
    let scalar_maps: Vec<_> = g
        .app
        .document
        .mesh()
        .uv
        .textures
        .iter()
        .filter(|image| image.channel != Channel::Color)
        .cloned()
        .collect();
    g.app.ui.preferences.paint_inspection = InspectionMode::Roughness;

    g.app.dispatch(Command::AddBrush(Kind::Paint), &g.ctx);
    g.app
        .texture_command(T::Paint(Some(Channel::Color)))
        .unwrap();
    g.panel(Tool::Brush, Dock::Right);
    g.frame(vec![]);
    assert_eq!(
        g.app.ui.preferences.paint_inspection,
        InspectionMode::Roughness,
        "Scalar inspection remains selected"
    );
    assert!(
        !g.text_positions
            .iter()
            .any(|(text, _)| text == "Linear RGB (float)")
    );
    click_paint_control(&mut g, "HDR colour values");
    assert!(
        g.text_positions
            .iter()
            .any(|(text, _)| text == "Linear RGB (float)")
    );
    click_paint_control(&mut g, "HDR colour values");
    assert!(
        g.text_positions
            .iter()
            .any(|(text, _)| text == "256 × 256 · 32-bit float")
    );
    click_paint_control(&mut g, "Focus Paint workspace");
    g.frame(vec![]);
    assert!(g.app.ui.preferences.paint_workspace_backup.is_some());
    click_paint_control(&mut g, "Roughness (grayscale)");
    click_guide_label(&mut g, "Metallic (grayscale)");
    assert_eq!(
        g.app.ui.preferences.paint_inspection,
        InspectionMode::Metallic
    );
    click_paint_control(&mut g, "Metallic (grayscale)");
    click_guide_label(&mut g, "Unlit colour");
    assert_eq!(g.app.ui.preferences.paint_inspection, InspectionMode::Color);
    g.save("paint-inspection-unlit");
    click_paint_control(&mut g, "Image: Base colour");
    click_guide_label(&mut g, "Roughness image · Roughness");
    assert_eq!(g.app.document.texture_paint, Some(Channel::Roughness));
    assert_eq!(g.app.ui.preferences.paint_inspection, InspectionMode::Lit);
    click_paint_control(&mut g, "Sample roughness");
    let point = g.frame(vec![]).0.center();
    g.frame(vec![
        egui::Event::PointerMoved(point),
        primary_event(point, true),
    ]);
    g.frame(vec![primary_event(point, false)]);
    assert!(
        (g.app.document.brushes()[g.app.ui.selected]
            .material
            .roughness
            - colour.roughness)
            .abs()
            < 3e-5
    );
    let brush_index = g.app.ui.selected;
    let mut brush = g.app.document.brushes()[brush_index].clone();
    brush.material = brush.material.unlinked();
    brush.material.roughness = 0.12;
    brush.strength = 1.;
    g.app
        .dispatch(Command::UpdateBrush(brush_index, brush), &g.ctx);
    let before_stroke = g.app.document.geometry_snapshot();
    let history = g.app.document.history_counts().0;
    let point = g.frame(vec![]).0.center();
    g.frame(vec![
        egui::Event::PointerMoved(point),
        primary_event(point, true),
    ]);
    let end = point + egui::vec2(24., 0.);
    g.frame(vec![egui::Event::PointerMoved(end)]);
    g.frame(vec![primary_event(end, false)]);
    let after_stroke = g.app.document.geometry_snapshot();
    assert_ne!(after_stroke, before_stroke);
    assert_eq!(g.app.document.history_counts().0, history + 1);
    for channel in [Channel::Color, Channel::Metallic] {
        assert_eq!(
            before_stroke
                .mesh
                .uv
                .textures
                .iter()
                .find(|image| image.channel == channel),
            after_stroke
                .mesh
                .uv
                .textures
                .iter()
                .find(|image| image.channel == channel),
            "Roughness strokes must not edit {channel:?}"
        );
    }
    g.app.dispatch(Command::Undo, &g.ctx);
    assert_eq!(g.app.document.geometry_snapshot(), before_stroke);
    g.app.dispatch(Command::Redo, &g.ctx);
    assert_eq!(g.app.document.geometry_snapshot(), after_stroke);
    g.app.dispatch(Command::Undo, &g.ctx);
    click_paint_control(&mut g, "Roughness image · Roughness");
    click_guide_label(&mut g, "Metallic image · Metallic");
    assert_eq!(g.app.document.texture_paint, Some(Channel::Metallic));
    click_paint_control(&mut g, "Metallic image · Metallic");
    click_guide_label(&mut g, "Vertices");
    click_paint_control(&mut g, "Whole material");
    click_guide_label(&mut g, "Roughness only");
    g.frame(vec![]);
    assert_eq!(g.app.document.texture_paint, None);
    assert_eq!(
        g.app.document.brushes()[g.app.ui.selected].paint_channels,
        crate::sculpt::PaintChannels::Roughness
    );
    assert!(
        g.text_positions
            .iter()
            .any(|(text, _)| text == "Brush roughness")
    );
    assert!(
        !g.text_positions
            .iter()
            .any(|(text, _)| text == "Stroke colour")
    );
    let brush_colour = g.app.document.brushes()[g.app.ui.selected]
        .material
        .base_color;
    click_paint_control(&mut g, "Sample roughness");
    let point = g.frame(vec![]).0.center();
    g.frame(vec![
        egui::Event::PointerMoved(point),
        primary_event(point, true),
    ]);
    g.frame(vec![primary_event(point, false)]);
    let sampled = &g.app.document.brushes()[g.app.ui.selected].material;
    assert!((sampled.roughness - colour.roughness).abs() < 1e-4);
    assert_eq!(
        sampled.base_color, brush_colour,
        "scalar sampling preserves brush colour"
    );
    click_paint_control(&mut g, "Roughness only");
    click_guide_label(&mut g, "Whole material");
    let geometry = g.app.document.geometry_snapshot();
    let materials = g.app.document.materials().to_vec();
    let history = g.app.document.history_counts();
    click_paint_control(&mut g, "Sample colour");
    let point = g.frame(vec![]).0.center();
    g.frame(vec![
        egui::Event::PointerMoved(point),
        primary_event(point, true),
    ]);
    g.frame(vec![primary_event(point, false)]);
    let sampled = &g.app.document.brushes()[g.app.ui.selected].material;
    assert!(sampled.primary_asset().is_none());
    for (actual, expected) in sampled.base_color.into_iter().zip(colour.base_color) {
        assert!(
            (actual - expected).abs() < 1e-5,
            "Sampler reads the visible image independently of paint target"
        );
    }
    assert_eq!(g.app.document.geometry_snapshot(), geometry);
    assert_eq!(g.app.document.materials(), materials);
    assert_eq!(g.app.document.history_counts(), history);
    assert_eq!(
        g.app
            .document
            .mesh()
            .uv
            .textures
            .iter()
            .filter(|image| image.channel != Channel::Color)
            .cloned()
            .collect::<Vec<_>>(),
        scalar_maps
    );
    click_paint_control(&mut g, "Vertices");
    click_guide_label(&mut g, "Image: Base colour");
    g.app.dispatch(Command::SelectSubmodel(untextured), &g.ctx);
    g.frame(vec![]);
    assert_eq!(g.app.document.texture_paint, None);
    reach_sidebar_control(&mut g, "Vertices");
    assert!(g.text_positions.iter().any(|(text, _)| text == "Vertices"));
    g.save("paint-target-fallback");
    click_guide_label(&mut g, "Restore workspace");
    assert!(g.app.ui.preferences.paint_workspace_backup.is_none());
}

#[test]
#[ignore = "guided retopology controls and comparison; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn guided_retopology_offscreen_review() {
    use crate::sculpt::{Geometry, paths::PathMode, retopology::tests::fixture};
    let directory = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    for (shape, bulb) in [("cylinder", false), ("bulb", true)] {
        let mut g = Guide::new(&directory, [1200, 800]);
        g.toolbar = false;
        g.interactive = true;
        let (mesh, path) = fixture(bulb);
        g.app
            .document
            .replace_geometry(Geometry::new(mesh))
            .unwrap();
        let id = g
            .app
            .document
            .create_path("Diagonal".into(), PathMode::Surface, path.points, false, 0.)
            .unwrap();
        if !bulb {
            g.app
                .document
                .set_symmetry(crate::sculpt::Symmetry {
                    enabled: true,
                    ..Default::default()
                })
                .unwrap();
        }
        let before = g.app.document.project();
        g.app.camera.pan = Vec2::new(175., 0.);
        g.app.camera.pitch = 0.22;
        g.app.camera.zoom = 0.68;
        g.app.dispatch(Command::OpenRetopology, &g.ctx);
        g.app.ui.projection.layout.target = 460;
        assert!(g.app.ui.projection.open, "{}", g.app.ui.status);
        g.save(&format!("{shape}-controls"));
        if !bulb {
            let mirror = "Follow model symmetry (X)";
            click_guide_label(&mut g, mirror);
            assert_eq!(g.app.ui.projection.layout.symmetry_axis, None);
            click_guide_label(&mut g, mirror);
            assert_eq!(
                g.app.ui.projection.layout.symmetry_axis,
                Some(crate::sculpt::Axis::X)
            );
        }
        for guided in [false, true] {
            // Real settings widgets invalidate the previous draft.
            g.app.dispatch(Command::ClearProjectionPreview, &g.ctx);
            g.app.ui.projection.flow_paths = if guided { vec![id] } else { Vec::new() };
            g.app.ui.projection.layout.density = if guided { 1. } else { 0. };
            g.frame(vec![]);
            click_guide_label(&mut g, "Preview layout");
            assert!(
                g.app.ui.projection.busy,
                "Preview click launches a new worker"
            );
            super::projection::finish_projection(&mut g.app);
            assert!(g.app.ui.projection.report.as_ref().unwrap().can_apply());
            if guided {
                let crate::ui::SurfaceReport::Retopology { guides, .. } =
                    g.app.ui.projection.report.as_ref().unwrap()
                else {
                    unreachable!()
                };
                assert!(!guides.is_empty());
                let (_, pixels) = g.frame(vec![]);
                assert!(
                    pixels
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .filter(|p| p[0] > 235 && p[1] > 165 && p[1] < 205 && p[2] < 110)
                        .count()
                        > 100,
                    "Visible path overlay"
                );
            }
            g.save(&format!(
                "{shape}-{}",
                if guided { "guided" } else { "baseline" }
            ));
        }
        click_guide_label(&mut g, "Apply as new model");
        assert_eq!(g.app.document.undo_label(), Some("Guided retopology"));
        g.app.dispatch(Command::Undo, &g.ctx);
        assert!(g.app.document.project() == before);
    }
}

#[test]
#[ignore = "renders and times existing subdivision level controls; requires Vulkan"]
fn subdivision_level_switch_offscreen_review() {
    use crate::sculpt::{Geometry, Mesh};
    let directory = std::path::PathBuf::from(
        std::env::var("CLAY_GUIDE_PREVIEW").unwrap_or_else(|_| "/tmp/clay-level-switch".into()),
    );
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1280, 1000]);
    g.interactive = true;
    g.panel(Tool::Mesh, Dock::Right);
    g.app.ui.preferences.right_width = 350.;
    let mut geometry = Geometry::new(Mesh::starting_sphere());
    let high_level = if std::env::var_os("CLAY_LEVEL_SWITCH_PROFILE").is_some() {
        4
    } else {
        3
    };
    for _ in 1..high_level {
        geometry.subdivide().unwrap();
    }
    g.app.document.replace_geometry(geometry).unwrap();
    let high = g.app.document.mesh().clone();
    g.save("level-switch-high-before");
    let (viewport, before_pixels) = g.frame(vec![egui::Event::PointerGone]);
    let hits = g.app.viewport.level_cache_hits();
    let start = std::time::Instant::now();
    click_guide_label(&mut g, "Lower");
    let down = start.elapsed();
    assert_eq!(g.app.document.mesh_settings().level(), high_level - 1);
    let start = std::time::Instant::now();
    g.frame(vec![]);
    let down_frame = start.elapsed();
    let start = std::time::Instant::now();
    click_guide_label(&mut g, "Higher");
    let up = start.elapsed();
    assert_eq!(g.app.document.mesh_settings().level(), high_level);
    let start = std::time::Instant::now();
    g.frame(vec![]);
    let up_frame = start.elapsed();
    assert_eq!(g.app.document.mesh(), &high);
    assert!(
        g.app.viewport.level_cache_hits() > hits,
        "returning to the saved high level restores its display"
    );
    let (_, after_pixels) = g.frame(vec![egui::Event::PointerGone]);
    for y in viewport.top().ceil() as usize..viewport.bottom().floor() as usize {
        let start = (y * g.size[0] as usize + viewport.left().ceil() as usize) * 4;
        let end = (y * g.size[0] as usize + viewport.right().floor() as usize) * 4;
        assert!(
            before_pixels[start..end] == after_pixels[start..end],
            "cached level pixels match at row {y}"
        );
    }
    let hits = g.app.viewport.level_cache_hits();
    let start = std::time::Instant::now();
    click_guide_label(&mut g, "Lower");
    g.frame(vec![]);
    let warm_down = start.elapsed();
    let start = std::time::Instant::now();
    click_guide_label(&mut g, "Higher");
    g.frame(vec![]);
    let warm_up = start.elapsed();
    assert_eq!(g.app.viewport.level_cache_hits(), hits + 2);
    assert_eq!(g.app.document.mesh(), &high);
    eprintln!(
        "level_switch_ms,vertices={},down_click={:.2},down_frame={:.2},up_click={:.2},up_frame={:.2},warm_down={:.2},warm_up={:.2}",
        high.vertices.len(),
        down.as_secs_f64() * 1000.,
        down_frame.as_secs_f64() * 1000.,
        up.as_secs_f64() * 1000.,
        up_frame.as_secs_f64() * 1000.,
        warm_down.as_secs_f64() * 1000.,
        warm_up.as_secs_f64() * 1000.
    );
    g.save("level-switch-high-after");
    click_guide_label(&mut g, "Lower");
    let hits = g.app.viewport.level_cache_hits();
    g.app.document.mask_region(|p| p.0 < 0., false).unwrap();
    g.frame(vec![]);
    click_guide_label(&mut g, "Higher");
    g.frame(vec![]);
    assert_eq!(
        g.app.viewport.level_cache_hits(),
        hits,
        "edits invalidate cached level displays"
    );
    g.app.dispatch(Command::Undo, &g.ctx);
    assert_eq!(g.app.document.mesh_settings().level(), high_level - 1);
}

#[test]
#[ignore = "renders and clicks the shared Slice chooser and pending tool transition; requires Vulkan"]
fn interaction_batch_offscreen_review() {
    use crate::{
        command::PathCommand,
        sculpt::{
            Vec3,
            paths::{PathMode, PathPoint},
        },
    };
    let directory = std::env::var_os("CLAY_GUIDE_PREVIEW")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("clay-interaction-review"));
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1000, 760]);
    g.interactive = true;
    g.panel(Tool::Library, Dock::Left);
    g.frame(vec![]);
    g.app.open_quick_menu(&g.ctx, Action::MaskVisibilityMenu);
    g.frame(vec![]);
    g.save("shared-chooser-before");
    // The toolbar also has a Slice label; target the foreground chooser tab.
    let point = g
        .text_positions
        .iter()
        .rev()
        .find(|(text, _)| text == "Slice")
        .unwrap()
        .1;
    g.frame(vec![
        egui::Event::PointerMoved(point),
        primary_event(point, true),
    ]);
    g.frame(vec![primary_event(point, false), egui::Event::PointerGone]);
    g.save("shared-chooser-after-tab");
    assert_eq!(
        g.app.ui.preferences.selection_mode,
        preferences::SelectionMode::Slice
    );
    g.save("slice-shared-chooser");
    click_guide_label(&mut g, "Trim");
    assert_eq!(g.app.ui.slice_options.mode, crate::sculpt::SliceMode::Trim);
    assert!(!g.app.ui.slice_active);
    let id = g
        .app
        .document
        .create_path(
            "Original guide".into(),
            PathMode::Free,
            [Vec3(-0.4, 0., 0.), Vec3(0.4, 0., 0.)]
                .into_iter()
                .map(|position| PathPoint {
                    position,
                    normal: Vec3(0., 0., 1.),
                })
                .collect(),
            false,
            0.,
        )
        .unwrap();
    g.app.dispatch(Command::Path(PathCommand::Open), &g.ctx);
    g.app
        .dispatch(Command::Path(PathCommand::Select(id)), &g.ctx);
    g.app.viewport.paths.draft.as_mut().unwrap().name = "Edited guide".into();
    let brush = g.app.document.brushes()[1].identity();
    g.app
        .dispatch(Command::Action(Action::SelectBrush(brush.clone())), &g.ctx);
    g.save("brush-switch-pending-edits");
    click_guide_label(&mut g, "Keep editing");
    assert_eq!(g.app.document.path(id).unwrap().name, "Original guide");
    assert!(g.app.viewport.paths.active);
    g.app
        .dispatch(Command::Action(Action::SelectBrush(brush)), &g.ctx);
    g.frame(vec![]);
    click_guide_label(&mut g, "Apply and switch");
    assert_eq!(g.app.document.path(id).unwrap().name, "Edited guide");
    assert!(!g.app.viewport.paths.active);
    assert_eq!(g.app.ui.selected, 1);
    g.save("brush-switch-restored-sculpting");
}

#[test]
#[ignore = "gizmo editing visual and interaction review; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn gizmo_edit_offscreen_review() {
    fn toggle_rect(g: &Guide) -> egui::Rect {
        g.ctx
            .data(|data| {
                data.get_temp::<egui::Rect>(egui::Id::new("gizmo_affect_model_toggle_response"))
            })
            .unwrap()
    }
    fn click_inline_toggle(g: &mut Guide) {
        let point = toggle_rect(g).center();
        g.frame(vec![
            egui::Event::PointerMoved(point),
            primary_event(point, true),
        ]);
        assert!(g.app.viewport.session.gesture.is_none());
        g.frame(vec![primary_event(point, false), egui::Event::PointerGone]);
    }
    let directory = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    for size in [[1100, 800], [640, 480]] {
        let mut g = Guide::new(&directory, size);
        g.interactive = true;
        g.app.camera.yaw = 0.;
        g.app.camera.pitch = 0.;
        g.app.dispatch(
            Command::TransformOperation(crate::viewport::TransformOperation::Universal),
            &g.ctx,
        );
        g.save(&format!("gizmo-initial-{}", size[0]));
        click_inline_toggle(&mut g);
        assert!(g.app.ui.edit_gizmo, "{}px: {}", size[0], g.app.ui.status);
        let rect = g.frame(vec![]).0;
        let before = g.app.document.geometry_snapshot();
        let history = g.app.document.history_counts();
        let center = rect.center();
        // Rotate about Z on a visible part of the ring away from axis handles.
        let radius = (rect.width().min(rect.height()) * 0.42).clamp(50., 130.) * (85. / 130.);
        let point = |angle: f32| center + Vec2::new(angle.cos(), -angle.sin()) * radius;
        let start = point(0.6);
        g.frame(vec![
            egui::Event::PointerMoved(start),
            primary_event(start, true),
        ]);
        assert!(g.app.viewport.session.gesture == Some(Gesture::Transform));
        g.frame(vec![egui::Event::PointerMoved(point(1.2))]);
        g.frame(vec![primary_event(point(1.2), false)]);
        assert_eq!(g.app.document.geometry_snapshot(), before);
        assert_eq!(g.app.document.history_counts(), history);
        let previous_toggle = toggle_rect(&g);
        g.stroke(center, center + Vec2::new(20., 10.));
        g.frame(vec![]);
        assert!((toggle_rect(&g).min - previous_toggle.min - Vec2::new(20., 10.)).length() < 1.);
        assert_eq!(g.app.document.geometry_snapshot(), before);
        assert_eq!(g.app.document.history_counts(), history);
        g.save(&format!("gizmo-edit-{}", size[0]));
        click_inline_toggle(&mut g);
        assert!(!g.app.ui.edit_gizmo);
        g.save(&format!("gizmo-affect-model-{}", size[0]));
        click_guide_label(&mut g, "Reset…");
        click_guide_label(&mut g, "Reset axes");
        click_guide_label(&mut g, "Edit gizmo");
        click_guide_label(&mut g, "Place pivot");
        click_guide_label(&mut g, "Move / rotate");
        click_guide_label(&mut g, "Reset…");
        click_guide_label(&mut g, "Reset gizmo");
        assert_eq!(g.app.document.geometry_snapshot(), before);
        g.app.viewport.destroy_renderer();
    }
}

#[test]
#[ignore = "surface adjustments interactive review; requires Vulkan and CLAY_GUIDE_PREVIEW"]
fn surface_adjustments_offscreen_review() {
    use crate::sculpt::{Geometry, Mesh};
    let directory = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1200, 850]);
    g.interactive = true;
    g.app
        .document
        .replace_geometry(Geometry::new(Mesh::sphere()))
        .unwrap();
    g.app.camera.pan = Vec2::new(200., 0.);
    let before = g.app.document.geometry_snapshot();

    for (operation, sign) in [("Inflate", 1.), ("Deflate", -1.)] {
        g.app.dispatch(Command::Action(Action::RelaxMesh), &g.ctx);
        g.frame(vec![]);
        click_guide_label(&mut g, operation);
        click_guide_label(&mut g, "Preview");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while g.app.ui.projection.busy {
            g.app.poll_projection();
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(g.app.document.geometry_snapshot(), before);
        let draft = g.app.projection.draft.as_ref().unwrap();
        assert!(draft.mesh.vertices[0].len() * sign > before.mesh.vertices[0].len() * sign);
        g.save(&format!("surface-adjustment-{}", operation.to_lowercase()));
        click_guide_label(&mut g, "Show original");
        g.frame(vec![]);
        assert!(g.app.viewport.session.projection_preview.is_none());
        click_guide_label(&mut g, "Show original");
        g.frame(vec![]);
        assert!(g.app.viewport.session.projection_preview.is_some());
        click_guide_label(&mut g, "Apply");
        assert_eq!(g.app.document.undo_label(), Some(operation));
        g.app.dispatch(Command::Undo, &g.ctx);
        assert_eq!(g.app.document.geometry_snapshot(), before);
    }
}

// Move across the scrolling Tube sidebar before pressing so travel
// from a popup to the next control cannot become a scroll drag.
fn click_tube_label(g: &mut Guide, label: &str) {
    let point = guide_label_position(g, label);
    g.frame(vec![egui::Event::PointerMoved(point)]);
    g.frame(vec![primary_event(point, true)]);
    g.frame(vec![primary_event(point, false), egui::Event::PointerGone]);
}

#[test]
#[ignore = "visual Tube brush review; requires Vulkan"]
fn tube_brush_offscreen_review() {
    let directory = std::path::PathBuf::from(
        std::env::var("CLAY_GUIDE_PREVIEW").unwrap_or_else(|_| "/tmp/clay-tube-review".into()),
    );
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1440, 1000]);
    g.interactive = true;
    g.panel(Tool::Library, Dock::Left);
    g.app.ui.preferences.left_width = 345.;
    click_tube_label(&mut g, "Tube");
    assert!(g.app.ui.tube_brush_active, "{}", g.app.ui.status);
    click_tube_label(&mut g, "Place points");
    let (rect, _) = g.frame(vec![]);
    for (x, y) in [(0.24, 0.92), (0.43, 0.83), (0.62, 0.91), (0.81, 0.82)] {
        let point = Pos2::new(
            rect.left() + rect.width() * x,
            rect.top() + rect.height() * y,
        );
        g.frame(vec![
            egui::Event::PointerMoved(point),
            primary_event(point, true),
        ]);
        g.frame(vec![primary_event(point, false)]);
    }
    assert_eq!(g.app.document.paths()[0].points.len(), 4);
    g.save("01-tube-point-placement");
    click_tube_label(&mut g, "Stop placing");
    assert_eq!(g.app.document.paths().len(), 1, "{}", g.app.ui.status);
    assert_eq!(g.app.document.instance_placements().unwrap().len(), 1);
    g.save("02-tube-applied");
    let before = g.app.document.project();
    click_tube_label(&mut g, "Thickness (×)");
    g.save("03-tube-thickness");
    click_tube_label(&mut g, "Rotation (°)");
    g.save("04-tube-rotation");
    assert!(g.app.document.project() == before);
    click_tube_label(&mut g, "Add key");
    let id = g.app.document.paths()[0].id;
    assert_eq!(g.app.document.tube_curves(id).unwrap().1.points.len(), 3);
    click_tube_label(&mut g, "Undo");
    assert!(g.app.document.project() == before);
}

#[test]
#[ignore = "requires Vulkan; click temporary transparency controls on nested spheres"]
fn xray_submodel_offscreen_review() {
    use crate::sculpt::{Geometry, Mesh, Submodel};
    let directory = std::env::temp_dir().join("sketchotter-xray");
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1200, 800]);
    g.interactive = true;
    g.panel(Tool::Submodels, Dock::Right);
    let mut geometry = Geometry::new(Mesh::sphere());
    geometry.name = "Shell".into();
    let mut inner = Mesh::sphere();
    for p in &mut inner.vertices {
        *p = *p * 0.42;
    }
    geometry.submodels.push(Submodel {
        name: "Core".into(),
        mesh: inner,
        metadata: Default::default(),
        mesh_settings: Default::default(),
    });
    g.app.document.replace_geometry(geometry).unwrap();
    g.app.document.select_submodel(1).unwrap();
    g.save("normal");
    click_guide_label(&mut g, "X-ray");
    let doc = &g.app.document;
    assert_eq!(doc.active_model_index(), 1);
    assert!(doc.xray_part(doc.model(0).unwrap().metadata));
    g.save("shell");
    click_guide_label(&mut g, "X-ray all visible submodels");
    assert!(g.app.document.xray_all);
    g.save("all");
    click_guide_label(&mut g, "X-ray all visible submodels");
    assert!(!g.app.document.xray_all);
    let center = g.frame(vec![]).0.center();
    let core = g.app.document.mesh().vertices.clone();
    let shell = g.app.document.model(0).unwrap().mesh.vertices.clone();
    g.stroke(center, center + egui::vec2(32., 0.));
    assert_eq!(g.app.document.active_model_index(), 1);
    assert!(g.app.document.mesh().vertices != core);
    assert!(g.app.document.model(0).unwrap().mesh.vertices == shell);
    g.app.dispatch(Command::Undo, &g.ctx);
    assert!(g.app.document.mesh().vertices == core);
    click_guide_label(&mut g, "X-ray");
    let doc = &g.app.document;
    assert!(!doc.xray_part(doc.model(0).unwrap().metadata));
}

#[test]
#[ignore = "Vulkan manual topology overlay"]
fn manual_projection_capture() {
    let directory = std::path::PathBuf::from(std::env::var("CLAY_GUIDE_PREVIEW").unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1000, 780]);
    g.interactive = true;
    let mut cube = Primitive::for_kind(PrimitiveKind::Cube);
    cube.divisions = [4; 3];
    g.app
        .document
        .replace_geometry(crate::sculpt::Geometry::new(cube.mesh().unwrap()))
        .unwrap();
    g.app.dispatch(Command::ModelingMode(true), &g.ctx);
    g.app.ui.modeling.projection.inspect = true;
    g.frame(vec![]);
    g.save("manual-projection");
}

#[test]
#[ignore = "Vulkan review of mirrored Tube editing and recovery"]
fn tube_linked_offscreen_review() {
    let directory = std::env::temp_dir().join("otter-linked-review");
    std::fs::create_dir_all(&directory).unwrap();
    let mut g = Guide::new(&directory, [1280, 850]);
    g.interactive = true;
    g.panel(Tool::Library, Dock::Left);
    g.app.ui.preferences.left_width = 310.;
    click_tube_label(&mut g, "Tube");
    click_tube_label(&mut g, "Enable symmetry");
    let drag = |g: &mut Guide, a: Pos2, b: Pos2| {
        g.frame(vec![egui::Event::PointerMoved(a), primary_event(a, true)]);
        for i in 1..=8 {
            g.frame(vec![egui::Event::PointerMoved(a.lerp(b, i as f32 / 8.))]);
        }
        g.frame(vec![primary_event(b, false), egui::Event::PointerGone]);
    };
    // Keep close handles for the deliberate bend rejection below.
    click_tube_label(&mut g, "Simplify · Balanced");
    g.save("simplify-options");
    click_tube_label(&mut g, "Off");
    assert_eq!(
        g.app.ui.preferences.tube_detail,
        crate::sculpt::instances::tube::FreehandDetail::Off
    );
    drag(&mut g, egui::pos2(445., 337.), egui::pos2(475., 640.));
    assert_eq!(g.app.document.paths()[0].points.len(), 9);
    assert_eq!(g.app.document.paths().len(), 2);
    let before = g.app.document.project();
    drag(&mut g, egui::pos2(460., 488.), egui::pos2(444., 485.));
    assert!(g.app.document.project() == before);
    assert!(
        g.app.viewport.paths.tube_edit_error.is_some(),
        "{}",
        g.app.ui.status
    );
    g.save("bend-warning");
    click_tube_label(&mut g, "New strokes");
    click_tube_label(&mut g, "Simplify · Off");
    click_tube_label(&mut g, "Balanced");
    assert_eq!(
        g.app.ui.preferences.tube_detail,
        crate::sculpt::instances::tube::FreehandDetail::Balanced
    );
    click_tube_label(&mut g, "New strokes");
    assert!(g.app.document.project() == before);
    click_tube_label(&mut g, "Add branch");
    drag(&mut g, egui::pos2(467., 564.), egui::pos2(368., 600.));
    assert_eq!(g.app.document.paths().len(), 4, "{}", g.app.ui.status);
    assert!(
        g.app.document.paths()[2..]
            .iter()
            .all(|p| p.points.len() <= 3)
    );
    g.save("linked-branch");
    let branch = g.app.viewport.paths.draft.as_ref().unwrap().id;
    let before = g.app.document.project();
    click_tube_label(&mut g, "Section 2 of 2");
    g.save("branch-picker");
    click_tube_label(&mut g, "Section 1 · Tube path");
    assert_ne!(g.app.viewport.paths.draft.as_ref().unwrap().id, branch);
    assert!(g.app.document.project() == before);
    click_tube_label(&mut g, "Unlink mirrors");
    assert!(
        g.app
            .document
            .paths()
            .iter()
            .all(|p| g.app.document.tube_partners(p.id).is_empty())
    );
    g.save("independent");
}

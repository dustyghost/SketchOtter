use super::*;

#[test]
fn tube_sidebar_editing_keeps_the_two_end_shapes_independent() {
    use crate::{
        command::PathCommand,
        sculpt::{
            Vec3,
            instances::{Thickness, TubeEndStyle, tube::Profile},
            paths::{PathMode, PathPoint},
        },
        viewport::paths::PathEditor,
    };
    let mut app = App::default();
    let ctx = egui::Context::default();
    ctx.style_mut(|style| style.animation_time = 0.);
    let mut path = PathEditor::new_draft(&app.document, PathMode::Free);
    path.points = [-0.7, 0.7]
        .map(|x| PathPoint {
            position: Vec3(x, 0., 0.),
            normal: Vec3(0., 0., 1.),
        })
        .to_vec();
    let (id, set) = app
        .document
        .apply_tube(path, 0.05, Thickness::default(), Profile::Round)
        .unwrap();
    let original_path = app.document.path(id).unwrap().clone();
    let original_mesh = app.document.instance_placements().unwrap().meshes[&(set, 0)].clone();
    app.dispatch(Command::Path(PathCommand::Open), &ctx);
    app.dispatch(Command::Path(PathCommand::Select(id)), &ctx);
    app.dispatch(Command::Path(PathCommand::ActivateTube), &ctx);
    let history = app.document.history_counts();
    let output = settle(&mut app, &ctx);
    click(&mut app, &ctx, text_center(&output, "Tube ends"));
    let output = settle(&mut app, &ctx);
    click(&mut app, &ctx, text_center(&output, "Start: Flat"));
    let output = settle(&mut app, &ctx);
    click(&mut app, &ctx, text_center(&output, "Rounded"));
    let rounded = app.document.tube_ends(id).unwrap();
    assert_eq!(
        rounded.start.style,
        TubeEndStyle::Rounded,
        "{}",
        app.ui.status
    );
    assert_eq!(rounded.end.style, TubeEndStyle::Flat);
    let output = settle(&mut app, &ctx);
    click(&mut app, &ctx, text_center(&output, "End: Flat"));
    let output = settle(&mut app, &ctx);
    click(&mut app, &ctx, text_center(&output, "Pointed"));

    let ends = app.document.tube_ends(id).unwrap();
    assert_eq!(ends.start, rounded.start);
    assert_eq!(ends.end.style, TubeEndStyle::Pointed, "{}", app.ui.status);
    assert_eq!(app.document.path(id), Some(&original_path));
    let changed = app.document.instance_placements().unwrap();
    assert_ne!(changed.meshes[&(set, 0)], original_mesh);
    assert_eq!(app.document.history_counts().0, history.0 + 2);
    app.dispatch(Command::Undo, &ctx);
    assert_eq!(app.document.tube_ends(id), Some(rounded));
}

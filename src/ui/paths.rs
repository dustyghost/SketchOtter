//! Path controls edit a private draft and emit commands for persistent operations.
use super::*;
use crate::{
    app::paths::PathState,
    command::PathCommand,
    sculpt::paths::PathMode,
    viewport::paths::{PathEditor, PathTool, RingAxis},
};
mod branches;
mod groups;
mod spiral;
mod transform;
mod tube_ends;
mod tube_settings;

pub(crate) fn show(
    viewport: &mut egui::Ui,
    editor: &mut PathEditor,
    state: &mut PathState,
    document: &Document,
    camera: &Camera,
    selected_brush: &mut usize,
) -> Vec<Command> {
    show_paths(
        viewport,
        editor,
        state,
        document,
        camera,
        selected_brush,
        false,
    )
}

pub(crate) struct TubeSidebar<'a> {
    pub editor: &'a mut PathEditor,
    pub state: &'a mut PathState,
}

impl TubeSidebar<'_> {
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        document: &Document,
        camera: &Camera,
        selected_brush: &mut usize,
    ) -> Vec<Command> {
        show_paths(
            ui,
            self.editor,
            self.state,
            document,
            camera,
            selected_brush,
            true,
        )
    }
}

fn show_paths(
    viewport: &mut egui::Ui,
    editor: &mut PathEditor,
    state: &mut PathState,
    document: &Document,
    camera: &Camera,
    selected_brush: &mut usize,
    sidebar: bool,
) -> Vec<Command> {
    let ctx = &viewport.ctx().clone();
    let mut commands = Vec::new();
    if !editor.active || editor.topology.is_some() {
        return commands;
    }
    if !sidebar
        && editor.spiral.is_some()
        && !ctx.wants_keyboard_input()
        && ctx.input(|input| input.key_pressed(egui::Key::Escape))
    {
        commands.push(Command::Path(PathCommand::CancelSpiral));
        return commands;
    }
    if !sidebar
        && editor.spiral.is_none()
        && !editor.smoothing_active()
        && !state.busy()
        && !state.has_preview()
        && !editor.gesture_active()
        && !ctx.wants_keyboard_input()
        && ctx.input(|i| {
            i.events.iter().any(|event| {
                matches!(event, egui::Event::Key {
            key: egui::Key::Delete, pressed: true, repeat: false, modifiers, ..
        } if modifiers.is_none())
            })
        })
    {
        let live_tube = editor
            .draft
            .as_ref()
            .is_some_and(|path| document.tube_radius(path.id).is_some());
        if live_tube {
            editor.remove_selected_curve_point();
        } else {
            editor.confirm_delete = editor.draft.as_ref().map(|p| p.id).filter(|&id| id != 0);
        }
    }
    let mut open = true;
    let mut open_panel = true;
    let tube_context = editor.tube.is_some() && editor.brush.is_some()
        || editor
            .draft
            .as_ref()
            .is_some_and(|path| document.tube_radius(path.id).is_some());
    let active_tube = editor.tube.is_some() && editor.brush.is_some();
    if editor.panel && active_tube == sidebar {
        let mut panel = |ui: &mut egui::Ui| {
            search::mark_destination(ui, "setting:Path editing options");
            if editor.smoothing_active() {
                if editor.brush.is_none() {
                    editor.smoothing_controls(ui, document);
                } else {
                    ui.weak("Finish smoothing in the Path Brush controls.");
                }
                return;
            }
            let busy = state.busy();
            let preview = state.has_preview();
            ui.spacing_mut().interact_size.y = 28.;
            ui.spacing_mut().button_padding = egui::vec2(8., 5.);
            ui.spacing_mut().item_spacing = egui::vec2(6., 6.);
            let name = document
                .model(document.active_model_index())
                .map_or("Active submodel", |model| model.name);
            ui.label(format!("Target: {name}"));
            if let Some(draft) = &mut editor.spiral {
                spiral::controls(ui, draft, &mut commands);
                return;
            }
            let tube_draft_undo = !busy && editor.tube_draft_undo_ready(document);
            let history_ready = !busy
                && if editor.tube.is_some() {
                    !editor.has_unfinished(document) && !editor.tube_history_busy()
                } else {
                    !editor.dirty(document)
                };
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        tube_draft_undo || (history_ready && document.can_undo()),
                        egui::Button::new("Undo"),
                    )
                    .on_hover_text(if tube_draft_undo {
                        "Undo the unsaved tube draft edits first".into()
                    } else {
                        document
                            .undo_label()
                            .map_or("Nothing to undo".into(), |label| {
                                format!("Undo {label}; keep Editable paths open")
                            })
                    })
                    .clicked()
                {
                    commands.push(Command::Undo);
                }
                if ui
                    .add_enabled(
                        history_ready && document.can_redo(),
                        egui::Button::new("Redo"),
                    )
                    .on_hover_text(
                        document
                            .redo_label()
                            .map_or("Nothing to redo".into(), |label| {
                                format!("Redo {label}; keep Editable paths open")
                            }),
                    )
                    .clicked()
                {
                    commands.push(Command::Redo);
                }
                if sidebar
                    && editor
                        .draft
                        .as_ref()
                        .is_some_and(|p| document.tube_radius(p.id).is_some())
                    && ui
                        .add_enabled(
                            history_ready && !editor.branch_pick,
                            egui::Button::new("Exit Tube"),
                        )
                        .clicked()
                {
                    editor.exit_brush = true;
                }
            });
            if branches::draft(ui, editor, &mut commands) {
                return;
            }
            let path_groups = groups::Groups::for_active_target(document);
            if tube_context {
                let active = editor.draft.as_ref().map(|path| path.id);
                let active_group = path_groups.connected_to(active);
                if !sidebar && let Some(group) = active_group {
                    groups::section_switcher(ui, group, editor, document, &mut commands);
                }
                let ready = !busy
                    && !preview
                    && !editor.has_unfinished(document)
                    && !editor.tube_history_busy();
                let live_id = editor
                    .draft
                    .as_ref()
                    .map(|path| path.id)
                    .filter(|id| document.tube_radius(*id).is_some());
                let mut chart = None;
                if sidebar {
                    if let Some(id) = live_id {
                        ui.horizontal_wrapped(|ui| {
                            if let Some(group) = active_group {
                                ui.add_enabled_ui(ready, |ui| {
                                    groups::tube_sections(ui, group, editor, &mut commands)
                                });
                            } else {
                                ui.strong("Tube");
                            }
                            branches::add_branch(
                                ui,
                                ready
                                    && document.path(id).is_some_and(|p| {
                                        p.ring_orientation.is_none() && !p.is_stale(document.mesh())
                                    }),
                                &mut commands,
                            );
                        });
                        let links = document.tube_partners(id);
                        if links.is_empty() {
                            ui.weak("Independent tube · edits do not mirror");
                        } else {
                            let mask = links.iter().fold(0, |mask, (_, link)| mask | link.mask);
                            let axes: String = ['X', 'Y', 'Z']
                                .into_iter()
                                .enumerate()
                                .filter_map(|(i, a)| (mask & (1 << i) != 0).then_some(a))
                                .collect();
                            ui.horizontal_wrapped(|ui| {
                                ui.strong(format!("Linked mirrors ({axes}) · {}", links.len() + 1))
                                    .on_hover_text("Edits affect this section and its mirrors.");
                                if ui.add_enabled(ready, egui::Button::new("Unlink mirrors"))
                                    .on_hover_text("Separate the mirrored tubes and their branches. Undo restores the links.")
                                    .clicked() {
                                    commands.push(Command::Path(PathCommand::UnlinkMirrors(id)));
                                }
                            });
                        }
                        chart = tube_settings::tabs(ui, document, id, editor.placing_more);
                        if chart.is_some()
                            && (editor.placing_more
                                || editor.point_tool_selected(PathTool::Insert)
                                || editor.point_tool_selected(PathTool::Add))
                        {
                            editor.choose_point_tool(PathTool::Move);
                        }
                    } else {
                        ui.strong("Tube settings");
                        if let Some(path) = editor.draft.as_ref().filter(|p| p.id != 0) {
                            branches::add_branch(
                                ui,
                                ready
                                    && path.ring_orientation.is_none()
                                    && !path.is_stale(document.mesh()),
                                &mut commands,
                            );
                        }
                    }
                    if chart.is_none() {
                        editor.brush_controls(ui, document);
                    }
                }
                if chart.is_none() {
                    branches::selected(ui, editor, document, &mut commands);
                }
                if sidebar && live_id.is_none() {
                    new_stroke_settings(
                        ui,
                        document,
                        editor,
                        !busy && !preview && !editor.tube_history_busy(),
                        false,
                        &mut commands,
                    );
                    ui.separator();
                }
                if let Some(id) = live_id {
                    if sidebar {
                        ui.add_enabled_ui(ready, |ui| {
                            editor.tube_dimensions_settings(
                                ui,
                                document,
                                chart != Some(tube_settings::Chart::Rotation),
                            )
                        });
                        if let Some(chart) = chart {
                            tube_settings::show(
                                ui,
                                document,
                                id,
                                chart,
                                ready,
                                &mut commands,
                                &mut state.tube_chart_notice,
                            );
                        } else {
                            tube_ends::show(
                                ui,
                                document,
                                id,
                                ready,
                                &mut commands,
                                state.tube_end_error.as_ref(),
                            );
                        }
                    } else {
                        if active_group.is_none()
                            && let Some(path) = document.path(id)
                        {
                            ui.strong(format!("Editing tube: {}", path.name));
                        }
                        if ui
                            .add_enabled(ready, egui::Button::new("Edit with Tube"))
                            .clicked()
                        {
                            commands.push(Command::Path(PathCommand::ActivateTube));
                        }
                    }
                    ui.separator();
                    if sidebar {
                        egui::CollapsingHeader::new("New strokes").show(ui, |ui| {
                            new_stroke_settings(ui, document, editor, ready, true, &mut commands);
                        });
                    }
                    if let Some(set) = document.tube_set_id(id)
                        && ui
                            .add_enabled(ready, egui::Button::new("Make sculptable…"))
                            .on_hover_text("Convert this Tube to a separately sculptable submodel")
                            .clicked()
                    {
                        state.make_tube_sculptable = Some(set);
                    }
                } else if let Some(path) = editor.draft.as_ref().filter(|path| path.id != 0) {
                    ui.strong(format!("Guide only: {}", path.name));
                    ui.weak("This curve does not have a tube yet.");
                    if editor.tube.is_some()
                        && editor.brush.is_some()
                        && ui
                            .add_enabled(ready, egui::Button::new("Tube from this path"))
                            .clicked()
                    {
                        commands.push(Command::Path(PathCommand::ApplyTube));
                    }
                } else {
                    ui.weak("Draw a tube, or tap an existing tube to edit it.");
                }
                egui::CollapsingHeader::new("Choose curve").show(ui, |ui| {
                    path_explorer(
                        ui,
                        editor,
                        document,
                        camera,
                        &mut commands,
                        &path_groups,
                        false,
                    );
                    if ui
                        .add_enabled(ready, egui::Button::new("New spiral…"))
                        .clicked()
                    {
                        commands.push(Command::Path(PathCommand::NewSpiral));
                    }
                });
                if tube_draft_undo {
                    ui.weak("An unfinished Tube edit is blocking these settings.");
                    if ui.button("Discard unfinished edit").clicked() {
                        commands.push(Command::Undo);
                    }
                } else if !ready {
                    ui.weak(
                        "Finish the current gesture before switching curves or applying a chart.",
                    );
                }
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(ready, egui::Button::new("General path tools"))
                        .clicked()
                    {
                        commands.push(Command::Path(PathCommand::LeaveTubeForPaths));
                    }
                });
                return;
            }
            branches::selected(ui, editor, document, &mut commands);
            if !history_ready {
                ui.weak(if busy {
                    "Wait or cancel the running stroke before Undo / Redo."
                } else if tube_draft_undo {
                    "Undo clears unsaved curve edits before undoing earlier changes."
                } else if editor.tube_history_busy() {
                    "Finish the current tube gesture before Undo / Redo."
                } else {
                    "Save or discard path edits before Undo / Redo."
                });
            }
            if busy {
                ui.spinner();
                ui.label(if state.applying_entire_path() {
                    "Stroking the entire path…"
                } else {
                    "Computing brush preview…"
                });
                if ui
                    .button(if state.applying_entire_path() {
                        "Cancel stroke"
                    } else {
                        "Cancel preview"
                    })
                    .clicked()
                {
                    commands.push(Command::Path(PathCommand::CancelPreview));
                }
            }
            if preview {
                ui.label("Brush preview — Apply or Cancel to continue editing.");
            }
            ui.add_enabled_ui(!busy && !preview,|ui| {
            let can_start = !editor.has_unfinished(document) && !editor.gesture_active();
            ui.horizontal_wrapped(|ui| {
                if editor.tube.is_none() && ui.add_enabled(can_start, egui::Button::new("Draw circle"))
                    .on_hover_text("Drag from the centre of a local opening to its rim").clicked() {
                    editor.start_circle();
                }
                for (label, command) in [
                    ("New ring", PathCommand::NewRing),
                    ("New spiral…", PathCommand::NewSpiral),
                    ("New surface path", PathCommand::New(PathMode::Surface)),
                    ("New free path", PathCommand::New(PathMode::Free)),
                ] {
                    if ui.add_enabled(can_start, egui::Button::new(label))
                        .on_disabled_hover_text("Save or discard your unfinished path before starting another")
                        .clicked() { commands.push(Command::Path(command)); }
                }
            });
            if editor.tool == PathTool::Ring || editor.draft.as_ref().is_some_and(|p| p.ring_orientation.is_some()) {
                let before = editor.ring_orientation();
                let mut axis = before;
                ui.add_enabled_ui(!editor.gesture_active(), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Ring axis");
                        for (value,label) in [(RingAxis::Auto,"Auto"),(RingAxis::X,"X"),(RingAxis::Y,"Y"),(RingAxis::Z,"Z")] {
                            ui.selectable_value(&mut axis, value, label);
                        }
                    });
                });
                if axis != before { editor.set_ring_axis(document, axis); }
                ui.weak("Drag on the model to place a ring. Auto fits the local shape; X / Y / Z fix its axis.");
                if before == RingAxis::Manual { ui.weak("Current ring: manual tilt"); }
            }
            path_explorer(ui, editor, document, camera, &mut commands, &path_groups, true);
            if editor.draft.is_some() {
                ui.horizontal_wrapped(|ui| {
                    for (tool, label) in [(PathTool::Add, "Add points"), (PathTool::Move, "Move points"), (PathTool::Insert, "Insert point")] {
                        let closed_tube = tool == PathTool::Add && editor.tube.is_some()
                            && editor.brush.is_some() && editor.draft.as_ref().is_some_and(|path| path.closed);
                        if ui.add_enabled(!closed_tube, egui::Button::new(label).selected(editor.point_tool_selected(tool)))
                            .on_disabled_hover_text("Insert a point between existing points on a closed loop")
                            .clicked() {
                            editor.choose_point_tool(tool);
                        }
                    }
                });
            }
            if editor.draft.as_ref().is_some_and(|path|path.points.len()>=2) {
                ui.horizontal_wrapped(|ui| {
                    if !tube_context && editor.draft.as_ref().is_some_and(|p| p.points.len() >= 3) && ui.button("Smooth path").clicked() {
                        editor.start_smoothing(document);
                    }
                    if ui.selectable_value(&mut editor.tool,PathTool::Whole,"Transform whole path").clicked() {
                        editor.brush = None;
                    }
                    if editor.tool==PathTool::Whole && ui.button("Edit points").clicked() { editor.tool=PathTool::Move; }
                });
            }
            if editor.tool == PathTool::Whole && let Some(path) = &mut editor.draft {
                if path.mode==PathMode::Surface {
                    use crate::viewport::paths::transform::Operation;
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(&mut editor.transform.operation, Operation::Move, "Move");
                        ui.selectable_value(&mut editor.transform.operation, Operation::Scale, "Resize");
                        ui.selectable_value(&mut editor.transform.operation, Operation::Rotate, "Rotate");
                    });
                    ui.weak("Resize with Width or Height to squash, or the square to scale both. Save path keeps the edit.");
                    ui.weak("Detach only for free space. Detached paths cannot guide retopology.");
                    if ui.button("Detach from surface").clicked() { commands.push(Command::Path(PathCommand::Detach)); }
                } else {
                    transform::controls(ui,path,&mut editor.transform,&mut editor.notice);
                }
            }
            if editor.tool!=PathTool::Whole && editor.draft.as_ref().is_some_and(|path|path.id!=0) {
            ui.separator();
            ui.strong("Automatic whole-path stroke");
            egui::ComboBox::from_id_salt("path_brush").selected_text(&document.brushes()[*selected_brush].name)
                .show_ui(ui,|ui| { for (i,brush) in document.brushes().iter().enumerate() { ui.selectable_value(selected_brush,i,&brush.name); } });
            let brush=&document.brushes()[*selected_brush];
            ui.label(format!("Strength {:.0}% · Spacing {:.0}% of radius",brush.strength*100.,brush.spacing*100.));
            let ready=editor.draft.as_ref().is_some_and(|p|p.id!=0 && p.mode==PathMode::Surface && !p.is_stale(document.mesh())) && !editor.dirty(document);
            ui.horizontal_wrapped(|ui| {
                let response=ui.add_enabled(ready,egui::Button::new(egui::RichText::new("Stroke entire path").strong()));
                if design::help(response,"Automatically apply the active brush over this entire saved path using the displayed size, constant pressure and current adaptive settings. Commits one undo step when finished; Cancel discards unfinished work.").clicked() { commands.push(Command::Path(PathCommand::StrokeEntirePath)); }
                if design::workflow_action(ui,Glyph::Path,"Preview stroke",ready,false).on_hover_text("Inspect the result before choosing Apply stroke.").clicked() { commands.push(Command::Path(PathCommand::Preview)); }
            });
            if !ready {ui.weak(match editor.draft.as_ref(){
                None=>"Select a surface path to preview a brush stroke.",
                Some(p) if p.mode!=PathMode::Surface=>"Brush strokes need a surface path.",
                Some(p) if p.is_stale(document.mesh())=>"Reproject the path onto the changed surface before stroking.",
                _=>"Save the path changes before stroking.",
            });}
            let linked=state.use_brush_size;
            if design::checkbox(ui, &mut state.use_brush_size,"Use active brush size").changed()
                && linked && !state.use_brush_size
                && let Some(radius)=state.brush_radius_world { state.options.radius=radius; }
            if state.use_brush_size {
                ui.label(format!("Brush radius {:.0} px · Pressure {:.0}%",brush.radius,state.options.pressure*100.));
                if let Some(radius)=state.brush_radius_world { ui.weak(format!("{radius:.3} model units at the nearest side of the path; held constant for this stroke.")); }
            } else {
                ui.label(format!("Custom radius {:.3} model units · Pressure {:.0}%",state.options.radius,state.options.pressure*100.));
            }
            ui.label(if document.mesh_settings().adaptive.enabled { "Adaptive sculpt: on — uses your current mesh settings" } else { "Adaptive sculpt: off — uses the existing mesh" });
            egui::CollapsingHeader::new("Automatic stroke settings").default_open(false).show(ui,|ui| {
            let mut brush=document.brushes()[*selected_brush].clone();
            ui.weak("Brush settings are shared with manual sculpting.");
            let mut changed=false;
            if state.use_brush_size {
                changed|=ui.add(egui::Slider::new(&mut brush.radius,1. ..=500.).text("Brush radius (px)")).changed();
            } else {
                ui.add(egui::DragValue::new(&mut state.options.radius).range(0.00001..=1000.).speed(0.01).prefix("Custom radius (model units) "));
            }
            changed|=ui.add(egui::Slider::new(&mut brush.strength,0. ..=1.).text("Brush strength")).changed();
            changed|=ui.add(egui::Slider::new(&mut brush.spacing,0.02..=1.).text("Brush spacing / radius")).changed();
            if changed { commands.push(Command::UpdateBrush(*selected_brush,brush)); }
            ui.add(egui::Slider::new(&mut state.options.pressure,0. ..=1.).text("Automatic pressure"));
            ui.weak("Pressure stays constant. Reduce it to match a lighter pen stroke; the brush pressure curve still applies.");
            ui.horizontal_wrapped(|ui| {
                design::checkbox(ui, &mut state.options.reverse,"Run in reverse");
                design::checkbox(ui, &mut state.options.invert,"Invert brush effect");
            });
            });
            ui.weak("Save edits first. Uses the active brush, masks, symmetry and adaptive sculpt settings; disable the stencil.");
            }
            ui.separator();
            let mut clear_section = false;
            if let Some(path)=editor.draft.as_mut() {
                ui.weak(if editor.tool==PathTool::Whole {
                    "Transform the whole draft with its gizmo or numeric controls. Save path commits one undo step; Esc cancels a drag."
                } else if editor.tool==PathTool::Ring {
                    "Drag to position a ring. Esc cancels the active drag."
                } else if path.mode==PathMode::Surface {
                    "Click or drag on the surface. Right-drag to orbit and continue around the model."
                } else {
                    "New points use the view plane through the last point (origin initially). Orbit then drag a point to edit depth."
                });
                ui.label(format!("{} points · {}",path.points.len(),if path.closed { "Closed loop" } else { "Open path" }));
                let explicit_rounding=(0..path.points.len()).any(|i|path.corner_rounding(i)>0.);
                ui.add_enabled(!explicit_rounding,egui::Slider::new(&mut path.smoothing,0. ..=1.).text("Smoothing"));
                if explicit_rounding { ui.weak("Individual rounded corners replace global smoothing."); }
                ui.horizontal_wrapped(|ui| {
                    if ui.button(if path.closed { "Open loop" } else { "Close loop" }).clicked() {
                        match path.set_closed(!path.closed) {
                            Ok(())=>{
                                editor.selected=None;
                                if !path.closed { clear_section = true; }
                            },
                            Err(e)=>editor.notice=Some(e),
                        }
                    }
                    if ui.button("Reverse direction").clicked() { path.reverse(); editor.selected=None; }
                });
                if let Some(index)=editor.selected.filter(|i|*i<path.points.len()) {
                    ui.label(format!("Selected point {}",index+1));
                    ui.horizontal_wrapped(|ui| {
                        let point=&mut path.points[index].position;
                        ui.add(egui::DragValue::new(&mut point.0).speed(0.01).prefix("X "));
                        ui.add(egui::DragValue::new(&mut point.1).speed(0.01).prefix("Y "));
                        ui.add(egui::DragValue::new(&mut point.2).speed(0.01).prefix("Z "));
                    });
                    let limit=path.corner_limit(index);
                    let mut rounding=path.corner_rounding(index);
                    let mut make_sharp=false;
                    ui.add_enabled_ui(limit>0.,|ui| {
                        ui.horizontal(|ui| {
                            ui.label("Corner");
                            if ui.selectable_label(rounding==0. && (editor.tube.is_none() || path.smoothing == 0. || explicit_rounding),"Sharp").clicked() { rounding=0.; make_sharp=true; }
                            if ui.selectable_label(rounding>0.,"Round").clicked() && rounding==0. { rounding=limit*0.5; }
                        });
                        ui.add(egui::Slider::new(&mut rounding,0. ..=limit.max(1e-6)).text("Rounding (model units)"))
                            .on_hover_text("Distance trimmed along each adjacent edge, using the same rounding as Slice.");
                    });
                    let changed = if make_sharp && editor.tube.is_some() {
                        path.set_sharp_corner(index)
                    } else if rounding != path.corner_rounding(index) {
                        path.set_corner_rounding(index,rounding)
                    } else { Ok(()) };
                    if let Err(error)=changed { editor.notice=Some(error); }
                    ui.weak(if limit>0. { "Move points: drag the diamond or either round handle to adjust this corner." } else { "Open endpoints and straight segments stay sharp." });
                    ui.horizontal_wrapped(|ui| {
                        let live_tube = editor.tube.is_some() && editor.brush.is_some() && path.id != 0;
                        let minimum = if path.closed { 3 } else { 2 };
                        if ui.add_enabled(!live_tube || path.points.len() > minimum, egui::Button::new("Delete point")).clicked() {
                            match path.remove_point(index) {
                                Ok(())=> {
                                    editor.selected=None;
                                    editor.commit_gesture |= live_tube;
                                }
                                Err(error)=>editor.notice=Some(error),
                            }
                        }
                        if ui.add_enabled(path.closed,egui::Button::new("Use as seam")).clicked()
                            && let Err(e)=path.set_seam(index) { editor.notice=Some(e); }
                    });
                }
                if path.id!=0 {
                    if path.is_stale(document.mesh()) { ui.colored_label(ui.visuals().warn_fg_color,"Surface changed. Reproject before editing or applying this path."); }
                    ui.horizontal_wrapped(|ui| {
                        ui.add(egui::DragValue::new(&mut state.reproject_distance).range(0.0001..=100.).speed(0.01).prefix("Distance "));
                        if ui.button(if path.mode==PathMode::Free { "Attach saved path to surface" } else { "Reproject saved path" }).clicked() { commands.push(Command::Path(PathCommand::Reproject)); }
                    });
                }
            }
            if clear_section { editor.clear_section(); }
        });
            if preview {
                ui.horizontal_wrapped(|ui| {
                    if design::workflow_action(ui, Glyph::Path, "Apply stroke", true, true)
                        .clicked()
                    {
                        commands.push(Command::Path(PathCommand::Apply));
                    }
                    if ui.button("Cancel preview").clicked() {
                        commands.push(Command::Path(PathCommand::CancelPreview));
                    }
                });
            }
            ui.separator();
            if ui.button("Done").clicked() {
                open_panel = false;
            }
        };
        if sidebar {
            panel(viewport);
        } else {
            egui::Window::new(if tube_context {
                "Tube settings"
            } else {
                "Editable paths"
            })
            .id(egui::Id::new("editable_paths"))
            .open(&mut open)
            .default_pos(egui::pos2(20., 80.))
            .default_width(330.)
            .default_height(620.)
            .resizable(true)
            .vscroll(true)
            .show(ctx, panel);
        }
    }
    if !open || !open_panel {
        if editor.spiral.is_some() {
            commands.push(Command::Path(PathCommand::CancelSpiral));
        } else if editor.tube.is_some() && editor.brush.is_some() {
            editor.panel = false;
        } else {
            commands.push(Command::Action(Action::Sculpt));
        }
    }
    if !sidebar
        && let Some(id) = editor.confirm_delete
        && let Some(path) = document.path(id)
    {
        let modal = egui::Modal::new(egui::Id::new("delete_path")).show(ctx, |ui| {
            ui.heading(format!("Delete “{}”?", path.name));
            ui.label("Undo restores the path.");
            ui.horizontal(|ui| {
                let cancel = ui.button("Cancel").clicked();
                let delete = ui.button("Delete path").clicked();
                (cancel, delete)
            })
            .inner
        });
        let (cancel, delete) = modal.inner;
        if delete {
            commands.push(Command::Path(PathCommand::Delete(id)));
        }
        if delete || cancel || modal.should_close() {
            editor.confirm_delete = None;
        }
    }
    if !sidebar
        && let Some(set) = state.make_tube_sculptable
        && super::instances::make_tube_sculptable_confirmation(ctx, document, set, &mut commands)
    {
        state.make_tube_sculptable = None;
    }
    commands
}

fn path_explorer(
    ui: &mut egui::Ui,
    editor: &mut PathEditor,
    document: &Document,
    camera: &Camera,
    commands: &mut Vec<Command>,
    path_groups: &groups::Groups<'_>,
    show_path_actions: bool,
) {
    let dirty = editor.dirty(document);
    let active = editor.draft.as_ref().map(|path| path.id);
    let target = document.active_model_id();
    let current_group = (!show_path_actions)
        .then(|| path_groups.connected_to(active))
        .flatten()
        .map(groups::Group::id);
    let visible_groups = || {
        path_groups
            .groups
            .iter()
            .filter(|group| Some(group.id()) != current_group)
    };
    ui.strong(if current_group.is_some() {
        "Other saved paths"
    } else {
        "Saved paths"
    });
    let thumbnail = visible_groups()
        .next()
        .map(|_| super::path_thumbnail::active_model(ui, document, camera));
    if thumbnail.is_none() && current_group.is_some() {
        ui.weak("No other saved paths for this model.");
    }
    egui::ScrollArea::vertical()
        .id_salt("path_explorer")
        .max_height(150.)
        .show(ui, |ui| {
            let can_switch = !dirty || editor.brush.is_some();
            let mut row =
                |ui: &mut egui::Ui, path: &crate::sculpt::paths::SurfacePath, label: &str| {
                    ui.push_id(path.id, |ui| {
                        ui.horizontal(|ui| {
                            groups::ghost_toggle(ui, editor, path.id);
                            let selected = active == Some(path.id);
                            let selectable = can_switch && !selected;
                            let preview_clicked = thumbnail
                                .as_ref()
                                .is_some_and(|preview| preview.show(ui, path).clicked());
                            if ui
                                .add_enabled(
                                    selectable,
                                    egui::Button::selectable(selected, label).truncate(),
                                )
                                .on_hover_text(label)
                                .on_disabled_hover_text(if selected {
                                    "The inspector is editing this path"
                                } else {
                                    "Save or discard your draft before switching paths"
                                })
                                .clicked()
                                || (selectable && preview_clicked)
                            {
                                commands.push(Command::Path(PathCommand::Select(path.id)));
                            }
                        });
                    });
                };
            for (mode, label) in [
                (PathMode::Surface, "Surface"),
                (PathMode::Free, "Free space"),
            ] {
                let matching = || visible_groups().filter(|group| group.mode() == mode);
                let count: usize = matching().map(|group| group.members.len()).sum();
                if count == 0 {
                    continue;
                }
                egui::CollapsingHeader::new(format!("{label} ({count})"))
                    .id_salt((target, label))
                    .default_open(true)
                    .show(ui, |ui| {
                        for group in matching() {
                            if group.members.len() == 1 {
                                let path = group.members[0];
                                row(ui, path, &path.name);
                            } else {
                                egui::CollapsingHeader::new(group.title())
                                    .id_salt(("connected_path_group", group.id()))
                                    .default_open(true)
                                    .show(ui, |ui| {
                                        for (index, path) in group.members.iter().enumerate() {
                                            row(
                                                ui,
                                                path,
                                                &groups::Group::section_label(index, path),
                                            );
                                        }
                                    });
                            }
                        }
                    });
            }
        });
    if show_path_actions && let Some(path) = &mut editor.draft {
        ui.horizontal(|ui| {
            ui.label("Name");
            ui.text_edit_singleline(&mut path.name);
        });
        if editor.tube.is_none() && path.mode == PathMode::Surface && path.points.len() >= 2 {
            if ui
                .button(if dirty {
                    "Save & guide"
                } else {
                    "Use as guide"
                })
                .clicked()
            {
                commands.push(Command::Path(PathCommand::UseAsGuide));
            }
        }
        let can_save = path.points.len() >= if path.closed { 3 } else { 2 };
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(dirty && can_save, egui::Button::new("Save path"))
                .clicked()
            {
                commands.push(Command::Path(PathCommand::Save));
            }
            if editor.brush.is_none()
                && ui
                    .add_enabled(can_save, egui::Button::new("Save & next"))
                    .on_hover_text("Save this path and start another of the same type")
                    .clicked()
            {
                commands.push(Command::Path(PathCommand::SaveAndNext));
            }
            if ui
                .add_enabled(
                    path.mode == PathMode::Surface && can_save,
                    egui::Button::new("Save & sculpt"),
                )
                .clicked()
            {
                commands.push(Command::Path(PathCommand::SaveAndSculpt));
            }
            if ui
                .add_enabled(dirty, egui::Button::new("Discard edits"))
                .clicked()
            {
                commands.push(Command::Path(PathCommand::Discard));
            }
            if ui
                .add_enabled(
                    path.id != 0 && document.tube_radius(path.id).is_none(),
                    egui::Button::new("Delete path"),
                )
                .on_disabled_hover_text(
                    "Remove the live Tube in Instances before deleting its guide",
                )
                .clicked()
            {
                editor.confirm_delete = Some(path.id);
            }
        });
        if dirty {
            ui.weak("Save or discard this draft to switch paths.");
        }
    }
    ui.separator();
}

fn new_stroke_settings(
    ui: &mut egui::Ui,
    document: &Document,
    editor: &mut PathEditor,
    ready: bool,
    live: bool,
    commands: &mut Vec<Command>,
) {
    if let Some(tube) = &mut editor.tube {
        use crate::sculpt::instances::tube::FreehandDetail;
        ui.add_enabled_ui(ready && !tube.place_points, |ui| {
            egui::ComboBox::from_id_salt("freehand_detail")
                .selected_text(format!("Simplify · {}", tube.detail.label()))
                .show_ui(ui, |ui| {
                    for option in [FreehandDetail::Fine, FreehandDetail::Balanced, FreehandDetail::Fewer, FreehandDetail::Off] {
                        ui.selectable_value(&mut tube.detail, option, option.label());
                    }
                }).response
                .on_hover_text("Simplify new freehand tubes and branches. Fine keeps small bends. Off keeps every sampled point.")
                .on_disabled_hover_text("Place points keeps every tap.");
        });
    }
    let symmetry = document.symmetry();
    let mut enabled = symmetry.enabled;
    if ui
        .add_enabled(
            ready,
            egui::Checkbox::new(
                &mut enabled,
                if live {
                    "Enable symmetry for new strokes"
                } else {
                    "Enable symmetry"
                },
            ),
        )
        .on_hover_text("Use the planes and center set in the main Symmetry menu.")
        .changed()
    {
        let mut settings = symmetry.clone();
        settings.enabled = enabled;
        commands.push(Command::SetSymmetry(settings));
    }
    if symmetry.enabled
        && let Some(tube) = &mut editor.tube
    {
        let supported = !symmetry.radial
            && symmetry.mirror.iter().any(|&axis| axis)
            && editor.brush == Some(crate::viewport::paths::PathBrush::Free)
            && tube.profile == crate::sculpt::instances::tube::Profile::Round.into();
        let axes: String = ['X', 'Y', 'Z']
            .into_iter()
            .zip(symmetry.mirror)
            .filter_map(|(axis, enabled)| enabled.then_some(axis))
            .collect();
        if supported {
            design::checkbox(ui, &mut tube.mirror_new, format!("Mirror new tubes ({axes})"))
                                .on_hover_text("Draw an open Round tube in Free space. Edits and branches stay linked across the original planes until you unlink. Crossing tubes can overlap.");
        } else {
            ui.weak("Tube mirror requires Free, Round and planar symmetry.");
        }
    }
}

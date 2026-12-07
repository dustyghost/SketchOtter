//! Pick a library alpha as a Tube section without changing any sculpting brush.
use super::*;
use crate::sculpt::instances::tube::{self, ContourMode, ProfileSource};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Scope {
    #[default]
    All,
    Builtin,
    Project,
}

pub(super) struct TubeAlphaPicker {
    target: Option<u64>,
    query: String,
    scope: Scope,
    selected: Option<Selection>,
    cutoff: u32,
    traced_cutoff: u32,
    mode: ContourMode,
    profile: Option<Result<ProfileSource, String>>,
    invalid: Vec<(Selection, String)>,
}

impl TubeAlphaPicker {
    pub(super) fn new(target: Option<u64>) -> Self {
        Self {
            target,
            query: String::new(),
            scope: Scope::default(),
            selected: None,
            cutoff: 50,
            traced_cutoff: 50,
            mode: ContourMode::Strict,
            profile: None,
            invalid: Vec::new(),
        }
    }

    fn select(&mut self, selected: Selection, document: &Document) {
        if self.selected == Some(selected) {
            return;
        }
        self.selected = Some(selected);
        if self.traced_cutoff != self.cutoff {
            self.invalid.clear();
        }
        self.traced_cutoff = self.cutoff;
        if let Some((_, error)) = self.invalid.iter().find(|(item, _)| *item == selected) {
            self.profile = Some(Err(error.clone()));
            return;
        }
        self.refresh(document);
    }

    fn refresh(&mut self, document: &Document) {
        let Some(selected) = self.selected else {
            return;
        };
        self.traced_cutoff = self.cutoff;
        let result = selected
            .asset(document)
            .ok_or_else(|| "That alpha is no longer available.".to_owned())
            .and_then(|asset| profile_from_alpha(&asset, self.cutoff, self.mode));
        if let Err(error) = &result {
            self.invalid.push((selected, error.clone()));
        }
        self.profile = Some(result);
    }
}

/// Preset brush footprints are procedural rather than stored image alphas.
/// Rasterize a chosen footprint once so it goes through the same contour checks.
fn profile_from_alpha(
    asset: &Asset,
    cutoff: u32,
    mode: ContourMode,
) -> Result<ProfileSource, String> {
    let cutoff = cutoff as f32 / 100.;
    if matches!(&asset.image, Alpha::Image { .. }) {
        return tube::alpha_source_with_cutoff(&asset.name, &asset.image, cutoff, mode);
    }
    const SIDE: usize = 192;
    let alpha = Alpha::Image {
        width: SIDE,
        height: SIDE,
        pixels: (0..SIDE * SIDE)
            .map(|i| {
                asset.image.sample(
                    (i % SIDE) as f32 / (SIDE - 1) as f32,
                    (i / SIDE) as f32 / (SIDE - 1) as f32,
                )
            })
            .collect::<Vec<_>>()
            .into(),
    };
    tube::alpha_source_with_cutoff(&asset.name, &alpha, cutoff, mode)
}

fn draw_cross_section(ui: &mut egui::Ui, profile: Option<&ProfileSource>) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(76.), egui::Sense::hover());
    let paint = ui.painter();
    paint.rect_filled(rect, 4., ui.visuals().extreme_bg_color);
    let Some(ProfileSource::Alpha(asset)) = profile else {
        paint.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "No outline",
            egui::FontId::proportional(12.),
            ui.visuals().weak_text_color(),
        );
        return;
    };
    let mesh = &asset.mesh;
    let color = ui.visuals().text_color();
    let end_vertices = mesh.vertices.iter().take_while(|v| v.1 == -1.).count();
    let to_screen = |i: usize| {
        let p = mesh.vertices[i];
        rect.center() + Vec2::new(p.0, -p.2) * 32.
    };
    let other_end = mesh.vertices.len() - end_vertices;
    for tri in mesh
        .triangles
        .iter()
        .rev()
        .take_while(|tri| {
            tri.iter().all(|&i| i < end_vertices) || tri.iter().all(|&i| i >= other_end)
        })
        .filter(|tri| tri.iter().all(|&i| i < end_vertices))
    {
        paint.add(egui::Shape::convex_polygon(
            tri.iter().map(|&i| to_screen(i)).collect(),
            color,
            egui::Stroke::NONE,
        ));
    }
}

impl UiState {
    pub(crate) fn tube_alpha_popup(
        &mut self,
        ctx: &egui::Context,
        document: &Document,
    ) -> Option<Command> {
        let mut picker = self.alphas.tube_picker.take()?;
        let mut command = None;
        let mut closing = false;
        let modal = egui::Modal::new(egui::Id::new("tube_alpha_library")).show(ctx, |ui| {
            let width = (ctx.content_rect().width() - 60.).clamp(240., 620.);
            ui.set_width(width);
            ui.heading("Alpha Library · Tube profile");
            ui.label("Pick an alpha and preview the cross-section before applying it.");
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut picker.scope, Scope::All, "All alphas");
                ui.selectable_value(&mut picker.scope, Scope::Builtin, "Built-in");
                ui.selectable_value(&mut picker.scope, Scope::Project, "Project");
            });
            ui.add(
                egui::TextEdit::singleline(&mut picker.query)
                    .hint_text("Search alpha names or categories")
                    .desired_width(f32::INFINITY),
            );
            let query = picker.query.trim().to_lowercase();
            let choices: Vec<_> = builtins()
                .iter()
                .enumerate()
                .filter(|_| picker.scope != Scope::Project)
                .map(|(index, asset)| (Selection::Builtin(index), asset))
                .chain(
                    document
                        .alphas()
                        .iter()
                        .enumerate()
                        .filter(|_| picker.scope != Scope::Builtin)
                        .map(|(index, asset)| (Selection::Project(index), asset)),
                )
                .filter(|(_, asset)| {
                    query.is_empty()
                        || asset.name.to_lowercase().contains(&query)
                        || asset.category.to_lowercase().contains(&query)
                })
                .collect();
            if choices.is_empty() {
                ui.weak("No matching alphas.");
            }
            let columns = ((width - 18.) / 106.).floor().clamp(1., 5.) as usize;
            let height = (ctx.content_rect().height() - 425.).clamp(86., 340.);
            let mut selected = None;
            egui::ScrollArea::vertical()
                .id_salt("tube_alpha_thumbnails")
                .max_height(height)
                .auto_shrink([false, false])
                .show_rows(ui, 82., choices.len().div_ceil(columns), |ui, rows| {
                    let tile_width = ((ui.available_width()
                        - (columns - 1) as f32 * ui.spacing().item_spacing.x)
                        / columns as f32)
                        .max(52.);
                    for row in rows {
                        ui.horizontal(|ui| {
                            let start = row * columns;
                            let end = ((row + 1) * columns).min(choices.len());
                            for &(selection, asset) in &choices[start..end] {
                                ui.push_id(format!("{selection:?}"), |ui| {
                                    let invalid = picker
                                        .invalid
                                        .iter()
                                        .find(|(checked, _)| *checked == selection)
                                        .map(|(_, error)| error.as_str());
                                    let name = if invalid.is_some() {
                                        format!("Invalid · {}", asset.name)
                                    } else {
                                        asset.name.clone()
                                    };
                                    let response = design::brush_tile_with_icon(
                                        ui,
                                        &name,
                                        picker.selected == Some(selection),
                                        tile_width,
                                        |ctx| Some(self.alphas.texture(ctx, &asset.image)),
                                    )
                                    .on_hover_text(invalid.unwrap_or(asset.category.as_str()));
                                    if response.clicked() {
                                        selected = Some(selection);
                                    }
                                });
                            }
                        });
                    }
                });
            if let Some(selected) = selected {
                picker.select(selected, document);
            }
            if let Some(asset) = picker.selected.and_then(|item| item.asset(document)) {
                let before = picker.mode;
                let response = ui.add(egui::Slider::new(&mut picker.cutoff, 1..=99).suffix("%").text("Cutoff"))
                    .on_hover_text("Include pixels at or above this brightness. Lower values include fainter details.");
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut picker.mode, ContourMode::Strict, "Strict outline")
                        .on_hover_text("Keep a single connected outline, including concave parts. Reject holes and separate islands.");
                    ui.selectable_value(&mut picker.mode, ContourMode::OuterEnvelope, "Outer envelope")
                        .on_hover_text("Draw the convex outline around all bright areas. Bridges gaps and fills holes.");
                });
                if picker.mode != before || response.drag_stopped() || (response.changed() && !response.dragged()) {
                    picker.invalid.clear();
                    picker.refresh(document);
                }
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label("Original alpha");
                        let texture = self.alphas.texture(ui.ctx(), &asset.image);
                        ui.image((texture, Vec2::splat(76.)));
                    });
                    ui.vertical(|ui| {
                        ui.label("Tube cross-section");
                        let profile = picker.profile.as_ref().and_then(|result| result.as_ref().ok());
                        draw_cross_section(ui, profile);
                    });
                });
                if picker.mode == ContourMode::OuterEnvelope {
                    ui.weak("Outer envelope bridges all islands and fills holes.");
                }
            }
            match &picker.profile {
                Some(Ok(profile)) => {
                    ui.label(format!("{} · Ready to use", profile.label()));
                }
                Some(Err(error)) => {
                    if picker.mode == ContourMode::Strict {
                        ui.weak("Adjust Cutoff, or preview a convex outline around the whole texture.");
                    }
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        format!("No profile at this cutoff: {error}"),
                    );
                }
                None => {
                    ui.weak("Select a thumbnail to check its outline.");
                }
            }
            if picker.mode == ContourMode::Strict && matches!(picker.profile, Some(Err(_)))
                && ui.button("Preview outer envelope").clicked()
            {
                picker.mode = ContourMode::OuterEnvelope;
                picker.invalid.clear();
                picker.refresh(document);
                ctx.request_repaint();
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        picker.cutoff == picker.traced_cutoff && matches!(picker.profile, Some(Ok(_))),
                        egui::Button::new("Use as tube profile"),
                    )
                    .clicked()
                    && let Some(Ok(profile)) = picker.profile.take()
                {
                    command = Some(Command::ChooseTubeAlpha(picker.target, profile));
                    closing = true;
                }
                closing |= ui.button("Cancel").clicked();
            });
        });
        if !closing && !modal.should_close() {
            self.alphas.tube_picker = Some(picker);
        }
        command
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;

    #[test]
    fn tube_alpha_library_pebbles_can_be_used_as_an_outer_envelope() {
        let document = Document::default();
        let index = builtins()
            .iter()
            .position(|asset| asset.name == "Pebbles")
            .unwrap();
        let mut picker = TubeAlphaPicker::new(None);
        picker.select(Selection::Builtin(index), &document);
        assert!(picker.profile.as_ref().unwrap().is_err());

        picker.mode = ContourMode::OuterEnvelope;
        picker.refresh(&document);
        let source = picker.profile.take().unwrap().unwrap().asset().unwrap();
        source.mesh.validate_closed().unwrap();
        assert_eq!(source.mesh.vertices.len() % 97, 0);
    }

    #[test]
    fn tube_alpha_library_checks_a_builtin_and_rejects_a_holed_project_alpha() {
        let mut document = Document::default();
        document
            .save_alpha(
                None,
                Asset {
                    name: "Holed alpha".into(),
                    category: "Tests".into(),
                    image: Alpha::Image {
                        width: 3,
                        height: 3,
                        pixels: vec![1., 1., 1., 1., 0., 1., 1., 1., 1.].into(),
                    },
                },
            )
            .unwrap();
        let mut picker = TubeAlphaPicker::new(None);
        let hard = builtins()
            .iter()
            .position(|a| a.image == Alpha::Hard)
            .unwrap();
        picker.select(Selection::Builtin(hard), &document);
        let profile = picker.profile.take().unwrap().unwrap();
        assert_eq!(profile.label(), "Hard");

        picker.select(Selection::Project(0), &document);
        assert!(
            picker
                .profile
                .as_ref()
                .unwrap()
                .as_ref()
                .unwrap_err()
                .contains("without holes")
        );
        assert_eq!(picker.invalid.len(), 1);
        picker.select(Selection::Project(0), &document);
        assert_eq!(picker.invalid.len(), 1);
    }
}

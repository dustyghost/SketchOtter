//! Pick a library alpha as a Tube section without changing any sculpting brush.
use super::*;
use crate::sculpt::instances::tube::{self, ProfileSource};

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
            profile: None,
            invalid: Vec::new(),
        }
    }

    fn select(&mut self, selected: Selection, document: &Document) {
        if self.selected == Some(selected) {
            return;
        }
        self.selected = Some(selected);
        if let Some((_, error)) = self.invalid.iter().find(|(item, _)| *item == selected) {
            self.profile = Some(Err(error.clone()));
            return;
        }
        let result = selected
            .asset(document)
            .ok_or_else(|| "That alpha is no longer available.".to_owned())
            .and_then(|asset| profile_from_alpha(&asset));
        if let Err(error) = &result {
            self.invalid.push((selected, error.clone()));
        }
        self.profile = Some(result);
    }
}

/// Preset brush footprints are procedural rather than stored image alphas.
/// Rasterize a chosen footprint once so it goes through the same contour checks.
fn profile_from_alpha(asset: &Asset) -> Result<ProfileSource, String> {
    if matches!(&asset.image, Alpha::Image { .. }) {
        return tube::alpha_source(&asset.name, &asset.image);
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
    tube::alpha_source(&asset.name, &alpha)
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
            ui.label("Choose one filled silhouette without holes or separate islands.");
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
            let height = (ctx.content_rect().height() - 295.).clamp(86., 350.);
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
            match &picker.profile {
                Some(Ok(profile)) => {
                    ui.label(format!("{} · Ready to use", profile.label()));
                }
                Some(Err(error)) => {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        format!("Not a Tube profile: {error}"),
                    );
                }
                None => {
                    ui.weak("Select a thumbnail to check its outline.");
                }
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        matches!(picker.profile, Some(Ok(_))),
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

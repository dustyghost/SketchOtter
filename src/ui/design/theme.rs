//! Workspace-derived colours and shared UI measures. Mesh materials and model
//! backgrounds are not inferred from the chrome palette.
use crate::preferences::Appearance;
use eframe::egui::{self, Color32};

const CONTROL_HEIGHT: f32 = 32.;
const TEXT_BODY: f32 = 13.;
const TEXT_SMALL: f32 = 11.;
const TEXT_HEADING: f32 = 19.;
const TEXT_CONTRAST: f64 = 4.5;
const EDGE_CONTRAST: f64 = 3.;

#[derive(Clone, Copy)]
struct Palette {
    mode: egui::Theme,
    panel: Color32,
    raised: Color32,
    field: Color32,
    faint: Color32,
    rest: Color32,
    hover: Color32,
    press: Color32,
    selected: Color32,
    accent: Color32,
    text: Color32,
    muted: Color32,
    outline: Color32,
    warning: Color32,
    error: Color32,
}

impl Palette {
    fn new(appearance: &Appearance) -> Self {
        use egui::Theme::{Dark, Light};
        let panel = rgb(appearance.panels);
        let rest = rgb(appearance.buttons);
        let accent = rgb(appearance.accent);
        let preferred_text = rgb(appearance.text);
        let dark = luminance(panel) < 0.18;
        let mode = if dark { Dark } else { Light };
        // Keep every panel-like surface on the same side of the contrast
        // threshold even with a custom button colour opposite to the panel.
        let surface = |amount: f32| {
            (0..=16)
                .rev()
                .map(|n| mix(panel, rest, amount * n as f32 / 16.))
                .find(|c| {
                    if dark {
                        luminance(*c) <= 0.18
                    } else {
                        luminance(*c) >= 0.18
                    }
                })
                .unwrap_or(panel)
        };
        let raised = surface(0.32);
        let faint = surface(0.18);
        let worst = [panel, raised, faint]
            .into_iter()
            .max_by(|a, b| {
                let ord = luminance(*a).total_cmp(&luminance(*b));
                if dark { ord } else { ord.reverse() }
            })
            .unwrap();
        let field = mix(
            panel,
            if dark { Color32::BLACK } else { Color32::WHITE },
            0.38,
        );
        let text = readable(preferred_text, worst, TEXT_CONTRAST);
        let muted = readable(mix(panel, text, 0.76), worst, TEXT_CONTRAST);
        let warning = rgb(if dark { [246, 192, 111] } else { [143, 72, 9] });
        let error = rgb(if dark { [255, 151, 151] } else { [150, 34, 55] });
        Self {
            mode,
            panel,
            raised,
            field,
            faint,
            rest,
            hover: mix(rest, accent, 0.13),
            press: mix(rest, accent, 0.24),
            selected: mix(panel, accent, 0.29),
            accent,
            text,
            muted,
            outline: mix(raised, text, 0.24),
            warning: readable(warning, worst, TEXT_CONTRAST),
            error: readable(error, worst, TEXT_CONTRAST),
        }
    }

    fn visuals(self, v: &mut egui::Visuals, rounding: u8) {
        let corners = egui::CornerRadius::same(rounding);
        v.disabled_alpha = 0.68;
        v.dark_mode = self.mode == egui::Theme::Dark;
        v.panel_fill = self.panel;
        v.window_fill = self.raised;
        v.extreme_bg_color = self.field;
        v.text_edit_bg_color = Some(self.field);
        v.faint_bg_color = self.faint;
        v.code_bg_color = self.field;
        v.override_text_color = None;
        v.weak_text_color = Some(self.muted);
        v.hyperlink_color = readable(self.accent, self.panel, TEXT_CONTRAST);
        v.warn_fg_color = self.warning;
        v.error_fg_color = self.error;
        v.selection.bg_fill = self.selected;
        v.selection.stroke =
            egui::Stroke::new(1_f32, readable(self.accent, self.selected, TEXT_CONTRAST));
        v.window_stroke = egui::Stroke::new(1_f32, self.outline);
        v.window_corner_radius = corners;
        v.menu_corner_radius = corners;
        v.text_cursor.stroke.color = readable(self.accent, self.field, EDGE_CONTRAST);
        for (state, fill, emphasized) in [
            (&mut v.widgets.noninteractive, self.panel, false),
            (&mut v.widgets.inactive, self.rest, false),
            (&mut v.widgets.hovered, self.hover, true),
            (&mut v.widgets.active, self.press, true),
            (&mut v.widgets.open, self.hover, true),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = if emphasized {
                egui::Stroke::new(1.5_f32, readable(self.accent, fill, EDGE_CONTRAST))
            } else {
                egui::Stroke::new(1_f32, mix(fill, self.text, 0.2))
            };
            state.fg_stroke = egui::Stroke::new(1_f32, readable(self.text, fill, TEXT_CONTRAST));
            state.corner_radius = corners;
            // Focus is a stroke, rather than a control changing its hit-box size.
            state.expansion = 0.;
        }
    }
}

fn rgb([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

fn mix(a: Color32, b: Color32, amount: f32) -> Color32 {
    let (a, b) = (a.to_array(), b.to_array());
    rgb(std::array::from_fn(|i| {
        (f32::from(a[i]) * (1. - amount) + f32::from(b[i]) * amount).round() as u8
    }))
}

fn luminance(color: Color32) -> f64 {
    let linear = |channel: u8| {
        let c = f64::from(channel) / 255.;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(color.r()) + 0.7152 * linear(color.g()) + 0.0722 * linear(color.b())
}

fn contrast(a: Color32, b: Color32) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (0.05 + a.max(b)) / (0.05 + a.min(b))
}

/// Keep supplied colours intact unless a foreground is unreadable over its
/// paired surface. Repair only that displayed colour, never the stored value.
fn readable(preferred: Color32, surface: Color32, minimum: f64) -> Color32 {
    if contrast(preferred, surface) >= minimum {
        return preferred;
    }
    let endpoint = if contrast(Color32::WHITE, surface) > contrast(Color32::BLACK, surface) {
        Color32::WHITE
    } else {
        Color32::BLACK
    };
    (1..=16)
        .map(|step| mix(preferred, endpoint, step as f32 / 16.))
        .find(|&colour| contrast(colour, surface) >= minimum)
        .unwrap_or(endpoint)
}

pub(in crate::ui) fn theme(ctx: &egui::Context) {
    let key = egui::Id::new("clay-design-installed");
    if ctx.data(|d| d.get_temp::<bool>(key)).unwrap_or(false) {
        return;
    }
    ctx.all_styles_mut(|style| {
        // Let drags over labels scroll the panel. Copyable text opts in with selectable(true).
        style.interaction.selectable_labels = false;
        style.spacing.button_padding = egui::vec2(8., 5.);
        style.spacing.item_spacing = egui::vec2(6., 6.);
        style.spacing.interact_size.y = CONTROL_HEIGHT;
        style.spacing.icon_width = 20.;
        style.spacing.icon_width_inner = 12.;
        use egui::TextStyle::{Body, Button, Heading, Monospace, Small};
        for (role, size) in [
            (Small, TEXT_SMALL),
            (Body, TEXT_BODY),
            (Button, TEXT_BODY),
            (Heading, TEXT_HEADING),
            (Monospace, TEXT_BODY),
        ] {
            if let Some(font) = style.text_styles.get_mut(&role) {
                font.size = size;
            }
        }
    });
    ctx.data_mut(|d| d.insert_temp(key, true));
}

pub(in crate::ui) fn appearance(ctx: &egui::Context, appearance: &Appearance) {
    theme(ctx);
    let key = egui::Id::new("workspace_appearance");
    if ctx.data(|d| d.get_temp::<Appearance>(key)).as_ref() == Some(appearance) {
        return;
    }
    let palette = Palette::new(appearance);
    // Use the proper native egui style for each palette, rather than flipping
    // only the dark-mode hint and accidentally retaining old default colours.
    ctx.set_theme(palette.mode);
    ctx.style_mut(|style| {
        style.spacing.item_spacing = egui::Vec2::splat(f32::from(appearance.spacing));
        palette.visuals(&mut style.visuals, appearance.rounding);
    });
    ctx.data_mut(|d| {
        d.insert_temp(key, appearance.clone());
        d.insert_temp(
            egui::Id::new("workspace_viewport_background"),
            rgb(appearance.viewport),
        );
    });
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;

    #[test]
    fn workspace_theme_presets_keep_legible_roles_and_preferences() {
        let ctx = egui::Context::default();
        let custom = Appearance {
            panels: [123; 3],
            buttons: [125; 3],
            accent: [124; 3],
            text: [123; 3],
            viewport: [17, 21, 98],
            spacing: 9,
            rounding: 8,
        };
        for (stored, mode) in [
            (Appearance::default(), egui::Theme::Dark),
            (Appearance::light(), egui::Theme::Light),
            (Appearance::warm(), egui::Theme::Dark),
            (custom, egui::Theme::Light),
        ] {
            let original = stored.clone();
            let _ = ctx.run(Default::default(), |ctx| {
                appearance(ctx, &stored);
                assert_eq!(ctx.theme(), mode);
                let style = ctx.style();
                let v = &style.visuals;
                assert_eq!(v.panel_fill, rgb(stored.panels));
                assert_eq!(
                    crate::preferences::viewport_background(ctx),
                    rgb(stored.viewport)
                );
                assert_eq!(
                    v.window_corner_radius,
                    egui::CornerRadius::same(stored.rounding)
                );
                assert_eq!(style.spacing.item_spacing.x, f32::from(stored.spacing));
                assert_eq!(style.spacing.interact_size.y, CONTROL_HEIGHT);
                assert!(!style.interaction.selectable_labels);
                assert_eq!(style.text_styles[&egui::TextStyle::Small].size, TEXT_SMALL);
                for state in [
                    v.widgets.noninteractive,
                    v.widgets.inactive,
                    v.widgets.hovered,
                    v.widgets.active,
                    v.widgets.open,
                ] {
                    assert!(contrast(state.text_color(), state.bg_fill) >= TEXT_CONTRAST);
                }
                assert!(contrast(v.selection.stroke.color, v.selection.bg_fill) >= TEXT_CONTRAST);
                assert!(contrast(v.weak_text_color(), v.panel_fill) >= TEXT_CONTRAST);
                for fill in [v.panel_fill, v.window_fill, v.faint_bg_color] {
                    for text in [
                        v.text_color(),
                        v.weak_text_color(),
                        v.warn_fg_color,
                        v.error_fg_color,
                    ] {
                        assert!(
                            contrast(text, fill) >= TEXT_CONTRAST,
                            "{text:?} over {fill:?}"
                        );
                    }
                }
                assert!(contrast(v.error_fg_color, v.window_fill) >= TEXT_CONTRAST);
                assert!(contrast(v.hyperlink_color, v.panel_fill) >= TEXT_CONTRAST);
                assert!(
                    contrast(v.widgets.active.bg_stroke.color, v.widgets.active.bg_fill)
                        >= EDGE_CONTRAST
                );
            });
            assert_eq!(stored, original);
        }
    }
}

use super::{Kind, Primitive, design, egui};
use crate::sculpt::SpiralMode as Mode;
#[derive(Clone, Copy, PartialEq)]
struct Tile(Kind, Option<Mode>);
impl Tile {
    fn name(self) -> &'static str {
        if self.0 == Kind::Prism {
            return "Prism";
        }
        match self.1 {
            Some(Mode::Screw) => "Screw",
            Some(Mode::Bolt) => "Bolt",
            Some(Mode::Nut) => "Nut",
            Some(Mode::Washer) => "Washer",
            Some(Mode::Spring) => "Spring",
            _ => self.0.label(),
        }
    }
    fn select(self, p: &mut Primitive) {
        if self.0 != p.kind {
            let mut next = Primitive::for_kind(self.0);
            next.center = p.center;
            next.basis = p.basis;
            *p = next;
        }
        if let Some(mode) = self.1 {
            p.spiral.change_mode(mode)
        }
    }
    fn icon(self, ctx: &egui::Context) -> Option<egui::TextureId> {
        let id = egui::Id::new(("primitive preview", self.name()));
        if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
            return Some(t.id());
        }
        let mut p = Primitive::default();
        self.select(&mut p);
        let camera = crate::camera::Camera {
            yaw: 0.48,
            pitch: if matches!(self.0, Kind::Gear | Kind::Torus)
                || matches!(self.1, Some(Mode::Nut | Mode::Washer))
            {
                -0.93
            } else {
                -0.39
            },
            ..Default::default()
        };
        let mesh = p.mesh().ok()?;
        let icon = crate::brush_icon::primitive(
            &mesh,
            &camera,
            matches!(p.kind, Kind::Grid | Kind::Icosphere),
        )
        .ok()?;
        let texture =
            super::super::icons::texture(ctx, format!("primitive-{}", self.name()), &icon);
        let handle = texture.id();
        ctx.data_mut(|d| d.insert_temp(id, texture));
        Some(handle)
    }
}

pub(super) fn name(p: &Primitive) -> &'static str {
    Tile(p.kind, (p.kind == Kind::Spiral).then_some(p.spiral.mode)).name()
}
pub(super) fn show(ui: &mut egui::Ui, current: Option<&Primitive>) -> Option<Primitive> {
    use Kind::*;
    let selected = current.map(name);
    let id = ui.id().with("primitive group");
    let default = match current.map(|p| p.kind) {
        Some(Spiral | Gear) => 2,
        Some(Capsule | RoundedBox | Prism | Pipe | Lathe | Shell) => 1,
        _ => 0,
    };
    let mut tab = ui.ctx().data(|d| d.get_temp(id).unwrap_or(default));
    ui.horizontal_wrapped(|ui| {
        for (i, label) in ["Basic", "Forms", "Mechanical"].into_iter().enumerate() {
            ui.selectable_value(&mut tab, i, label);
        }
    });
    ui.ctx().data_mut(|d| d.insert_temp(id, tab));
    let tiles: &[Tile] = match tab {
        1 => &[Capsule, RoundedBox, Prism, Pipe, Lathe, Shell].map(|k| Tile(k, None)),
        2 => &[
            Tile(Gear, None),
            Tile(Spiral, Some(Mode::Flat)),
            Tile(Spiral, Some(Mode::Spring)),
            Tile(Spiral, Some(Mode::Screw)),
            Tile(Spiral, Some(Mode::Bolt)),
            Tile(Spiral, Some(Mode::Nut)),
            Tile(Spiral, Some(Mode::Washer)),
        ],
        _ => &[
            Cube, UvSphere, Icosphere, Cylinder, Cone, Torus, Plane, Grid, Circle,
        ]
        .map(|k| Tile(k, None)),
    };
    let columns = if ui.available_width() < 242. { 2 } else { 3 };
    let width = ((ui.available_width() - ui.spacing().item_spacing.x * (columns - 1) as f32)
        / columns as f32)
        .clamp(72., 110.);
    let mut chosen = None;
    for row in tiles.chunks(columns) {
        ui.horizontal(|ui| {
            for &tile in row {
                if design::brush_tile_with_icon(
                    ui,
                    tile.name(),
                    Some(tile.name()) == selected,
                    width,
                    |ctx| tile.icon(ctx),
                )
                .clicked()
                {
                    let mut p = current.cloned().unwrap_or_default();
                    tile.select(&mut p);
                    chosen = Some(p);
                }
            }
        });
    }
    chosen
}

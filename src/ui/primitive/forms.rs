use super::{Primitive, design, egui, resolution_control, search};
use crate::sculpt::{
    Aperture, Drive, Head, RidgeProfile, SpiralControl as C, SpiralMode as Mode, Thread,
};

fn scalar(ui: &mut egui::Ui, label: &str, x: &mut f32, range: std::ops::RangeInclusive<f32>) {
    ui.add(
        egui::Slider::new(x, range)
            .clamping(egui::SliderClamping::Edits)
            .max_decimals(3)
            .text(label),
    );
}
fn choose<T: PartialEq + Copy>(ui: &mut egui::Ui, id: &str, x: &mut T, options: &[(T, &str)]) {
    let title = options.iter().find(|o| o.0 == *x).map_or("", |o| o.1);
    egui::ComboBox::from_label(id)
        .selected_text(title)
        .show_ui(ui, |ui| {
            for &(value, label) in options {
                ui.selectable_value(x, value, label);
            }
        });
}

pub(super) fn spiral_controls(ui: &mut egui::Ui, p: &mut Primitive) {
    ui.spacing_mut().slider_width = (ui.available_width() - 150.).clamp(60., 100.);
    let s = &mut *p.spiral;
    ui.horizontal_wrapped(|ui|{
        for (mode,name) in [(Mode::Flat,"Flat"),(Mode::Spring,"Spring"),(Mode::Screw,"Screw"),(Mode::Bolt,"Bolt"),(Mode::Nut,"Nut"),(Mode::Washer,"Washer")]{
            let b=ui.selectable_label(s.mode==mode,name);
            let b=search::setting_response(b,"Primitive spiral");
            if b.clicked() && s.mode!=mode{s.change_mode(mode);}
            design::help(b,"Switch to this shape and load its starting values. Undo restores your previous settings");
        }
    });
    super::openings(ui, p);
    let s = &mut *p.spiral;
    if s.mode.shaft() {
        let previous = s.head;
        let mut drive = s.drive_kind();
        choose(
            ui,
            "Head",
            &mut s.head,
            &[
                (Head::None, "Headless"),
                (Head::Round, "Cylindrical"),
                (Head::Hex, "Hex"),
                (Head::Square, "Square"),
                (Head::Countersunk, "Countersunk"),
                (Head::Pan, "Pan"),
                (Head::Button, "Button"),
                (Head::Raised, "Raised countersunk"),
                (Head::Wing, "Wing"),
            ],
        );
        if previous != s.head {
            s.drive = Some(drive);
        }
        choose(
            ui,
            "Drive",
            &mut drive,
            &[
                (Drive::None, "None"),
                (Drive::Slot, "Flat slot"),
                (Drive::Phillips, "Phillips"),
                (Drive::Pozidriv, "Pozidriv"),
                (Drive::Allen, "Allen / Hex socket"),
                (Drive::Torx, "Torx"),
                (Drive::Robertson, "Robertson"),
                (Drive::TriWing, "Tri-wing"),
                (Drive::Security, "Security Torx"),
            ],
        );
        if drive != s.drive_kind() {
            s.drive = Some(drive);
        }
    }
    for &c in C::ALL {
        if !c.visible(s) {
            continue;
        }
        let mut v = c.value(s);
        scalar(ui, c.title(s), &mut v, c.range());
        if v != c.value(s) {
            c.set(s, v);
        }
    }
    if s.mode != Mode::Washer {
        design::checkbox(
            ui,
            &mut s.left,
            if s.mode == Mode::Flat {
                "Clockwise"
            } else {
                "Left handed"
            },
        );
    }
    if s.mode.hardware() && s.mode != Mode::Washer {
        choose(
            ui,
            "Thread",
            &mut s.thread,
            &[
                (Thread::V, "V"),
                (Thread::Round, "Round"),
                (Thread::Trapezoid, "Trapezoid"),
                (Thread::Square, "Square"),
            ],
        );
        ui.add(egui::Slider::new(&mut s.starts, 1..=4).text("Starts"));
        ui.weak(format!(
            "Length {:.3} · lead {:.3}",
            s.pitch * s.turns,
            s.pitch * s.starts as f32
        ));
    } else if !s.mode.hardware() {
        let diameter = 2. * s.wire * s.taper.max(1.) * s.aspect.max(1.);
        let spacing = (s.end - s.start).abs() / s.turns;
        if s.start.min(s.end) <= diameter * 0.5
            || (s.turns >= 1.
                && spacing.hypot(if s.mode == Mode::Flat { 0. } else { s.pitch }) <= diameter)
        {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "Turns may overlap. Spread the radii, increase pitch or reduce wire radius.",
            );
        }
    }
    ui.collapsing("Resolution", |ui| {
        if p.spiral.mode != Mode::Washer {
            resolution_control(ui, "Per turn", &mut p.segments, 12, 128);
        }
        resolution_control(ui, "Sides", &mut p.rings, 6, 96);
        let (rows, n) = p.spiral.spans(p);
        ui.weak(format!("{rows} spans × {n} sides"));
    });
}

pub(super) fn presets(ui: &mut egui::Ui, p: &mut Primitive) {
    let mut choice = None;
    let response = egui::ComboBox::from_id_salt("shell_presets")
        .selected_text("Load shell preset…")
        .show_ui(ui, |ui| {
            for label in [
                "Nautilus",
                "Ammonite",
                "Conch",
                "Whelk",
                "Turritella",
                "Scallop",
                "Oyster",
                "Mussel",
                "Clam",
            ] {
                if ui.selectable_label(false, label).clicked() {
                    choice = Some(label);
                }
            }
        })
        .response;
    design::help(
        response,
        "Replace shell settings and curves. Size and placement stay fixed",
    );
    if let Some(label) = choice {
        p.shell_preset(label);
    }
}

pub(super) fn growth_controls(ui: &mut egui::Ui, p: &mut Primitive) {
    let valve = p.bivalve;
    let g = &mut *p.growth;
    if valve {
        ui.collapsing("Hinge and pair", |ui| {
            scalar(ui, "Hinge ears", &mut g.ears, 0. ..=1.);
            scalar(ui, "Hinge offset", &mut g.offset, -1. ..=1.);
            scalar(ui, "Cup position", &mut g.cup_pos, 0.1..=0.9);
            scalar(ui, "Serration", &mut g.teeth, 0. ..=1.);
            design::checkbox(ui, &mut g.pair, "Paired valves");
            if g.pair {
                scalar(ui, "Opening (°)", &mut g.opening, 0. ..=180.);
            }
        });
    } else {
        ui.collapsing("Coil and opening", |ui| {
            design::checkbox(ui, &mut g.left, "Reverse winding");
            scalar(ui, "Whorl overlap", &mut g.overlap, 0. ..=1.);
            scalar(ui, "Pitch bias", &mut g.pitch_bias, -1. ..=1.);
            choose(
                ui,
                "Opening",
                &mut g.aperture,
                &[
                    (Aperture::Oval, "Oval"),
                    (Aperture::Triangle, "Triangle"),
                    (Aperture::Teardrop, "Teardrop"),
                ],
            );
            scalar(ui, "Rotation (°)", &mut g.rotation, -360. ..=360.);
            scalar(ui, "Siphonal canal", &mut g.canal, 0. ..=1.);
            if design::checkbox(ui, &mut g.hollow, "Hollow wall").changed() && g.hollow {
                p.filled = false;
            }
            if g.hollow {
                scalar(ui, "Wall fraction", &mut g.wall, 0.01..=0.99);
            }
        });
    }
    ui.collapsing("Ridges and texture", |ui| {
        if !valve {
            ui.add(egui::Slider::new(&mut g.ribs, 0..=24).text("Longitudinal ribs"));
            scalar(ui, "Rib height", &mut g.relief, 0. ..=0.5);
            ui.add(egui::Slider::new(&mut g.rings, 0..=64).text("Growth ridges"));
            scalar(ui, "Ridge height", &mut g.ridge, 0. ..=0.5);
        }
        choose(
            ui,
            "Profile",
            &mut g.profile,
            &[
                (RidgeProfile::Round, "Rounded"),
                (RidgeProfile::Point, "Pointed"),
                (RidgeProfile::Flat, "Flat top"),
                (RidgeProfile::Lean, "Asymmetric"),
            ],
        );
        scalar(ui, "Rib width", &mut g.width, 0.1..=1.);
        scalar(ui, "Sharpness", &mut g.sharp, 0.2..=6.);
        scalar(ui, "Variation", &mut g.variation, 0. ..=1.);
        scalar(ui, "Growth bias", &mut g.bias, -1. ..=1.);
        scalar(ui, "Twist (turns)", &mut g.twist, -3. ..=3.);
        scalar(ui, "End falloff", &mut g.fade, 0. ..=1.);
        scalar(ui, "Spines", &mut g.spines, 0. ..=1.);
        ui.weak("Spines follow ribs. Raise the rib count to see them.");
        scalar(ui, "Surface noise", &mut g.noise, 0. ..=1.);
        ui.add(
            egui::DragValue::new(&mut g.seed)
                .range(0..=9999)
                .prefix("Seed "),
        );
    });
    ui.collapsing("Lip and interior", |ui| {
        scalar(ui, "Lip flare", &mut g.flare, 0. ..=1.);
        scalar(ui, "Lip thickness", &mut g.lip, 0. ..=1.);
        scalar(ui, "Edge waves", &mut g.wave, 0. ..=1.);
        if valve || g.hollow {
            scalar(ui, "Smooth inside", &mut g.smooth_inside, 0. ..=1.);
        }
    });
    ui.collapsing("Growth curves",|ui|{
        ui.weak("Start → rim. Values multiply the matching control. Enable ribs for twist and a wall for thickness.");
        for (i,name) in ["Width","Ridge height","Ridge spacing","Twist","Wall thickness"].iter().enumerate(){
            ui.push_id(i,|ui|{
                ui.collapsing(*name,|ui|{
                    crate::ui::instances::growth_chart(ui,&mut g.curves[i]);
                    if ui.button("Reset curve").clicked(){g.curves[i]=crate::sculpt::Growth::default().curves[i].clone();}
                });
            });
        }
    });
}

pub(super) fn shape_controls(ui: &mut egui::Ui, p: &mut Primitive) {
    use crate::sculpt::{Dial, PrimitiveKind as K};
    ui.spacing_mut().slider_width = (ui.available_width() - 150.).clamp(60., 100.);
    for &d in Dial::list(p.kind) {
        let (name, min, max, hint) = d.spec();
        let mut x = d.value(p);
        let r = ui.add(
            egui::Slider::new(&mut x, min..=max)
                .clamping(egui::SliderClamping::Edits)
                .text(name)
                .max_decimals(3),
        );
        if r.changed() {
            d.set(p, x)
        }
        design::help(r, hint);
    }
    if p.kind == K::RoundedBox {
        resolution_control(ui, "Corner steps", &mut p.subdivisions, 1, 6);
        return;
    }
    let (around, along, min, max) = match p.kind {
        K::Gear => ("Teeth", "Height spans", 2, 32),
        K::Lathe => ("Sides", "Profile steps", 2, 32),
        K::Pipe => ("Tube sides", "Bend steps", 4, 128),
        K::Capsule => ("Sides", "Cap steps", 2, 128),
        _ => ("Sides", "Height spans", 2, 128),
    };
    resolution_control(
        ui,
        around,
        &mut p.segments,
        3,
        if p.kind == K::Gear { 96 } else { 256 },
    );
    resolution_control(ui, along, &mut p.rings, min, max);
}

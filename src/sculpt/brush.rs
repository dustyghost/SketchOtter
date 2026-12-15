use serde::{Deserialize, Serialize};
use std::sync::Arc;
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Kind {
    Standard,
    Clay,
    Inflate,
    Smooth,
    Flatten,
    Polish,
    Pinch,
    Crease,
    Grab,
    Mask,
    Snake,
    Detail,
    Decimate,
    Relax,
    Paint,
    RestoreShape,
}
impl Kind {
    pub const ALL: [Self; 15] = [
        Self::Standard,
        Self::Clay,
        Self::Inflate,
        Self::Smooth,
        Self::Flatten,
        Self::Polish,
        Self::Pinch,
        Self::Crease,
        Self::Grab,
        Self::Mask,
        Self::Snake,
        Self::Detail,
        Self::Decimate,
        Self::Relax,
        Self::Paint,
    ];
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum StrokeMode {
    #[default]
    Freehand,
    Line,
    DragRect,
    DragDot,
}
impl StrokeMode {
    pub const ALL: [Self; 4] = [Self::Freehand, Self::Line, Self::DragRect, Self::DragDot];
    pub fn label(self) -> &'static str {
        match self {
            Self::Freehand => "Freehand",
            Self::Line => "Line",
            Self::DragRect => "Drag Rect",
            Self::DragDot => "Drag Dot",
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            Self::Freehand => "Paint continuously along the pointer path.",
            Self::Line => {
                "Drag a straight line; brush spacing controls the dabs. Apply on release."
            }
            Self::DragRect => {
                "Drag to resize and rotate a live stamp preview. Release to keep it; Esc cancels."
            }
            Self::DragDot => {
                "Move a live fixed-size stamp preview. Release to keep it; Esc cancels."
            }
        }
    }
    fn is_freehand(value: &Self) -> bool {
        *value == Self::Freehand
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Alpha {
    Soft,
    Hard,
    Square,
    Image {
        width: usize,
        height: usize,
        pixels: Arc<[f32]>,
    },
}
impl PartialEq for Alpha {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Soft, Self::Soft) | (Self::Hard, Self::Hard) | (Self::Square, Self::Square) => {
                true
            }
            (
                Self::Image {
                    width: a,
                    height: b,
                    pixels: c,
                },
                Self::Image {
                    width: x,
                    height: y,
                    pixels: z,
                },
            ) => a == x && b == y && (Arc::ptr_eq(c, z) || c.as_ref() == z.as_ref()),
            _ => false,
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct BrushIcon {
    pub size: usize,
    pub rgba: Arc<[u8]>,
}
impl BrushIcon {
    pub fn validate(&self) -> Result<(), String> {
        if self.size == 0 || self.size > 256 || self.rgba.len() != self.size * self.size * 4 {
            return Err("Invalid brush icon (maximum 256 × 256)".into());
        }
        Ok(())
    }
}
#[derive(Serialize, Deserialize)]
struct IconFile {
    size: usize,
    png: Vec<u8>,
}
impl Serialize for BrushIcon {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use image::ImageEncoder;
        self.validate().map_err(serde::ser::Error::custom)?;
        let mut png = Vec::new();
        image::codecs::png::PngEncoder::new_with_quality(
            &mut png,
            image::codecs::png::CompressionType::Best,
            image::codecs::png::FilterType::Adaptive,
        )
        .write_image(
            &self.rgba,
            self.size as u32,
            self.size as u32,
            image::ExtendedColorType::Rgba8,
        )
        .map_err(serde::ser::Error::custom)?;
        IconFile {
            size: self.size,
            png,
        }
        .serialize(serializer)
    }
}
impl<'de> Deserialize<'de> for BrushIcon {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let file = IconFile::deserialize(deserializer)?;
        if file.size == 0 || file.size > 256 || file.png.len() > 1024 * 1024 {
            return Err(serde::de::Error::custom(
                "Invalid brush icon dimensions or data",
            ));
        }
        let mut reader = image::ImageReader::with_format(
            std::io::Cursor::new(file.png),
            image::ImageFormat::Png,
        );
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(256);
        limits.max_image_height = Some(256);
        reader.limits(limits);
        let image = reader
            .decode()
            .map_err(serde::de::Error::custom)?
            .to_rgba8();
        if image.width() != file.size as u32 || image.height() != file.size as u32 {
            return Err(serde::de::Error::custom(
                "Brush icon size does not match image",
            ));
        }
        Ok(Self {
            size: file.size,
            rgba: image.into_raw().into(),
        })
    }
}
fn guid(bytes: [u8; 16]) -> String {
    let h = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
    format!(
        "{}-{}-{}-{}-{}",
        &h[..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..]
    )
}
fn content_guid(data: &[u8]) -> String {
    let mut a = 0xcbf29ce484222325u64;
    let mut b = 0x84222325cbf29ce4u64;
    for &v in data {
        a = (a ^ v as u64).wrapping_mul(0x100000001b3);
        b = (b ^ (v as u64 + 1)).wrapping_mul(0x100000001b3);
    }
    let mut bytes = [0; 16];
    bytes[..8].copy_from_slice(&a.to_le_bytes());
    bytes[8..].copy_from_slice(&b.to_le_bytes());
    bytes[6] = (bytes[6] & 15) | 0x80;
    bytes[8] = (bytes[8] & 63) | 0x80;
    guid(bytes)
}
pub(crate) fn fresh_brush_id() -> String {
    use std::{
        hash::{BuildHasher, Hasher},
        io::Read,
        sync::atomic::{AtomicU64, Ordering},
    };
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let mut bytes = [0; 16];
    if std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .is_err()
    {
        for chunk in bytes.chunks_mut(8) {
            let mut h = std::collections::hash_map::RandomState::new().build_hasher();
            h.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
            h.write_u128(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos(),
            );
            chunk.copy_from_slice(&h.finish().to_le_bytes());
        }
    }
    bytes[6] = (bytes[6] & 15) | 0x40;
    bytes[8] = (bytes[8] & 63) | 0x80;
    guid(bytes)
}
fn zero_radius(value: &f32) -> bool {
    *value == 0.
}
fn disabled_cursor(value: &bool) -> bool {
    !*value
}
fn default_stabilizer_distance() -> f32 {
    30.
}
fn default_stabilizer(value: &f32) -> bool {
    *value == default_stabilizer_distance()
}
fn default_relax_tolerance() -> f32 {
    0.002
}
fn is_default_relax_tolerance(v: &f32) -> bool {
    *v == default_relax_tolerance()
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Brush {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<BrushIcon>,
    pub name: String,
    pub kind: Kind,
    pub alpha: Alpha,
    pub radius: f32,
    pub strength: f32,
    #[serde(default, skip_serializing_if = "super::Material::is_default")]
    pub material: super::Material,
    #[serde(default, skip_serializing_if = "super::PaintChannels::is_default")]
    pub paint_channels: super::PaintChannels,
    #[serde(
        default = "default_relax_tolerance",
        skip_serializing_if = "is_default_relax_tolerance"
    )]
    pub relax_tolerance: f32,
    pub falloff: f32,
    #[serde(default, skip_serializing_if = "zero_radius")]
    pub inner_radius: f32,
    #[serde(default, skip_serializing_if = "disabled_cursor")]
    pub surface_cursor: bool,
    #[serde(default, skip_serializing_if = "StrokeMode::is_freehand")]
    pub stroke_mode: StrokeMode,
    #[serde(default, skip_serializing_if = "disabled_cursor")]
    pub stabilize: bool,
    #[serde(
        default = "default_stabilizer_distance",
        skip_serializing_if = "default_stabilizer"
    )]
    pub stabilizer_distance: f32,
    pub spacing: f32,
    pub rotation: f32,
    pub subtract: bool,
    pub pressure: bool,
    pub pressure_radius: bool,
    pub pressure_curve: f32,
    #[serde(default, skip_serializing_if = "super::PaintEffect::is_default")]
    pub paint_effect: super::PaintEffect,
    /// Linear HDR colour for float texture targets; vertex materials remain bounded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture_colour: Option<[f32; 3]>,
    /// Standby colour; primary remains material.base_color for legacy presets and painting.
    #[serde(
        default = "default_secondary_colour",
        skip_serializing_if = "is_default_secondary_colour"
    )]
    pub secondary_colour: [f32; 3],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary_texture_colour: Option<[f32; 3]>,
}
pub fn default_secondary_colour() -> [f32; 3] {
    [1.; 3]
}
fn is_default_secondary_colour(colour: &[f32; 3]) -> bool {
    *colour == default_secondary_colour()
}

impl Brush {
    pub fn set_paint_colour(&mut self, secondary: bool, colour: [f32; 3]) {
        if secondary {
            self.secondary_colour = colour;
            self.secondary_texture_colour = None;
        } else {
            self.material.set_colour(colour);
            self.texture_colour = None;
        }
    }
    pub fn swap_paint_colours(&mut self) {
        let primary = self.material.base_color;
        self.material.set_colour(self.secondary_colour);
        self.secondary_colour = primary;
        std::mem::swap(&mut self.texture_colour, &mut self.secondary_texture_colour);
    }
    pub fn reset_paint_colours(&mut self) {
        self.set_paint_colour(false, super::Material::default().base_color);
        self.set_paint_colour(true, default_secondary_colour());
    }
    /// A ready-to-place image stamp, independent of the Standard preset's identity.
    pub fn alpha_drag() -> Self {
        Self {
            id: Some(content_guid(b"clay-form/default-brush/AlphaDrag")),
            name: "Alpha Drag".into(),
            stroke_mode: StrokeMode::DragRect,
            alpha: super::alpha::builtins()
                .iter()
                .find(|asset| asset.name == "Wood grain")
                .expect("built-in Wood grain alpha")
                .image
                .clone(),
            ..Self::new(Kind::Standard)
        }
    }

    pub fn new(kind: Kind) -> Self {
        Self {
            id: Some(content_guid(
                format!("clay-form/default-brush/{kind:?}").as_bytes(),
            )),
            icon: None,
            name: if kind == Kind::RestoreShape {
                "Restore Shape".into()
            } else {
                format!("{kind:?}")
            },
            kind,
            alpha: Alpha::Soft,
            radius: 60.,
            strength: match kind {
                Kind::Snake => 1.,
                Kind::Detail => 0.35,
                _ => 0.25,
            },
            material: if kind == Kind::Paint {
                super::Material::default().with_link(super::Material::DEFAULT_PRESET_ID)
            } else {
                super::Material::default()
            },
            paint_channels: super::PaintChannels::default(),
            relax_tolerance: default_relax_tolerance(),
            falloff: 1.5,
            inner_radius: 0.,
            surface_cursor: false,
            stroke_mode: StrokeMode::Freehand,
            stabilize: false,
            stabilizer_distance: default_stabilizer_distance(),
            spacing: if kind == Kind::Detail { 0.08 } else { 0.15 },
            rotation: 0.,
            subtract: false,
            pressure: true,
            pressure_radius: false,
            pressure_curve: 1.,
            paint_effect: Default::default(),
            texture_colour: None,
            secondary_colour: default_secondary_colour(),
            secondary_texture_colour: None,
        }
    }
    /// Reset behavior for this operation without replacing the user's preset identity.
    pub fn reset_settings(&mut self) {
        let mut defaults = Self::new(self.kind);
        defaults.id = self.id.take();
        defaults.name = std::mem::take(&mut self.name);
        defaults.icon = self.icon.take();
        *self = defaults;
    }

    pub fn effective_stroke_mode(&self) -> StrokeMode {
        if matches!(
            self.kind,
            Kind::Grab | Kind::Snake | Kind::Relax | Kind::RestoreShape
        ) {
            StrokeMode::Freehand
        } else {
            self.stroke_mode
        }
    }
    pub fn supports_stabilization(&self) -> bool {
        self.stroke_mode == StrokeMode::Freehand && !matches!(self.kind, Kind::Grab | Kind::Snake)
    }
    pub fn identity(&self) -> String {
        if let Some(id) = &self.id {
            return id.to_ascii_lowercase();
        }
        let mut default = Self::new(self.kind);
        let id = default.id.take().unwrap();
        if *self == default {
            return id;
        }
        content_guid(&serde_json::to_vec(self).expect("brush serialization"))
    }
    pub fn ensure_identity(&mut self) {
        self.id = Some(self.identity());
    }
    pub(crate) fn renew_identity(&mut self) {
        self.id = Some(fresh_brush_id());
    }
    pub(crate) fn snake_weight(&self, dab: super::Dab, offset: super::Vec3) -> f32 {
        let r = offset.len() / dab.radius;
        // Keep a rigid core: repeatedly attenuating every off-center vertex
        // pinches a long drag down to a single needle, even after remeshing.
        let t = ((1. - r) / (0.65 * (1. - self.inner_radius)).max(0.0001)).clamp(0., 1.);
        let volume = t * t * (3. - 2. * t);
        match &self.alpha {
            Alpha::Soft => volume.powf(self.falloff),
            _ => {
                volume
                    * self.weight(
                        offset.dot(dab.right) / dab.radius,
                        offset.dot(dab.up) / dab.radius,
                    )
            }
        }
    }
    pub fn snake_motion(&self, dab: super::Dab) -> super::Vec3 {
        let gain = self.strength
            * if self.pressure {
                dab.pressure.powf(self.pressure_curve)
            } else {
                1.
            }
            * self.weight(0., 0.);
        let sign = if self.subtract ^ dab.invert { -1. } else { 1. };
        (dab.delta + dab.normal * (dab.delta.len() * 0.12)) * (gain * sign)
    }
    pub fn weight(&self, x: f32, y: f32) -> f32 {
        self.prepare_weight().weight(x, y)
    }
    pub(super) fn prepare_weight(&self) -> PreparedWeight<'_> {
        PreparedWeight {
            brush: self,
            rotation: self.rotation.to_radians().sin_cos(),
            fade_width: (1. - self.inner_radius).max(0.0001),
        }
    }
    pub(super) fn dab_pressure(&self, dab: &super::Dab) -> f32 {
        if self.pressure {
            dab.pressure.powf(self.pressure_curve)
        } else {
            1.
        }
    }
}
pub fn validate_brush(b: &Brush) -> Result<(), String> {
    if b.texture_colour
        .is_some_and(|c| c.iter().any(|v| !v.is_finite()))
        || b.secondary_texture_colour
            .is_some_and(|c| c.iter().any(|v| !v.is_finite()))
        || b.secondary_colour
            .iter()
            .any(|v| !v.is_finite() || !(0. ..=1.).contains(v))
        || !b.paint_effect.valid()
        || b.name.len() > 256
        || !b.radius.is_finite()
        || !(1. ..=500.).contains(&b.radius)
        || !b.strength.is_finite()
        || !(0. ..=1.).contains(&b.strength)
        || !b.relax_tolerance.is_finite()
        || !(0.000001..=1.).contains(&b.relax_tolerance)
        || !b.inner_radius.is_finite()
        || !(0. ..=1.).contains(&b.inner_radius)
        || !b.falloff.is_finite()
        || !(0.1..=8.).contains(&b.falloff)
        || !b.spacing.is_finite()
        || !(0.01..=1.).contains(&b.spacing)
        || !b.stabilizer_distance.is_finite()
        || !(1. ..=200.).contains(&b.stabilizer_distance)
        || !b.rotation.is_finite()
        || !b.pressure_curve.is_finite()
        || !(0.1..=4.).contains(&b.pressure_curve)
    {
        return Err("Invalid brush settings".into());
    }
    if let Some(id) = &b.id
        && (id.len() != 36
            || id.bytes().enumerate().any(|(i, c)| {
                if [8, 13, 18, 23].contains(&i) {
                    c != b'-'
                } else {
                    !c.is_ascii_hexdigit()
                }
            }))
    {
        return Err("Invalid brush identity".into());
    }
    if let Some(icon) = &b.icon {
        icon.validate()?;
    }
    b.material.validate()?;
    b.alpha.validate()?;
    Ok(())
}

/// Borrowed for one operation, so edits cannot leave cached brush values stale.
pub(super) struct PreparedWeight<'a> {
    pub(super) brush: &'a Brush,
    rotation: (f32, f32),
    fade_width: f32,
}
impl PreparedWeight<'_> {
    pub fn weight(&self, x: f32, y: f32) -> f32 {
        let (s, c) = self.rotation;
        let (x, y) = (x * c - y * s, x * s + y * c);
        let r = (x * x + y * y).sqrt();
        if r >= 1. {
            return 0.;
        }
        let fade = || {
            ((1. - r) / self.fade_width)
                .clamp(0., 1.)
                .powf(self.brush.falloff)
        };
        match &self.brush.alpha {
            Alpha::Soft => fade(),
            Alpha::Hard => 1.,
            Alpha::Square => {
                if x.abs().max(y.abs()) < 0.7 {
                    1.
                } else {
                    0.
                }
            }
            Alpha::Image {
                width,
                height,
                pixels,
            } => {
                let px = (x + 1.) * 0.5 * (*width - 1) as f32;
                let py = (1. - y) * 0.5 * (*height - 1) as f32;
                let ix = px.floor() as usize;
                let iy = py.floor() as usize;
                let nx = (ix + 1).min(*width - 1);
                let ny = (iy + 1).min(*height - 1);
                let tx = px - ix as f32;
                let ty = py - iy as f32;
                let top = pixels[iy * width + ix] * (1. - tx) + pixels[iy * width + nx] * tx;
                let bottom = pixels[ny * width + ix] * (1. - tx) + pixels[ny * width + nx] * tx;
                (top * (1. - ty) + bottom * ty) * fade()
            }
        }
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod footprint_tests {
    use super::*;
    #[test]
    fn inner_radius_preserves_alpha_and_fades_outside_core() {
        let mut brush = Brush::new(Kind::Standard);
        let old = brush.weight(0.25, 0.);
        brush.inner_radius = 0.5;
        assert_eq!(brush.weight(0.25, 0.), 1.);
        assert!(brush.weight(0.75, 0.) < 1.);
        assert_eq!(brush.weight(1., 0.), 0.);
        brush.alpha = Alpha::Image {
            width: 2,
            height: 2,
            pixels: vec![0.2; 4].into(),
        };
        assert!((brush.weight(0.25, 0.) - 0.2).abs() < 1e-6);
        brush.inner_radius = 0.;
        brush.alpha = Alpha::Soft;
        assert_eq!(brush.weight(0.25, 0.), old);
        let mut json = serde_json::to_value(&brush).unwrap();
        json.as_object_mut().unwrap().remove("inner_radius");
        json.as_object_mut().unwrap().remove("surface_cursor");
        let legacy: Brush = serde_json::from_value(json).unwrap();
        assert_eq!(legacy.inner_radius, 0.);
        assert!(!legacy.surface_cursor);
        brush.inner_radius = f32::NAN;
        assert!(validate_brush(&brush).is_err());
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod stroke_tests {
    use super::*;
    #[test]
    fn stabilization_preserves_legacy_identity_and_validates_distance() {
        let legacy = include_str!("../../tests/fixtures/v1-project.json");
        let project: super::super::Project = serde_json::from_str(legacy).unwrap();
        let brush = &project.brushes[0];
        assert!(!brush.stabilize);
        assert_eq!(brush.stabilizer_distance, 30.);
        let encoded = serde_json::to_string(brush).unwrap();
        assert!(!encoded.contains("stabiliz"));
        let mut enabled = brush.clone();
        enabled.stabilize = true;
        enabled.stabilizer_distance = 75.;
        let restored: Brush =
            serde_json::from_str(&serde_json::to_string(&enabled).unwrap()).unwrap();
        assert!(restored == enabled);
        for distance in [0., -1., 201., f32::NAN, f32::INFINITY] {
            enabled.stabilizer_distance = distance;
            assert!(validate_brush(&enabled).is_err());
        }
        for kind in Kind::ALL {
            let mut brush = Brush::new(kind);
            for mode in StrokeMode::ALL {
                brush.stroke_mode = mode;
                assert_eq!(
                    brush.supports_stabilization(),
                    mode == StrokeMode::Freehand && !matches!(kind, Kind::Grab | Kind::Snake)
                );
            }
        }
    }
    #[test]
    fn stroke_modes_roundtrip_and_legacy_brushes_remain_freehand() {
        let base = Brush::new(Kind::Standard);
        let json = serde_json::to_string(&base).unwrap();
        assert!(!json.contains("stroke_mode"));
        assert_eq!(
            serde_json::from_str::<Brush>(&json).unwrap().stroke_mode,
            StrokeMode::Freehand
        );
        for mode in StrokeMode::ALL {
            let mut brush = base.clone();
            brush.stroke_mode = mode;
            validate_brush(&brush).unwrap();
            assert!(
                serde_json::from_str::<Brush>(&serde_json::to_string(&brush).unwrap()).unwrap()
                    == brush
            );
        }
        for kind in [Kind::Grab, Kind::Snake] {
            let mut brush = Brush::new(kind);
            brush.stroke_mode = StrokeMode::DragRect;
            assert_eq!(brush.effective_stroke_mode(), StrokeMode::Freehand);
        }
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod weight_tests;

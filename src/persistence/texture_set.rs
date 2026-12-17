//! Reusable, explicit single-tile exports of assigned paint images.
use crate::sculpt::{
    Mesh,
    detail_bake::{displacement, normals::NormalMap},
    texture::{Channel, Pixels, Precision, Texture, bake::resample},
};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, fs, path::Path};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preset {
    pub filename: String,
    pub outputs: Vec<Output>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Output {
    pub name: String,
    pub source: Source,
    pub format: Format,
    #[serde(default, skip_serializing_if = "Resolution::is_native")]
    pub resolution: Resolution,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub enum Resolution {
    #[default]
    Native,
    Fixed {
        width: u32,
        height: u32,
    },
}
impl Resolution {
    fn is_native(&self) -> bool {
        *self == Self::Native
    }

    fn fixed_size(self) -> Result<Option<[u32; 2]>, String> {
        let Self::Fixed { width, height } = self else {
            return Ok(None);
        };
        const MAX_FIXED_PIXELS: u32 = 2048 * 2048;
        if [width, height]
            .into_iter()
            .any(|d| !(16..=crate::sculpt::texture::MAX_SIZE).contains(&d))
            || width.saturating_mul(height) > MAX_FIXED_PIXELS
        {
            return Err("Custom outputs need 16–4096 pixels per side and at most 4,194,304 pixels (2048²). Use Native for larger assigned images.".into());
        }
        Ok(Some([width, height]))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Source {
    Image {
        channel: Channel,
    },
    Asset {
        id: u64,
    },
    /// Explicit export copy with independent RGB and alpha channels.
    RawAsset {
        id: u64,
    },
    Packed {
        rgba: [Component; 4],
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Component {
    // Scalar image values are already linear; never gamma-convert these inputs.
    Roughness,
    Metallic,
    Constant { value: f32 },
    Image { id: u64, channel: u8, invert: bool },
}

impl Component {
    fn channel(self) -> Option<Channel> {
        match self {
            Self::Roughness => Some(Channel::Roughness),
            Self::Metallic => Some(Channel::Metallic),
            Self::Constant { .. } | Self::Image { .. } => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    Png16,
    Exr32,
}
impl Format {
    fn extension(self) -> &'static str {
        match self {
            Self::Png16 => "png",
            Self::Exr32 => "exr",
        }
    }
    fn precision(self) -> Precision {
        match self {
            Self::Png16 => Precision::U16,
            Self::Exr32 => Precision::Float32,
        }
    }
}

impl Default for Preset {
    fn default() -> Self {
        Self {
            filename: "{model}_{map}".into(),
            outputs: vec![Output {
                name: "base_colour".into(),
                source: Source::Image {
                    channel: Channel::Color,
                },
                format: Format::Png16,
                resolution: Resolution::Native,
            }],
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct PlannedOutput {
    pub file: String,
    pub dimensions: [u32; 2],
    pub encoding: &'static str,
    pub resolution: Resolution,
    pub source: Source,
    pub format: Format,
}

fn image(images: &[Texture], channel: Channel) -> Result<&Texture, String> {
    images
        .iter()
        .find(|t| t.is_paintable() && t.channel == channel)
        .ok_or_else(|| {
            format!(
                "Assign a {} image to the active model first.",
                channel.label()
            )
        })
}

fn asset(images: &[Texture], id: u64) -> Result<&Texture, String> {
    let mut matches = images.iter().filter(|t| t.id == id);
    let t = matches
        .next()
        .ok_or_else(|| format!("Saved image {id} is unavailable; choose its source again."))?;
    if matches.next().is_some() {
        return Err("Export image IDs must be unique.".into());
    }
    t.validate()?;
    Ok(t)
}
fn component_image(
    component: Component,
    images: &[Texture],
) -> Result<Option<(&Texture, usize, bool)>, String> {
    match component {
        Component::Image {
            id,
            channel,
            invert,
        } => {
            if channel > 3 {
                return Err("Packed image component must be R, G, B or A.".into());
            }
            Ok(Some((asset(images, id)?, channel as usize, invert)))
        }
        Component::Constant { .. } => Ok(None),
        _ => {
            let texture = image(images, component.channel().unwrap())?;
            texture.validate()?;
            Ok(Some((texture, 0, false)))
        }
    }
}
fn encoding(texture: &Texture, format: Format) -> &'static str {
    if texture.baked.is_some() {
        "linear numeric data; straight independent channels; reviewed bake interpretation"
    } else {
        match (texture.is_colour(), format) {
            (true, Format::Png16) => "sRGB or embedded ICC profile; alpha is paint coverage",
            (true, Format::Exr32) => "linear Rec.709; associated alpha is paint coverage",
            (false, Format::Png16) => "linear data; alpha is paint coverage",
            (false, Format::Exr32) => "linear data; associated alpha is paint coverage",
        }
    }
}
fn slug(name: &str) -> String {
    name.chars()
        .take(64)
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

impl Preset {
    pub fn plan(&self, model: &str, images: &[Texture]) -> Result<Vec<PlannedOutput>, String> {
        if !(1..=32).contains(&self.outputs.len()) {
            return Err("Choose one to32 texture outputs.".into());
        }
        if self.filename.is_empty() || self.filename.len() > 100 {
            return Err("Use a filename pattern of 1–100 characters.".into());
        }
        let mut filenames = HashSet::new();
        let model = slug(model);
        self.outputs.iter().map(|output| {
            if output.name.is_empty() || output.name != slug(&output.name) {
                return Err("Output names may contain up to 64 letters, digits, hyphens or underscores.".into());
            }
            let stem = self.filename.replace("{model}", &model).replace("{map}", &output.name);
            if stem.is_empty() || stem.len() > 180 || !stem.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
                return Err("Use letters, digits, hyphens, underscores, {model} or {map} in filenames; folders and other tokens are not supported.".into());
            }
            let file = format!("{stem}.{}", output.format.extension());
            if !filenames.insert(file.to_ascii_lowercase()) {
                return Err(format!("More than one output would write {file}; give the maps distinct names."));
            }
            let fixed = output.resolution.fixed_size()?;
            let (dimensions, encoding) = match output.source {
                Source::Image { channel } => {
                    let source = image(images, channel)?;
                    source.validate()?;
                    if output.format == Format::Png16 && source.pixels.precision() == Precision::Float32 {
                        return Err(format!("{} is a float image. Choose EXR to preserve its precision.", channel.label()));
                    }
                    (fixed.unwrap_or([source.width, source.height]), encoding(source,output.format))
                }
                Source::Asset {id} | Source::RawAsset {id} => {
                    let source=asset(images,id)?;
                    if source.baked.is_some() && fixed.is_some_and(|size|size != [source.width,source.height]) {
                        return Err("Saved baked maps retain their reviewed resolution. Choose Native for this output.".into());
                    }
                    if output.format==Format::Png16 && source.pixels.precision()==Precision::Float32 {
                        return Err(format!("{} is a float image. Choose EXR to preserve its precision.",source.name));
                    }
                    let description = if matches!(output.source,Source::RawAsset{..}) {
                        match (source.is_colour(),output.format) {
                            (true,Format::Png16) => "sRGB colour RGB; straight independent alpha (opacity/glossiness/data)",
                            (true,Format::Exr32) => "linear Rec.709 RGB; straight independent alpha (opacity/glossiness/data)",
                            _ => "linear numeric data; straight independent RGBA; no alpha association",
                        }
                    } else { encoding(source,output.format) };
                    (fixed.unwrap_or([source.width,source.height]),description)
                }
                Source::Packed { rgba } => {
                    let mut dimensions = None;
                    for component in rgba {
                        if let Some((t,_,_)) = component_image(component,images)? {
                            let size = [t.width, t.height];
                            if fixed.is_none() && dimensions.is_some_and(|d| d != size) {
                                return Err("Native packed inputs must match in size. Choose Custom resolution to resample them explicitly.".into());
                            }
                            dimensions = Some(size);
                        } else if let Component::Constant { value } = component
                            && (!value.is_finite() || output.format==Format::Png16 && !(0. ..=1.).contains(&value)) {
                            return Err("Packed constants must be finite; PNG requires values between0 and1.".into());
                        }
                    }
                    let dimensions = fixed.or(dimensions).ok_or("Include an image or choose Custom resolution for a constants-only pack.")?;
                    if output.format == Format::Exr32 {
                        // Generic EXR texture writers associate alpha. Packing treats it
                        // as an independent data channel and therefore uses a raw encoder.
                        (dimensions, "linear RGBA data; independent channels (no alpha association)")
                    } else {
                        (dimensions, "linear RGBA data; independent channels; UNORM16")
                    }
                }
            };
            Ok(PlannedOutput { file, dimensions, encoding, source: output.source, format: output.format, resolution: output.resolution })
        }).collect()
    }
}

/// Write a new directory only, and publish a manifest last. A failed export never
/// overwrites pre-existing files or presents a partial set as a completed export.
#[cfg(test)]
fn export(
    directory: &Path,
    model: &str,
    preset: &Preset,
    images: &[Texture],
    cancel: &impl Fn() -> bool,
) -> Result<(), String> {
    prepare(directory, model, preset, images, None, cancel)?.finish()
}

pub(crate) struct Prepared {
    directory: std::path::PathBuf,
    files: Vec<String>,
    manifest: serde_json::Value,
    complete: bool,
    includes_detail: bool,
}

impl Prepared {
    pub(crate) fn annotate(&mut self, key: &str, value: serde_json::Value) {
        self.manifest[key] = value;
    }
    pub(crate) fn finish(mut self) -> Result<(), String> {
        let bytes = super::json_bytes(&self.manifest)?;
        super::write_bytes(&self.directory.join("textures.json"), &bytes)?;
        self.complete = true;
        Ok(())
    }
}
impl Drop for Prepared {
    fn drop(&mut self) {
        if !self.complete {
            for file in &self.files {
                let _ = fs::remove_file(self.directory.join(file));
            }
            let _ = fs::remove_file(self.directory.join("textures.json"));
            if self.includes_detail {
                let detail = self.directory.join("detail");
                for file in super::detail_bake::EXPORT_FILES {
                    let _ = fs::remove_file(detail.join(file));
                }
                let _ = fs::remove_dir(detail);
            }
            let _ = fs::remove_dir(&self.directory);
        }
    }
}

pub(crate) struct DetailBundle {
    pub target: Mesh,
    pub map: std::sync::Arc<NormalMap>,
    pub settings: displacement::Settings,
    pub source_description: String,
}

pub(crate) fn prepare(
    directory: &Path,
    model: &str,
    preset: &Preset,
    images: &[Texture],
    detail: Option<&DetailBundle>,
    cancel: &dyn Fn() -> bool,
) -> Result<Prepared, String> {
    let outputs = preset.plan(model, images)?;
    let cancelled = || {
        if cancel() {
            Err("Texture-set export cancelled".to_owned())
        } else {
            Ok(())
        }
    };
    cancelled()?;
    fs::create_dir(directory).map_err(|e| format!("Choose a new export directory: {e}"))?;
    let mut prepared = Prepared {
        directory: directory.to_path_buf(),
        files: outputs.iter().map(|output| output.file.clone()).collect(),
        manifest: serde_json::json!({
            "schema": "sketchotter.texture-set.v1",
            "complete": true,
            "model": model,
            "tile": 1001,
            "outputs": outputs,
            "assets": images.iter().map(|image|serde_json::json!({"id":image.id,"name":image.name,"dimensions":[image.width,image.height],"bake":image.baked,"units":image.baked.as_ref().and_then(|b|b.units()),"value_meaning":image.baked.as_ref().map(|b|b.meaning())})).collect::<Vec<_>>(),
            "detail_manifest": detail.map(|_| "detail/bake.json"),
            "packing": "Uses source scalar red values, ignoring source alpha. RGB and A are independent. Import packs as Non-Color and ignore alpha association.",
            "resampling": "Native preserves image dimensions. Custom applies area filtering when shrinking and bilinear when enlarging. Assigned images filter in linear light with paint coverage. RawAsset images filter RGB in linear light with independent alpha. Packed values filter as independent linear scalars. Detail maps retain their bake resolution."
        }),
        complete: false,
        includes_detail: false,
    };
    for output in &outputs {
        cancelled()?;
        let file = directory.join(&output.file);
        match output.source {
            Source::Image { channel } => {
                let original = image(images, channel)?;
                if [original.width, original.height] == output.dimensions {
                    super::texture::save(&file, original)?;
                } else {
                    let resized = resized_image(original, output, &cancelled)?;
                    super::texture::save(&file, &resized)?;
                }
            }
            Source::Asset { id } | Source::RawAsset { id } => {
                let original = asset(images, id)?;
                let save = if matches!(output.source, Source::RawAsset { .. }) {
                    super::texture::save_straight
                } else {
                    super::texture::save
                };
                if [original.width, original.height] == output.dimensions {
                    save(&file, original)?;
                } else {
                    let resized = resized_image(original, output, &cancelled)?;
                    save(&file, &resized)?;
                }
            }
            Source::Packed { rgba } => packed(&file, output, images, rgba, &cancelled)?,
        }
    }
    if let Some(detail) = detail {
        cancelled()?;
        super::detail_bake::export_candidate(
            &directory.join("detail"),
            &detail.target,
            &detail.map,
            detail.settings,
            &detail.source_description,
            &cancel,
        )?;
        prepared.includes_detail = true;
    }
    cancelled()?;
    Ok(prepared)
}

fn resized_image(
    original: &Texture,
    output: &PlannedOutput,
    cancelled: &impl Fn() -> Result<(), String>,
) -> Result<Texture, String> {
    use std::sync::Arc;
    let [width, height] = output.dimensions;
    let count = width as usize * height as usize;
    let each_sample = |visit: &mut dyn FnMut([f32; 4])| -> Result<(), String> {
        for y in 0..height as usize {
            cancelled()?;
            for x in 0..width as usize {
                let sample = if matches!(output.source, Source::RawAsset { .. }) {
                    std::array::from_fn(|channel| {
                        resample_independent_component(original, x, y, width, height, channel, true)
                    })
                } else {
                    resample(original, x, y, width, height)
                };
                visit(sample);
            }
        }
        Ok(())
    };
    let pixels = if output.format == Format::Png16 {
        let mut pixels = Vec::with_capacity(4 * count);
        each_sample(&mut |mut sample| {
            if original.is_colour() {
                for value in &mut sample[..3] {
                    *value = crate::sculpt::material::linear_to_srgb(*value);
                }
            }
            pixels.extend(sample.map(|v| (v.clamp(0., 1.) * 65535.).round() as u16));
        })?;
        Pixels::U16(Arc::new(pixels))
    } else {
        let mut pixels = Vec::with_capacity(4 * count);
        each_sample(&mut |sample| pixels.extend(sample))?;
        Pixels::Float32(Arc::new(pixels))
    };
    let mut resized = original.clone();
    resized.width = width;
    resized.height = height;
    resized.pixels = pixels;
    if resized.pixels.precision() == Precision::Float32 {
        resized.profile.clear();
    }
    resized.exchange = None;
    Ok(resized)
}

pub(crate) fn resample_component(
    texture: &Texture,
    x: usize,
    y: usize,
    width: u32,
    height: u32,
    component: usize,
) -> f32 {
    resample_independent_component(texture, x, y, width, height, component, false)
}
fn resample_independent_component(
    texture: &Texture,
    x: usize,
    y: usize,
    width: u32,
    height: u32,
    component: usize,
    linear_rgb: bool,
) -> f32 {
    fn footprint(index: usize, source: u32, target: u32) -> (i32, i32, f32, f32, bool) {
        let scale = source as f32 / target as f32;
        if scale > 1. {
            let lo = index as f32 * scale;
            let hi = (index + 1) as f32 * scale;
            (lo.floor() as i32, hi.ceil() as i32 - 1, lo, hi, true)
        } else {
            let center = (index as f32 + 0.5) * scale - 0.5;
            (
                center.floor() as i32,
                center.floor() as i32 + 1,
                center,
                0.,
                false,
            )
        }
    }
    fn weight(index: i32, f: (i32, i32, f32, f32, bool)) -> f32 {
        if f.4 {
            ((index + 1) as f32).min(f.3) - (index as f32).max(f.2)
        } else {
            (1. - (index as f32 - f.2).abs()).max(0.)
        }
    }
    let fx = footprint(x, texture.width, width);
    let fy = footprint(y, texture.height, height);
    let (mut sum, mut total) = (0., 0.);
    for sy in fy.0..=fy.1 {
        for sx in fx.0..=fx.1 {
            let w = weight(sx, fx) * weight(sy, fy);
            if w <= 0. {
                continue;
            }
            let index = sy.clamp(0, texture.height as i32 - 1) as usize * texture.width as usize
                + sx.clamp(0, texture.width as i32 - 1) as usize;
            let value = if linear_rgb && component < 3 {
                texture.linear_pixel(index)[component]
            } else {
                texture.pixels.pixel(index)[component]
            };
            sum += value * w;
            total += w;
        }
    }
    sum / total.max(f32::MIN_POSITIVE)
}

fn packed(
    path: &Path,
    output: &PlannedOutput,
    images: &[Texture],
    rgba: [Component; 4],
    cancelled: &impl Fn() -> Result<(), String>,
) -> Result<(), String> {
    use image::ImageEncoder;
    let [width, height] = output.dimensions;
    let source = rgba
        .map(|c| component_image(c, images))
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    let mut bytes = Vec::new();
    let sample = |index: usize| {
        std::array::from_fn::<_, 4, _>(|c| match rgba[c] {
            Component::Constant { value } => value,
            _ => {
                let (texture, channel, invert) =
                    source[c].expect("preflight requires source image");
                let value = if [texture.width, texture.height] == output.dimensions {
                    texture.pixels.pixel(index)[channel]
                } else {
                    resample_component(
                        texture,
                        index % width as usize,
                        index / width as usize,
                        width,
                        height,
                        channel,
                    )
                };
                if invert { 1. - value } else { value }
            }
        })
    };
    let count = width as usize * height as usize;
    if output.format.precision() == Precision::U16 {
        let mut pixels = Vec::with_capacity(count * 4);
        for i in 0..count {
            if i.is_multiple_of(width as usize) {
                cancelled()?;
            }
            let p = sample(i);
            if p.iter().any(|v| !(0. ..=1.).contains(v)) {
                return Err(
                    "Packed PNG needs 0–1 values; choose EXR to preserve out-of-range data.".into(),
                );
            }
            pixels.extend(p.map(|v| (v * 65535.).round() as u16));
        }
        image::codecs::png::PngEncoder::new(&mut bytes)
            .write_image(
                bytemuck::cast_slice(&pixels),
                width,
                height,
                image::ExtendedColorType::Rgba16,
            )
            .map_err(|error| error.to_string())?;
    } else {
        let mut pixels = Vec::with_capacity(count * 4);
        for i in 0..count {
            if i.is_multiple_of(width as usize) {
                cancelled()?;
            }
            let values = sample(i);
            if values.iter().any(|v| !v.is_finite()) {
                return Err("Packed EXR requires finite values.".into());
            }
            pixels.extend(values);
        }
        let mut encoded = std::io::Cursor::new(Vec::new());
        image::codecs::openexr::OpenExrEncoder::new(&mut encoded)
            .write_image(
                bytemuck::cast_slice(&pixels),
                width,
                height,
                image::ExtendedColorType::Rgba32F,
            )
            .map_err(|error| error.to_string())?;
        bytes = encoded.into_inner();
    }
    cancelled()?;
    super::write_bytes(path, &bytes)
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    use crate::sculpt::Material;
    #[test]
    fn texture_set_custom_dimensions_preserve_channel_meanings_and_project_images() {
        let material = Material {
            metallic: 0.8,
            ..Default::default()
        };
        let mut colour = Texture::new(Channel::Color, 32, &material).unwrap();
        let mut rough =
            Texture::new_with_precision(Channel::Roughness, 32, &material, Precision::Float32)
                .unwrap();
        let metal = Texture::new(Channel::Metallic, 16, &material).unwrap();
        for y in 0..32 {
            for x in 0..32 {
                let i = y * 32 + x;
                let even = x % 2 == 0;
                let rgba = match (y < 2, even) {
                    (true, true) => [1., 0., 0., 0.],
                    (true, false) => [0., 1., 0., 1.],
                    (false, true) => [0., 0., 0., 1.],
                    (false, false) => [1., 1., 1., 1.],
                };
                colour.pixels.set_pixel(i, rgba);
                let (r, a) = if even { (0.1, 0.) } else { (0.7, 1.) };
                rough.pixels.set_pixel(i, [r, r, r, a]);
            }
        }
        let images = [colour, rough, metal];
        let before = images.clone();
        let custom = Resolution::Fixed {
            width: 16,
            height: 16,
        };
        let packed = Source::Packed {
            rgba: [
                Component::Constant { value: 0.2 },
                Component::Roughness,
                Component::Metallic,
                Component::Constant { value: 1. },
            ],
        };
        let preset = Preset {
            filename: "{map}".into(),
            outputs: vec![
                Output {
                    name: "base".into(),
                    source: Source::Image {
                        channel: Channel::Color,
                    },
                    format: Format::Png16,
                    resolution: custom,
                },
                Output {
                    name: "orm".into(),
                    source: packed,
                    format: Format::Png16,
                    resolution: custom,
                },
                Output {
                    name: "rough".into(),
                    source: Source::Image {
                        channel: Channel::Roughness,
                    },
                    format: Format::Exr32,
                    resolution: custom,
                },
            ],
        };
        let saved = serde_json::to_vec(&preset).unwrap();
        let preset: Preset = serde_json::from_slice(&saved).unwrap();
        assert!(
            preset
                .plan("Plate", &images)
                .unwrap()
                .iter()
                .all(|o| o.dimensions == [16, 16])
        );
        let mut invalid = preset.clone();
        invalid.outputs[1].resolution = Resolution::Native;
        assert!(
            invalid
                .plan("Plate", &images)
                .unwrap_err()
                .contains("Custom resolution")
        );
        invalid.outputs[1].resolution = Resolution::Fixed {
            width: 4096,
            height: 4096,
        };
        assert!(invalid.plan("Plate", &images).is_err());
        let legacy: Output = serde_json::from_value(serde_json::json!({
            "name": "base", "source": { "kind": "image", "channel": "Color" }, "format": "png16"
        }))
        .unwrap();
        assert_eq!(legacy.resolution, Resolution::Native);
        let dir =
            std::env::temp_dir().join(format!("sketchotter-resized-set-{}", Texture::new_id()));
        export(&dir, "Plate", &preset, &images, &|| false).unwrap();
        let color = image::open(dir.join("base.png")).unwrap().to_rgba16();
        assert_eq!(color.get_pixel(0, 0).0, [0, 65535, 0, 32768]);
        let half_linear = (crate::sculpt::material::linear_to_srgb(0.5) * 65535.).round() as u16;
        assert_eq!(
            color.get_pixel(0, 1).0,
            [half_linear, half_linear, half_linear, 65535]
        );
        let orm = image::open(dir.join("orm.png")).unwrap().to_rgba16();
        assert_eq!(orm.get_pixel(0, 0).0, [13107, 26214, 52428, 65535]);
        let rough = super::super::texture::load(
            dir.join("rough.exr").to_str().unwrap(),
            Channel::Roughness,
        )
        .unwrap();
        let [value, _, _, coverage] = rough.pixels.pixel(0);
        assert!((value - 0.7).abs() < 1e-6);
        assert_eq!(coverage, 0.5);
        assert_eq!(images, before);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn texture_set_preset_reuses_names_and_independent_rgba_with_no_overwrite() {
        let material = Material {
            roughness: 0.33,
            metallic: 0.72,
            ..Default::default()
        };
        let images = [
            Texture::new_with_precision(Channel::Roughness, 16, &material, Precision::Float32)
                .unwrap(),
            Texture::new(Channel::Metallic, 16, &material).unwrap(),
        ];
        let recipe = |format, name: &str| Output {
            name: name.into(),
            format,
            resolution: Resolution::Native,
            source: Source::Packed {
                rgba: [
                    Component::Roughness,
                    Component::Metallic,
                    Component::Constant { value: 0.14 },
                    Component::Constant { value: 0.25 },
                ],
            },
        };
        let preset = Preset {
            filename: "{model}_{map}".into(),
            outputs: vec![
                recipe(Format::Png16, "packed"),
                recipe(Format::Exr32, "packed"),
            ],
        };
        let preset: Preset =
            serde_json::from_str(&serde_json::to_string(&preset).unwrap()).unwrap();
        let dir = std::env::temp_dir().join(format!("sketchotter-textures-{}", Texture::new_id()));
        export(&dir, "Panel A", &preset, &images, &|| false).unwrap();
        let finite = [0.33, images[1].pixels.pixel(0)[0], 0.14, 0.25];
        let png = image::open(dir.join("Panel_A_packed.png"))
            .unwrap()
            .to_rgba16();
        assert_eq!(
            png.get_pixel(0, 0).0,
            finite.map(|v| (v * 65535.).round() as u16)
        );
        let exr = image::open(dir.join("Panel_A_packed.exr"))
            .unwrap()
            .to_rgba32f();
        assert_eq!(exr.get_pixel(0, 0).0, finite);
        let unrelated = dir.join("important.txt");
        fs::write(&unrelated, b"keep").unwrap();
        assert!(export(&dir, "Panel A", &preset, &images, &|| false).is_err());
        assert_eq!(fs::read(&unrelated).unwrap(), b"keep");
        assert!(preset.plan("Panel A", &images[..1]).is_err());
        assert!(
            Preset {
                filename: "../{map}".into(),
                ..preset.clone()
            }
            .plan("Panel A", &images)
            .is_err()
        );
        assert!(
            Preset {
                outputs: vec![
                    recipe(Format::Png16, "packed"),
                    recipe(Format::Png16, "PACKED")
                ],
                ..preset.clone()
            }
            .plan("Panel A", &images)
            .is_err()
        );
        let cancelled_dir = dir.with_extension("cancelled");
        let waits = std::cell::Cell::new(0);
        let cancel = || {
            waits.set(waits.get() + 1);
            waits.get() == 6
        };
        assert!(export(&cancelled_dir, "Panel A", &preset, &images, &cancel).is_err());
        assert!(!cancelled_dir.exists());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn unified_asset_sources_preserve_baked_pixels_and_do_not_shadow_paint_channels() {
        use crate::sculpt::detail_bake::normals::NormalOrientation;
        use crate::sculpt::texture::baked::{BakedImage, BakedImageKind};
        let colour = Texture::new(Channel::Color, 16, &Material::default()).unwrap();
        let mut normal = colour.clone();
        normal.id = Texture::new_id();
        normal.name = "Normal".into();
        normal.baked = Some(BakedImage {
            kind: BakedImageKind::Normal,
            target: "Target".into(),
            source: "Source".into(),
            normal_orientation: Some(NormalOrientation::DirectX),
            displacement: None,
        });
        normal.pixels.u16_mut()[..4].copy_from_slice(&[12345, 54321, 65535, 0]);
        let images = vec![normal.clone(), colour.clone()];
        let before = images.clone();
        assert_eq!(image(&images, Channel::Color).unwrap().id, colour.id);
        let preset = Preset {
            filename: "{map}".into(),
            outputs: vec![
                Output {
                    name: "paint".into(),
                    source: Source::Image {
                        channel: Channel::Color,
                    },
                    format: Format::Png16,
                    resolution: Resolution::Native,
                },
                Output {
                    name: "normal".into(),
                    source: Source::Asset { id: normal.id },
                    format: Format::Png16,
                    resolution: Resolution::Native,
                },
            ],
        };
        let dir = std::env::temp_dir().join(format!("unified-assets-{}", Texture::new_id()));
        let mut prepared = prepare(&dir, "Target", &preset, &images, None, &|| false).unwrap();
        prepared.annotate("renderer", serde_json::json!("test"));
        prepared.finish().unwrap();
        assert_eq!(
            image::open(dir.join("normal.png"))
                .unwrap()
                .to_rgba16()
                .as_raw(),
            normal.pixels.u16()
        );
        assert_eq!(
            image::open(dir.join("paint.png"))
                .unwrap()
                .to_rgba16()
                .as_raw(),
            colour.pixels.u16()
        );
        let metadata: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.join("textures.json")).unwrap()).unwrap();
        assert_eq!(metadata["renderer"], "test");
        assert_eq!(
            metadata["assets"][0]["bake"]["normal_orientation"],
            "DirectX"
        );
        assert_eq!(images, before);
        let mut resized = preset.clone();
        resized.outputs[1].resolution = Resolution::Fixed {
            width: 32,
            height: 32,
        };
        assert!(
            resized
                .plan("Target", &images)
                .unwrap_err()
                .contains("reviewed resolution")
        );
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn unified_numeric_pack_resamples_1k_ao_and_selected_components_without_alpha_association() {
        use crate::sculpt::texture::baked::{BakedImage, BakedImageKind};
        let mut ao = Texture::new(Channel::Color, 1024, &Material::default()).unwrap();
        ao.baked = Some(BakedImage {
            kind: BakedImageKind::AmbientOcclusion,
            target: "Target".into(),
            source: "Source".into(),
            normal_orientation: None,
            displacement: None,
        });
        for i in 0..1024 * 1024 {
            let v = if i % 2 == 0 { 0 } else { 65535 };
            ao.pixels.u16_mut()[4 * i..4 * i + 4].copy_from_slice(&[v, v, v, 65535]);
        }
        let mut rough = Texture::new_with_precision(
            Channel::Roughness,
            16,
            &Material::default(),
            Precision::Float32,
        )
        .unwrap();
        rough.pixels = Pixels::Float32(std::sync::Arc::new([0.25, 0.5, 0.75, 0.125].repeat(256)));
        let images = vec![ao.clone(), rough.clone()];
        let before = images.clone();
        let preset = Preset {
            filename: "{map}".into(),
            outputs: vec![Output {
                name: "packed".into(),
                format: Format::Exr32,
                resolution: Resolution::Fixed {
                    width: 16,
                    height: 16,
                },
                source: Source::Packed {
                    rgba: [
                        Component::Image {
                            id: ao.id,
                            channel: 0,
                            invert: false,
                        },
                        Component::Image {
                            id: rough.id,
                            channel: 2,
                            invert: true,
                        },
                        Component::Image {
                            id: rough.id,
                            channel: 3,
                            invert: false,
                        },
                        Component::Constant { value: 0.2 },
                    ],
                },
            }],
        };
        let dir = std::env::temp_dir().join(format!("unified-numeric-pack-{}", Texture::new_id()));
        export(&dir, "Target", &preset, &images, &|| false).unwrap();
        let pixels = image::open(dir.join("packed.exr")).unwrap().to_rgba32f();
        for pixel in pixels.pixels() {
            for (actual, expected) in pixel.0.into_iter().zip([0.5, 0.25, 0.125, 0.2]) {
                assert!((actual - expected).abs() < 1e-6, "{actual} vs{expected}");
            }
        }
        assert_eq!(images, before);
        let mut invalid = preset.clone();
        invalid.outputs[0].source = Source::Packed {
            rgba: [Component::Image {
                id: ao.id,
                channel: 4,
                invert: false,
            }; 4],
        };
        assert!(invalid.plan("Target", &images).is_err());
        invalid.outputs[0].source = Source::Packed {
            rgba: [Component::Constant { value: f32::NAN }; 4],
        };
        assert!(invalid.plan("Target", &images).is_err());
        invalid.outputs[0].source = Source::Packed {
            rgba: [Component::Constant { value: 2.5 }; 4],
        };
        assert!(invalid.plan("Target", &images).is_ok());
        invalid.outputs[0].format = Format::Png16;
        assert!(invalid.plan("Target", &images).is_err());
        let mut native = preset.clone();
        native.outputs[0].resolution = Resolution::Native;
        assert!(native.plan("Target", &images).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod independent_alpha_tests {
    use super::*;
    #[test]
    fn texture_set_raw_asset_exr_keeps_independent_alpha_and_linear_rgb() {
        let mut texture = Texture::new_with_precision(
            Channel::Color,
            16,
            &Default::default(),
            Precision::Float32,
        )
        .unwrap();
        for y in 0..16 {
            for x in 0..16 {
                texture.pixels.set_pixel(
                    y * 16 + x,
                    if x < 8 {
                        [0.8, 0.4, 0.1, 0.25]
                    } else {
                        [0.2, 0.6, 0.9, 0.]
                    },
                );
            }
        }
        let before = texture.clone();
        let preset = Preset {
            filename: "{map}".into(),
            outputs: vec![
                Output {
                    name: "straight".into(),
                    source: Source::RawAsset { id: texture.id },
                    format: Format::Exr32,
                    resolution: Resolution::Native,
                },
                Output {
                    name: "associated".into(),
                    source: Source::Asset { id: texture.id },
                    format: Format::Exr32,
                    resolution: Resolution::Native,
                },
                Output {
                    name: "resized".into(),
                    source: Source::RawAsset { id: texture.id },
                    format: Format::Exr32,
                    resolution: Resolution::Fixed {
                        width: 32,
                        height: 16,
                    },
                },
            ],
        };
        let directory = std::env::temp_dir().join(format!(
            "texture-set-independent-alpha-{}",
            Texture::new_id()
        ));
        export(
            &directory,
            "Test",
            &preset,
            std::slice::from_ref(&texture),
            &|| false,
        )
        .unwrap();
        let raw = image::open(directory.join("straight.exr"))
            .unwrap()
            .to_rgba32f();
        assert_eq!(raw.get_pixel(0, 0).0, [0.8, 0.4, 0.1, 0.25]);
        assert_eq!(raw.get_pixel(8, 0).0, [0.2, 0.6, 0.9, 0.]);
        let associated = image::open(directory.join("associated.exr"))
            .unwrap()
            .to_rgba32f();
        assert_eq!(
            associated.get_pixel(0, 0).0,
            [0.2, 0.1, 0.025, 0.25],
            "existing paint-coverage Asset semantics remain unchanged"
        );
        let resized = image::open(directory.join("resized.exr"))
            .unwrap()
            .to_rgba32f();
        let expected = [0.65, 0.45, 0.3, 0.1875];
        for (actual, expected) in resized.get_pixel(15, 0).0.into_iter().zip(expected) {
            assert!(
                (actual - expected).abs() < 1e-6,
                "independent bilinear channel oracle"
            );
        }
        let manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(directory.join("textures.json")).unwrap()).unwrap();
        assert_eq!(manifest["outputs"][0]["source"]["kind"], "raw_asset");
        assert!(
            manifest["outputs"][0]["encoding"]
                .as_str()
                .unwrap()
                .contains("independent alpha")
        );
        assert_eq!(
            texture, before,
            "export never changes source pixels or metadata"
        );
        fs::remove_dir_all(directory).unwrap();
    }
}

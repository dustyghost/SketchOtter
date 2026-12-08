//! Reusable, explicit single-tile exports of assigned paint images.
use crate::sculpt::{
    Mesh,
    detail_bake::{displacement, normals::NormalMap},
    texture::{Channel, Precision, Texture},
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
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Source {
    Image { channel: Channel },
    Packed { rgba: [Component; 4] },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Component {
    // Scalar image values are already linear; never gamma-convert these inputs.
    Roughness,
    Metallic,
    Constant { value: f32 },
}

impl Component {
    fn channel(self) -> Option<Channel> {
        match self {
            Self::Roughness => Some(Channel::Roughness),
            Self::Metallic => Some(Channel::Metallic),
            Self::Constant { .. } => None,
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
            }],
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct PlannedOutput {
    pub file: String,
    pub dimensions: [u32; 2],
    pub encoding: &'static str,
    pub source: Source,
    pub format: Format,
}

fn image(images: &[Texture], channel: Channel) -> Result<&Texture, String> {
    images.iter().find(|t| t.channel == channel).ok_or_else(|| {
        format!(
            "Assign a {} image to the active model first.",
            channel.label()
        )
    })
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
        if !(1..=8).contains(&self.outputs.len()) {
            return Err("Choose one to eight texture outputs.".into());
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
            let (dimensions, encoding) = match output.source {
                Source::Image { channel } => {
                    let source = image(images, channel)?;
                    if output.format == Format::Png16 && source.pixels.precision() == Precision::Float32 {
                        return Err(format!("{} is a float image. Choose EXR to preserve its precision.", channel.label()));
                    }
                    ([source.width, source.height], match (channel, output.format) {
                        (Channel::Color, Format::Png16) => "sRGB or embedded ICC profile; alpha is paint coverage",
                        (Channel::Color, Format::Exr32) => "linear Rec.709; associated alpha is paint coverage",
                        (_, Format::Png16) => "linear data; alpha is paint coverage",
                        (_, Format::Exr32) => "linear data; associated alpha is paint coverage",
                    })
                }
                Source::Packed { rgba } => {
                    let mut dimensions = None;
                    for component in rgba {
                        if let Some(channel) = component.channel() {
                            let t = image(images, channel)?;
                            let size = [t.width, t.height];
                            if dimensions.is_some_and(|d| d != size) {
                                return Err("Packed images must have the same width and height; this export does not resample data.".into());
                            }
                            dimensions = Some(size);
                        } else if let Component::Constant { value } = component
                            && (!value.is_finite() || !(0. ..=1.).contains(&value)) {
                            return Err("Packed constants must be finite values between 0 and 1.".into());
                        }
                    }
                    let dimensions = dimensions.ok_or("Include at least one image to define packed dimensions.")?;
                    if output.format == Format::Exr32 {
                        // Generic EXR texture writers associate alpha. Packing treats it
                        // as an independent data channel and therefore uses a raw encoder.
                        (dimensions, "linear RGBA data; independent channels (no alpha association)")
                    } else {
                        (dimensions, "linear RGBA data; independent channels; UNORM16")
                    }
                }
            };
            Ok(PlannedOutput { file, dimensions, encoding, source: output.source, format: output.format })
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
            "detail_manifest": detail.map(|_| "detail/bake.json"),
            "packing": "Uses source scalar red values directly; source alpha is ignored. RGB and A in a packed output are independent data. Import as Non-Color and ignore alpha association."
        }),
        complete: false,
        includes_detail: false,
    };
    for output in &outputs {
        cancelled()?;
        let file = directory.join(&output.file);
        match output.source {
            Source::Image { channel } => super::texture::save(&file, image(images, channel)?)?,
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

fn packed(
    path: &Path,
    output: &PlannedOutput,
    images: &[Texture],
    rgba: [Component; 4],
    cancelled: &impl Fn() -> Result<(), String>,
) -> Result<(), String> {
    use image::ImageEncoder;
    let [width, height] = output.dimensions;
    let source = rgba.map(|c| c.channel().and_then(|channel| image(images, channel).ok()));
    let mut bytes = Vec::new();
    let sample = |index: usize| {
        std::array::from_fn::<_, 4, _>(|c| {
            if let Component::Constant { value } = rgba[c] {
                value
            } else {
                source[c]
                    .expect("preflight requires source image")
                    .pixels
                    .pixel(index)[0]
            }
        })
    };
    let count = width as usize * height as usize;
    if output.format.precision() == Precision::U16 {
        let mut pixels = Vec::with_capacity(count * 4);
        for i in 0..count {
            if i.is_multiple_of(65536) {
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
            if i.is_multiple_of(65536) {
                cancelled()?;
            }
            pixels.extend(sample(i));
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
}

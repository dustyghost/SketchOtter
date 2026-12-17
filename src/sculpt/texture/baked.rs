//! Saved numeric bake snapshots, separate from paint destinations.
use super::{Channel, Pixels, Texture};
use crate::sculpt::detail_bake::{
    displacement,
    normals::{NormalMap, NormalOrientation},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BakedImageKind {
    Normal,
    Displacement,
    AmbientOcclusion,
    Curvature,
    Thickness,
}
impl BakedImageKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Displacement => "Displacement",
            Self::AmbientOcclusion => "Ambient occlusion",
            Self::Curvature => "Curvature",
            Self::Thickness => "Thickness",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BakedImage {
    pub kind: BakedImageKind,
    pub target: String,
    pub source: String,
    pub normal_orientation: Option<NormalOrientation>,
    pub displacement: Option<displacement::Settings>,
}
impl BakedImage {
    pub fn label(&self) -> &'static str {
        self.kind.label()
    }
    pub fn units(&self) -> Option<&'static str> {
        match self.kind {
            BakedImageKind::Displacement | BakedImageKind::Thickness => Some("model units"),
            BakedImageKind::Curvature => Some("inverse model units"),
            _ => None,
        }
    }
    pub fn meaning(&self) -> &'static str {
        match self.kind {
            BakedImageKind::Normal => {
                "Tangent-space normal; retain the recorded normal orientation"
            }
            BakedImageKind::Displacement => {
                "Signed distance along the reference normal; decode using the recorded encoding"
            }
            BakedImageKind::AmbientOcclusion => {
                "Ambient visibility: 1 open, 0 occluded; indirect lighting only"
            }
            BakedImageKind::Curvature => "Signed mean curvature: positive convex, negative concave",
            BakedImageKind::Thickness => {
                "Inward normal-ray distance to the next opposite surface of the closed detailed source"
            }
        }
    }
    pub fn validate_storage(&self, pixels: &Pixels) -> Result<(), String> {
        let float = match self.kind {
            BakedImageKind::Curvature | BakedImageKind::Thickness => true,
            BakedImageKind::Displacement => {
                self.displacement
                    .ok_or("Missing displacement settings")?
                    .precision
                    != displacement::Precision::Integer16
            }
            _ => false,
        };
        if float != (pixels.precision() == super::Precision::Float32) {
            return Err("Baked pixels do not match their saved encoding".into());
        }
        Ok(())
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.target.is_empty()
            || self.source.is_empty()
            || self.target.len() > 256
            || self.source.len() > 256
        {
            return Err("Bake source and target names are too long".into());
        }
        match self.kind {
            BakedImageKind::Normal
                if self.normal_orientation.is_none() || self.displacement.is_some() =>
            {
                Err("Normal map requires its orientation".into())
            }
            BakedImageKind::Displacement
                if self.normal_orientation.is_some() || self.displacement.is_none() =>
            {
                Err("Displacement requires its encoding".into())
            }
            BakedImageKind::Displacement => self.displacement.unwrap().validate(),
            BakedImageKind::AmbientOcclusion
            | BakedImageKind::Curvature
            | BakedImageKind::Thickness
                if self.normal_orientation.is_some() || self.displacement.is_some() =>
            {
                Err("Invalid ambient occlusion metadata".into())
            }
            _ => Ok(()),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    pub normal: bool,
    pub displacement: bool,
    pub ambient_occlusion: bool,
    pub curvature: bool,
    pub thickness: bool,
}
impl Default for Selection {
    fn default() -> Self {
        Self {
            normal: true,
            displacement: true,
            ambient_occlusion: true,
            curvature: true,
            thickness: true,
        }
    }
}

pub fn images(
    map: &NormalMap,
    settings: displacement::Settings,
    target: &str,
    source: &str,
    selection: Selection,
) -> Result<Vec<Texture>, String> {
    let size = map.options.capture.size;
    let count = (size as usize)
        .checked_mul(size as usize)
        .ok_or("Invalid bake size")?;
    if size == 0
        || size > super::MAX_SIZE
        || map.pixels.len() != count
        || map.heights.len() != count
        || map.report.valid == 0
    {
        return Err("Bake valid full-resolution maps before adding images".into());
    }
    if selection.ambient_occlusion
        && map.ambient.is_none()
        && !selection.normal
        && !selection.displacement
        && !selection.curvature
        && !selection.thickness
    {
        return Err("This bake has no ambient occlusion map".into());
    }
    let mut result = Vec::new();
    let mut add = |kind, pixels, orientation, displacement, side| -> Result<(), String> {
        let metadata = BakedImage {
            kind,
            target: target.to_owned(),
            source: source.to_owned(),
            normal_orientation: orientation,
            displacement,
        };
        let asset = Texture {
            upload: Default::default(),
            profile: vec![],
            exchange: None,
            id: Texture::new_id(),
            name: format!(
                "{} — {}",
                target.chars().take(48).collect::<String>(),
                kind.label()
            ),
            channel: Channel::Color,
            baked: Some(metadata),
            width: side,
            height: side,
            pixels,
        };
        asset.validate()?;
        result.push(asset);
        Ok(())
    };
    if selection.normal {
        add(
            BakedImageKind::Normal,
            Pixels::U16(Arc::new(map.pixels.iter().flatten().copied().collect())),
            Some(map.options.orientation),
            None,
            size,
        )?;
    }
    if selection.displacement {
        settings.validate()?;
        let pixels = if settings.precision == displacement::Precision::Integer16 {
            let mut values = Vec::with_capacity(count * 4);
            for &h in &map.heights {
                let v = (settings.encoding.encode(h)? * 65535.).round() as u16;
                values.extend_from_slice(&[v, v, v, u16::MAX]);
            }
            Pixels::U16(Arc::new(values))
        } else {
            let mut values = Vec::with_capacity(count * 4);
            for &h in &map.heights {
                let h = settings.quantize(h)?;
                values.extend_from_slice(&[h, h, h, 1.]);
            }
            Pixels::Float32(Arc::new(values))
        };
        add(
            BakedImageKind::Displacement,
            pixels,
            None,
            Some(settings),
            size,
        )?;
    }
    if selection.ambient_occlusion
        && let Some(ambient) = &map.ambient
    {
        if ambient.pixels.len() != (ambient.size as usize).pow(2) {
            return Err("Invalid ambient occlusion image".into());
        }
        add(
            BakedImageKind::AmbientOcclusion,
            Pixels::U16(Arc::new(
                ambient
                    .pixels
                    .iter()
                    .flat_map(|&v| [v, v, v, u16::MAX])
                    .collect(),
            )),
            None,
            None,
            ambient.size,
        )?;
    }
    for (selected, kind, map) in [
        (
            selection.curvature,
            BakedImageKind::Curvature,
            map.curvature.as_ref(),
        ),
        (
            selection.thickness,
            BakedImageKind::Thickness,
            map.thickness.as_ref(),
        ),
    ] {
        if selected && let Some(map) = map {
            let pixels = Pixels::Float32(Arc::new(
                map.pixels
                    .iter()
                    .zip(&map.valid)
                    .flat_map(|(&v, &valid)| [v, v, v, if valid { 1. } else { 0. }])
                    .collect(),
            ));
            add(kind, pixels, None, None, map.size)?;
        }
    }
    if result.is_empty() {
        return Err("Choose at least one baked map".into());
    }
    Ok(result)
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    use crate::sculpt::detail_bake::{normals::NormalBakeOptions, tests::plane};
    fn fixture() -> NormalMap {
        let mut options = NormalBakeOptions::default();
        options.capture.size = 16;
        options.capture.outward = 0.5;
        plane(0.)
            .bake_normal_map(&plane(0.125), options, &|| false, &|_| {})
            .unwrap()
    }
    #[test]
    fn baked_library_numeric_snapshots_roundtrip_without_colour_conversion() {
        let mut map = fixture();
        map.pixels[0] = [12345, 45678, 54321, 0];
        map.heights[0] = -0.125;
        let images = images(
            &map,
            Default::default(),
            "Target",
            "Source",
            Selection {
                normal: true,
                displacement: true,
                ambient_occlusion: false,
                curvature: false,
                thickness: false,
            },
        )
        .unwrap();
        assert_eq!(images[0].pixels.u16()[..4], map.pixels[0]);
        assert_eq!(
            images[0].linear_pixel(0),
            map.pixels[0].map(|v| v as f32 / 65535.)
        );
        assert_eq!(images[1].pixels.pixel(0), [-0.125, -0.125, -0.125, 1.]);
        for asset in images {
            assert!(!asset.is_paintable());
            let restored: Texture =
                serde_json::from_slice(&serde_json::to_vec(&asset).unwrap()).unwrap();
            assert_eq!(restored, asset);
            let path = std::env::temp_dir().join(format!(
                "baked-library-{}.{}",
                asset.id,
                if asset.pixels.precision() == super::super::Precision::U16 {
                    "png"
                } else {
                    "exr"
                }
            ));
            crate::persistence::texture::save(&path, &asset).unwrap();
            let raw = image::open(&path).unwrap();
            if asset.pixels.precision() == super::super::Precision::U16 {
                assert_eq!(raw.to_rgba16().as_raw(), asset.pixels.u16());
            } else {
                assert_eq!(
                    raw.to_rgba32f().as_raw(),
                    &asset
                        .pixels
                        .pixel(0)
                        .into_iter()
                        .chain((1..256).flat_map(|i| asset.pixels.pixel(i)))
                        .collect::<Vec<_>>()
                );
            }
            std::fs::remove_file(path).unwrap();
        }
    }
    #[test]
    fn baked_library_integer_displacement_rejects_clipping_and_keeps_encoding() {
        let mut map = fixture();
        let settings = displacement::Settings {
            precision: displacement::Precision::Integer16,
            ..Default::default()
        };
        let selection = Selection {
            normal: false,
            displacement: true,
            ambient_occlusion: false,
            curvature: false,
            thickness: false,
        };
        let asset = images(&map, settings, "Target", "Source", selection)
            .unwrap()
            .remove(0);
        let encoded = (settings.encoding.encode(map.heights[0]).unwrap() * 65535.).round() as u16;
        assert_eq!(
            &asset.pixels.u16()[..4],
            &[encoded, encoded, encoded, 65535]
        );
        assert_eq!(asset.baked.unwrap().displacement, Some(settings));
        map.heights[0] = 100.;
        assert!(images(&map, settings, "Target", "Source", selection).is_err());
        assert!(
            images(
                &map,
                settings,
                "Target",
                "Source",
                Selection {
                    normal: false,
                    displacement: false,
                    ambient_occlusion: false,
                    curvature: false,
                    thickness: false
                }
            )
            .is_err()
        );
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod compatibility_tests {
    use super::*;
    #[test]
    fn baked_library_ao_samples_and_legacy_texture_schema_survive() {
        let target = crate::sculpt::detail_bake::tests::plane(0.);
        let mut options = crate::sculpt::detail_bake::normals::NormalBakeOptions::default();
        options.capture.size = 16;
        options.capture.outward = 0.5;
        options.ambient.enabled = true;
        options.ambient.samples = 8;
        let map = target
            .bake_normal_map(
                &crate::sculpt::detail_bake::tests::plane(0.125),
                options,
                &|| false,
                &|_| {},
            )
            .unwrap();
        let asset = images(
            &map,
            Default::default(),
            "Target",
            "Source",
            Selection {
                normal: false,
                displacement: false,
                ambient_occlusion: true,
                curvature: false,
                thickness: false,
            },
        )
        .unwrap()
        .remove(0);
        for (pixel, &expected) in asset
            .pixels
            .u16()
            .as_chunks::<4>()
            .0
            .iter()
            .zip(&map.ambient.as_ref().unwrap().pixels)
        {
            assert_eq!(*pixel, [expected, expected, expected, 65535]);
        }
        let old = Texture::new(Channel::Color, 16, &Default::default()).unwrap();
        let mut json = serde_json::to_value(&old).unwrap();
        json.as_object_mut().unwrap().remove("baked");
        let restored: Texture = serde_json::from_value(json).unwrap();
        assert!(restored.baked.is_none());
        assert!(restored.is_paintable());
    }
}

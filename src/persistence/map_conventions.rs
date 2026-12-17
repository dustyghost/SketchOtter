//! Export-only conventions. Samples supplied here are linear, straight numeric values.
use crate::sculpt::detail_bake::normals::NormalOrientation;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportTarget {
    #[default]
    Generic,
    Blender,
    Gltf,
    Unreal,
    UnityUrpMetallic,
    SpecularGlossiness,
}
impl ExportTarget {
    pub const ALL: [Self; 6] = [
        Self::Generic,
        Self::Blender,
        Self::Gltf,
        Self::Unreal,
        Self::UnityUrpMetallic,
        Self::SpecularGlossiness,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Generic => "Separate maps",
            Self::Blender => "Blender Principled",
            Self::Gltf => "glTF metallic / roughness",
            Self::Unreal => "Unreal ORM",
            Self::UnityUrpMetallic => "Unity URP Lit — Metallic Alpha",
            Self::SpecularGlossiness => "Specular / glossiness compatibility",
        }
    }
    /// None preserves the source convention. Unity's file input uses +Y,
    /// regardless of the graphics API/platform used for rendering.
    pub fn normal_orientation(self) -> Option<NormalOrientation> {
        match self {
            Self::Generic => None,
            Self::Unreal => Some(NormalOrientation::DirectX),
            _ => Some(NormalOrientation::OpenGl),
        }
    }
    pub fn instructions(self) -> &'static str {
        match self {
            Self::Generic => {
                "Use the source normal orientation. Base colour/emission are colour; roughness, metallic, opacity and baked maps are data. Keep displacement interpretation metadata."
            }
            Self::Blender => {
                "Principled BSDF: base colour/emission as colour; remaining maps Non-Color. Normal Map node in Tangent Space, +Y. Displacement requires the exported units/encoding and matching reference surface."
            }
            Self::Gltf => {
                "glTF 2.0: ORM R=occlusion, G=roughness, B=metallic; linear data. Base colour RGB is sRGB and alpha is material opacity. Tangent normal +Y. These are map files, not a complete glTF asset."
            }
            Self::Unreal => {
                "Unreal material: ORM R=Ambient Occlusion, G=Roughness, B=Metallic; disable sRGB. Normal input uses DirectX -Y and normal-map import settings. Connect opacity to Opacity Mask for Masked materials; displacement needs a suitable material setup."
            }
            Self::UnityUrpMetallic => {
                "Unity URP Lit, Metallic workflow: metallic R; smoothness in metallic-map A; set Smoothness Source=Metallic Alpha and multiplier=1. Occlusion is a separate map read from G. Import normal as Normal Map (+Y). Base Map alpha is material opacity; enable Alpha Clipping for cutouts. HDRP Mask Map is a different layout."
            }
            Self::SpecularGlossiness => {
                "Legacy specular/glossiness compatibility: diffuse RGB and specular RGB are colour; glossiness=1-roughness is linear alpha of specular/glossiness. Dielectric F0 is an explicit conversion assumption; layered, anisotropic and transmission models are outside this conversion."
            }
        }
    }
}
fn unit(value: f32, label: &str) -> Result<f32, String> {
    if value.is_finite() && (0. ..=1.).contains(&value) {
        Ok(value)
    } else {
        Err(format!(
            "{label} must be finite and inside 0–1; conversion will not silently clip source data."
        ))
    }
}
/// ORM is straight numeric data; its alpha is not paint coverage.
pub fn pack_orm(occlusion: f32, roughness: f32, metallic: f32) -> Result<[f32; 4], String> {
    Ok([
        unit(occlusion, "AO")?,
        unit(roughness, "Roughness")?,
        unit(metallic, "Metallic")?,
        1.,
    ])
}
pub fn pack_unity_metallic_smoothness(metallic: f32, roughness: f32) -> Result<[f32; 4], String> {
    Ok([
        unit(metallic, "Metallic")?,
        0.,
        0.,
        1. - unit(roughness, "Roughness")?,
    ])
}
pub fn pack_unity_occlusion(occlusion: f32) -> Result<[f32; 4], String> {
    let ao = unit(occlusion, "AO")?;
    Ok([ao, ao, ao, 1.])
}
/// Base RGB stays linear until the destination colour encoder runs. Opacity
/// replaces alpha explicitly; input paint-coverage alpha is not reused.
pub fn base_with_opacity(base: [f32; 3], opacity: f32) -> Result<[f32; 4], String> {
    if base.iter().any(|v| !v.is_finite()) {
        return Err("Base colour must be finite".into());
    }
    Ok([base[0], base[1], base[2], unit(opacity, "Opacity")?])
}
pub fn orient_normal_u16(
    mut value: [u16; 4],
    from: NormalOrientation,
    to: NormalOrientation,
) -> [u16; 4] {
    if from != to {
        value[1] = u16::MAX - value[1];
    }
    value
}
pub fn orient_normal_float(
    mut value: [f32; 4],
    from: NormalOrientation,
    to: NormalOrientation,
) -> Result<[f32; 4], String> {
    for c in value {
        unit(c, "Encoded normal sample")?;
    }
    if from != to {
        value[1] = 1. - value[1];
    }
    Ok(value)
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpecularGlossiness {
    pub diffuse: [f32; 3],
    pub specular: [f32; 3],
    pub glossiness: f32,
    pub opacity: f32,
}
pub const DEFAULT_DIELECTRIC_F0: f32 = 0.04;
/// Scalar dielectric F0, matching the material's IOR/specular-level convention.
/// A level of 0.5 is the unmodified physical IOR Fresnel value.
pub fn dielectric_f0(ior: f32, specular_level: f32) -> Result<f32, String> {
    if !ior.is_finite() || ior < 1. {
        return Err("IOR must be finite and at least one".into());
    }
    unit(specular_level, "Specular level")?;
    let ratio = (ior - 1.) / (ior + 1.);
    unit(ratio * ratio * 2. * specular_level, "Dielectric F0")
}
/// Energy-scaled diffuse convention used by Microsoft's glTF SDK MRToSG.
/// Diffuse*(1-max(specular)) reproduces base*(1-F0)*(1-metallic).
/// Input values outside the physical unit interval are rejected, not clipped.
pub fn metal_rough_to_spec_gloss(
    base: [f32; 3],
    metallic: f32,
    roughness: f32,
    opacity: f32,
    dielectric: f32,
) -> Result<SpecularGlossiness, String> {
    for c in base {
        unit(c, "Base colour for specular conversion")?;
    }
    let m = unit(metallic, "Metallic")?;
    let r = unit(roughness, "Roughness")?;
    let a = unit(opacity, "Opacity")?;
    let f0 = unit(dielectric, "Dielectric F0")?;
    let specular = base.map(|c| f0 * (1. - m) + c * m);
    let remaining = 1. - specular.into_iter().fold(0f32, f32::max);
    let diffuse = if remaining <= f32::EPSILON {
        [0.; 3]
    } else {
        base.map(|c| c * (1. - f0) * (1. - m) / remaining)
    };
    for c in diffuse {
        unit(c, "Converted diffuse")?;
    }
    Ok(SpecularGlossiness {
        diffuse,
        specular,
        glossiness: 1. - r,
        opacity: a,
    })
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    #[test]
    fn map_conventions_pack_distinct_channels_and_keep_opacity_separate() {
        assert_eq!(pack_orm(0.2, 0.4, 0.8).unwrap(), [0.2, 0.4, 0.8, 1.]);
        assert_eq!(
            pack_unity_metallic_smoothness(0.8, 0.25).unwrap(),
            [0.8, 0., 0., 0.75]
        );
        assert_eq!(pack_unity_occlusion(0.2).unwrap()[1], 0.2);
        assert_eq!(
            base_with_opacity([2., 0.2, -0.1], 0.3).unwrap(),
            [2., 0.2, -0.1, 0.3]
        );
        assert!(pack_orm(1.1, 0.5, 0.5).is_err());
        assert!(pack_unity_metallic_smoothness(0.5, f32::NAN).is_err());
    }
    #[test]
    fn map_conventions_normal_roundtrip_preserves_padding_and_alpha() {
        let raw = [1000, 12345, 60000, 0];
        let changed = orient_normal_u16(raw, NormalOrientation::OpenGl, NormalOrientation::DirectX);
        assert_eq!(changed, [1000, 53190, 60000, 0]);
        assert_eq!(
            orient_normal_u16(
                changed,
                NormalOrientation::DirectX,
                NormalOrientation::OpenGl
            ),
            raw
        );
        assert_eq!(
            ExportTarget::UnityUrpMetallic.normal_orientation(),
            Some(NormalOrientation::OpenGl)
        );
        assert_eq!(
            ExportTarget::Unreal.normal_orientation(),
            Some(NormalOrientation::DirectX)
        );
    }
    #[test]
    fn map_conventions_specular_endpoints_and_diffuse_energy_match_oracle() {
        let base = [0.8, 0.3, 0.1];
        let dielectric = metal_rough_to_spec_gloss(base, 0., 0.25, 0.7, 0.04).unwrap();
        for (a, b) in dielectric.diffuse.into_iter().zip(base) {
            assert!((a - b).abs() < 1e-6);
        }
        assert_eq!(dielectric.specular, [0.04; 3]);
        assert_eq!(dielectric.glossiness, 0.75);
        assert_eq!(dielectric.opacity, 0.7);
        let metal = metal_rough_to_spec_gloss(base, 1., 0.25, 1., 0.04).unwrap();
        assert_eq!(metal.specular, base);
        assert_eq!(metal.diffuse, [0.; 3]);
        for m in [0.1, 0.5, 0.9] {
            let result = metal_rough_to_spec_gloss(base, m, 0.3, 1., 0.04).unwrap();
            let max = result.specular.into_iter().fold(0f32, f32::max);
            for (actual, original) in result.diffuse.into_iter().zip(base) {
                assert!((actual * (1. - max) - original * 0.96 * (1. - m)).abs() < 1e-6);
            }
        }
        assert!((dielectric_f0(1.5, 0.5).unwrap() - 0.04).abs() < 1e-6);
        assert!(metal_rough_to_spec_gloss([2., 0., 0.], 0., 0.3, 1., 0.04).is_err());
    }
}

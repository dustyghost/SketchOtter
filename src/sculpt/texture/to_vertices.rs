//! Coverage-aware image transfer without splitting shared geometry at UV seams.
use super::{Channel, Mesh, Precision, Texture};
use crate::sculpt::{
    Material,
    material::{layers::layers_default, srgb_to_linear},
};

/// Same pixel-centre, clamped, premultiplied bilinear sampling as the viewport.
fn sample(texture: &Texture, uv: [f32; 2]) -> [f32; 4] {
    let size = [texture.width as usize, texture.height as usize];
    let xy = [
        uv[0].clamp(0., 1.) * size[0] as f32 - 0.5,
        (1. - uv[1]).clamp(0., 1.) * size[1] as f32 - 0.5,
    ];
    let lo =
        std::array::from_fn::<_, 2, _>(|i| xy[i].floor().clamp(0., size[i] as f32 - 1.) as usize);
    let hi = std::array::from_fn::<_, 2, _>(|i| {
        (xy[i].floor() + 1.).clamp(0., size[i] as f32 - 1.) as usize
    });
    // Evaluate the convex combination in double precision so opaque scalar
    // endpoints remain inside their range despite float weight rounding.
    let t = xy.map(|v| f64::from(v - v.floor()));
    let weights = [
        (1. - t[0]) * (1. - t[1]),
        t[0] * (1. - t[1]),
        (1. - t[0]) * t[1],
        t[0] * t[1],
    ];
    let total = weights.iter().sum::<f64>();
    let weights = weights.map(|w| w / total);
    let coords = [
        [lo[0], lo[1]],
        [hi[0], lo[1]],
        [lo[0], hi[1]],
        [hi[0], hi[1]],
    ];
    let mut result = [0f64; 4];
    for ([x, y], weight) in coords.into_iter().zip(weights) {
        let mut p = texture.pixels.pixel(y * size[0] + x);
        for c in 0..3 {
            if texture.channel.is_colour() && texture.pixels.precision() == Precision::U16 {
                p[c] = srgb_to_linear(p[c]);
            }
            result[c] += f64::from(p[c]) * f64::from(p[3]) * weight;
        }
        result[3] += f64::from(p[3]) * weight;
    }
    // Return premultiplied values: compositing needs no unstable unpremultiply.
    result.map(|v| v as f32)
}
impl Mesh {
    /// Shared seam vertices receive geometric-face-area weighted corner colours.
    /// No source pixels, vertex attributes or topology are changed on failure.
    pub(crate) fn texture_to_vertex_materials(
        &self,
        channel: Channel,
        cancel: &impl Fn() -> bool,
    ) -> Result<Vec<Material>, String> {
        if cancel() {
            return Err("Image-to-vertex copy cancelled".into());
        }
        self.validate()?;
        if !self.uv.current(self) {
            return Err("Generate current UVs before copying an image to vertices".into());
        }
        let texture = self
            .uv
            .textures
            .iter()
            .find(|t| t.channel == channel && t.is_paintable())
            .ok_or("Assign a paint image for this channel before copying it to vertices")?;
        texture.validate()?;
        let mut sum = vec![[0f64; 4]; self.vertices.len()];
        let mut weights = vec![0f64; self.vertices.len()];
        for (f, face) in self.triangles.iter().enumerate() {
            if cancel() {
                return Err("Image-to-vertex copy cancelled".into());
            }
            if !self.uv.mapped(f) {
                continue;
            }
            let [a, b, c] = face.map(|i| self.vertices[i]);
            let area = f64::from((b - a).cross(c - a).len());
            if area <= 1e-12 {
                continue;
            }
            for (corner, &i) in face.iter().enumerate() {
                let p = sample(texture, self.uv.corners[f][corner]);
                for c in 0..4 {
                    sum[i][c] += f64::from(p[c]) * area;
                }
                weights[i] += area;
            }
        }
        let mut result = Vec::with_capacity(self.vertices.len());
        for i in 0..self.vertices.len() {
            if i % 1024 == 0 && cancel() {
                return Err("Image-to-vertex copy cancelled".into());
            }
            let mut m = self.material(i);
            if weights[i] > 0. && sum[i][3] > 0. {
                if !layers_default(&m.layers) {
                    return Err(
                        "Flatten material layers before copying an image to vertices".into(),
                    );
                }
                if matches!(channel, Channel::Emission | Channel::Opacity) && !m.links.is_empty() {
                    return Err(
                        "Detach linked materials before copying emission or opacity to vertices"
                            .into(),
                    );
                }
                let p = sum[i].map(|v| (v / weights[i]) as f32);
                let blend = |old: [f32; 3]| std::array::from_fn(|c| p[c] + old[c] * (1. - p[3]));
                match channel {
                    Channel::Color => {
                        let color = blend(m.base_color);
                        // Barycentric capture and bilinear sampling can overshoot a
                        // saturated endpoint by a few float rounding units. Only
                        // normalize that bounded error; genuine HDR stays rejected.
                        const ROUNDING_TOLERANCE: f32 = 1e-6;
                        if color.iter().any(|v| {
                            !v.is_finite()
                                || !(-ROUNDING_TOLERANCE..=1. + ROUNDING_TOLERANCE).contains(v)
                        }) {
                            let low = color.iter().copied().fold(f32::INFINITY, f32::min);
                            let high = color.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                            return Err(format!(
                                "Vertex colour supports the 0–1 range (sample range {low}–{high}). Keep the float image assigned to preserve HDR colour"
                            ));
                        }
                        m.set_colour(color.map(|v| v.clamp(0., 1.)));
                    }
                    Channel::Roughness => {
                        m.roughness = p[0] + m.roughness * (1. - p[3]);
                        for link in std::sync::Arc::make_mut(&mut m.links) {
                            link.weights[1] = 0.;
                        }
                    }
                    Channel::Metallic => {
                        m.metallic = p[0] + m.metallic * (1. - p[3]);
                        for link in std::sync::Arc::make_mut(&mut m.links) {
                            link.weights[2] = 0.;
                        }
                    }
                    Channel::Emission => {
                        let radiance = blend(m.emission.map(|v| v * m.emission_strength));
                        let strength = radiance.iter().copied().fold(1., f32::max);
                        if strength > 100. {
                            return Err("Image emission exceeds vertex material strength; keep the HDR image assigned".into());
                        }
                        m.emission = radiance.map(|v| v / strength);
                        m.emission_strength = strength;
                    }
                    Channel::Opacity => {
                        m.opacity = p[0] + m.opacity * (1. - p[3]);
                    }
                }
                m.validate()?;
            }
            result.push(m);
        }
        if cancel() {
            return Err("Image-to-vertex copy cancelled".into());
        }
        Ok(result)
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    use crate::sculpt::{Vec3, texture::Pixels, uv::UvMap};
    use std::sync::Arc;
    fn fixture(channel: Channel, pixels: Vec<f32>) -> Mesh {
        let mut m = Mesh::starting_sphere();
        m.vertices = vec![
            Vec3(0., 0., 0.),
            Vec3(1., 0., 0.),
            Vec3(0., 1., 0.),
            Vec3(2., 2., 0.),
        ];
        m.mask = vec![0.; 4];
        m.quads.clear();
        m.triangles = vec![[0, 1, 2]];
        m.materials = vec![Material::default(); 4];
        m.vertex_groups.clear();
        m.polygroups.clear();
        m.hidden_faces.clear();
        let mut t = Texture::new(channel, 16, &Material::default()).unwrap();
        t.width = 2;
        t.height = 2;
        t.pixels = Pixels::Float32(Arc::new(pixels));
        m.uv = UvMap {
            topology: m.triangles.clone(),
            corners: vec![[[0.25, 0.75], [0.75, 0.75], [0.25, 0.25]]],
            textures: vec![t],
            ..Default::default()
        };
        m
    }
    fn close(a: f32, b: f32) {
        assert!((a - b).abs() < 1e-6, "{a} != {b}");
    }
    #[test]
    fn copy_image_reads_pixel_centres_and_keeps_unreferenced_material_and_sources() {
        let m = fixture(
            Channel::Color,
            vec![
                1., 0., 0., 1., 0., 1., 0., 1., 0., 0., 1., 1., 1., 1., 1., 1.,
            ],
        );
        let before = m.clone();
        let out = m
            .texture_to_vertex_materials(Channel::Color, &|| false)
            .unwrap();
        assert_eq!(out[0].base_color, [1., 0., 0.]);
        assert_eq!(out[1].base_color, [0., 1., 0.]);
        assert_eq!(out[2].base_color, [0., 0., 1.]);
        assert_eq!(out[3], m.material(3));
        for (i, value) in out.iter().enumerate() {
            let mut old = m.material(i);
            old.base_color = value.base_color;
            assert_eq!(*value, old);
        }
        assert_eq!(m, before);
    }
    #[test]
    fn copy_image_premultiplies_alpha_before_bilinear_and_decodes_integer_colour() {
        let mut m = fixture(
            Channel::Color,
            vec![
                1., 0., 0., 1., 0., 1., 0., 0., 0., 0., 1., 0., 1., 1., 1., 0.,
            ],
        );
        m.uv.corners[0][0] = [0.5, 0.5];
        let old = m.material(0).base_color;
        let out = m
            .texture_to_vertex_materials(Channel::Color, &|| false)
            .unwrap();
        close(out[0].base_color[0], 0.25 + old[0] * 0.75);
        close(out[0].base_color[1], old[1] * 0.75);
        m.uv.textures[0].pixels = Pixels::U16(Arc::new([32768u16, 32768, 32768, 65535].repeat(4)));
        let out = m
            .texture_to_vertex_materials(Channel::Color, &|| false)
            .unwrap();
        close(out[0].base_color[0], srgb_to_linear(32768. / 65535.));
    }
    #[test]
    fn copy_image_preserves_hdr_emission_and_linear_scalar_channels() {
        for channel in [
            Channel::Emission,
            Channel::Roughness,
            Channel::Metallic,
            Channel::Opacity,
        ] {
            let p = if channel == Channel::Emission {
                [4., 2., 1., 1.]
            } else {
                [0.25, 0.25, 0.25, 1.]
            };
            let m = fixture(channel, p.repeat(4));
            let out = m.texture_to_vertex_materials(channel, &|| false).unwrap();
            let v = &out[0];
            match channel {
                Channel::Emission => {
                    assert_eq!(v.emission.map(|x| x * v.emission_strength), [4., 2., 1.])
                }
                Channel::Roughness => assert_eq!(v.roughness, 0.25),
                Channel::Metallic => assert_eq!(v.metallic, 0.25),
                Channel::Opacity => assert_eq!(v.opacity, 0.25),
                _ => unreachable!(),
            }
            assert_eq!(v.base_color, m.material(0).base_color);
        }
    }
    #[test]
    fn copy_image_shared_seam_uses_face_area_and_removed_faces_do_not_contribute() {
        let mut m = fixture(
            Channel::Color,
            vec![
                1., 0., 0., 1., 0., 0., 1., 1., 1., 0., 0., 1., 0., 0., 1., 1.,
            ],
        );
        m.vertices[3] = Vec3(0., -3., 0.);
        m.triangles.push([0, 3, 1]);
        m.uv.topology = m.triangles.clone();
        m.uv.corners.push([[0.75, 0.75]; 3]);
        let out = m
            .texture_to_vertex_materials(Channel::Color, &|| false)
            .unwrap();
        close(out[0].base_color[0], 0.25);
        close(out[0].base_color[2], 0.75);
        m.uv.removed = vec![false, true];
        let out = m
            .texture_to_vertex_materials(Channel::Color, &|| false)
            .unwrap();
        assert_eq!(out[0].base_color, [1., 0., 0.]);
        assert_eq!(out[3], m.material(3));
    }
    #[test]
    fn copy_image_cancellation_and_transparent_image_leave_source_unchanged() {
        let m = fixture(Channel::Color, [1., 0., 0., 0.].repeat(4));
        let before = m.clone();
        let calls = std::cell::Cell::new(0);
        assert!(
            m.texture_to_vertex_materials(Channel::Color, &|| {
                calls.set(calls.get() + 1);
                calls.get() > 2
            })
            .is_err()
        );
        assert_eq!(m, before);
        let out = m
            .texture_to_vertex_materials(Channel::Color, &|| false)
            .unwrap();
        assert_eq!(out, m.materials);
        assert_eq!(m, before);
    }
    #[test]
    fn copy_image_preserves_unrelated_shared_bindings_and_rejects_unsupported_layers() {
        use crate::sculpt::material::layers::Influence;
        let mut m = fixture(Channel::Roughness, [0.25, 0.25, 0.25, 1.].repeat(4));
        m.materials[0].links = Arc::new(vec![Influence {
            id: 42,
            weights: [1.; 4],
        }]);
        let out = m
            .texture_to_vertex_materials(Channel::Roughness, &|| false)
            .unwrap();
        assert_eq!(out[0].links[0].weights, [1., 0., 1., 1.]);
        m.materials[0].layers[0].weight = 1.;
        assert!(
            m.texture_to_vertex_materials(Channel::Roughness, &|| false)
                .unwrap_err()
                .contains("Flatten material layers")
        );
    }
    #[test]
    fn hdr_colour_outside_vertex_range_is_rejected_without_clipping() {
        let m = fixture(Channel::Color, [2., 0.5, 0.25, 1.].repeat(4));
        let before = m.clone();
        let error = m
            .texture_to_vertex_materials(Channel::Color, &|| false)
            .unwrap_err();
        assert!(error.contains("0–1 range"));
        assert_eq!(m, before);
    }
    #[test]
    fn saturated_colour_roundoff_is_normalized_but_real_hdr_is_rejected() {
        let above_one = f32::from_bits(1f32.to_bits() + 1);
        let m = fixture(Channel::Color, [above_one, 1., 0., 1.].repeat(4));
        let before = m.clone();
        let result = m
            .texture_to_vertex_materials(Channel::Color, &|| false)
            .unwrap();
        assert_eq!(result[0].base_color, [1., 1., 0.]);
        assert_eq!(m, before);
        let m = fixture(Channel::Color, [1.01, 0.5, 0.25, 1.].repeat(4));
        let before = m.clone();
        let error = m
            .texture_to_vertex_materials(Channel::Color, &|| false)
            .unwrap_err();
        assert!(error.contains("sample range"));
        assert_eq!(m, before);
    }
    #[test]
    fn opaque_scalar_endpoints_remain_in_range_at_fractional_uvs() {
        // These fractional coordinates produce an f32 bilinear weight sum
        // greater than one with the former accumulation order.
        let uv = [(0.5 + 0.01980198) / 2., 1. - (0.5 + 0.33009708) / 2.];
        for channel in [Channel::Roughness, Channel::Metallic, Channel::Opacity] {
            let mut m = fixture(channel, [1., 1., 1., 1.].repeat(4));
            m.uv.corners[0] = [uv; 3];
            let value = sample(&m.uv.textures[0], uv);
            assert_eq!(value, [1.; 4]);
            assert!(value[3] <= 1.);
            let output = m.texture_to_vertex_materials(channel, &|| false).unwrap();
            for material in &output[..3] {
                let value = match channel {
                    Channel::Roughness => material.roughness,
                    Channel::Metallic => material.metallic,
                    Channel::Opacity => material.opacity,
                    _ => unreachable!(),
                };
                assert_eq!(value, 1.);
                material.validate().unwrap();
            }
        }
    }
}

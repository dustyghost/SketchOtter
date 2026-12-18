//! Prepare a paint capture without mutating the live document or its UV layouts.
use crate::sculpt::{Geometry, Mesh, texture::Texture, uv::UvMap};

pub(super) struct CaptureResult {
    pub textures: Vec<Texture>,
    pub layouts: Option<Vec<(usize, UvMap)>>,
    pub vertex_paint: Option<(Vec<crate::sculpt::Material>, Texture)>,
}
fn same_layout(a: &UvMap, b: &UvMap) -> bool {
    a.corners == b.corners
        && a.topology == b.topology
        && a.seams == b.seams
        && a.masks == b.masks
        && a.removed == b.removed
}
/// Collect only the continuous UV-layout family containing the active level.
/// Independent layouts stop image assignment; geometry and vertex paint are read-only.
pub(super) fn prepare_capture(
    mut geometry: Geometry,
    cancel: &impl Fn() -> bool,
) -> Result<(Mesh, Vec<(usize, UvMap)>), String> {
    geometry.restore_texture_uvs(cancel)?;
    let active = geometry.settings.level();
    let mut previous: Option<Mesh> = None;
    let mut family: Vec<(usize, UvMap)> = Vec::new();
    let levels = geometry
        .settings
        .lower
        .iter()
        .chain(std::iter::once(&geometry.mesh))
        .chain(geometry.settings.upper.iter().rev());
    for (index, mesh) in levels.enumerate() {
        if cancel() {
            return Err("Texture capture cancelled".into());
        }
        let level = index + 1;
        let inherited = previous
            .as_ref()
            .map(|low| low.inherited_texture_uv(mesh, cancel))
            .transpose();
        let inherited = match inherited {
            Ok(uv) => uv,
            Err(_) if mesh.uv.current(mesh) => None,
            Err(error) if level > active => {
                if cancel() {
                    return Err("Texture capture cancelled".into());
                }
                // A separate incompatible upper layout is outside this capture.
                if family.iter().any(|(l, _)| *l == active) {
                    break;
                }
                return Err(error);
            }
            Err(error) => return Err(error),
        };
        let independent = mesh.uv.current(mesh)
            && inherited
                .as_ref()
                .is_none_or(|uv| !same_layout(uv, &mesh.uv));
        if independent {
            if family.iter().any(|(l, _)| *l == active) {
                break;
            }
            family.clear();
        }
        let uv = if mesh.uv.current(mesh) {
            mesh.uv.clone()
        } else if let Some(uv) = inherited {
            uv
        } else {
            previous = None;
            family.clear();
            continue;
        };
        let mut next = mesh.clone();
        next.uv = uv.clone();
        family.push((level, uv));
        previous = Some(next);
    }
    if cancel() {
        return Err("Texture capture cancelled".into());
    }
    if !family.iter().any(|(level, _)| *level == active) {
        return Err(
            "Generate UVs on this model or a lower subdivision level before capturing paint".into(),
        );
    }
    Ok((geometry.mesh, family))
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    use crate::{
        app::{App, textures::TextureCommand},
        sculpt::{
            Material, Primitive, PrimitiveKind,
            texture::{Channel, Precision},
        },
    };
    use eframe::egui;

    fn painted_stack() -> (Geometry, usize) {
        let mut p = Primitive::for_kind(PrimitiveKind::Plane);
        p.divisions = [2; 3];
        let mut mesh = p.mesh().unwrap();
        let lo = mesh
            .vertices
            .iter()
            .map(|p| p.0)
            .fold(f32::INFINITY, f32::min);
        let hi = mesh
            .vertices
            .iter()
            .map(|p| p.0)
            .fold(f32::NEG_INFINITY, f32::max);
        let uv = |i: usize| {
            let p = mesh.vertices[i];
            [(p.0 - lo) / (hi - lo), (p.1 - lo) / (hi - lo)]
        };
        mesh.uv.corners = mesh.triangles.iter().map(|t| t.map(uv)).collect();
        mesh.uv.topology = mesh.triangles.clone();
        mesh.materials = vec![Material::from_srgb([0., 0., 1.], 0.4, 0.); mesh.vertices.len()];
        let mut g = Geometry::new(mesh);
        for _ in 0..3 {
            g.subdivide().unwrap();
        }
        let prefix = g.settings.lower.last().unwrap().vertices.len();
        for m in &mut g.mesh.materials[prefix..] {
            m.base_color = [1., 0., 0.];
        }
        // Mimic a project saved before UV inheritance, with paint only at level 4.
        g.mesh.uv = UvMap::default();
        for low in g.settings.lower.iter_mut().skip(1) {
            low.uv = UvMap::default();
        }
        (g, prefix)
    }
    #[test]
    fn subdivision_paint_capture_recovers_uvs_and_preserves_detail_history_and_export() {
        let (g, prefix) = painted_stack();
        assert_eq!(g.settings.level(), 4);
        assert!(!g.mesh.uv.current(&g.mesh));
        assert!(g.settings.lower[0].uv.current(&g.settings.lower[0]));
        let mut app = App::default();
        app.document.replace_geometry(g).unwrap();
        let before = app.document.geometry_snapshot();
        let history = app.document.history_counts();
        app.texture_command(TextureCommand::Capture(
            Channel::Color,
            128,
            Precision::Float32,
        ))
        .unwrap();
        app.finish_texture_exchange_for_test(&egui::Context::default());
        assert!(
            app.ui.status.starts_with("Texture capture complete."),
            "{}",
            app.ui.status
        );
        let after = app.document.geometry_snapshot();
        let image = &after.mesh.uv.textures[0];
        assert_eq!(image.channel, Channel::Color);
        assert!(after.mesh.uv.current(&after.mesh));
        // Sample beside an interior vertex that exists only at the final level.
        let point = after
            .mesh
            .triangles
            .iter()
            .zip(&after.mesh.uv.corners)
            .find_map(|(t, uv)| {
                t.iter()
                    .zip(uv)
                    .find(|(i, p)| **i >= prefix && p.iter().all(|v| (0.2..0.8).contains(v)))
                    .map(|(_, p)| *p)
            })
            .unwrap();
        let x = (point[0] * 128.).floor() as usize;
        let y = ((1. - point[1]) * 128.).floor() as usize;
        let pixel = image.pixels.pixel(y * 128 + x);
        assert!(
            pixel[0] > 0.65 && pixel[2] < 0.35,
            "detailed red paint missing: {pixel:?}"
        );
        assert!(
            before
                .settings
                .lower
                .iter()
                .flat_map(|m| &m.materials)
                .all(|m| m.base_color == [0., 0., 1.])
        );
        for low in &after.settings.lower {
            assert!(low.uv.current(low));
            assert_eq!(low.uv.textures[0].id, image.id);
            assert_eq!(low.uv.textures[0].pixels, image.pixels);
        }
        let mut attributes = after.clone();
        attributes.mesh.uv = before.mesh.uv.clone();
        for (mesh, old) in attributes
            .settings
            .lower
            .iter_mut()
            .zip(&before.settings.lower)
        {
            mesh.uv = old.uv.clone();
        }
        attributes.scene = before.scene.clone();
        assert_eq!(
            attributes, before,
            "capture changes only UVs and image data"
        );
        assert_eq!(app.document.history_counts().0, history.0 + 1);
        app.document.undo();
        assert_eq!(app.document.geometry_snapshot(), before);
        app.document.redo();
        assert_eq!(app.document.geometry_snapshot(), after);
        let bytes = serde_json::to_vec(&app.document.project()).unwrap();
        let project: crate::sculpt::Project = serde_json::from_slice(&bytes).unwrap();
        project.validate().unwrap();
        let mut restored = crate::document::Document::default();
        restored
            .replace_project(project, "paint-roundtrip.clay")
            .unwrap();
        assert_eq!(restored.mesh().uv, after.mesh.uv);
        let mut switched = restored.geometry_snapshot();
        switched.set_level(1).unwrap();
        assert_eq!(switched.mesh.uv.textures[0].id, image.id);
        switched.set_level(4).unwrap();
        assert_eq!(
            switched.mesh, after.mesh,
            "down/up preserves detail and captured image"
        );
        let path = std::env::temp_dir().join(format!("paint-level-capture-{}.exr", image.id));
        crate::persistence::texture::save(&path, image).unwrap();
        let exported =
            crate::persistence::texture::load(path.to_str().unwrap(), Channel::Color).unwrap();
        assert_eq!(exported.pixels, image.pixels);
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn subdivision_paint_capture_rejects_cancelled_and_stale_results_atomically() {
        let (g, _) = painted_stack();
        assert!(prepare_capture(g.clone(), &|| true).is_err());
        let mut app = App::default();
        app.document.replace_geometry(g).unwrap();
        let before = app.document.geometry_snapshot();
        let history = app.document.history_counts();
        app.texture_command(TextureCommand::Capture(Channel::Color, 32, Precision::U16))
            .unwrap();
        app.texture_command(TextureCommand::Cancel).unwrap();
        app.finish_texture_exchange_for_test(&egui::Context::default());
        assert_eq!(app.document.geometry_snapshot(), before);
        assert_eq!(app.document.history_counts(), history);
        app.texture_command(TextureCommand::Capture(Channel::Color, 32, Precision::U16))
            .unwrap();
        let mut edited = app.document.geometry_snapshot();
        edited.mesh.vertices[0].1 += 0.01;
        app.document.replace_geometry(edited.clone()).unwrap();
        let counts = app.document.history_counts();
        app.finish_texture_exchange_for_test(&egui::Context::default());
        assert!(
            app.ui.status.contains("document changed"),
            "{}",
            app.ui.status
        );
        assert_eq!(app.document.geometry_snapshot(), edited);
        assert_eq!(app.document.history_counts(), counts);
    }
    #[test]
    fn subdivision_paint_capture_keeps_independent_layout_and_assignment() {
        let (mut g, _) = painted_stack();
        g.restore_texture_uvs(&|| false).unwrap();
        for t in &mut g.mesh.uv.corners {
            for p in t {
                p[0] = p[0] * 0.8 + 0.1;
            }
        }
        let other = Texture::new(
            Channel::Color,
            32,
            &Material::from_srgb([0., 1., 0.], 0.5, 0.),
        )
        .unwrap();
        g.settings.lower[0].uv.textures.push(other.clone());
        let lower = g.settings.lower.clone();
        let mut app = App::default();
        app.document.replace_geometry(g).unwrap();
        app.texture_command(TextureCommand::Capture(Channel::Color, 32, Precision::U16))
            .unwrap();
        app.finish_texture_exchange_for_test(&egui::Context::default());
        assert!(
            app.ui.status.starts_with("Texture capture complete."),
            "{}",
            app.ui.status
        );
        assert_eq!(app.document.mesh_settings().lower, lower);
        assert_ne!(app.document.mesh().uv.textures[0].id, other.id);
    }
    #[test]
    fn subdivision_paint_capture_does_not_restore_intentionally_removed_faces() {
        let (mut g, _) = painted_stack();
        g.restore_texture_uvs(&|| false).unwrap();
        g.mesh.uv.removed = vec![true; g.mesh.triangles.len()];
        assert_eq!(g.settings.texture_uv_level(&g.mesh), None);
        let mut app = App::default();
        app.document.replace_geometry(g).unwrap();
        let before = app.document.geometry_snapshot();
        let history = app.document.history_counts();
        app.texture_command(TextureCommand::Capture(Channel::Color, 32, Precision::U16))
            .unwrap();
        app.finish_texture_exchange_for_test(&egui::Context::default());
        assert!(!app.ui.status.starts_with("Texture capture complete."));
        assert_eq!(app.document.geometry_snapshot(), before);
        assert_eq!(app.document.history_counts(), history);
    }
    #[test]
    fn subdivision_image_to_vertex_paint_preserves_sources_channels_and_history() {
        let (mut g, _) = painted_stack();
        g.restore_texture_uvs(&|| false).unwrap();
        let mut image = Texture::new_with_precision(
            Channel::Color,
            32,
            &Material::default(),
            Precision::Float32,
        )
        .unwrap();
        for i in 0..32 * 32 {
            image.pixels.set_pixel(i, [0.8, 0.2, 0.1, 0.5]);
        }
        let roughness = Texture::new(Channel::Roughness, 32, &Material::default()).unwrap();
        g.mesh.uv.textures = vec![image.clone(), roughness.clone()];
        let mut app = App::default();
        app.document.replace_geometry(g).unwrap();
        app.texture_command(TextureCommand::Paint(Some(Channel::Color)))
            .unwrap();
        let before = app.document.geometry_snapshot();
        let history = app.document.history_counts();
        app.texture_command(TextureCommand::ApplyToVertices(Channel::Color))
            .unwrap();
        app.finish_texture_exchange_for_test(&egui::Context::default());
        assert!(
            app.ui
                .status
                .starts_with("Texture applied to vertex paint."),
            "{}",
            app.ui.status
        );
        let after = app.document.geometry_snapshot();
        for (old, new) in before.mesh.materials.iter().zip(&after.mesh.materials) {
            for c in 0..3 {
                assert!(
                    (new.base_color[c] - ([0.4, 0.1, 0.05][c] + old.base_color[c] * 0.5)).abs()
                        < 1e-6
                );
            }
            let mut expected = old.clone();
            expected.base_color = new.base_color;
            assert_eq!(*new, expected, "other material channels preserved");
        }
        assert_eq!(after.mesh.vertices, before.mesh.vertices);
        assert_eq!(after.mesh.triangles, before.mesh.triangles);
        assert_eq!(after.mesh.mask, before.mesh.mask);
        assert_eq!(after.mesh.uv.textures, vec![roughness]);
        assert_eq!(app.document.texture_asset(image.id), Some(&image));
        assert_eq!(app.document.texture_paint, None);
        assert_eq!(app.document.history_counts().0, history.0 + 1);
        app.document.undo();
        assert_eq!(app.document.geometry_snapshot(), before);
        app.document.redo();
        assert_eq!(app.document.geometry_snapshot(), after);
        let project: crate::sculpt::Project =
            serde_json::from_slice(&serde_json::to_vec(&app.document.project()).unwrap()).unwrap();
        project.validate().unwrap();
        let mut restored = crate::document::Document::default();
        restored
            .replace_project(project, "converted-vertices.clay")
            .unwrap();
        assert_eq!(restored.mesh().materials, after.mesh.materials);
        assert_eq!(restored.texture_asset(image.id), Some(&image));
        let mut switched = restored.geometry_snapshot();
        switched.set_level(1).unwrap();
        switched.set_level(4).unwrap();
        assert_eq!(
            switched.mesh, after.mesh,
            "reverse conversion survives down/up without image overlay"
        );
        app.texture_command(TextureCommand::ApplyToVertices(Channel::Color))
            .unwrap();
        app.finish_texture_exchange_for_test(&egui::Context::default());
        assert_eq!(
            app.document.geometry_snapshot(),
            after,
            "missing source rejects atomically"
        );
    }
    #[test]
    fn subdivision_image_to_vertices_cancel_and_stale_result_keep_original_project() {
        let (mut g, _) = painted_stack();
        g.restore_texture_uvs(&|| false).unwrap();
        g.mesh
            .uv
            .textures
            .push(Texture::new(Channel::Color, 32, &Material::default()).unwrap());
        let mut app = App::default();
        app.document.replace_geometry(g).unwrap();
        let before = app.document.geometry_snapshot();
        let history = app.document.history_counts();
        app.texture_command(TextureCommand::ApplyToVertices(Channel::Color))
            .unwrap();
        app.texture_command(TextureCommand::Cancel).unwrap();
        app.finish_texture_exchange_for_test(&egui::Context::default());
        assert_eq!(app.document.geometry_snapshot(), before);
        assert_eq!(app.document.history_counts(), history);
        app.texture_command(TextureCommand::ApplyToVertices(Channel::Color))
            .unwrap();
        let mut edited = app.document.geometry_snapshot();
        edited.mesh.vertices[0].2 += 0.01;
        app.document.replace_geometry(edited.clone()).unwrap();
        let history = app.document.history_counts();
        app.finish_texture_exchange_for_test(&egui::Context::default());
        assert!(
            app.ui.status.contains("document changed"),
            "{}",
            app.ui.status
        );
        assert_eq!(app.document.geometry_snapshot(), edited);
        assert_eq!(app.document.history_counts(), history);
    }
    #[test]
    #[ignore = "manual bounded level-4 sphere capture and image-to-vertex memory review"]
    fn subdivision_paint_dense_sphere_conversion_review() {
        let mut mesh = Mesh::starting_sphere();
        mesh.uv = mesh.unwrap_uv(true, 0.01, &|| false).unwrap();
        let mut g = Geometry::new(mesh);
        for _ in 0..3 {
            g.subdivide().unwrap();
        }
        assert_eq!(g.mesh.vertices.len(), 301058);
        let prefix = g.settings.lower.last().unwrap().vertices.len();
        g.mesh.materials = (0..g.mesh.vertices.len())
            .map(|i| {
                Material::from_srgb(
                    if i >= prefix && g.mesh.vertices[i].2 > 0.5 {
                        [1., 0., 0.]
                    } else {
                        [0., 0., 1.]
                    },
                    0.4,
                    0.,
                )
            })
            .collect();
        g.mesh.uv = UvMap::default();
        for low in g.settings.lower.iter_mut().skip(1) {
            low.uv = UvMap::default();
        }
        let before = g.clone();
        let start = std::time::Instant::now();
        let (mut source, layouts) = prepare_capture(g, &|| false).unwrap();
        let prepared_ms = start.elapsed().as_secs_f64() * 1000.;
        let textures = source
            .bake_texture_channels(
                &[Channel::Color],
                crate::sculpt::texture::bake::BakeOptions {
                    size: 256,
                    precision: Precision::Float32,
                    preserve_existing: false,
                    composite: false,
                },
                &|| false,
                &|_| {},
            )
            .unwrap();
        assert!((0..256 * 256).any(|i| textures[0].pixels.pixel(i)[0] > 0.8));
        source.uv.textures = textures;
        let materials = source
            .texture_to_vertex_materials(Channel::Color, &|| false)
            .unwrap();
        assert_eq!(materials.len(), 301058);
        assert!(materials.iter().any(|m| m.base_color[0] > 0.8));
        assert_eq!(source.vertices, before.mesh.vertices);
        assert_eq!(source.triangles, before.mesh.triangles);
        assert_eq!(source.materials, before.mesh.materials);
        assert_eq!(layouts.len(), 4);
        println!(
            "vertices={},triangles={},capture_size=256,prepare_ms={prepared_ms:.2},total_ms={:.2}",
            source.vertices.len(),
            source.triangles.len(),
            start.elapsed().as_secs_f64() * 1000.
        );
        if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
            for line in status.lines().filter(|line| line.starts_with("VmHWM:")) {
                println!("{line}");
            }
        }
    }
}

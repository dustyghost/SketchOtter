//! Read-only comparison of the actual source, target and decoded normal map.
//! This renderer is isolated from sculpt display buffers and authored textures.
use crate::sculpt::{
    Mesh, Vec3,
    detail_bake::normals::{NormalMap, NormalOrientation, Tangents},
};
use eframe::{
    egui,
    egui_wgpu::{self, wgpu},
};
use std::sync::{Arc, Mutex};
mod gpu;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
    tangent: [f32; 3],
    bitangent: [f32; 3],
    uv: [f32; 2],
}
fn xyz(v: Vec3) -> [f32; 3] {
    [v.0, v.1, v.2]
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct LineVertex {
    position: [f32; 3],
    color: [f32; 3],
}
pub(crate) struct Scene {
    source: Vec<Vertex>,
    bounds: Vec<LineVertex>,
    cage_radius: f32,
    target: Vec<Vertex>,
    displaced: Vec<Vertex>,
    pub refinement: u32,
    pub settings: crate::sculpt::detail_bake::displacement::Settings,
    heights: Vec<f32>,
    centre: Vec3,
    radius: f32,
    map: Arc<NormalMap>,
}
impl Scene {
    pub fn locate_uv(&self, uv: [f32; 2]) -> Vec<Vec3> {
        let mut positions = Vec::new();
        for t in self.target.as_chunks::<3>().0 {
            let a = t[0].uv;
            let b = t[1].uv;
            let c = t[2].uv;
            let det = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            if det.abs() < 1e-12 {
                continue;
            }
            let y = ((uv[0] - a[0]) * (c[1] - a[1]) - (uv[1] - a[1]) * (c[0] - a[0])) / det;
            let z = ((b[0] - a[0]) * (uv[1] - a[1]) - (b[1] - a[1]) * (uv[0] - a[0])) / det;
            let weights = [1. - y - z, y, z];
            if weights.iter().any(|&w| w < -1e-6) {
                continue;
            }
            let p = (0..3).fold(Vec3::default(), |p, k| {
                p + Vec3(t[k].position[0], t[k].position[1], t[k].position[2]) * weights[k]
            });
            if positions
                .iter()
                .all(|q: &Vec3| (*q - p).len() > self.radius * 1e-6)
            {
                positions.push(p);
            }
            if positions.len() == 32 {
                break;
            }
        }
        positions
    }
    #[cfg(test)]
    pub fn new(
        target: &Mesh,
        source: &Mesh,
        map: Arc<NormalMap>,
        cancel: &impl Fn() -> bool,
    ) -> Result<Self, String> {
        Self::with_settings(
            target,
            source,
            map,
            crate::sculpt::detail_bake::displacement::Settings::default(),
            cancel,
        )
    }
    pub fn with_settings(
        target: &Mesh,
        source: &Mesh,
        map: Arc<NormalMap>,
        settings: crate::sculpt::detail_bake::displacement::Settings,
        cancel: &impl Fn() -> bool,
    ) -> Result<Self, String> {
        source.validate()?;
        map.options.validate()?;
        let count = map.options.capture.size as usize * map.options.capture.size as usize;
        if map.pixels.len() != count
            || map.status.len() != count
            || map.padding_mask.len() != count
            || map.heights.len() != count
        {
            return Err("Invalid normal candidate dimensions".into());
        }
        if source.triangles.len() > 1_000_000 {
            return Err("3D review supports sources up to 1,000,000 triangles; the normal candidate can still be exported".into());
        }
        if cancel() {
            return Err("3D review cancelled".into());
        }
        let tangents = Tangents::new(target, cancel)?;
        if tangents.signature() != map.target_signature {
            return Err("3D review target differs from the baked reference".into());
        }
        let mut out = Self {
            bounds: Vec::new(),
            cage_radius: 1.,
            displaced: Vec::new(),
            refinement: 1,
            settings,
            heights: map
                .heights
                .iter()
                .map(|&h| settings.quantize(h))
                .collect::<Result<_, _>>()?,
            source: Vec::with_capacity(source.triangles.len() * 3),
            target: Vec::with_capacity(target.triangles.len() * 3),
            centre: Vec3::default(),
            radius: 1.,
            map,
        };
        let source_shading = (out.map.options.source_normals
            == crate::sculpt::detail_bake::normals::SourceNormals::Smooth)
            .then(|| source.surface_shading());
        for (face, triangle) in source.triangles.iter().enumerate() {
            if face.is_multiple_of(1024) && cancel() {
                return Err("3D review cancelled".into());
            }
            if !source.face_visible(face) {
                continue;
            }
            let [a, b, c] = triangle.map(|i| source.vertices[i]);
            let normal = (b - a).cross(c - a).norm();
            for (k, &i) in triangle.iter().enumerate() {
                let normal = source_shading
                    .as_ref()
                    .map_or(normal, |s| s.vertices[s.triangles[face][k]].1);
                out.source.push(Vertex {
                    position: xyz(source.vertices[i]),
                    normal: xyz(normal),
                    tangent: [0.; 3],
                    bitangent: [0.; 3],
                    uv: [-1.; 2],
                });
            }
        }
        for (face, triangle) in target.triangles.iter().enumerate() {
            if face.is_multiple_of(1024) && cancel() {
                return Err("3D review cancelled".into());
            }
            if !target.face_visible(face) {
                continue;
            }
            for (k, &i) in triangle.iter().enumerate() {
                let n = tangents.shading.vertices[tangents.shading.triangles[face][k]].1;
                let [x, y, z, sign] = tangents.corners[face][k];
                let t = Vec3(x, y, z);
                out.target.push(Vertex {
                    position: xyz(target.vertices[i]),
                    normal: xyz(n),
                    tangent: xyz(t),
                    bitangent: xyz(n.cross(t) * sign),
                    uv: if target.uv.mapped(face) {
                        target.uv.corners[face][k]
                    } else {
                        [-1.; 2]
                    },
                });
            }
        }
        let reference = crate::sculpt::detail_bake::displacement::Reconstruction::new(
            target, &out.map, settings, cancel,
        )?;
        out.refinement = reference.refinement;
        out.displaced = reference
            .vertices
            .into_iter()
            .map(|v| Vertex {
                position: xyz(v.position),
                normal: xyz(v.normal),
                tangent: [if v.valid { 1. } else { 0. }, 0., 0.],
                bitangent: [0.; 3],
                uv: v.uv,
            })
            .collect();
        if out.source.is_empty() || out.target.is_empty() {
            return Err("Show source and target faces for 3D comparison".into());
        }
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        for v in out.source.iter().chain(&out.target) {
            for k in 0..3 {
                lo[k] = lo[k].min(v.position[k]);
                hi[k] = hi[k].max(v.position[k]);
            }
        }
        out.centre = Vec3(
            (lo[0] + hi[0]) * 0.5,
            (lo[1] + hi[1]) * 0.5,
            (lo[2] + hi[2]) * 0.5,
        );
        out.radius = out
            .source
            .iter()
            .chain(&out.target)
            .map(|v| (Vec3(v.position[0], v.position[1], v.position[2]) - out.centre).len())
            .fold(0f32, f32::max)
            .max(1e-6);
        let directions = target.angle_weighted_normals();
        let mut edges = std::collections::HashSet::new();
        for (f, t) in target.triangles.iter().enumerate() {
            if f.is_multiple_of(1024) && cancel() {
                return Err("Bounds review cancelled".into());
            }
            if !target.face_visible(f) {
                continue;
            }
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                if !edges.insert((a.min(b), a.max(b))) {
                    continue;
                }
                for outer in [false, true] {
                    for i in [a, b] {
                        let p = target.vertices[i];
                        let direction = out
                            .map
                            .cage_positions
                            .as_ref()
                            .map_or(directions[i], |cage| (cage[i] - p).norm());
                        let point =
                            if outer {
                                out.map.cage_positions.as_ref().map_or(
                                    p + direction * out.map.options.capture.outward,
                                    |cage| cage[i],
                                )
                            } else {
                                p - direction * out.map.options.capture.inward
                            };
                        out.bounds.push(LineVertex {
                            position: xyz(point),
                            color: if outer {
                                [0.15, 0.75, 1.]
                            } else {
                                [1., 0.5, 0.1]
                            },
                        });
                    }
                }
            }
        }
        out.cage_radius = out
            .bounds
            .iter()
            .map(|v| (Vec3(v.position[0], v.position[1], v.position[2]) - out.centre).len())
            .fold(out.radius, f32::max);
        if cancel() {
            return Err("3D review cancelled".into());
        }
        Ok(out)
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Effect {
    #[default]
    Normal,
    Bump,
    Displacement,
}
impl Effect {
    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "Normal — shading detail",
            Self::Bump => "Height — bump shading",
            Self::Displacement => "Displacement — changes geometry",
        }
    }
}
#[derive(Clone, Copy)]
pub(crate) struct Camera {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub pan: [f32; 2],
    pub light: f32,
    pub coverage: bool,
    pub bounds: bool,
    pub effect: Effect,
    pub strength: f32,
    pub focus: Option<Vec3>,
    pub marker: Option<Vec3>,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            yaw: 0.4,
            pitch: 0.25,
            zoom: 1.,
            pan: [0.; 2],
            light: 0.7,
            coverage: false,
            bounds: false,
            effect: Effect::Normal,
            strength: 1.,
            focus: None,
            marker: None,
        }
    }
}
impl Camera {
    fn basis(self) -> [Vec3; 3] {
        let view = Vec3(
            self.yaw.sin() * self.pitch.cos(),
            self.pitch.sin(),
            self.yaw.cos() * self.pitch.cos(),
        );
        let right = Vec3(self.yaw.cos(), 0., -self.yaw.sin());
        [right, view.cross(right), view]
    }
}
#[derive(Default)]
pub(crate) struct Canvas {
    format: Option<wgpu::TextureFormat>,
    gpu: Arc<Mutex<Option<gpu::Gpu>>>,
}
impl Canvas {
    pub fn initialize(&mut self, format: wgpu::TextureFormat) {
        if self.format != Some(format) {
            self.clear();
        }
        self.format = Some(format);
    }
    pub fn clear(&self) {
        *self.gpu.lock().unwrap() = None;
    }
    pub fn show(&self, ui: &mut egui::Ui, scene: Arc<Scene>, camera: &mut Camera) {
        let Some(format) = self.format else {
            ui.label("3D review requires the desktop GPU renderer.");
            return;
        };
        ui.columns(3, |panes| {
            for (ui, label) in panes.iter_mut().zip([
                "Detailed source",
                "Target — unchanged",
                camera.effect.label(),
            ]) {
                ui.strong(label);
            }
        });
        let size = egui::vec2(
            ui.available_width().max(90.),
            ui.available_height().max(180.),
        );
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::drag());
        if response.dragged_by(egui::PointerButton::Primary) {
            let delta = ui.input(|i| i.pointer.delta());
            camera.yaw -= delta.x * 0.01;
            camera.pitch = (camera.pitch + delta.y * 0.01).clamp(-1.5, 1.5);
        }
        if response.dragged_by(egui::PointerButton::Secondary)
            || response.dragged_by(egui::PointerButton::Middle)
        {
            let delta = ui.input(|i| i.pointer.delta());
            camera.pan[0] += delta.x / (rect.width() / 3.);
            camera.pan[1] -= delta.y / rect.height();
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            camera.zoom = (camera.zoom * (scroll * 0.002).exp()).clamp(0.2, 6.);
        }
        ui.painter().add(egui_wgpu::Callback::new_paint_callback(
            rect,
            Callback {
                scene,
                camera: *camera,
                gpu: self.gpu.clone(),
                format,
                rect,
            },
        ));
    }
}
fn bounded_size(size: [u32; 2]) -> [u32; 2] {
    let size = [size[0].max(3), size[1].max(1)];
    let scale = (3072. / size[0] as f32).min(1536. / size[1] as f32).min(1.);
    [
        (size[0] as f32 * scale).round().max(3.) as u32,
        (size[1] as f32 * scale).round().max(1.) as u32,
    ]
}

struct Callback {
    scene: Arc<Scene>,
    camera: Camera,
    gpu: Arc<Mutex<Option<gpu::Gpu>>>,
    format: wgpu::TextureFormat,
    rect: egui::Rect,
}
impl egui_wgpu::CallbackTrait for Callback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: &egui_wgpu::ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        _: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let mut gpu = self.gpu.lock().unwrap();
        if gpu
            .as_ref()
            .is_none_or(|gpu| !Arc::ptr_eq(&gpu.scene, &self.scene))
        {
            *gpu = Some(gpu::Gpu::new(
                device,
                queue,
                self.format,
                self.scene.clone(),
            ));
        }
        let viewport = egui::PaintCallbackInfo {
            viewport: self.rect,
            clip_rect: self.rect,
            pixels_per_point: screen.pixels_per_point,
            screen_size_px: screen.size_in_pixels,
        }
        .viewport_in_pixels();
        let size = bounded_size([
            viewport.width_px.max(3) as u32,
            viewport.height_px.max(1) as u32,
        ]);
        gpu.as_mut()
            .unwrap()
            .render(device, queue, encoder, size, self.camera);
        Vec::new()
    }
    fn paint(
        &self,
        _: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        _: &egui_wgpu::CallbackResources,
    ) {
        if let Some(gpu) = self.gpu.lock().unwrap().as_ref() {
            gpu.paint(pass);
        }
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests;

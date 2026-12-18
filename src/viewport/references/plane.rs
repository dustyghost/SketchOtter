//! Fixed scene-space reference planes and inverse placement picking.
use crate::{camera::Camera, reference::PlanePlacement, sculpt::Vec3};
use eframe::egui::{self, Color32, Pos2, Rect, Vec2};

#[derive(Clone, Copy)]
pub(super) struct Projection {
    camera: Camera,
    viewport: Rect,
}
impl Projection {
    pub fn new(camera: Camera, viewport: Rect) -> Self {
        Self { camera, viewport }
    }

    pub fn opacity(self, layout: PlanePlacement) -> f32 {
        if self.camera.perspective && !layout.perspective {
            return 0.;
        }
        let normal = layout.view.basis().2;
        let facing = normal.dot(self.camera.basis().2);
        if self.camera.perspective && self.camera.eye_distance() * facing <= layout.depth {
            return 0.;
        }
        // Adjacent views gently crossfade around diagonals. Never draw the
        // back-facing image, even with the wider visibility range enabled.
        let (start, full) = if layout.extend_visibility {
            (0.05, 0.25)
        } else {
            (55_f32.to_radians().cos(), 35_f32.to_radians().cos())
        };
        let t = ((facing - start) / (full - start)).clamp(0., 1.);
        t * t * (3. - 2. * t)
    }

    fn project(self, p: Vec3) -> Option<Pos2> {
        let (right, up, toward_eye) = self.camera.basis();
        let eye = self.camera.eye_distance();
        if eye > 0. && eye - p.dot(toward_eye) < eye * 0.01 {
            // A plane crossing the eye is hidden instead of stretching a
            // clamped texture across the window. Move its depth back to recover.
            return None;
        }
        let scale = self.camera.scale_at(self.viewport.size(), p);
        let pos =
            self.viewport.center() + self.camera.pan + Vec2::new(p.dot(right), -p.dot(up)) * scale;
        pos.is_finite().then_some(pos)
    }

    pub fn hit(self, pos: Pos2, plane: PlanePlacement) -> Option<Vec2> {
        let (right, up, view) = self.camera.basis();
        let delta = (pos - self.viewport.center() - self.camera.pan)
            / self.camera.scale_at(self.viewport.size(), Vec3::default());
        let flat = right * delta.x - up * delta.y;
        let eye = self.camera.eye_distance();
        let (origin, ray) = if eye > 0. {
            let origin = view * eye;
            (origin, (flat - origin).norm())
        } else {
            (flat, view * -1.)
        };
        let (x, y, normal) = plane.view.basis();
        let facing = ray.dot(normal);
        if facing >= -1e-5 {
            return None;
        }
        let t = (plane.depth - origin.dot(normal)) / facing;
        if eye > 0. && t <= 0. {
            return None;
        }
        let p = origin + ray * t;
        let result = Vec2::new(p.dot(x), p.dot(y));
        result.is_finite().then_some(result)
    }

    fn point(self, plane: PlanePlacement, size: Vec2, uv: Vec2) -> Option<Pos2> {
        let xy = Vec2::new(uv.x - 0.5, 0.5 - uv.y) * size;
        let xy = rotate(xy, plane.degrees) + Vec2::from(plane.offset);
        let (x, y, normal) = plane.view.basis();
        self.project(x * xy.x + y * xy.y + normal * plane.depth)
    }

    pub fn alignment_origin(self, plane: PlanePlacement) -> Option<Pos2> {
        self.project(plane.view.basis().2 * plane.depth)
    }

    pub fn corners(self, plane: PlanePlacement, size: Vec2) -> Option<[Pos2; 4]> {
        Some([
            self.point(plane, size, Vec2::ZERO)?,
            self.point(plane, size, Vec2::X)?,
            self.point(plane, size, Vec2::splat(1.))?,
            self.point(plane, size, Vec2::Y)?,
        ])
    }

    pub fn mesh(
        self,
        layout: PlanePlacement,
        size: Vec2,
        texture: egui::TextureId,
        shade: Color32,
    ) -> Option<egui::Mesh> {
        let corners = self.corners(layout, size)?;
        let mut bounds = Rect::NOTHING;
        for p in corners {
            bounds.extend_with(p);
        }
        if !bounds.intersects(self.viewport) {
            return None;
        }
        // egui UVs are screen-linear. Subdivide in perspective to limit
        // distortion as the plane tilts; orthographic quads are exact.
        let spans: u32 = if self.camera.perspective { 16 } else { 1 };
        let mut mesh = egui::Mesh::with_texture(texture);
        for row in 0..=spans {
            for col in 0..=spans {
                let uv = Vec2::new(col as f32, row as f32) / spans as f32;
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: self.point(layout, size, uv)?,
                    uv: Pos2::new(
                        if layout.flip_x { 1. - uv.x } else { uv.x },
                        if layout.flip_y { 1. - uv.y } else { uv.y },
                    ),
                    color: shade,
                });
                if row < spans && col < spans {
                    let a = row * (spans + 1) + col;
                    let d = a + spans + 1;
                    mesh.add_triangle(a, a + 1, d + 1);
                    mesh.add_triangle(a, d + 1, d);
                }
            }
        }
        Some(mesh)
    }
}

pub(super) fn rotate(v: Vec2, degrees: f32) -> Vec2 {
    let (s, c) = degrees.to_radians().sin_cos();
    Vec2::new(v.x * c - v.y * s, v.x * s + v.y * c)
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    use crate::reference::PlaneView;

    #[test]
    fn reference_planes_follow_all_named_views_without_mirroring_opposites() {
        let rect = Rect::from_min_size(Pos2::new(15., 20.), Vec2::splat(800.));
        let half = std::f32::consts::FRAC_PI_2;
        for (index, (yaw, pitch)) in [
            (0., 0.),
            (2. * half, 0.),
            (-half, 0.),
            (half, 0.),
            (0., -half),
            (0., half),
        ]
        .into_iter()
        .enumerate()
        {
            let camera = Camera {
                yaw,
                pitch,
                ..Default::default()
            };
            for (i, view) in PlaneView::ALL.into_iter().enumerate() {
                let plane = PlanePlacement::new(view, [1, 1]);
                let projection = Projection::new(camera, rect);
                assert_eq!(projection.opacity(plane), if i == index { 1. } else { 0. });
                if i == index {
                    let [tl, tr, br, bl] = projection.corners(plane, Vec2::splat(2.)).unwrap();
                    assert!((tl.x - bl.x).abs() < 0.001);
                    assert!((tl.y - tr.y).abs() < 0.001);
                    assert!(tl.x < tr.x && tl.y < bl.y && bl.x < br.x);
                }
            }
        }
        let view = Projection::new(
            Camera {
                yaw: std::f32::consts::FRAC_PI_4,
                ..Default::default()
            },
            rect,
        );
        let front = view.opacity(PlanePlacement::new(PlaneView::Front, [1, 1]));
        let right = view.opacity(PlanePlacement::new(PlaneView::Right, [1, 1]));
        assert!(front > 0. && front < 1.);
        assert!((front - right).abs() < 1e-6);
        assert_eq!(
            view.opacity(PlanePlacement::new(PlaneView::Back, [1, 1])),
            0.
        );
    }

    #[test]
    fn reference_planes_recover_model_coordinates_across_camera_changes() {
        let rect = Rect::from_min_size(Pos2::new(20., 50.), Vec2::new(900., 600.));
        let mut layout = PlanePlacement::new(PlaneView::Front, [5, 3]);
        layout.offset = [0.17, 0.21];
        layout.depth = 0.33;
        layout.degrees = 57.;
        let size = Vec2::from(layout.size([5, 3]));
        let uv = Vec2::new(0.3, 0.15);
        let expected =
            Vec2::from(layout.offset) + rotate(Vec2::new(-0.2, 0.35) * size, layout.degrees);
        for perspective in [false, true] {
            let camera = Camera {
                perspective,
                roll: 0.65,
                pan: Vec2::new(133., -90.),
                yaw: 0.3,
                pitch: 0.2,
                zoom: 0.7,
                ..Default::default()
            };
            let camera =
                Camera::from_saved_view(camera.saved_view(rect.size()).unwrap(), rect.size() * 0.7)
                    .unwrap();
            let projection = Projection::new(camera, rect.scale_from_center(0.7));
            if perspective {
                assert_eq!(projection.opacity(layout), 0.);
                layout.perspective = true;
            }
            assert!(projection.opacity(layout) > 0.6);
            let projected = projection.point(layout, size, uv).unwrap();
            assert!((projection.hit(projected, layout).unwrap() - expected).length() < 1e-5);
        }
    }
}

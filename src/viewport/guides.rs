//! Surface symmetry guides, independent of sculpt edits and gesture handling.
use super::scene::Scene;
use crate::sculpt::{Mesh, Symmetry, Vec3};
use eframe::egui::{self, Color32};
pub(super) fn paint(
    scene: &Scene,
    painter: &egui::Painter,
    mesh: &Mesh,
    symmetry: &Symmetry,
    opacity: f32,
) {
    for guide in symmetry.guides() {
        let normal = guide.normal;
        let color = if guide.side.is_some() {
            Color32::from_rgb(255, 215, 115)
        } else if normal.0.abs() > 0.99999 {
            Color32::from_rgb(255, 120, 140)
        } else if normal.1.abs() > 0.99999 {
            Color32::from_rgb(135, 245, 160)
        } else if normal.2.abs() > 0.99999 {
            Color32::from_rgb(130, 190, 255)
        } else {
            Color32::from_rgb(255, 215, 115)
        };
        for &(face, _) in scene.active_faces() {
            let triangle = mesh.triangles[face].map(|i| mesh.vertices[i]);
            for segment in plane_segments(triangle, normal, symmetry.center) {
                let Some([a, b]) = clip_guide(segment, guide.side, symmetry.center) else {
                    continue;
                };
                let Some(line) = scene.clip_segment([a, b]) else {
                    continue;
                };
                painter.line_segment(
                    line,
                    egui::Stroke::new(3_f32, Color32::from_black_alpha((opacity * 150.) as u8)),
                );
                painter.line_segment(
                    line,
                    egui::Stroke::new(1.5_f32, color.gamma_multiply(opacity)),
                );
            }
        }
    }
}
/// The intersection of the mirror plane and the camera-facing drawing plane.
fn free_plane_segment(
    rect: egui::Rect,
    mut distance_at: impl FnMut(egui::Pos2) -> f32,
) -> Option<[egui::Pos2; 2]> {
    let corners = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ];
    let distances = corners.map(&mut distance_at);
    if distances.iter().all(|d| d.abs() < 1e-6) {
        return None; // Face-on to the mirror plane: there is no unique line.
    }
    let mut ends = Vec::with_capacity(2);
    for (i, j) in [(0, 1), (1, 2), (2, 3), (3, 0)] {
        let (a, b) = (distances[i], distances[j]);
        let candidate = if a.abs() < 1e-6 {
            Some(corners[i])
        } else if a.signum() != b.signum() && b.abs() >= 1e-6 {
            Some(corners[i] + (corners[j] - corners[i]) * (a / (a - b)))
        } else {
            None
        };
        if let Some(p) = candidate
            && !ends.iter().any(|q| p.distance(*q) < 0.1)
        {
            ends.push(p);
        }
    }
    (ends.len() == 2).then(|| [ends[0], ends[1]])
}

pub(super) fn paint_free_planes(
    scene: &Scene,
    painter: &egui::Painter,
    symmetry: &Symmetry,
    anchor: Vec3,
    opacity: f32,
) {
    if !symmetry.enabled || symmetry.radial {
        return;
    }
    for (i, (axis, colour)) in crate::sculpt::Axis::ALL
        .into_iter()
        .zip([
            Color32::from_rgb(255, 120, 140),
            Color32::from_rgb(135, 245, 160),
            Color32::from_rgb(130, 190, 255),
        ])
        .enumerate()
    {
        if symmetry.mirror[i]
            && let Some(line) = free_plane_segment(scene.rect.shrink(5.), |p| {
                (scene.at_depth(p, anchor) - symmetry.center).dot(axis.vector())
            })
        {
            painter.line_segment(
                line,
                egui::Stroke::new(3_f32, Color32::from_black_alpha((opacity * 205.) as u8)),
            );
            painter.line_segment(
                line,
                egui::Stroke::new(1.5_f32, colour.gamma_multiply(opacity)),
            );
        }
    }
}

fn clip_guide(mut segment: [Vec3; 2], side: Option<Vec3>, center: Vec3) -> Option<[Vec3; 2]> {
    let Some(side) = side else {
        return Some(segment);
    };
    let a = (segment[0] - center).dot(side);
    let b = (segment[1] - center).dot(side);
    if a < -1e-6 && b < -1e-6 {
        return None;
    }
    if a < -1e-6 || b < -1e-6 {
        let intersection = segment[0] + (segment[1] - segment[0]) * (a / (a - b));
        if a < -1e-6 {
            segment[0] = intersection;
        } else {
            segment[1] = intersection;
        }
    }
    Some(segment)
}

/// Triangle/plane intersection, including vertices and edges exactly on the plane.
fn plane_segments(triangle: [Vec3; 3], normal: Vec3, center: Vec3) -> Vec<[Vec3; 2]> {
    const EPS: f32 = 1e-6;
    let distances = triangle.map(|v| (v - center).dot(normal));
    if distances.iter().all(|d| d.abs() < EPS) {
        return vec![
            [triangle[0], triangle[1]],
            [triangle[1], triangle[2]],
            [triangle[2], triangle[0]],
        ];
    }
    let mut points = Vec::new();
    for (i, j) in [(0, 1), (1, 2), (2, 0)] {
        let (a, b) = (distances[i], distances[j]);
        if a.abs() < EPS {
            points.push(triangle[i]);
        }
        if a * b < 0. {
            points.push(triangle[i] + (triangle[j] - triangle[i]) * (a / (a - b)));
        }
    }
    let mut unique: Vec<Vec3> = Vec::new();
    for point in points {
        if !unique.iter().any(|p| (*p - point).len() < EPS) {
            unique.push(point);
        }
    }
    if unique.len() >= 2 {
        vec![[unique[0], unique[1]]]
    } else {
        vec![]
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    #[test]
    fn free_mirror_plane_clips_at_edges_and_ignores_face_on_planes() {
        let rect = egui::Rect::from_min_max(egui::pos2(10., 20.), egui::pos2(110., 80.));
        let p = free_plane_segment(rect, |p| p.x - 82.).unwrap();
        assert_eq!(p, [egui::pos2(82., 20.), egui::pos2(82., 80.)]);
        assert!(free_plane_segment(rect, |_| 0.).is_none());
        assert!(free_plane_segment(rect, |p| p.x - 900.).is_none());
    }

    #[test]
    fn radial_boundaries_are_clipped_to_one_side_of_the_axis() {
        let segment = [Vec3(-1., 0., 0.), Vec3(1., 0., 0.)];
        let clipped = clip_guide(segment, Some(Vec3(1., 0., 0.)), Vec3::default()).unwrap();
        assert_eq!(clipped, [Vec3::default(), Vec3(1., 0., 0.)]);
        assert!(clip_guide(segment, Some(Vec3(1., 0., 0.)), Vec3(2., 0., 0.)).is_none());
    }
    #[test]
    fn guides_intersect_the_surface_and_handle_vertices_on_the_plane() {
        let normal = Vec3(1., 0., 0.);
        let segments = plane_segments(
            [Vec3(-1., 0., 1.), Vec3(1., 0., 1.), Vec3(1., 1., 1.)],
            normal,
            Vec3::default(),
        );
        assert_eq!(segments.len(), 1);
        for point in segments[0] {
            assert_eq!(point.0, 0.);
            assert_eq!(point.2, 1.);
        }
        let on_edge = plane_segments(
            [Vec3(0., 0., 1.), Vec3(0., 1., 1.), Vec3(1., 1., 1.)],
            normal,
            Vec3::default(),
        );
        assert_eq!(on_edge, vec![[Vec3(0., 0., 1.), Vec3(0., 1., 1.)]]);
        assert!(
            plane_segments(
                [Vec3(1., 0., 0.), Vec3(2., 0., 0.), Vec3(1., 1., 0.)],
                normal,
                Vec3::default()
            )
            .is_empty()
        );
    }
}

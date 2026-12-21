//! Fitted deformation frames and editable modifiers.
mod modifier;
use super::{Axis, Mesh, Vec3};
pub(crate) use modifier::*;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Cage {
    #[serde(default)]
    pub rotation: Vec3,
    pub low: Vec3,
    pub high: Vec3,
}

#[derive(Clone, Copy)]
pub(crate) enum Preview {
    New(Tool),
    Resume(Tool),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Adjustment {
    Pull(usize, Vec3),
    Bend(Axis, f32),
    Twist(Axis, f32),
}

impl Cage {
    pub fn fit(mesh: &Mesh) -> Option<Self> {
        Self::fit_positions(&mesh.vertices)
    }
    pub fn fit_positions(vertices: &[Vec3]) -> Option<Self> {
        let &first = vertices.first()?;
        let (mut low, mut high) = (first, first);
        for &p in vertices {
            low = Vec3(low.0.min(p.0), low.1.min(p.1), low.2.min(p.2));
            high = Vec3(high.0.max(p.0), high.1.max(p.1), high.2.max(p.2));
        }
        // Leave a usable frame around planes and lines as well as solids.
        let span = high - low;
        let pad = span.0.max(span.1).max(span.2).max(1e-4) * 0.035;

        let extend = |s: f32| if s == 0. { pad } else { 0. };
        let margin = Vec3(extend(span.0), extend(span.1), extend(span.2));
        Some(Self {
            rotation: Vec3::default(),
            low: low - margin,
            high: high + margin,
        })
    }

    pub fn vector(self, v: Vec3) -> Vec3 {
        if self.rotation == Vec3::default() {
            return v;
        }
        super::instances::rotate(v, self.rotation)
    }
    pub fn local_vector(self, mut v: Vec3) -> Vec3 {
        let Vec3(x, y, z) = self.rotation;
        for (a, d) in [(Axis::Z, z), (Axis::Y, y), (Axis::X, x)] {
            if d != 0. {
                v = a.rotate(v, -d.to_radians());
            }
        }
        v
    }
    pub fn world(self, p: Vec3) -> Vec3 {
        if self.rotation == Vec3::default() {
            return p;
        }
        let center = (self.low + self.high) * 0.5;
        center + self.vector(p - center)
    }
    pub fn corner(self, index: usize) -> Vec3 {
        let coord = |axis, lo, hi| {
            if index & (1usize << axis) == 0usize {
                lo
            } else {
                hi
            }
        };
        self.world(Vec3(
            coord(0, self.low.0, self.high.0),
            coord(1, self.low.1, self.high.1),
            coord(2, self.low.2, self.high.2),
        ))
    }

    #[cfg(all(test, not(feature = "focused-retopology")))]
    pub fn point(self, p: Vec3, edit: Adjustment) -> Vec3 {
        Modifier::quick(self, edit, false).point(p)
    }
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;
    #[test]
    fn cage_rotation_turns_axes_about_the_center_and_keeps_pull_in_view_space() {
        let mut c = Cage::fit_positions(&[Vec3(1., 2., 3.), Vec3(3., 4., 5.)]).unwrap();
        let legacy: Cage = serde_json::from_str(r#"{"low":[1,2,3],"high":[3,4,5]}"#).unwrap();
        assert_eq!(legacy, c);
        c.rotation = Vec3(0., 0., 90.);
        assert!((c.corner(7) - Vec3(1., 4., 5.)).len() < 1e-5);
        let p = Vec3(1., 4., 4.);
        let mut m = Modifier::new(c, Axis::Y, false);
        assert_eq!(m.point(p), p);
        m.tool = Tool::Taper;
        m.amount = 50.;
        assert!((m.point(p) - Vec3(1., 4.5, 4.)).len() < 1e-5);
        c.rotation = Vec3(-23., 48., 31.);
        let d = Vec3(0.1, -0.2, 0.05);
        let p = c.corner(7);
        assert!((c.point(p, Adjustment::Pull(7, d)) - p - d).len() < 1e-5);
        let mut invalid = Modifier::new(c, Axis::X, false);
        invalid.cage.rotation.2 = f32::NAN;
        assert!(!invalid.valid());
    }

    #[test]
    fn cage_axial_deformations_anchor_the_base_and_progress_with_height() {
        let cage = Cage {
            rotation: Vec3::default(),
            low: Vec3(-1., 0., -1.),
            high: Vec3(1., 2., 1.),
        };
        let angle = std::f32::consts::FRAC_PI_2;
        for height in [0., 1., 2.] {
            let p = Vec3(1., height, 0.);
            let turned = cage.point(p, Adjustment::Twist(Axis::Y, angle));
            let expected = Vec3(
                (angle * height / 2.).cos(),
                height,
                -(angle * height / 2.).sin(),
            );
            assert!((turned - expected).len() < 1e-6);
        }
        let edit = Adjustment::Bend(Axis::Y, angle);
        assert_eq!(cage.point(Vec3(0.5, 0., 0.), edit), Vec3(0.5, 0., 0.));
        let radius = 2. / angle;
        assert!((cage.point(Vec3(0., 2., 0.), edit) - Vec3(radius, radius, 0.)).len() < 1e-5);
        let pull = Adjustment::Pull(7, Vec3(0.5, 0., 0.));
        for i in 0..7 {
            assert_eq!(cage.point(cage.corner(i), pull), cage.corner(i));
        }
        assert_eq!(
            cage.point(cage.corner(7), pull),
            cage.corner(7) + Vec3(0.5, 0., 0.)
        );
    }
}

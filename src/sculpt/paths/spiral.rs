//! Ordinary free-path control points for circular and tapered helices.
use super::{PathPoint, Vec3};

pub(crate) const MIN_TURNS: f32 = 0.25;
pub(crate) const MAX_TURNS: f32 = 12.;
pub(crate) const MIN_RADIUS: f32 = 0.001;
pub(crate) const MAX_DISTANCE: f32 = 1000.;
const POINTS_PER_TURN: f32 = 16.;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(crate) enum Axis {
    X,
    Y,
    #[default]
    Z,
}

impl Axis {
    fn frame(self) -> (Vec3, Vec3, Vec3) {
        let x = Vec3(1., 0., 0.);
        let y = Vec3(0., 1., 0.);
        let z = Vec3(0., 0., 1.);
        match self {
            Self::X => (y, z, x),
            Self::Y => (z, x, y),
            Self::Z => (x, y, z),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Spiral {
    pub axis: Axis,
    pub turns: f32,
    pub start_radius: f32,
    pub end_radius: f32,
    pub height: f32,
    pub clockwise: bool,
}

impl Spiral {
    pub fn for_extent(extent: f32) -> Self {
        Self {
            axis: Axis::default(),
            turns: 2.,
            start_radius: (extent * 0.25).clamp(MIN_RADIUS, MAX_DISTANCE * 0.5),
            end_radius: (extent * 0.65).clamp(MIN_RADIUS * 2., MAX_DISTANCE),
            height: 0.,
            clockwise: false,
        }
    }

    /// Height runs along the signed axis from the first point to the last.
    pub fn points(self, centre: Vec3) -> Result<Vec<PathPoint>, &'static str> {
        if !(MIN_TURNS..=MAX_TURNS).contains(&self.turns)
            || !(MIN_RADIUS..=MAX_DISTANCE).contains(&self.start_radius)
            || !(MIN_RADIUS..=MAX_DISTANCE).contains(&self.end_radius)
            || !(-MAX_DISTANCE..=MAX_DISTANCE).contains(&self.height)
            || centre.len() + self.start_radius.max(self.end_radius) + self.height.abs() > 1e6
            || ![centre.0, centre.1, centre.2].iter().all(|v| v.is_finite())
        {
            return Err("Use finite spiral settings within the displayed ranges.");
        }
        if self.turns >= 1.
            && self.height.abs() < 1e-6
            && (self.start_radius - self.end_radius).abs() < 1e-6
        {
            return Err("Change a radius or the height so complete turns do not overlap.");
        }
        let (u, v, axis) = self.axis.frame();
        let intervals = (self.turns * POINTS_PER_TURN).ceil() as usize;
        let angle = std::f32::consts::TAU * self.turns * if self.clockwise { -1. } else { 1. };
        Ok((0..=intervals)
            .map(|index| {
                let t = index as f32 / intervals as f32;
                let (sin, cos) = (angle * t).sin_cos();
                let radial = u * cos + v * sin;
                let radius = self.start_radius * (1. - t) + self.end_radius * t;
                PathPoint {
                    position: centre + radial * radius + axis * (self.height * t),
                    normal: radial,
                }
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spiral_points_support_all_axes_flat_and_signed_helix_height() {
        let centre = Vec3(2., 3., 4.);
        for axis in [Axis::X, Axis::Y, Axis::Z] {
            let (u, _, normal) = axis.frame();
            for height in [-2., 0., 2.] {
                let spiral = Spiral {
                    axis,
                    height,
                    ..Spiral::for_extent(2.)
                };
                let points = spiral.points(centre).unwrap();
                assert!((points[0].position - centre - u * spiral.start_radius).len() < 1e-5);
                let end = points.last().unwrap().position - centre;
                assert!((end.dot(normal) - height).abs() < 1e-5);
                assert!((end - normal * height - u * spiral.end_radius).len() < 1e-5);
                assert!(points.windows(2).all(|pair| pair[0] != pair[1]));
            }
        }
    }

    #[test]
    fn spiral_points_bound_density_and_reverse_winding() {
        let centre = Vec3::default();
        let base = Spiral {
            turns: MAX_TURNS,
            axis: Axis::Z,
            ..Spiral::for_extent(1.)
        };
        let positive = base.points(centre).unwrap();
        let negative = Spiral {
            clockwise: true,
            ..base
        }
        .points(centre)
        .unwrap();
        assert_eq!(positive.len(), 193);
        assert_eq!(positive[0], negative[0]);
        assert!(positive[1].position.1 > 0. && negative[1].position.1 < 0.);
        assert!(
            Spiral {
                turns: f32::NAN,
                ..base
            }
            .points(centre)
            .is_err()
        );
        assert!(
            Spiral {
                end_radius: base.start_radius,
                ..base
            }
            .points(centre)
            .is_err()
        );
    }
}

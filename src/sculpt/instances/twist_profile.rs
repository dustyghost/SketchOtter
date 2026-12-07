//! Rotation sampled by distance along a path assembly's transported frame.
use serde::{Deserialize, Serialize};

pub const MAX_TWIST_POINTS: usize = 4096;
pub const MAX_TWIST_DEGREES: f32 = 3600.;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TwistPoint {
    pub position: f32,
    pub degrees: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TwistProfile {
    pub smooth: bool,
    pub points: Vec<TwistPoint>,
}

const NEUTRAL: [TwistPoint; 2] = [
    TwistPoint {
        position: 0.,
        degrees: 0.,
    },
    TwistPoint {
        position: 1.,
        degrees: 0.,
    },
];

impl Default for TwistProfile {
    fn default() -> Self {
        Self {
            smooth: true,
            points: NEUTRAL.to_vec(),
        }
    }
}

impl TwistProfile {
    pub(super) fn is_default(&self) -> bool {
        self.smooth && self.points == NEUTRAL
    }

    pub fn validate(&self) -> Result<(), String> {
        if !(2..=MAX_TWIST_POINTS).contains(&self.points.len())
            || self.points.first().is_none_or(|p| p.position != 0.)
            || self.points.last().is_none_or(|p| p.position != 1.)
            || self.points.iter().any(|p| {
                !(0. ..=1.).contains(&p.position)
                    || !(-MAX_TWIST_DEGREES..=MAX_TWIST_DEGREES).contains(&p.degrees)
            })
            || self
                .points
                .windows(2)
                .any(|p| p[1].position <= p[0].position)
        {
            return Err(
                "Rotation needs 2–4096 ordered points from 0% to 100%, between −3600° and 3600°."
                    .into(),
            );
        }
        Ok(())
    }

    /// Closed loops finish with the starting orientation while keeping the
    /// requested whole turns. Call after validation, including for chart endpoints.
    pub fn end_degrees(&self, closed: bool) -> f32 {
        let end = self.points[self.points.len() - 1].degrees;
        if closed {
            let start = self.points[0].degrees;
            start + ((end - start) / 360.).round() * 360.
        } else {
            end
        }
    }

    /// Sample validated keys; preserve unwrapped angles so deliberate full
    /// turns interpolate normally rather than choosing a shortest arc.
    pub fn at(&self, position: f32, closed: bool) -> f32 {
        if self.points == NEUTRAL {
            return 0.;
        }
        let t = if closed {
            position.rem_euclid(1.)
        } else {
            position.clamp(0., 1.)
        };
        let i = self
            .points
            .partition_point(|p| p.position < t)
            .clamp(1, self.points.len() - 1);
        let (a, b) = (self.points[i - 1], self.points[i]);
        let end = if i + 1 == self.points.len() {
            self.end_degrees(closed)
        } else {
            b.degrees
        };
        let f = (t - a.position) / (b.position - a.position);
        let f = if self.smooth {
            f * f * (3. - 2. * f)
        } else {
            f
        };
        a.degrees * (1. - f) + end * f
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(smooth: bool) -> TwistProfile {
        TwistProfile {
            smooth,
            points: [(0., 30.), (0.5, 90.), (1., 400.)]
                .map(|(position, degrees)| TwistPoint { position, degrees })
                .to_vec(),
        }
    }

    #[test]
    fn twist_profile_interpolates_unwrapped_angles_and_aligns_the_closed_seam() {
        let linear = profile(false);
        linear.validate().unwrap();
        assert_eq!(linear.at(-1., false), 30.);
        assert_eq!(linear.at(0.25, false), 60.);
        assert_eq!(linear.at(0.75, false), 245.);
        assert_eq!(linear.at(1., false), 400.);
        assert_eq!(linear.end_degrees(false), 400.);
        assert_eq!(linear.end_degrees(true), 390.);
        assert_eq!(linear.at(0., true), linear.at(1., true));
        assert_eq!(linear.at(0.75, true), 240.);
        assert!((linear.at(-1e-5, true).rem_euclid(360.) - 30.).abs() < 0.01);
        let smooth = profile(true);
        assert_eq!(smooth.at(0.125, false), 39.375);
        assert!((smooth.at(-0.0001, true).rem_euclid(360.) - 30.).abs() < 0.001);
    }

    #[test]
    fn twist_profile_validates_all_points_and_defaults_to_no_rotation() {
        let neutral = TwistProfile::default();
        assert!(neutral.is_default());
        neutral.validate().unwrap();
        for t in [-1., 0., 0.25, 0.5, 1., 2.] {
            assert_eq!(neutral.at(t, false), 0.);
            assert_eq!(neutral.at(t, true), 0.);
        }
        for degrees in [f32::NAN, f32::INFINITY, MAX_TWIST_DEGREES + 1.] {
            let mut invalid = profile(true);
            invalid.points[1].degrees = degrees;
            assert!(invalid.validate().is_err());
        }
        for position in [0., 1., f32::NAN, f32::INFINITY] {
            let mut invalid = profile(true);
            invalid.points[1].position = position;
            assert!(invalid.validate().is_err());
        }
        let mut invalid = profile(true);
        invalid.points.clear();
        assert!(invalid.validate().is_err());
    }
}

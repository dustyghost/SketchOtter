//! The Tube brush is an ordinary welded path assembly with a built-in source.
use super::*;
use crate::sculpt::paths::PathSample;
use crate::sculpt::{Primitive, PrimitiveKind};

pub(crate) const SOURCE_NAME: &str = "Tube brush · round section";
pub(crate) const DEFAULT_RADIUS: f32 = 0.08;
pub(crate) const MIN_RADIUS: f32 = 0.001;
pub(crate) const MAX_RADIUS: f32 = 10.0;

pub(crate) fn source_unassigned() -> Result<Asset, String> {
    let primitive = Primitive {
        segments: 20,
        divisions: [1, 96, 1],
        ..Primitive::for_kind(PrimitiveKind::Cylinder)
    };
    Ok(Asset {
        id: 0,
        name: SOURCE_NAME.into(),
        mesh: Arc::new(primitive.mesh()?),
        capture_angles: default_capture_angles(),
        pivot: Vec3::default(),
        forward: 1,
        up: 2,
        options: ObjectOptions::default(),
    })
}

pub(crate) fn recipe(path: u64, asset: u64, radius: f32, thickness: Thickness) -> PathAssembly {
    PathAssembly {
        regions: None,
        path,
        start: None,
        middle: Piece {
            source: Source::Asset(asset),
            pivot: Vec3::default(),
            forward: 1,
            up: 2,
        },
        end: None,
        count: 1,
        spacing: 1.,
        fit_count: true,
        twist: 0.,
        scale: radius,
        bend: true,
        fit_sections: true,
        join: JoinMode::Weld,
        join_distance: 0.0001,
        thickness,
    }
}

pub(crate) fn check_bends(path: &SurfacePath, recipe: &PathAssembly) -> Result<(), String> {
    let length: f32 = path
        .dense_curve()
        .windows(2)
        .map(|p| (p[1].position - p[0].position).len())
        .sum();
    if !length.is_finite() || length < 1e-4 {
        return Err("Draw a longer curve for the tube".into());
    }
    let mut samples = path.sample(length / 192.)?;
    // The path sampler reports the tangent of the current polyline segment.
    // Compare over roughly two output rings rather than across one tiny sample:
    // a chord boundary isn't a kink in the actual meshed tube.
    const WINDOW: usize = 4;
    if path.closed {
        for i in 0..WINDOW.min(samples.len()) {
            let first = samples[i];
            samples.push(PathSample {
                distance: length + first.distance,
                ..first
            });
        }
    }
    for window in samples.windows(WINDOW + 1) {
        let [a, b] = [window[0], window[WINDOW]];
        let span = b.distance - a.distance;
        if span <= 1e-6 {
            continue;
        }
        let turn = (b.tangent - a.tangent).len();
        let radius = recipe.scale
            * recipe
                .thickness
                .at((a.distance + b.distance) / (2. * length), path.closed);
        if radius * turn > span * 0.9 {
            return Err(
                "This bend is too tight for the tube: reduce its radius or smooth the curve".into(),
            );
        }
    }
    Ok(())
}

//! The Tube brush is an ordinary welded path assembly with a built-in source.
use super::*;
use crate::sculpt::Symmetry;
use crate::sculpt::paths::{PathMode, PathPoint, PathSample};
use crate::sculpt::{Alpha, Primitive, PrimitiveKind};
mod freehand;
pub(crate) use freehand::{FreehandDetail, prepare_freehand, simplify_surface};
mod silhouette;
pub(crate) use silhouette::ContourMode;

use std::sync::OnceLock;

pub(crate) const DEFAULT_RADIUS: f32 = 0.08;
pub(crate) const MIN_RADIUS: f32 = 0.001;
pub(crate) const MAX_RADIUS: f32 = 10.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Profile {
    #[default]
    Round,
    Oval,
    RoundedSquare,
    Triangle,
}

impl Profile {
    pub(crate) const ALL: [Self; 4] =
        [Self::Round, Self::Oval, Self::RoundedSquare, Self::Triangle];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Round => "Round",
            Self::Oval => "Oval",
            Self::RoundedSquare => "Rounded square",
            Self::Triangle => "Triangle",
        }
    }

    fn source_name(self) -> &'static str {
        match self {
            // Retain the existing built-in asset for older projects.
            Self::Round => "Tube brush · round section",
            Self::Oval => "Tube brush · oval section",
            Self::RoundedSquare => "Tube brush · rounded square section",
            Self::Triangle => "Tube brush · triangle section",
        }
    }

    pub(crate) fn from_source_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|profile| name == profile.source_name())
    }
}

const ALPHA_SOURCE_PREFIX: &str = "Tube brush · alpha: ";

pub(crate) fn is_source_name(name: &str) -> bool {
    Profile::from_source_name(name).is_some() || name.starts_with(ALPHA_SOURCE_PREFIX)
}

pub(crate) fn alpha_label(name: &str) -> Option<&str> {
    name.strip_prefix(ALPHA_SOURCE_PREFIX)
}

#[derive(Clone, Debug)]
pub(crate) enum ProfileSource {
    Preset(Profile),
    Alpha(Arc<Asset>),
}

impl Default for ProfileSource {
    fn default() -> Self {
        Profile::Round.into()
    }
}

impl From<Profile> for ProfileSource {
    fn from(profile: Profile) -> Self {
        Self::Preset(profile)
    }
}

impl PartialEq for ProfileSource {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Preset(a), Self::Preset(b)) => a == b,
            // Imported source assets are immutable and shared by draft/cache.
            (Self::Alpha(a), Self::Alpha(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl ProfileSource {
    pub(crate) fn label(&self) -> &str {
        match self {
            Self::Preset(profile) => profile.label(),
            Self::Alpha(asset) => alpha_label(&asset.name).unwrap_or("Alpha silhouette"),
        }
    }

    pub(crate) fn asset(&self) -> Result<Asset, String> {
        match self {
            Self::Preset(profile) => source_unassigned(*profile),
            Self::Alpha(asset) => Ok((**asset).clone()),
        }
    }
}

pub(crate) fn alpha_source(name: &str, alpha: &Alpha) -> Result<ProfileSource, String> {
    alpha_source_with_cutoff(name, alpha, 0.5, ContourMode::Strict)
}

pub(crate) fn alpha_source_with_cutoff(
    name: &str,
    alpha: &Alpha,
    cutoff: f32,
    mode: ContourMode,
) -> Result<ProfileSource, String> {
    let clean: String = name.chars().filter(|c| !c.is_control()).take(45).collect();
    let title = if clean.trim().is_empty() {
        "Silhouette"
    } else {
        clean.trim()
    };
    let mut source_name = ALPHA_SOURCE_PREFIX.to_owned();
    // Asset names are limited in bytes, including multibyte filename stems.
    for ch in title.chars() {
        if source_name.len() + ch.len_utf8() > 128 {
            break;
        }
        source_name.push(ch);
    }
    let mesh = Arc::new(silhouette::section(alpha, cutoff, mode)?);
    Ok(ProfileSource::Alpha(Arc::new(make_asset(
        source_name,
        mesh,
    ))))
}

pub(crate) fn source_unassigned(profile: Profile) -> Result<Asset, String> {
    static SHAPES: [OnceLock<Result<Arc<Mesh>, String>>; Profile::ALL.len()] =
        [const { OnceLock::new() }; Profile::ALL.len()];
    let mesh = SHAPES[profile as usize]
        .get_or_init(|| section_mesh(profile).map(Arc::new))
        .clone()?;
    Ok(make_asset(profile.source_name().into(), mesh))
}

fn make_asset(name: String, mesh: Arc<Mesh>) -> Asset {
    Asset {
        id: 0,
        name,
        mesh,
        capture_angles: default_capture_angles(),
        pivot: Vec3::default(),
        forward: 1,
        up: 2,
        options: ObjectOptions::default(),
    }
}

fn section_mesh(profile: Profile) -> Result<Mesh, String> {
    let primitive = Primitive {
        segments: match profile {
            // Keep the exact original Round mesh for existing assets.
            Profile::Round => 20,
            Profile::Oval | Profile::RoundedSquare => 32,
            Profile::Triangle => 3,
        },
        divisions: [1, 96, 1],
        ..Primitive::for_kind(PrimitiveKind::Cylinder)
    };
    let mut mesh = primitive.mesh()?;
    for point in &mut mesh.vertices {
        let Vec3(x, y, z) = *point;
        *point = match profile {
            Profile::Round => *point,
            Profile::Oval => Vec3(x, y, z * 0.58),
            Profile::RoundedSquare => {
                // An n=4 superellipse, scaled to keep its diagonal radius
                // at one. The bend checks can use the same outer envelope.
                let radial = (x.powi(4) + z.powi(4)).sqrt().sqrt();
                if radial > 1e-6 {
                    let scale = std::f32::consts::FRAC_1_SQRT_2.sqrt() / radial;
                    Vec3(x * scale, y, z * scale)
                } else {
                    *point
                }
            }
            // The tip points along the placed path's up axis.
            Profile::Triangle => Vec3(-z, y, x),
        };
    }
    if profile == Profile::Triangle {
        // Crisp longitudinal corners without splitting the welded shell.
        mesh.creases = mesh
            .polygon_edges()
            .into_iter()
            .filter(|&[a, b]| {
                let Vec3(x, _, z) = mesh.vertices[a];
                let Vec3(v, _, w) = mesh.vertices[b];
                x == v && z == w
            })
            .collect();
    }
    mesh.validate_closed()?;
    Ok(mesh)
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
        twist_profile: Default::default(),
        reflected_section: false,
        tube_mirror: None,
        tube_ends: Default::default(),
        scale: radius,
        bend: true,
        fit_sections: true,
        join: JoinMode::Weld,
        join_distance: 0.0001,
        thickness,
    }
}

pub(crate) fn mirror_eligible(
    path: &SurfacePath,
    profile: &ProfileSource,
    symmetry: &Symmetry,
) -> bool {
    symmetry.enabled
        && !symmetry.radial
        && symmetry.mirror.iter().any(|&axis| axis)
        && path.id == 0
        && path.mode == PathMode::Free
        && !path.closed
        && path.ring_orientation.is_none()
        && *profile == Profile::Round.into()
}

/// Group identity is independent of names and survives deletion of the first member.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Mirror {
    pub group: u64,
    pub mask: u8,
    pub center: Vec3,
}

impl Mirror {
    pub fn reflect(self, point: &mut PathPoint) {
        for (i, axis) in crate::sculpt::Axis::ALL.into_iter().enumerate() {
            if self.mask & (1 << i) != 0 {
                let axis = axis.vector();
                point.position =
                    point.position - axis * (2. * (point.position - self.center).dot(axis));
                point.normal = point.normal - axis * (2. * point.normal.dot(axis));
            }
        }
    }

    pub fn reflected(self, path: &SurfacePath) -> SurfacePath {
        let mut copy = path.clone();
        for point in &mut copy.points {
            self.reflect(point);
        }
        copy
    }
}

/// Shared reflection and coincidence rules for the preview and saved tubes.
pub(crate) fn mirrored_drafts(
    original: SurfacePath,
    symmetry: &Symmetry,
    thickness: &Thickness,
) -> Vec<SurfacePath> {
    mirror_members(original, symmetry, thickness)
        .into_iter()
        .map(|(p, _)| p)
        .collect()
}

pub(crate) fn mirror_members(
    original: SurfacePath,
    symmetry: &Symmetry,
    thickness: &Thickness,
) -> Vec<(SurfacePath, u8)> {
    let mut masks = vec![0];
    let curve = original.dense_curve();
    let mut paths = vec![original];
    let mut curves = vec![curve];
    let uniform = thickness.mode == ThicknessMode::Uniform;
    for (i, axis) in crate::sculpt::Axis::ALL.into_iter().enumerate() {
        if !symmetry.mirror[i] {
            continue;
        }
        let axis = axis.vector();
        let reflect = |p: Vec3| p - axis * (2. * (p - symmetry.center).dot(axis));
        let count = paths.len();
        for j in 0..count {
            let centreline: Vec<_> = curves[j]
                .iter()
                .map(|point: &PathPoint| PathPoint {
                    position: reflect(point.position),
                    normal: point.normal - axis * (2. * point.normal.dot(axis)),
                })
                .collect();
            let same = |(a, b): (&PathPoint, &PathPoint)| (a.position - b.position).len() <= 1e-6;
            // A round tube on the plane needs no copy. A uniform round
            // tube can also coincide with its reflection end-for-end.
            if curves.iter().any(|other| {
                other.len() == centreline.len()
                    && (centreline.iter().zip(other).all(same)
                        || (uniform && centreline.iter().zip(other.iter().rev()).all(same)))
            }) {
                continue;
            }
            let mut reflected = paths[j].clone();
            for point in &mut reflected.points {
                point.position = reflect(point.position);
                point.normal = point.normal - axis * (2. * point.normal.dot(axis));
            }
            masks.push(masks[j] | (1 << i));
            paths.push(reflected);
            curves.push(centreline);
        }
    }
    paths.into_iter().zip(masks).collect()
}

pub(crate) fn check_bends(path: &SurfacePath, recipe: &PathAssembly) -> Result<(), String> {
    let (load, _) = bend_load(path, recipe)?;
    if load > 1. {
        return Err(
            "This bend is too tight for the tube: reduce its radius or smooth the curve".into(),
        );
    }
    Ok(())
}

/// Recover a new freehand stroke at its requested thickness by moving only
/// interior control points a small distance from the recorded stroke.
pub(crate) fn fit_freehand_bends(
    path: &SurfacePath,
    radius: f32,
    thickness: &Thickness,
) -> Option<SurfacePath> {
    if path.id != 0
        || path.mode != PathMode::Free
        || path.closed
        || path.smoothing != 1.
        || !path.corner_rounding.is_empty()
        || path.points.len() < 3
    {
        return None;
    }
    let recipe = recipe(1, 1, radius, thickness.clone());
    let mut fitted = path.clone();
    fitted.id = 1;
    fitted.target = path.target.max(1);
    if bend_load(&fitted, &recipe).ok()?.0 <= 1. {
        return None;
    }

    let limits: Vec<_> = path
        .points
        .windows(3)
        .map(|w| {
            let left = (w[1].position - w[0].position).len();
            let right = (w[2].position - w[1].position).len();
            (left.min(right) / 3.).min(radius / 4.)
        })
        .collect();
    let mut previous = fitted.points.clone();
    for _ in 0..4 {
        for (i, (w, &limit)) in previous.windows(3).zip(&limits).enumerate() {
            let [a, p, b] = [w[0].position, w[1].position, w[2].position];
            let left = (p - a).len();
            let right = (b - p).len();
            if left + right <= 1e-6 {
                continue;
            }
            // Distance weighting leaves straight runs with uneven pen samples alone.
            let chord = a + (b - a) * (left / (left + right));
            let original = path.points[i + 1].position;
            let delta = p + (chord - p) * 0.5 - original;
            fitted.points[i + 1].position = original + delta.norm() * delta.len().min(limit);
        }
        if check_bends(&fitted, &recipe).is_ok() {
            fitted.id = path.id;
            fitted.target = path.target;
            return Some(fitted);
        }
        previous.clone_from(&fitted.points);
    }
    None
}

/// Choose a smaller legal radius for the existing centreline and thickness
/// profile. The caller decides whether to use it; nothing is saved here.
pub(crate) fn radius_fitted_to_bends(
    path: &SurfacePath,
    mut recipe: PathAssembly,
) -> Result<Option<f32>, String> {
    // Unsaved guides need a temporary identity for path sampling, just as
    // they do for preview. Leave the actual draft unchanged.
    let mut sampling_path = path.clone();
    sampling_path.id = sampling_path.id.max(1);
    sampling_path.target = sampling_path.target.max(1);
    let (load, _) = bend_load(&sampling_path, &recipe)?;
    if load <= 1. {
        return Ok(None);
    }
    recipe.scale = (recipe.scale * (0.98 / load)).max(MIN_RADIUS);
    check_bends(&sampling_path, &recipe)?;
    Ok(Some(recipe.scale))
}

/// Keep path edits saveable, including edits propagated to other junction members.
pub(crate) fn check_edited_bends(
    before: &crate::sculpt::Geometry,
    after: &crate::sculpt::Geometry,
) -> Result<(), String> {
    let library = &after.scene.instances;
    for set in &library.sets {
        if let Layout::Path(recipe) = &set.layout
            && recipe.bend
            && matches!(recipe.middle.source, Source::Asset(id) if library.assets.iter().any(|asset| asset.id == id && is_source_name(&asset.name)))
            && let Some(path) = after.paths.iter().find(|path| path.id == recipe.path)
        {
            let same_curve = before
                .paths
                .iter()
                .find(|old| old.id == path.id)
                .is_some_and(|old| {
                    old.points == path.points
                        && old.mode == path.mode
                        && old.smoothing == path.smoothing
                        && old.offset == path.offset
                        && old.ring_orientation == path.ring_orientation
                        && old.corner_rounding == path.corner_rounding
                        && old.closed == path.closed
                        && old.seam == path.seam
                        && old.attached_route == path.attached_route
                });
            let same_radius = before.scene.instances.sets.iter().find(|old| old.id == set.id).is_some_and(|old| {
                matches!(&old.layout, Layout::Path(old) if old.scale == recipe.scale && old.thickness == recipe.thickness)
            });
            if !same_curve || !same_radius {
                check_bends(path, recipe)
                    .map_err(|reason| format!("Tube ‘{}’: {reason}", path.name))?;
            }
        }
    }
    Ok(())
}

/// Peak ratio of requested radius to allowed radius and its path fraction.
pub(crate) fn bend_load(path: &SurfacePath, recipe: &PathAssembly) -> Result<(f32, f32), String> {
    let length: f32 = path
        .dense_curve()
        .windows(2)
        .map(|p| (p[1].position - p[0].position).len())
        .sum();
    if !length.is_finite() || length < 1e-4 {
        return Err("Draw a longer curve for the tube".into());
    }
    let mut samples = path.sample(length / 192.)?;
    const SPAN: usize = 4;
    let smooth = path.smoothing > 0. && path.corner_rounding.is_empty();
    let real_samples = samples.len();
    if path.closed {
        for i in 0..(2 * SPAN).min(real_samples) {
            let first = samples[i];
            samples.push(PathSample {
                distance: length + first.distance,
                ..first
            });
        }
    }
    let mut peak = (0., 0.);
    let mut check = |turn: f32, span: f32, distance: f32| {
        if span <= 1e-6 {
            return;
        }
        let fraction = if path.closed {
            (distance / length).rem_euclid(1.)
        } else {
            (distance / length).clamp(0., 1.)
        };
        let radius = recipe.scale * recipe.thickness.at(fraction, path.closed);
        let load = radius * turn / (span * 0.9);
        if load > peak.0 {
            peak = (load, fraction);
        }
    };
    if smooth {
        // Use centreline chords over about two output rings on either side.
        // Tangents of tiny interpolated segments overreact to freehand jitter;
        // persistent curvature still produces a turn between these chords.
        for w in samples.windows(2 * SPAN + 1).take(real_samples) {
            let (a, m, b) = (w[0], w[SPAN], w[2 * SPAN]);
            let left = (m.position - a.position).norm();
            let right = (b.position - m.position).norm();
            check(
                (right - left).len(),
                (b.distance - a.distance) * 0.5,
                m.distance,
            );
        }
    }
    for w in samples.windows(SPAN + 1).take(real_samples) {
        let (a, b) = (w[0], w[SPAN]);
        let turn = (b.tangent - a.tangent).len();
        // Retain the original hard-corner guard. For a smoothed curve still
        // check abrupt reversals so averaging cannot hide a real hook.
        if !smooth || turn >= 0.75 {
            check(
                turn,
                b.distance - a.distance,
                (a.distance + b.distance) * 0.5,
            );
        }
    }
    Ok(peak)
}

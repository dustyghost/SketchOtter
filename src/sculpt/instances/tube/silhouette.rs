//! Convert one image-alpha boundary into a bounded, closed tube source.
use crate::sculpt::{Alpha, Mesh, Vec3};
use std::collections::BTreeMap;

type Pixel = [i32; 2];
const MAX_BOUNDARY: usize = 32_768;
const MAX_OUTLINE: usize = 160;
const RINGS: usize = 97;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ContourMode {
    #[default]
    Strict,
    OuterEnvelope,
}

pub(super) fn section(alpha: &Alpha, cutoff: f32, mode: ContourMode) -> Result<Mesh, String> {
    if !(0.01..=0.99).contains(&cutoff) {
        return Err("Choose a Tube alpha cutoff between 1% and 99%.".into());
    }
    alpha.validate()?;
    let Alpha::Image {
        width,
        height,
        pixels,
    } = alpha
    else {
        return Err("Choose an image alpha for the tube silhouette.".into());
    };
    let width = *width as i32;
    let height = *height as i32;
    let inside = |x, y| {
        (0..width).contains(&x)
            && (0..height).contains(&y)
            && pixels[(y * width + x) as usize] >= cutoff
    };
    let mut outline = match mode {
        ContourMode::Strict => strict_outline(width, height, inside)?,
        ContourMode::OuterEnvelope => outer_envelope(width, height, inside)?,
    };
    outline = remove_collinear(&outline);
    if outline.len() > MAX_OUTLINE {
        let tolerance = (width.max(height) as f64 * 0.006).clamp(0.7, 8.);
        for epsilon in [0.65, 1., 2., 4., tolerance] {
            if let Some(simplified) = simplify_cycle(&outline, epsilon.min(tolerance)) {
                outline = remove_collinear(&simplified);
                break;
            }
        }
    }
    if outline.len() > MAX_OUTLINE {
        return Err("The silhouette has too many fine contours. Try a simpler outline.".into());
    }
    if outline.len() < 3 || crossing(&outline) {
        return Err(
            "The simplified silhouette is pinched or crossing. Try a cleaner outline.".into(),
        );
    }

    let (bounds_min, bounds_max) =
        outline
            .iter()
            .fold(([i32::MAX; 2], [i32::MIN; 2]), |(lo, hi), p| {
                (
                    [lo[0].min(p[0]), lo[1].min(p[1])],
                    [hi[0].max(p[0]), hi[1].max(p[1])],
                )
            });
    let pivot = [
        (bounds_max[0] + bounds_min[0]) as f64 * 0.5,
        (bounds_max[1] + bounds_min[1]) as f64 * 0.5,
    ];
    let mut shape: Vec<[f64; 2]> = outline
        .iter()
        .map(|[x, y]| [*x as f64 - pivot[0], pivot[1] - *y as f64])
        .collect();
    let radius = shape.iter().map(|p| p[0].hypot(p[1])).fold(0., f64::max);
    for p in &mut shape {
        p[0] /= radius;
        p[1] /= radius;
    }
    // The surface uses clockwise x/z before extrusion along +y.
    let area: f64 = shape
        .iter()
        .zip(shape.iter().cycle().skip(1))
        .map(|(a, b)| a[0] * b[1] - a[1] * b[0])
        .sum();
    if area.abs() < 1e-5 {
        return Err("The silhouette is too narrow to make a tube.".into());
    }
    if area > 0. {
        shape.reverse();
    }
    capped_section(&shape)
}

fn strict_outline(
    width: i32,
    height: i32,
    inside: impl Fn(i32, i32) -> bool,
) -> Result<Vec<Pixel>, String> {
    // Each directed edge has foreground to its right in image coordinates.
    let mut edges = BTreeMap::<Pixel, Pixel>::new();
    for y in 0..height {
        for x in 0..width {
            if !inside(x, y) {
                continue;
            }
            for (covered, a, b) in [
                (inside(x, y - 1), [x, y], [x + 1, y]),
                (inside(x + 1, y), [x + 1, y], [x + 1, y + 1]),
                (inside(x, y + 1), [x + 1, y + 1], [x, y + 1]),
                (inside(x - 1, y), [x, y + 1], [x, y]),
            ] {
                if !covered {
                    if edges.insert(a, b).is_some() {
                        return Err("The silhouette touches itself at a corner. Use one clean outline without touching islands.".into());
                    }
                    if edges.len() > MAX_BOUNDARY {
                        return Err("The silhouette boundary is too detailed. Try a smaller or simpler image.".into());
                    }
                }
            }
        }
    }
    let start = *edges
        .keys()
        .next()
        .ok_or("The silhouette is empty. Use white on black or an opaque shape on transparency.")?;
    let mut current = start;
    let mut outline = Vec::with_capacity(edges.len());
    loop {
        outline.push(current);
        current = edges
            .remove(&current)
            .ok_or("The silhouette does not have a valid closed outline.")?;
        if current == start {
            break;
        }
    }
    if !edges.is_empty() {
        return Err("Use one connected silhouette without holes or separate islands.".into());
    }
    Ok(outline)
}

/// Take a convex envelope of all foreground pixels, not just the largest island.
/// The two occupied extrema per row are sufficient for the same pixel hull.
fn outer_envelope(
    width: i32,
    height: i32,
    inside: impl Fn(i32, i32) -> bool,
) -> Result<Vec<Pixel>, String> {
    let mut extrema = Vec::with_capacity(height as usize * 4);
    for y in 0..height {
        if let Some(left) = (0..width).find(|&x| inside(x, y)) {
            let right = (left..width).rev().find(|&x| inside(x, y)).unwrap() + 1;
            extrema.extend([[left, y], [left, y + 1], [right, y], [right, y + 1]]);
        }
    }
    if extrema.is_empty() {
        return Err("Nothing meets this cutoff. Try a lower cutoff or another alpha.".into());
    }
    extrema.sort_unstable();
    extrema.dedup();
    let mut lower = hull_chain(extrema.iter().copied());
    let mut upper = hull_chain(extrema.iter().rev().copied());
    lower.pop();
    upper.pop();
    lower.extend(upper);
    Ok(lower)
}

fn hull_chain(points: impl Iterator<Item = Pixel>) -> Vec<Pixel> {
    let mut result = Vec::<Pixel>::new();
    for p in points {
        while result.len() >= 2
            && orientation(result[result.len() - 2], result[result.len() - 1], p) <= 0
        {
            result.pop();
        }
        result.push(p);
    }
    result
}

fn orientation(a: Pixel, b: Pixel, p: Pixel) -> i32 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

fn remove_collinear(points: &[Pixel]) -> Vec<Pixel> {
    let n = points.len();
    (0..n)
        .filter_map(|i| {
            let b = points[i];
            (orientation(points[(i + n - 1) % n], b, points[(i + 1) % n]) != 0).then_some(b)
        })
        .collect()
}

fn crossing(points: &[Pixel]) -> bool {
    let n = points.len();
    let on = |a: Pixel, b: Pixel, p: Pixel| {
        (a[0].min(b[0])..=a[0].max(b[0])).contains(&p[0])
            && (a[1].min(b[1])..=a[1].max(b[1])).contains(&p[1])
    };
    for i in 0..n {
        let (a, b) = (points[i], points[(i + 1) % n]);
        for j in i + 2..n {
            if i == 0 && j + 1 == n {
                continue;
            }
            let (c, d) = (points[j], points[(j + 1) % n]);
            let [ab_c, ab_d, cd_a, cd_b] = [
                orientation(a, b, c),
                orientation(a, b, d),
                orientation(c, d, a),
                orientation(c, d, b),
            ];
            if (ab_c.signum() * ab_d.signum() < 0 && cd_a.signum() * cd_b.signum() < 0)
                || (ab_c == 0 && on(a, b, c))
                || (ab_d == 0 && on(a, b, d))
                || (cd_a == 0 && on(c, d, a))
                || (cd_b == 0 && on(c, d, b))
            {
                return true;
            }
        }
    }
    false
}

fn simplify_cycle(points: &[Pixel], tolerance: f64) -> Option<Vec<Pixel>> {
    let n = points.len();
    let dist = |a: Pixel, b: Pixel| (a[0] - b[0]).pow(2) + (a[1] - b[1]).pow(2);
    let opposite = (1..n).max_by_key(|&i| dist(points[0], points[i])).unwrap();
    let mut kept = vec![false; n];
    kept[0] = true;
    kept[opposite] = true;
    let mut count = 2;
    let mut stack = vec![(0, opposite), (opposite, n)];
    while let Some((first, last)) = stack.pop() {
        let a = points[first];
        let b = points[last % n];
        let dx = (b[0] - a[0]) as f64;
        let dy = (b[1] - a[1]) as f64;
        let d2 = (dx * dx + dy * dy).max(1.);
        let mut best = (tolerance * tolerance, first);
        for (i, p) in points.iter().enumerate().take(last).skip(first + 1) {
            let x = (p[0] - a[0]) as f64;
            let y = (p[1] - a[1]) as f64;
            let t = ((x * dx + y * dy) / d2).clamp(0., 1.);
            let error = (x - t * dx).powi(2) + (y - t * dy).powi(2);
            if error > best.0 {
                best = (error, i);
            }
        }
        if best.1 != first {
            count += 1;
            if count > MAX_OUTLINE {
                return None;
            }
            kept[best.1] = true;
            stack.extend([(first, best.1), (best.1, last)]);
        }
    }
    Some(
        points
            .iter()
            .copied()
            .zip(kept)
            .filter_map(|(p, keep)| keep.then_some(p))
            .collect(),
    )
}

fn capped_section(shape: &[[f64; 2]]) -> Result<Mesh, String> {
    let n = shape.len();
    let flat: Vec<_> = shape.iter().flatten().copied().collect();
    let cap =
        earcutr::earcut(&flat, &[], 2).map_err(|_| "Could not triangulate the silhouette caps.")?;
    if cap.len() != 3 * (n - 2) {
        return Err("The silhouette has edges too thin to cap. Try a cleaner outline.".into());
    }
    let mut mesh = Mesh::default();
    for ring in 0..RINGS {
        let y = ring as f32 / (RINGS - 1) as f32 * 2. - 1.;
        mesh.vertices
            .extend(shape.iter().map(|[x, z]| Vec3(*x as f32, y, *z as f32)));
    }
    for ring in 0..RINGS - 1 {
        for i in 0..n {
            let a = ring * n + i;
            let b = ring * n + (i + 1) % n;
            let (c, d) = (b + n, a + n);
            mesh.quads.push([a, b, c, d]);
            mesh.triangles.extend([[a, b, c], [a, c, d]]);
        }
    }
    let top = (RINGS - 1) * n;
    for face in cap.chunks_exact(3) {
        let [i, mut j, mut k] = [face[0], face[1], face[2]];
        let (a, b, c) = (shape[i], shape[j], shape[k]);
        if (b[0] - a[0]) * (c[1] - a[1]) > (b[1] - a[1]) * (c[0] - a[0]) {
            std::mem::swap(&mut j, &mut k);
        }
        mesh.triangles
            .extend([[i, k, j], [top + i, top + j, top + k]]);
    }
    mesh.mask.resize(mesh.vertices.len(), 0.);
    mesh.validate_closed()
        .map_err(|error| format!("The silhouette could not make a closed section: {error}"))?;
    Ok(mesh)
}

#[cfg(all(test, not(feature = "focused-retopology")))]
mod tests {
    use super::*;

    fn alpha(rows: &[&str]) -> Alpha {
        Alpha::Image {
            width: rows[0].len(),
            height: rows.len(),
            pixels: rows
                .iter()
                .flat_map(|row| row.bytes().map(|v| f32::from(v == b'#')))
                .collect::<Vec<_>>()
                .into(),
        }
    }

    #[test]
    fn tube_alpha_silhouette_traces_concave_outline_and_caps_it() {
        let mask = alpha(&[".....", ".#...", ".#...", ".###.", "....."]);
        let mesh = section(&mask, 0.5, ContourMode::Strict).unwrap();
        assert_eq!(mesh.vertices.len(), 6 * RINGS);
        assert_eq!(mesh.quads.len(), 6 * (RINGS - 1));
        assert_eq!(mesh.triangles.len(), 2 * mesh.quads.len() + 8);
        assert!(mesh.vertices.iter().all(|v| v.0.hypot(v.2) <= 1.000_001));
        mesh.validate_closed().unwrap();
    }

    #[test]
    fn tube_alpha_silhouette_rejects_empty_separate_holed_and_touching_masks() {
        for (rows, error) in [
            (&["...", "..."][..], "empty"),
            (&["#.#", "..."][..], "separate islands"),
            (&["###", "#.#", "###"][..], "without holes"),
            (&["#.", ".#"][..], "touches itself"),
        ] {
            assert!(
                section(&alpha(rows), 0.5, ContourMode::Strict)
                    .unwrap_err()
                    .contains(error)
            );
        }
    }

    #[test]
    fn tube_alpha_cutoff_changes_the_normalized_cross_section() {
        let mask = Alpha::Image {
            width: 4,
            height: 2,
            pixels: vec![1., 1., 0.25, 0.25, 1., 1., 0.25, 0.25].into(),
        };
        let below = section(&mask, 0.2, ContourMode::Strict).unwrap();
        let above = section(&mask, 0.8, ContourMode::Strict).unwrap();
        let height = |m: &Mesh| m.vertices.iter().map(|v| v.2.abs()).fold(0., f32::max);
        assert!(height(&below) + 0.2 < height(&above));
        below.validate_closed().unwrap();
        above.validate_closed().unwrap();
        assert!(section(&mask, f32::NAN, ContourMode::Strict).is_err());
    }

    #[test]
    fn tube_alpha_outer_envelope_includes_every_fragment_and_fills_the_interior() {
        let mask = alpha(&["#...#", ".....", "#...#"]);
        assert!(section(&mask, 0.5, ContourMode::Strict).is_err());
        let all = section(&mask, 0.5, ContourMode::OuterEnvelope).unwrap();
        let expected = section(
            &alpha(&["#####", "#####", "#####"]),
            0.5,
            ContourMode::OuterEnvelope,
        )
        .unwrap();
        assert_eq!(all, expected);
    }

    #[test]
    fn tube_alpha_silhouette_simplifies_a_large_rounded_outline() {
        let size = 400usize;
        let mask = Alpha::Image {
            width: size,
            height: size,
            pixels: (0..size)
                .flat_map(|y| {
                    (0..size).map(move |x| {
                        let a = x as f32 - 199.5;
                        let b = y as f32 - 199.5;
                        f32::from(a * a + b * b < 193. * 193.)
                    })
                })
                .collect::<Vec<_>>()
                .into(),
        };
        let mesh = section(&mask, 0.5, ContourMode::Strict).unwrap();
        assert!(mesh.vertices.len() <= MAX_OUTLINE * RINGS);
        mesh.validate_closed().unwrap();
    }
}

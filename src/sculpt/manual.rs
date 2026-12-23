//! Surface path tools for building an independent retopology mesh.
use super::{Mesh, Vec3, paths::SurfacePath, projection::Surface};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum Layout {
    #[default]
    Quad,
    Strip,
    Contours,
    Network,
}

pub(crate) type Settings = (Layout, usize, f32, f32);
pub(crate) fn validate(mesh: &Mesh) -> Result<(), String> {
    super::modeling::manifold(mesh)
}
fn resample(points: &[Vec3], closed: bool, n: usize) -> Result<Vec<Vec3>, String> {
    let mut path = points.to_vec();
    if closed {
        path.push(*points.first().ok_or("Empty contour")?)
    }
    let mut lengths = vec![0.];
    for w in path.windows(2) {
        lengths.push(lengths.last().unwrap() + (w[1] - w[0]).len());
    }
    let total = *lengths.last().unwrap();
    if total < 1e-6 {
        return Err("Path is too short".into());
    }
    Ok((0..n + usize::from(!closed))
        .map(|k| {
            let d = total * (k as f32 / n as f32);
            let j = lengths.partition_point(|&s| s < d).clamp(1, path.len() - 1);
            let t = (d - lengths[j - 1]) / (lengths[j] - lengths[j - 1]).max(1e-10);
            path[j - 1] + (path[j] - path[j - 1]) * t
        })
        .collect())
}
pub(crate) fn build(
    reference: &Mesh,
    paths: &[&SurfacePath],
    layout: Layout,
    count: usize,
    width: f32,
    offset: f32,
) -> Result<Mesh, String> {
    let n = count.clamp(3, 256);
    let path = *paths
        .last()
        .ok_or("Draw a surface path on the active sculpt first")?;
    let surface = Surface::new(reference, &|| false)?;
    let mut budget = 10_000_000;
    let mut hit = |p: Vec3| -> Result<(Vec3, Vec3, usize), String> {
        let (f, q, _) = surface
            .nearest(p, 1000., None, &mut budget)?
            .ok_or("Missed reference")?;
        let [a, b, c] = reference.triangles[f].map(|i| reference.vertices[i]);
        let normal = (b - a).cross(c - a).norm();
        Ok((q + normal * offset, normal, surface.components[f]))
    };
    let sample = |p: &SurfacePath| -> Result<Vec<Vec3>, String> {
        if p.is_stale(reference) {
            return Err("Reproject stale paths before building topology".into());
        }
        let len: f32 = p
            .points
            .windows(2)
            .map(|w| (w[1].position - w[0].position).len())
            .sum();
        let points = p.samples_on_mesh(reference, (len / (4 * n) as f32).max(0.0001))?;
        resample(
            &points.iter().map(|p| p.position).collect::<Vec<_>>(),
            p.closed,
            n,
        )
    };
    let mut mesh = Mesh::default();
    let mut faces = Vec::new();
    match layout {
        Layout::Quad => {
            if path.points.len() != 4 || path.is_stale(reference) {
                return Err("Draw a fresh four-point path in perimeter order".into());
            }
            mesh.vertices = path.points.iter().map(|v| v.position).collect();
            faces.push(vec![0, 1, 2, 3]);
        }
        Layout::Strip => {
            let line = sample(path)?;
            let size = line.len();
            for (i, &p) in line.iter().enumerate() {
                let prev = if i == 0 && path.closed {
                    size - 1
                } else {
                    i.saturating_sub(1)
                };
                let next = if path.closed {
                    (i + 1) % size
                } else {
                    (i + 1).min(size - 1)
                };
                let (_, normal, _) = hit(p)?;
                let side = normal.cross(line[next] - line[prev]).norm() * (width * 0.5);
                mesh.vertices.extend([p - side, p + side]);
                if i < n {
                    let a = 2 * i;
                    let b = 2 * ((i + 1) % size);
                    faces.push(vec![a, b, b + 1, a + 1]);
                }
            }
        }
        Layout::Contours => {
            let rings: Vec<_> = paths.iter().filter(|p| p.closed).collect();
            if rings.len() < 2 {
                return Err("Draw at least two closed contours in order".into());
            }
            for p in rings {
                let mut ring = sample(p)?;
                let k = mesh.vertices.len();
                if k > 0 {
                    let prev = &mesh.vertices[k - n..];
                    let score = |shift: usize, reverse: bool| -> f32 {
                        (0..n)
                            .map(|i| {
                                let j = if reverse { n - i } else { i };
                                let d = prev[i] - ring[(shift + j) % n];
                                d.dot(d)
                            })
                            .sum()
                    };
                    let (_, shift, rev) = (0..n)
                        .flat_map(|s| [(s, false), (s, true)])
                        .map(|(s, r)| (score(s, r), s, r))
                        .min_by(|a, b| a.0.total_cmp(&b.0))
                        .unwrap();
                    ring.rotate_left(shift);
                    if rev {
                        ring[1..].reverse()
                    }
                    for i in 0..n {
                        let j = (i + 1) % n;
                        faces.push(vec![k - n + i, k - n + j, k + j, k + i]);
                    }
                }
                mesh.vertices.extend(ring);
            }
        }
        Layout::Network => {
            if paths.iter().any(|p| p.is_stale(reference)) {
                return Err("Reproject stale paths before filling cells".into());
            }
            let mut sheet = None;
            for point in paths.iter().flat_map(|p| &p.points) {
                let (_, normal, id) = hit(point.position)?;
                if normal.dot(point.normal) <= 0.
                    || sheet.replace(id).is_some_and(|prev| prev != id)
                {
                    return Err(
                        "Draw the topology network on one continuous visible surface".into(),
                    );
                }
            }
            let (points, cells) = network(paths, width)?;
            mesh.vertices = points;
            faces = cells;
        }
    }
    finish(mesh, faces, hit)
}
fn finish(
    mut mesh: Mesh,
    faces: Vec<Vec<usize>>,
    mut hit: impl FnMut(Vec3) -> Result<(Vec3, Vec3, usize), String>,
) -> Result<Mesh, String> {
    let mut normals = Vec::new();
    let mut component = None;
    for p in &mut mesh.vertices {
        let (q, normal, id) = hit(*p)?;
        if component.replace(id).is_some_and(|prev| prev != id) {
            return Err("Paths cross disconnected surfaces".into());
        }
        *p = q;
        normals.push(normal);
    }
    mesh.mask.resize(mesh.vertices.len(), 0.);
    for mut face in faces {
        let normal = face.iter().fold(Vec3::default(), |s, &i| s + normals[i]);
        let a = mesh.vertices[face[0]];
        let sign = |i: usize, j: usize| {
            (mesh.vertices[i] - a)
                .cross(mesh.vertices[j] - a)
                .dot(normal)
        };
        if sign(face[1], face[2]) < 0. {
            face[1..].reverse()
        }
        if face[1..].windows(2).any(|w| sign(w[0], w[1]) <= 0.) {
            return Err("Folded face. Adjust path spacing or width".into());
        }
        mesh.push_polygon(&face, 0, false);
    }
    super::modeling::manifold(&mesh)?;
    Ok(mesh)
}

// Construct a graph from the control segments in object space. Walk directed
// edges in tangent-plane order so adjacent cells share the same vertices.
fn network(paths: &[&SurfacePath], tolerance: f32) -> Result<(Vec<Vec3>, Vec<Vec<usize>>), String> {
    if !tolerance.is_finite() || tolerance <= 0. {
        return Err("Use a positive join tolerance".into());
    }
    let mut segments = Vec::new();
    for path in paths {
        let mut p = path.points.clone();
        if path.closed && !p.is_empty() {
            p.push(p[0])
        }
        for pair in p.windows(2) {
            segments.push((pair[0], pair[1]))
        }
    }
    if segments.len() > 512 {
        return Err("Simplify the network to 512 control segments or fewer".into());
    }
    let mut crossings = vec![Vec::new(); segments.len()];
    let mut points: Vec<Vec3> = vec![];
    let mut normals = vec![];
    for (i, &(a, b)) in segments.iter().enumerate() {
        for (j, &(c, d)) in segments.iter().enumerate().skip(i + 1) {
            let u = b.position - a.position;
            let v = d.position - c.position;
            let w = c.position - a.position;
            let axis = u.cross(v);
            let det = axis.dot(axis);
            if det < 1e-16 || a.normal.dot(c.normal) <= 0. {
                continue;
            }
            let t = w.cross(v).dot(axis) / det;
            let s = w.cross(u).dot(axis) / det;
            let p = a.position + u * t.clamp(0., 1.);
            let q = c.position + v * s.clamp(0., 1.);
            let gap = p - q;
            // Near parallel sheets can be close in space but separated in depth.
            let across = (a.normal + b.normal + c.normal + d.normal).norm();
            if gap.len() > tolerance || gap.dot(across).abs() > tolerance * 0.25 {
                continue;
            }
            if points.len() >= 2048 {
                return Err("Simplify the network to fewer than 2048 junctions".into());
            }
            let mid = (p + q) * 0.5;
            let k = points
                .iter()
                .position(|&x| (x - mid).len() < tolerance)
                .unwrap_or_else(|| {
                    points.push(mid);
                    normals.push(a.normal);
                    points.len() - 1
                });
            crossings[i].push((t, k));
            crossings[j].push((s, k));
        }
    }
    let cells = walk_cells(&points, &normals, &mut crossings, true)?;
    if cells.is_empty() {
        return Err("Draw crossing paths to enclose a cell".into());
    }
    Ok(compact(&points, cells))
}

pub(crate) mod ink;
type Crossings = Vec<(f32, usize)>;
fn walk_cells(
    points: &[Vec3],
    normals: &[Vec3],
    crossings: &mut [Crossings],
    triangulate: bool,
) -> Result<Vec<Vec<usize>>, String> {
    use std::collections::{BTreeMap, BTreeSet};
    let mut adjacent = BTreeMap::<usize, BTreeSet<usize>>::new();
    for line in crossings {
        line.sort_by(|a, b| a.0.total_cmp(&b.0));
        for pair in line.windows(2) {
            let (a, b) = (pair[0].1, pair[1].1);
            if a != b {
                adjacent.entry(a).or_default().insert(b);
                adjacent.entry(b).or_default().insert(a);
            }
        }
    }
    let mut seen = BTreeSet::new();
    let mut cells = vec![];
    for (&start, neighbors) in &adjacent {
        for &second in neighbors {
            let mut face = vec![];
            let (mut a, mut b) = (start, second);
            while seen.insert((a, b)) {
                face.push(a);
                let incoming = points[a] - points[b];
                let angle = |i: usize| {
                    let v = points[i] - points[b];
                    let theta = v.cross(incoming).dot(normals[b]).atan2(incoming.dot(v));
                    if theta <= 0. {
                        theta + std::f32::consts::TAU
                    } else {
                        theta
                    }
                };
                let Some(&next) = adjacent[&b]
                    .iter()
                    .filter(|&&v| v != a)
                    .min_by(|&&i, &&j| angle(i).total_cmp(&angle(j)))
                else {
                    break;
                };
                a = b;
                b = next;
            }
            if (a, b) == (start, second) && face.len() >= 3 {
                let area = face
                    .iter()
                    .enumerate()
                    .map(|(i, &v)| {
                        points[v]
                            .cross(points[face[(i + 1) % face.len()]])
                            .dot(normals[start])
                    })
                    .sum::<f32>();
                if area > 0. {
                    if face.len() <= 4 {
                        if face.iter().copied().collect::<BTreeSet<_>>().len() == face.len() {
                            cells.push(face)
                        }
                    } else if triangulate {
                        let origin = points[start];
                        let x = (points[second] - origin).norm();
                        let y = normals[start].cross(x).norm();
                        let xy: Vec<_> = face
                            .iter()
                            .flat_map(|&i| {
                                let d = points[i] - origin;
                                [d.dot(x) as f64, d.dot(y) as f64]
                            })
                            .collect();
                        let tris = earcutr::earcut(&xy, &[], 2)
                            .map_err(|_| "Cannot triangulate this cell")?;
                        if tris.len() != 3 * (face.len() - 2) {
                            return Err("Ambiguous cell. Adjust the path junctions".into());
                        }
                        for t in tris.as_chunks::<3>().0 {
                            cells.push(t.iter().map(|&i| face[i]).collect());
                        }
                    }
                }
            }
        }
    }
    // A disconnected loop inside a cell would put two faces over the same
    // area. Reject it before compacting the junctions into the output mesh.
    let used_nodes: BTreeSet<_> = cells.iter().flatten().copied().collect();
    for face in &cells {
        let n = normals[face[0]];
        let origin = points[face[0]];
        let x = (points[face[1]] - origin).norm();
        let y = n.cross(x).norm();
        let project = |v: usize| {
            let d = points[v] - origin;
            (d.dot(x), d.dot(y))
        };
        for &i in &used_nodes {
            if face.contains(&i) || normals[i].dot(n) <= 0. {
                continue;
            }
            let (u, v) = project(i);
            let mut inside = false;
            for (&a, &b) in face.iter().zip(face.iter().cycle().skip(1)) {
                let (ax, ay) = project(a);
                let (bx, by) = project(b);
                if (ay > v) != (by > v) && u < ax + (bx - ax) * (v - ay) / (by - ay) {
                    inside = !inside;
                }
            }
            if inside {
                return Err("Nested cells would overlap. Connect the outlines or use Bridge closed contours".into());
            }
        }
    }
    Ok(cells)
}
fn compact(points: &[Vec3], mut cells: Vec<Vec<usize>>) -> (Vec<Vec3>, Vec<Vec<usize>>) {
    use std::collections::BTreeMap;
    let mut ids = BTreeMap::new();
    let mut used = vec![];
    for cell in &mut cells {
        for i in cell {
            let v = *i;
            *i = *ids.entry(v).or_insert_with(|| {
                used.push(points[v]);
                used.len() - 1
            });
        }
    }
    (used, cells)
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Brush {
    #[default]
    Off,
    Quad,
    Grab,
    Relax,
    Pinch,
    Spread,
    Straighten,
    Reproject,
    Pin,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sculpt::paths::{PathMode, PathPoint};
    #[test]
    fn manual_projection_strip_quad_and_contour_counts() {
        let reference = Mesh {
            vertices: vec![
                Vec3(-2., -2., 0.),
                Vec3(2., -2., 0.),
                Vec3(2., 2., 0.),
                Vec3(-2., 2., 0.),
            ],
            triangles: vec![[0, 1, 2], [0, 2, 3]],
            mask: vec![0.; 4],
            ..Default::default()
        };
        let square = |s: f32| SurfacePath {
            id: 1,
            name: "Square".into(),
            target: 1,
            mode: PathMode::Surface,
            points: [(-s, -s), (s, -s), (s, s), (-s, s)]
                .map(|(x, y)| PathPoint {
                    position: Vec3(x, y, 0.),
                    normal: Vec3(0., 0., 1.),
                })
                .to_vec(),
            closed: true,
            smoothing: 0.,
            seam: 0,
            surface_signature: super::super::paths::mesh_signature(&reference),
            corner_rounding: Vec::new(),
            ring_orientation: None,
            offset: 0.,
            attached_route: None,
        };
        let outer = square(1.);
        let inner = square(0.5);
        let quad = build(&reference, &[&inner], Layout::Quad, 4, 0.1, 0.02).unwrap();
        assert_eq!(quad.quads.len(), 1);
        assert!(quad.vertices.iter().all(|v| (v.2 - 0.02).abs() < 1e-6));
        let annulus = build(&reference, &[&inner, &outer], Layout::Contours, 8, 0.1, 0.).unwrap();
        assert_eq!(annulus.quads.len(), 8);
        assert_eq!(annulus.vertices.len(), 16);
        assert!(
            build(&reference, &[&inner, &outer], Layout::Network, 8, 0.01, 0.)
                .unwrap_err()
                .contains("Nested")
        );
        let mut line = outer;
        line.closed = false;
        line.points.truncate(2);
        let strip = build(&reference, &[&line], Layout::Strip, 6, 0.1, 0.).unwrap();
        assert_eq!(strip.quads.len(), 6);
        assert_eq!(strip.vertices.len(), 14);
        let mut pentagon = square(1.);
        pentagon.points = (0..5)
            .map(|i| {
                let angle = std::f32::consts::TAU * i as f32 / 5.;
                PathPoint {
                    position: Vec3(angle.cos(), angle.sin(), 0.),
                    normal: Vec3(0., 0., 1.),
                }
            })
            .collect();
        let filled = build(&reference, &[&pentagon], Layout::Network, 4, 0.01, 0.).unwrap();
        assert_eq!(filled.triangles.len(), 3);
        assert_eq!(filled.vertices.len(), 5);
    }
}

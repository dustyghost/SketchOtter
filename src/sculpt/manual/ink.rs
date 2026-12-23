//! A stroke is one curve. Samples along it describe curvature, never face corners.
use super::{Crossings, Mesh, Surface, compact, finish, walk_cells};
use crate::sculpt::paths::PathPoint as Point;

pub(crate) type Curves = Vec<Vec<Point>>;
#[derive(Default)]
pub(crate) struct Graph {
    pub nodes: Vec<Point>,
    pub marks: Vec<Crossings>,
    pub faces: Vec<Vec<usize>>,
}

fn lerp(a: Point, b: Point, t: f32) -> Point {
    Point {
        position: a.position + (b.position - a.position) * t,
        normal: (a.normal + (b.normal - a.normal) * t).norm(),
    }
}

// Return stations on the two polylines. Only endpoints may snap beyond
// their span. A near miss in depth is not a crossing on a folded surface.
fn crossing(a: Point, b: Point, c: Point, d: Point, tol: f32) -> Option<(f32, f32, Point)> {
    let u = b.position - a.position;
    let v = d.position - c.position;
    let w = c.position - a.position;
    let axis = u.cross(v);
    let det = axis.dot(axis);
    let (t, s) = if det <= 1e-8 * u.dot(u) * v.dot(v) {
        // Collinear strokes can still meet end to end.
        [
            (0., 0., a, c),
            (0., 1., a, d),
            (1., 0., b, c),
            (1., 1., b, d),
        ]
        .into_iter()
        .find(|(_, _, p, q)| (p.position - q.position).len() < tol * 0.1)
        .map(|(t, s, _, _)| (t, s))?
    } else {
        (w.cross(v).dot(axis) / det, w.cross(u).dot(axis) / det)
    };
    let (t, s) = (t.clamp(0., 1.), s.clamp(0., 1.));
    let p = lerp(a, b, t);
    let q = lerp(c, d, s);
    let gap = p.position - q.position;
    let mid = lerp(p, q, 0.5);
    if p.normal.dot(q.normal) <= 0. || gap.len() > tol || gap.dot(mid.normal).abs() > tol * 0.35 {
        return None;
    }
    Some((t, s, mid))
}

impl Graph {
    pub fn trace(lines: &Curves, tol: f32) -> Result<Self, String> {
        if lines.iter().map(Vec::len).sum::<usize>() > 2048 {
            return Err("Finish this patch before adding more strokes (2048 samples).".into());
        }
        let mut graph = Graph {
            marks: vec![vec![]; lines.len()],
            ..Default::default()
        };
        for (i, line) in lines.iter().enumerate() {
            for (j, other) in lines[..i].iter().enumerate() {
                for (a, p) in line.windows(2).enumerate() {
                    for (b, q) in other.windows(2).enumerate() {
                        let Some((t, s, mid)) = crossing(p[0], p[1], q[0], q[1], tol) else {
                            continue;
                        };
                        let internal = |k: usize, n: usize, x: f32| {
                            (x == 0. && k > 0) || (x == 1. && k + 2 < n)
                        };
                        if (internal(a, line.len(), t) || internal(b, other.len(), s))
                            && (lerp(p[0], p[1], t).position - lerp(q[0], q[1], s).position).len()
                                > tol * 0.34
                        {
                            continue;
                        }
                        let id = if let Some(k) = graph.nodes.iter().position(|x| {
                            x.normal.dot(mid.normal) > 0.
                                && (x.position - mid.position).len() < tol * 1.25
                        }) {
                            k
                        } else {
                            if graph.nodes.len() >= 1024 {
                                return Err("Too many crossings. Simplify the strokes.".into());
                            }
                            graph.nodes.push(mid);
                            graph.nodes.len() - 1
                        };
                        for (idx, at) in [(i, a as f32 + t), (j, b as f32 + s)] {
                            let marks = &mut graph.marks[idx];
                            if !marks.iter().any(|&(_, v)| v == id) {
                                marks.push((at, id))
                            }
                        }
                    }
                }
            }
        }
        let positions: Vec<_> = graph.nodes.iter().map(|p| p.position).collect();
        let normals: Vec<_> = graph.nodes.iter().map(|p| p.normal).collect();
        graph.faces = walk_cells(&positions, &normals, &mut graph.marks, false)?;
        Ok(graph)
    }
    pub fn key(&self, face: &[usize]) -> Vec<super::Vec3> {
        face.iter().map(|&i| self.nodes[i].position).collect()
    }
    fn matches(nodes: &[Point], face: &[usize], key: &[super::Vec3], tol: f32) -> bool {
        face.len() == key.len()
            && face
                .iter()
                .all(|&i| key.iter().any(|&p| (p - nodes[i].position).len() <= tol))
    }
    pub fn contains_face(&self, key: &[super::Vec3], tol: f32) -> bool {
        self.faces
            .iter()
            .any(|f| Self::matches(&self.nodes, f, key, tol))
    }
    pub fn hide(&mut self, holes: &[Vec<super::Vec3>]) {
        self.faces
            .retain(|f| !holes.iter().any(|h| Self::matches(&self.nodes, f, h, 0.)));
    }
    pub fn build(&self, reference: &Mesh, thickness: f32) -> Result<Mesh, String> {
        if self.faces.is_empty() {
            return Err("Cross strokes to enclose a triangle or quad.".into());
        }
        let surface = Surface::new(reference, &|| false)?;
        let mut budget = 10_000_000;
        let positions: Vec<_> = self.nodes.iter().map(|p| p.position).collect();
        let (vertices, faces) = compact(&positions, self.faces.clone());
        let mesh = finish(
            Mesh {
                vertices,
                ..Default::default()
            },
            faces,
            |p| {
                let (f, q, _) = surface
                    .nearest(p, 1000., None, &mut budget)?
                    .ok_or("Missed the sculpt")?;
                let [a, b, c] = reference.triangles[f].map(|i| reference.vertices[i]);
                let normal = (b - a).cross(c - a).norm();
                if !reference.face_visible(f)
                    || self
                        .nodes
                        .iter()
                        .any(|node| node.position == p && node.normal.dot(normal) <= 0.)
                {
                    return Err("A crossing moved behind the sculpt. Adjust the strokes.".into());
                }
                Ok((q, normal, surface.components[f]))
            },
        )?;
        if thickness == 0. {
            return Ok(mesh);
        }
        let shell = mesh.solidify(thickness)?;
        super::validate(&shell)?;
        Ok(shell)
    }
    // Each erased span ends exactly on its surviving neighbours.
    pub fn trim(&self, lines: &Curves, hit: impl Fn(Point, Point) -> bool) -> Curves {
        let mut out = vec![];
        for (line, marks) in lines.iter().zip(&self.marks) {
            let mut cuts = vec![(0., line[0])];
            for &(at, k) in marks {
                cuts.push((at, self.nodes[k]))
            }
            cuts.push(((line.len() - 1) as f32, *line.last().unwrap()));
            let mut kept = vec![];
            let mut changed = false;
            let start = out.len();
            for pair in cuts.windows(2) {
                let [(a, p), (b, q)] = [pair[0], pair[1]];
                if b - a < 0.001 {
                    continue;
                }
                let mut part = vec![p];
                part.extend_from_slice(&line[a.floor() as usize + 1..b.ceil() as usize]);
                part.push(q);
                if part.windows(2).any(|w| hit(w[0], w[1])) {
                    changed = true;
                    if kept.len() > 1 {
                        out.push(std::mem::take(&mut kept))
                    }
                } else {
                    if kept.is_empty() {
                        kept.push(p)
                    }
                    kept.extend_from_slice(&part[1..])
                }
            }
            if !changed {
                out.truncate(start);
                out.push(line.clone())
            } else if kept.len() > 1 {
                out.push(kept)
            }
        }
        out
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TopologyDrawing {
    pub(crate) signature: u64,
    pub(crate) recipe: Recipe,
}
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Recipe {
    #[serde(default)]
    pub holes: Vec<Vec<super::Vec3>>,
    pub sheet: Option<usize>,
    pub lines: Curves,
    pub tolerance: f32,
    pub thickness: f32,
}
impl Recipe {
    pub fn validate(&self) -> Result<(), String> {
        let valid = |p: super::Vec3| p.len().is_finite();
        if !self.tolerance.is_finite()
            || self.tolerance <= 0.
            || !(0.0..=100.).contains(&self.thickness)
            || self.lines.is_empty()
            || self.lines.iter().map(Vec::len).sum::<usize>() > 2048
            || self.lines.iter().any(|l| {
                l.len() < 2
                    || l.iter()
                        .any(|p| !valid(p.position) || !(0.5..=1.5).contains(&p.normal.len()))
            })
            || self.holes.len() > 2048
            || self
                .holes
                .iter()
                .any(|h| !(3..=4).contains(&h.len()) || h.iter().any(|&p| !valid(p)))
        {
            return Err("Invalid topology drawing in this submodel".into());
        }
        Ok(())
    }
    pub fn bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.holes.capacity() * std::mem::size_of::<Vec<super::Vec3>>()
            + self
                .holes
                .iter()
                .map(|h| h.capacity() * std::mem::size_of::<super::Vec3>())
                .sum::<usize>()
            + self.lines.capacity() * std::mem::size_of::<Vec<Point>>()
            + self
                .lines
                .iter()
                .map(|l| l.capacity() * std::mem::size_of::<Point>())
                .sum::<usize>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sculpt::Vec3;
    #[test]
    fn topology_ink_curves_share_nodes_and_thicken() {
        let point = |x, y| Point {
            position: Vec3(x, y, 0.),
            normal: Vec3(0., 0., 1.),
        };
        let mut lines = vec![
            vec![point(-0.4, -0.2), point(0., -0.18), point(0.4, -0.2)],
            vec![point(-0.4, 0.2), point(0., 0.18), point(0.4, 0.2)],
            vec![point(-0.2, -0.3), point(-0.2, 0.3)],
            vec![point(0.2, -0.3), point(0.2, 0.3)],
        ];
        let reference = crate::sculpt::Primitive::for_kind(crate::sculpt::PrimitiveKind::Grid)
            .mesh()
            .unwrap();
        let graph = Graph::trace(&lines, 0.01).unwrap();
        assert_eq!(graph.nodes.len(), 4);
        assert_eq!(graph.faces.len(), 1);
        assert_eq!(graph.faces[0].len(), 4);
        let shell = graph.build(&reference, 0.02).unwrap();
        assert_eq!(shell.vertices.len(), 8);
        assert_eq!(shell.triangles.len(), 12);
        lines.push(vec![point(-0.2, -0.19), point(0.2, 0.19)]);
        let split = Graph::trace(&lines, 0.01).unwrap();
        assert_eq!(split.faces.len(), 2);
        assert!(split.faces.iter().all(|f| f.len() == 3));
        assert!(
            Graph::trace(&lines[..3].to_vec(), 0.01)
                .unwrap()
                .build(&reference, 0.)
                .is_err()
        );
    }
}

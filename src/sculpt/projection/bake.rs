//! Bake-only segment queries. Existing sculpt projection keeps its hit policy.
use super::{Surface, Vec3, xyz};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Hit {
    pub face: usize,
    pub weights: [f32; 3],
    pub height: f32,
    pub normal: Vec3,
}

pub(crate) enum BakeHit {
    Missed,
    Opposed,
    Ambiguous,
    Hit(Hit),
}

pub(crate) fn spend(work: &mut usize, cancel: &impl Fn() -> bool) -> Result<(), String> {
    if *work == 0 {
        return Err(
            "Detail bake search budget exceeded; reduce resolution or projection distances".into(),
        );
    }
    *work -= 1;
    if (*work).is_multiple_of(256) && cancel() {
        return Err("Detail bake cancelled".into());
    }
    Ok(())
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.into_iter().zip(b).map(|(a, b)| a * b).sum()
}

impl Surface<'_> {
    /// All intersections in [-inward, outward] matter: do not search through a
    /// nearer opposing sheet or silently choose between distinct surfaces.
    pub(crate) fn bake_hit(
        &self,
        p: Vec3,
        normal: Vec3,
        inward: f32,
        outward: f32,
        work: &mut usize,
        cancel: &impl Fn() -> bool,
    ) -> Result<BakeHit, String> {
        let origin = xyz(p).map(f64::from);
        let direction = xyz(normal).map(f64::from);
        let mut stack = vec![0];
        let mut hit: Option<Hit> = None;
        let mut nearest_distance: f64 = 0.;
        let mut ambiguous = false;
        while let Some(index) = stack.pop() {
            spend(work, cancel)?;
            let node = &self.nodes[index];
            let mut low = -f64::from(inward);
            let mut high = f64::from(outward);
            for axis in 0..3 {
                let a = f64::from(node.min[axis]) - origin[axis];
                let b = f64::from(node.max[axis]) - origin[axis];
                if direction[axis] == 0. {
                    if a > 0. || b < 0. {
                        low = f64::INFINITY;
                    }
                } else {
                    let a = a / direction[axis];
                    let b = b / direction[axis];
                    low = low.max(a.min(b));
                    high = high.min(a.max(b));
                }
            }
            if low > high {
                continue;
            }
            if let Some(children) = node.children {
                stack.extend(children);
                continue;
            }
            for &face in &self.faces[node.range.clone()] {
                spend(work, cancel)?;
                let [a, b, c] =
                    self.mesh.triangles[face].map(|i| xyz(self.mesh.vertices[i]).map(f64::from));
                let ab = sub(b, a);
                let ac = sub(c, a);
                let h = cross(direction, ac);
                let det = dot(ab, h);
                if det == 0. {
                    continue;
                }
                let s = sub(origin, a);
                let u = dot(s, h) / det;
                let q = cross(s, ab);
                let v = dot(direction, q) / det;
                if u < -1e-10 || v < -1e-10 || u + v > 1. + 1e-10 {
                    continue;
                }
                let t = dot(ac, q) / det;
                if t < -f64::from(inward) || t > f64::from(outward) {
                    continue;
                }
                let n = cross(ab, ac);
                let length = dot(n, n).sqrt();
                let candidate = Hit {
                    face,
                    weights: [(1. - u - v) as f32, u as f32, v as f32],
                    height: t as f32,
                    normal: Vec3(
                        (n[0] / length) as f32,
                        (n[1] / length) as f32,
                        (n[2] / length) as f32,
                    ),
                };
                if let Some(old) = hit {
                    // Adjacent triangles meeting at the same point represent one
                    // hit. Distinct components at that point remain ambiguous.
                    let magnitude = origin.into_iter().map(f64::abs).fold(
                        t.abs().max(f64::from(inward).max(f64::from(outward))),
                        f64::max,
                    );
                    let tolerance = 128. * f64::EPSILON * magnitude;
                    let triangle = self.mesh.triangles[face];
                    let previous = self.mesh.triangles[old.face];
                    let shared = triangle.iter().filter(|v| previous.contains(v)).count();
                    let weights = [1. - u - v, u, v];
                    let on_shared_boundary = (1..=2).contains(&shared)
                        && (0..3)
                            .all(|k| previous.contains(&triangle[k]) || weights[k].abs() <= 1e-10);
                    if (t - nearest_distance).abs() > tolerance || !on_shared_boundary {
                        ambiguous = true;
                    }
                    if t.abs() < nearest_distance.abs()
                        || (t == nearest_distance && face < old.face)
                    {
                        hit = Some(candidate);
                        nearest_distance = t;
                    }
                } else {
                    hit = Some(candidate);
                    nearest_distance = t;
                }
            }
        }
        Ok(match hit {
            None => BakeHit::Missed,
            Some(hit) if hit.normal.dot(normal) <= 0. => BakeHit::Opposed,
            Some(_) if ambiguous => BakeHit::Ambiguous,
            Some(hit) => BakeHit::Hit(hit),
        })
    }
}

impl Surface<'_> {
    /// AO accepts any double-sided hit on the forward ray; it does not use
    /// the facing/ambiguity policy of the source-to-target detail projection.
    pub(crate) fn occludes(
        &self,
        point: Vec3,
        ray: Vec3,
        [near, far]: [f64; 2],
        exclude: Option<usize>,
        work: &mut usize,
        cancel: &impl Fn() -> bool,
    ) -> Result<bool, String> {
        let origin = xyz(point).map(f64::from);
        let direction = xyz(ray).map(f64::from);
        let mut stack = [0; usize::BITS as usize];
        let mut count = 1;
        while count > 0 {
            count -= 1;
            let node = &self.nodes[stack[count]];
            ambient_spend(work, cancel)?;
            let mut low = near;
            let mut high = far;
            for axis in 0..3 {
                let a = f64::from(node.min[axis]) - origin[axis];
                let b = f64::from(node.max[axis]) - origin[axis];
                if direction[axis] == 0. {
                    if a > 0. || b < 0. {
                        low = f64::INFINITY;
                    }
                } else {
                    let a = a / direction[axis];
                    let b = b / direction[axis];
                    low = low.max(a.min(b));
                    high = high.min(a.max(b));
                }
            }
            if low > high {
                continue;
            }
            if let Some([left, right]) = node.children {
                // Equal-size recursion bounds the stack to log2(face count).
                stack[count] = left;
                stack[count + 1] = right;
                count += 2;
                continue;
            }
            for &face in &self.faces[node.range.clone()] {
                if exclude == Some(face) {
                    continue;
                }
                ambient_spend(work, cancel)?;
                let [a, b, c] =
                    self.mesh.triangles[face].map(|i| xyz(self.mesh.vertices[i]).map(f64::from));
                let ab = sub(b, a);
                let ac = sub(c, a);
                let h = cross(direction, ac);
                let det = dot(ab, h);
                if det == 0. {
                    continue;
                }
                let s = sub(origin, a);
                let u = dot(s, h) / det;
                let q = cross(s, ab);
                let v = dot(direction, q) / det;
                let t = dot(ac, q) / det;
                if u >= -1e-10 && v >= -1e-10 && u + v <= 1. + 1e-10 && (near..=far).contains(&t) {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
}

fn ambient_spend(work: &mut usize, cancel: &impl Fn() -> bool) -> Result<(), String> {
    if *work == 0 {
        return Err("Ambient occlusion search budget exceeded. Reduce resolution, distance or samples, or exclude other models.".into());
    }
    *work -= 1;
    if (*work).is_multiple_of(256) && cancel() {
        return Err("Ambient occlusion cancelled".into());
    }
    Ok(())
}

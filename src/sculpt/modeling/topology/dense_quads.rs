//! Bounded constrained patch tessellation and general-graph quad matching.
//! Every original rim edge is a constraint. Only newly added vertices are fitted.
use super::*;
use spade::{ConstrainedDelaunayTriangulation, Point2, PositionInTriangulation, Triangulation};
type Cdt = ConstrainedDelaunayTriangulation<Point2<f64>>;
type Blend = [(usize, f32); 2];
const MAX_RIM: usize = 8192;
const MAX_POINTS: usize = 32768;
const GRID_POINTS: usize = 4096;
const ATTRIBUTE_WORK: usize = 16_000_000;
const POINT_CLEARANCE: f64 = 0.28;

struct Frame {
    origin: Vec3,
    normal: Vec3,
    u: Vec3,
    v: Vec3,
    scale: f32,
    points: Vec<Point2<f64>>,
    heights: Vec<f64>,
}
impl Frame {
    fn new(source: &Mesh, cycle: &[usize]) -> Result<Self, String> {
        if cycle.len() > MAX_RIM {
            return Err(format!(
                "This opening exceeds the dense repair resource budget ({MAX_RIM} rim edges); divide the repair into smaller openings"
            ));
        }
        let origin = source.vertices[cycle[0]];
        let scale = cycle
            .iter()
            .map(|&i| (source.vertices[i] - origin).len())
            .fold(0_f32, f32::max);
        let sum = (0..cycle.len()).fold(Vec3::default(), |sum, i| {
            sum + (source.vertices[cycle[i]] - origin)
                .cross(source.vertices[cycle[(i + 1) % cycle.len()]] - origin)
        });
        let normal = sum.norm();
        if !scale.is_finite() || scale < 1e-8 || normal.len() < 0.9 {
            return Err("The dense rim is collapsed or has ambiguous winding; separate overlapping boundary runs".into());
        }
        let u0 = (source.vertices[cycle[1]] - origin).norm();
        let v = normal.cross(u0).norm();
        let u = v.cross(normal).norm();
        let points: Vec<_> = cycle
            .iter()
            .map(|&i| {
                let p = source.vertices[i] - origin;
                Point2::new((p.dot(u) / scale) as f64, (p.dot(v) / scale) as f64)
            })
            .collect();
        let heights: Vec<_> = cycle
            .iter()
            .map(|&i| ((source.vertices[i] - origin).dot(normal) / scale) as f64)
            .collect();
        if heights.iter().any(|h| !h.is_finite() || h.abs() > 0.5) {
            return Err("Dense rim depth exceeds 50% of span; split this overhanging repair into locally projectable regions".into());
        }
        if (0..points.len()).any(|i| distance(points[i], points[(i + 1) % points.len()]) < 1e-7) {
            return Err("A dense rim edge collapses in the repair projection; repair the overlapping or edge-on boundary run locally".into());
        }
        Ok(Self {
            origin,
            normal,
            u,
            v,
            scale,
            points,
            heights,
        })
    }
}
fn distance(a: Point2<f64>, b: Point2<f64>) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

pub(super) fn fill(
    source: &Mesh,
    mesh: &mut Mesh,
    cycle: &[usize],
    cancel: &dyn Fn() -> bool,
) -> Result<(), String> {
    fill_with_options(source, mesh, cycle, None, cancel)
}

/// Fixed-rim, triangle-only Sculpt Adaptive layout (dense rims or failed seeds).
pub(super) fn fill_triangles(
    source: &Mesh,
    mesh: &mut Mesh,
    cycle: &[usize],
    options: CapOptions,
    cancel: &dyn Fn() -> bool,
) -> Result<(), String> {
    if !(25..=200).contains(&options.spacing) || options.fairing > 100 {
        return Err("Cap spacing must be 25–200% and fairing 0–100%".into());
    }
    fill_with_options(source, mesh, cycle, Some(options), cancel)
}

fn fill_with_options(
    source: &Mesh,
    mesh: &mut Mesh,
    cycle: &[usize],
    adaptive: Option<CapOptions>,
    cancel: &dyn Fn() -> bool,
) -> Result<(), String> {
    let frame = Frame::new(source, cycle)?;
    let mut cdt = Cdt::new();
    let mut boundary = Vec::with_capacity(cycle.len());
    let mut blends = Vec::new();
    for (i, &point) in frame.points.iter().enumerate() {
        if i % 64 == 0 {
            crate::sculpt::fusion::cancelled(cancel)?;
        }
        let h = cdt
            .insert(point)
            .map_err(|e| format!("Dense rim projection is invalid: {e:?}"))?;
        if h.index() != i {
            return Err("Two dense rim vertices coincide in projection; separate the folded boundary before repair".into());
        }
        boundary.push(h);
        blends.push([(cycle[i], 1.), (cycle[i], 0.)]);
    }
    for i in 0..cycle.len() {
        crate::sculpt::fusion::cancelled(cancel)?;
        let edges = cdt.try_add_constraint(boundary[i], boundary[(i + 1) % cycle.len()]);
        if edges.len() != 1 {
            return Err(format!(
                "Dense rim crosses or touches another boundary run at edge {}; repair that overlap locally",
                i + 1
            ));
        }
    }
    let lengths: Vec<_> = (0..cycle.len())
        .map(|i| distance(frame.points[i], frame.points[(i + 1) % cycle.len()]))
        .collect();
    let mut sorted = lengths.clone();
    sorted.sort_by(f64::total_cmp);
    let median = sorted[sorted.len() / 2];
    let perimeter: f64 = lengths.iter().sum();
    let minx = frame
        .points
        .iter()
        .map(|p| p.x)
        .fold(f64::INFINITY, f64::min);
    let maxx = frame
        .points
        .iter()
        .map(|p| p.x)
        .fold(f64::NEG_INFINITY, f64::max);
    let miny = frame
        .points
        .iter()
        .map(|p| p.y)
        .fold(f64::INFINITY, f64::min);
    let maxy = frame
        .points
        .iter()
        .map(|p| p.y)
        .fold(f64::NEG_INFINITY, f64::max);
    let density = adaptive.map_or(1., |o| o.spacing as f64 / 100.);
    let grid_limit = ((GRID_POINTS as f64 / (density * density)) as usize).clamp(16, GRID_POINTS);
    let grid_budget = (ATTRIBUTE_WORK / cycle.len()).clamp(16, grid_limit);
    let mut step = (median * 1.5 * density)
        .max(((maxx - minx) * (maxy - miny) / grid_budget as f64).sqrt() * 1.1);
    while (((maxx - minx) / step).ceil() as usize + 1)
        * (((maxy - miny) / step).ceil() as usize + 1)
        > grid_budget
    {
        step *= 1.05;
    }
    // One close sample per original edge, followed by geometrically graded rows.
    // These are vertices, not additional constraints: concave steps can tessellate
    // locally without forcing an invalid homothetic/radial strip.
    for i in 0..cycle.len() {
        if i % 64 == 0 {
            crate::sculpt::fusion::cancelled(cancel)?;
        }
        let a = frame.points[i];
        let b = frame.points[(i + 1) % cycle.len()];
        let l = lengths[i];
        let spatial = l.hypot(frame.heights[(i + 1) % cycle.len()] - frame.heights[i]);
        insert(
            &mut cdt,
            &mut blends,
            &frame.heights,
            Point2::new(
                (a.x + b.x) * 0.5 - (b.y - a.y) / l * spatial * 0.75,
                (a.y + b.y) * 0.5 + (b.x - a.x) / l * spatial * 0.75,
            ),
            [(cycle[i], 0.5), (cycle[(i + 1) % cycle.len()], 0.5)],
            l * POINT_CLEARANCE,
        )?;
    }
    let mut spacing = median * 2. * density;
    let mut sample_work = cycle.len();
    while spacing < step * 1.5 {
        let count = (perimeter / spacing).ceil() as usize;
        sample_work = sample_work.saturating_add(count);
        if sample_work > MAX_POINTS * 4 {
            return Err("Dense rim sampling varies too sharply for the bounded transition search; regularize only the local rim spacing".into());
        }
        let mut edge = 0;
        let mut before = 0.;
        for sample in 0..count {
            if sample % 64 == 0 {
                crate::sculpt::fusion::cancelled(cancel)?;
            }
            let at = perimeter * (sample as f64 + 0.35) / count as f64;
            while edge + 1 < lengths.len() && before + lengths[edge] < at {
                before += lengths[edge];
                edge += 1;
            }
            let t = ((at - before) / lengths[edge]).clamp(0., 1.);
            let a = frame.points[edge];
            let b = frame.points[(edge + 1) % cycle.len()];
            let l = lengths[edge];
            let p = Point2::new(
                a.x + (b.x - a.x) * t - (b.y - a.y) / l * spacing * 0.75,
                a.y + (b.y - a.y) * t + (b.x - a.x) / l * spacing * 0.75,
            );
            insert(
                &mut cdt,
                &mut blends,
                &frame.heights,
                p,
                [
                    (cycle[edge], (1. - t) as f32),
                    (cycle[(edge + 1) % cycle.len()], t as f32),
                ],
                spacing * POINT_CLEARANCE,
            )?;
        }
        spacing *= 2.;
    }
    let cols = ((maxx - minx) / step).ceil() as usize;
    let rows = ((maxy - miny) / step).ceil() as usize;
    for y in 0..=rows {
        crate::sculpt::fusion::cancelled(cancel)?;
        for x in 0..=cols {
            let p = Point2::new(minx + x as f64 * step, miny + y as f64 * step);
            let (edge, t, d) = nearest_segment(p, &frame.points);
            if d < median * 0.45 {
                continue;
            }
            insert(
                &mut cdt,
                &mut blends,
                &frame.heights,
                p,
                [
                    (cycle[edge], (1. - t) as f32),
                    (cycle[(edge + 1) % cycle.len()], t as f32),
                ],
                step * POINT_CLEARANCE,
            )?;
        }
    }
    crate::sculpt::fusion::cancelled(cancel)?;
    if cdt.num_constraints() != cycle.len()
        || (0..cycle.len())
            .any(|i| !cdt.exists_constraint(boundary[i], boundary[(i + 1) % cycle.len()]))
    {
        return Err("Dense fitting would split an original rim edge; original kept".into());
    }
    // Flood from the outer face, never crossing the original rim constraints.
    let mut adjacency = vec![Vec::new(); cdt.num_all_faces()];
    for edge in cdt.undirected_edges() {
        if !edge.is_constraint_edge() {
            let d = edge.as_directed();
            let a = d.face().index();
            let b = d.rev().face().index();
            adjacency[a].push(b);
            adjacency[b].push(a);
        }
    }
    let mut outside = vec![false; cdt.num_all_faces()];
    let mut todo = vec![cdt.outer_face().index()];
    let mut visits = 0;
    while let Some(f) = todo.pop() {
        visits += 1;
        if visits % 256 == 0 {
            crate::sculpt::fusion::cancelled(cancel)?;
        }
        if !outside[f] {
            outside[f] = true;
            todo.extend(&adjacency[f]);
        }
    }
    let faces: Vec<_> = cdt
        .inner_faces()
        .filter(|f| !outside[f.index()])
        .map(|f| f.vertices().map(|v| v.index()))
        .collect();
    let points: Vec<_> = cdt.vertices().map(|v| v.position()).collect();
    let mut used = vec![false; points.len()];
    for face in &faces {
        for &v in face {
            used[v] = true;
        }
    }
    if used[..cycle.len()].iter().any(|&used| !used) {
        return Err("Dense tessellation dropped a rim vertex; original kept".into());
    }
    let heights = fit_heights(&points, &faces, &frame.heights, &used, cancel)?;
    let first_face = mesh.triangles.len();
    let first_quad = mesh.quads.len();
    let added = used.iter().skip(cycle.len()).filter(|&&v| v).count();
    if mesh.vertices.len() + added > max_vertices()
        || mesh.triangles.len() + faces.len() > max_triangles()
    {
        return Err("Dense patch exceeds the configured mesh capacity; increase capacity or divide the repair".into());
    }
    let first_vertex = mesh.vertices.len();
    let mut vertices = vec![usize::MAX; points.len()];
    vertices[..cycle.len()].copy_from_slice(cycle);
    for i in cycle.len()..points.len() {
        if i % 64 == 0 {
            crate::sculpt::fusion::cancelled(cancel)?;
        }
        if used[i] {
            let p = points[i];
            let position = frame.origin
                + frame.u * (p.x as f32 * frame.scale)
                + frame.v * (p.y as f32 * frame.scale)
                + frame.normal * (heights[i] as f32 * frame.scale);
            vertices[i] = mesh.append_blend(source, &blends[i], position);
        }
    }
    let triangles: Vec<_> = faces.iter().map(|f| f.map(|v| vertices[v])).collect();
    if let Some(options) = adaptive {
        crate::sculpt::fusion::cancelled(cancel)?;
        if options.fairing > 0 {
            super::caps::fair_cap_interior(
                mesh,
                &triangles,
                first_vertex,
                (median * frame.scale as f64 * density * 0.15) as f32,
                options.fairing as f32 / 100.,
            );
        }
        crate::sculpt::fusion::cancelled(cancel)?;
    }
    let worst = triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|v| mesh.vertices[v]);
            let cross = (b - a).cross(c - a);
            let longest = [(b - a), (c - b), (a - c)]
                .into_iter()
                .map(|e| e.dot(e))
                .fold(0_f32, f32::max);
            (
                if longest.is_finite() && cross.len().is_finite() {
                    longest / cross.len()
                } else {
                    f32::INFINITY
                },
                cross.dot(frame.normal),
            )
        })
        .fold((0_f32, f32::INFINITY), |(aspect, orientation), (a, o)| {
            (aspect.max(a), orientation.min(o))
        });
    let (aspect, orientation) = worst;
    if aspect > 20. || orientation <= frame.scale * frame.scale * 1e-10 {
        return Err(format!(
            "Dense patch has a narrow or folded rendered face (worst aspect {aspect:.1}, limit 20); regularize the local rim spacing or divide this opening"
        ));
    }
    if adaptive.is_some() {
        for (i, face) in triangles.iter().enumerate() {
            if i % 128 == 0 {
                crate::sculpt::fusion::cancelled(cancel)?;
            }
            mesh.push_polygon(face, 0, false);
        }
        return Ok(());
    }
    pair_general(mesh, &triangles, frame.normal, cancel)?;
    super::sculpt_quads::quality(mesh, first_quad, first_face, frame.normal, frame.scale)?;
    let quads = mesh.quads.len() - first_quad;
    let singles = mesh.triangles.len() - first_face - 2 * quads;
    if quads < singles {
        return Err(format!(
            "Dense layout is not quad-dominant ({quads} quads, {singles} triangles); regularize the local rim sampling or repair smaller regions"
        ));
    }
    Ok(())
}

fn insert(
    cdt: &mut Cdt,
    blends: &mut Vec<Blend>,
    boundary_heights: &[f64],
    point: Point2<f64>,
    blend: Blend,
    clearance: f64,
) -> Result<(), String> {
    if cdt.num_vertices() >= MAX_POINTS {
        return Err(format!(
            "Dense patch reached its {MAX_POINTS}-point fitting budget; repair smaller regions"
        ));
    }
    let local = match cdt.locate(point) {
        PositionInTriangulation::OnVertex(_) => return Ok(()),
        PositionInTriangulation::OnEdge(e) => {
            let e = cdt.directed_edge(e);
            if e.is_constraint_edge() {
                return Ok(());
            }
            for face in [e.face(), e.rev().face()] {
                if let Some(face) = face.as_inner()
                    && face.adjacent_edges().iter().any(|e| {
                        e.is_constraint_edge() && {
                            let [a, b] = e.vertices().map(|v| v.position());
                            boundary_sliver(
                                a,
                                b,
                                point,
                                boundary_heights[e.from().index()]
                                    - boundary_heights[e.to().index()],
                            )
                        }
                    })
                {
                    return Ok(());
                }
            }
            e.vertices()
                .into_iter()
                .map(|v| v.position())
                .collect::<Vec<_>>()
        }
        PositionInTriangulation::OnFace(f) => {
            let face = cdt.face(f);
            if face.adjacent_edges().iter().any(|e| {
                e.is_constraint_edge() && {
                    let [a, b] = e.vertices().map(|v| v.position());
                    boundary_sliver(
                        a,
                        b,
                        point,
                        boundary_heights[e.from().index()] - boundary_heights[e.to().index()],
                    )
                }
            }) {
                return Ok(());
            }
            face.vertices().into_iter().map(|v| v.position()).collect()
        }
        PositionInTriangulation::OutsideOfConvexHull(e) => cdt
            .directed_edge(e)
            .vertices()
            .into_iter()
            .map(|v| v.position())
            .collect(),
        PositionInTriangulation::NoTriangulation => {
            return Err("Dense rim does not enclose a projected region".into());
        }
    };
    if local.iter().any(|&p| distance(point, p) < clearance) {
        return Ok(());
    }
    let h = cdt
        .insert(point)
        .map_err(|e| format!("Dense patch point insertion failed: {e:?}"))?;
    if h.index() == blends.len() {
        blends.push(blend);
    }
    Ok(())
}
// A sample very close to a *different* fixed edge would force a sliver that
// Delaunay flips cannot remove. Skip that sample rather than weakening gates.
fn boundary_sliver(a: Point2<f64>, b: Point2<f64>, p: Point2<f64>, height_delta: f64) -> bool {
    let area = ((b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)).abs();
    let longest = distance(a, b).max(distance(b, p)).max(distance(p, a));
    let length = distance(a, b);
    let stretch = length.hypot(height_delta) / length;
    area <= 1e-14 || longest * longest / area * stretch > 12.
}
fn nearest_segment(p: Point2<f64>, rim: &[Point2<f64>]) -> (usize, f64, f64) {
    let mut best = (0, 0., f64::INFINITY);
    for i in 0..rim.len() {
        let a = rim[i];
        let b = rim[(i + 1) % rim.len()];
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
        let d = (p.x - a.x - t * dx).hypot(p.y - a.y - t * dy);
        if d < best.2 {
            best = (i, t, d);
        }
    }
    best
}

fn fit_heights(
    points: &[Point2<f64>],
    faces: &[[usize; 3]],
    boundary: &[f64],
    used: &[bool],
    cancel: &dyn Fn() -> bool,
) -> Result<Vec<f64>, String> {
    let mut edges: Vec<_> = faces
        .iter()
        .flat_map(|&[a, b, c]| [edge(a, b), edge(b, c), edge(c, a)])
        .collect();
    edges.sort_unstable();
    edges.dedup();
    let mut graph = vec![Vec::new(); points.len()];
    for [a, b] in edges {
        let w = 1. / distance(points[a], points[b]).max(1e-12);
        graph[a].push((b, w));
        graph[b].push((a, w));
    }
    let unknown: Vec<_> = (boundary.len()..points.len())
        .filter(|&v| used[v])
        .collect();
    let mut ids = vec![usize::MAX; points.len()];
    for (i, &v) in unknown.iter().enumerate() {
        ids[v] = i;
    }
    let mut diag = vec![0.; unknown.len()];
    let mut rhs = diag.clone();
    for (i, &v) in unknown.iter().enumerate() {
        for &(u, w) in &graph[v] {
            diag[i] += w;
            if u < boundary.len() {
                rhs[i] += w * boundary[u];
            }
        }
    }
    let apply = |values: &[f64]| -> Vec<f64> {
        unknown
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                diag[i] * values[i]
                    - graph[v]
                        .iter()
                        .filter(|&&(u, _)| ids[u] != usize::MAX)
                        .map(|&(u, w)| w * values[ids[u]])
                        .sum::<f64>()
            })
            .collect()
    };
    let mean = boundary.iter().sum::<f64>() / boundary.len() as f64;
    let mut x = vec![mean; unknown.len()];
    let ax = apply(&x);
    let mut residual: Vec<_> = rhs.iter().zip(ax).map(|(&b, a)| b - a).collect();
    let mut z: Vec<_> = residual.iter().zip(&diag).map(|(&r, &d)| r / d).collect();
    let mut direction = z.clone();
    let mut rz = residual.iter().zip(&z).map(|(&r, &z)| r * z).sum::<f64>();
    let converged = |r: &[f64]| r.iter().zip(&diag).all(|(&r, &d)| (r / d).abs() < 1e-6);
    for _ in 0..384 {
        crate::sculpt::fusion::cancelled(cancel)?;
        if converged(&residual) {
            break;
        }
        let ad = apply(&direction);
        let denominator = direction.iter().zip(&ad).map(|(&p, &a)| p * a).sum::<f64>();
        if !denominator.is_finite() || denominator <= 0. {
            return Err(
                "Dense patch height fit is singular; separate overlapping boundary runs".into(),
            );
        }
        let alpha = rz / denominator;
        for i in 0..x.len() {
            x[i] += alpha * direction[i];
            residual[i] -= alpha * ad[i];
            z[i] = residual[i] / diag[i];
        }
        let next = residual.iter().zip(&z).map(|(&r, &z)| r * z).sum::<f64>();
        let beta = next / rz;
        for i in 0..direction.len() {
            direction[i] = z[i] + beta * direction[i];
        }
        rz = next;
    }
    if !converged(&residual) {
        return Err("Dense patch height fit reached its iteration budget; divide the opening or regularize its rim sampling".into());
    }
    let mut heights = vec![mean; points.len()];
    heights[..boundary.len()].copy_from_slice(boundary);
    for (i, &v) in unknown.iter().enumerate() {
        heights[v] = x[i];
    }
    Ok(heights)
}

fn quad_for(mesh: &Mesh, a: [usize; 3], b: [usize; 3], n: Vec3) -> Option<([usize; 4], f32)> {
    let i = (0..3).find(|&i| !b.contains(&a[i]))?;
    let [tip, u, v] = [a[i], a[(i + 1) % 3], a[(i + 2) % 3]];
    let opposite = b.into_iter().find(|&w| w != u && w != v)?;
    let q = [u, opposite, v, tip];
    let p = q.map(|i| mesh.vertices[i]);
    let mut score = 1_f32;
    for i in 0..4 {
        let a = p[(i + 1) % 4] - p[i];
        let b = p[(i + 2) % 4] - p[(i + 1) % 4];
        let corner = a.cross(b).dot(n) / (a.len() * b.len());
        if !corner.is_finite() || corner < 0.12 || a.len().max(b.len()) / a.len().min(b.len()) > 10.
        {
            return None;
        }
        score = score.min(corner);
    }
    let a = (p[1] - p[0]).cross(p[2] - p[0]).norm();
    let b = (p[2] - p[0]).cross(p[3] - p[0]).norm();
    (a.dot(b) >= 0.5).then_some((q, score))
}
fn pair_general(
    mesh: &mut Mesh,
    faces: &[[usize; 3]],
    normal: Vec3,
    cancel: &dyn Fn() -> bool,
) -> Result<(), String> {
    let mut first = BTreeMap::new();
    let mut choices = Vec::new();
    let mut graph = vec![Vec::new(); faces.len()];
    for (i, &[a, b, c]) in faces.iter().enumerate() {
        if i % 128 == 0 {
            crate::sculpt::fusion::cancelled(cancel)?;
        }
        for key in [edge(a, b), edge(b, c), edge(c, a)] {
            if let Some(j) = first.insert(key, i)
                && let Some((q, score)) = quad_for(mesh, faces[j], faces[i], normal)
            {
                let k = choices.len();
                choices.push((score, j, i, q));
                graph[j].push(k);
                graph[i].push(k);
            }
        }
    }
    let mut order: Vec<_> = (0..choices.len()).collect();
    order.sort_by(|&a, &b| choices[b].0.total_cmp(&choices[a].0).then(a.cmp(&b)));
    let mut partner = vec![None; faces.len()];
    for k in order {
        let (_, a, b, _) = choices[k];
        if partner[a].is_none() && partner[b].is_none() {
            partner[a] = Some(k);
            partner[b] = Some(k);
        }
    }
    // Bounded length-three augmenting paths work on cyclic triangulation duals.
    // This is deliberately not Modeling's boundary-only tree matcher.
    for _ in 0..3 {
        for a in 0..faces.len() {
            if a % 128 == 0 {
                crate::sculpt::fusion::cancelled(cancel)?;
            }
            if partner[a].is_some() {
                continue;
            }
            'search: for &ab in &graph[a] {
                let (_, u, v, _) = choices[ab];
                let b = if u == a { v } else { u };
                let Some(bc) = partner[b] else {
                    partner[a] = Some(ab);
                    partner[b] = Some(ab);
                    break;
                };
                let (_, u, v, _) = choices[bc];
                let c = if u == b { v } else { u };
                for &cd in &graph[c] {
                    let (_, u, v, _) = choices[cd];
                    let d = if u == c { v } else { u };
                    if d != a && partner[d].is_none() {
                        partner[a] = Some(ab);
                        partner[b] = Some(ab);
                        partner[c] = Some(cd);
                        partner[d] = Some(cd);
                        break 'search;
                    }
                }
            }
        }
    }
    for (i, &face) in faces.iter().enumerate() {
        match partner[i] {
            Some(k) => {
                let (_, a, b, q) = choices[k];
                if i == a.min(b) {
                    mesh.push_polygon(&q, 0, false);
                }
            }
            None => mesh.push_polygon(&face, 0, false),
        }
    }
    Ok(())
}

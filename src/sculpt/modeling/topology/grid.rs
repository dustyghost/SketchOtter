//! Structured quad caps with one grid edge per rim edge.
use super::*;

pub(super) fn fill(
    source: &Mesh,
    mesh: &mut Mesh,
    cycle: &[usize],
    normal: Vec3,
    scale: f32,
    options: CapOptions,
) -> Result<(), String> {
    let count = cycle.len();
    if count < 4 || !count.is_multiple_of(2) {
        return Err("Grid Fill needs an even rim of at least four edges. Try Quad-oriented for this opening.".into());
    }
    let half = count / 2;
    if options.grid_span >= half {
        return Err(format!(
            "First side must use 1–{} edges, or 0 for Auto.",
            half - 1
        ));
    }
    let points: Vec<_> = cycle
        .iter()
        .map(|&vertex| source.vertices[vertex])
        .collect();
    let turns: Vec<_> = (0..count)
        .map(|i| {
            let incoming = (points[i] - points[(i + count - 1) % count]).norm();
            let outgoing = (points[(i + 1) % count] - points[i]).norm();
            incoming.cross(outgoing).dot(normal)
        })
        .collect();
    let corners = |start, width| {
        [
            start,
            (start + width) % count,
            (start + half) % count,
            (start + half + width) % count,
        ]
    };
    // Prefer real corners, with a small bias toward balanced row counts for smooth rims.
    let rank = |start, width: usize| {
        let corners = corners(start, width);
        corners.into_iter().map(|corner| turns[corner]).sum::<f32>()
            + 0.025 * width.min(half - width) as f32 / half as f32
    };
    let auto = options.grid_span == 0;
    let mut layouts = Vec::new();
    for width in 1..half {
        if !auto && options.grid_span != width {
            continue;
        }
        for start in 0..count {
            let indices = corners(start, width);
            // Opposite starts are equivalent. A quarter turn is also equivalent
            // when the artist lets the tool choose the span.
            if start > indices[2] || auto && indices.iter().any(|&i| start > i) {
                continue;
            }
            layouts.push((rank(start, width), start, width));
        }
    }
    layouts.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    let mut hit_capacity = false;
    for &(_, start, width) in layouts
        .iter()
        .take(if options.grid_offset == 0 { 24 } else { 1 })
    {
        let start = (start + options.grid_offset % count) % count;
        let height = half - width;
        if mesh.vertices.len() + (width - 1) * (height - 1) > max_vertices()
            || mesh.triangles.len() + 2 * width * height > max_triangles()
        {
            hit_capacity = true;
            continue;
        }
        if let Some(grid) = layout(source, cycle, start, width, height, normal, scale) {
            grid.append(source, mesh);
            return Ok(());
        }
    }
    if hit_capacity {
        return Err("A compatible grid layout exceeds the mesh capacity. Try a smaller first side or Quad-oriented.".into());
    }
    Err("The grid folds or collapses on this rim. Change Corner offset or First side, or choose Quad-oriented.".into())
}

struct Grid {
    width: usize,
    height: usize,
    points: Vec<Vec3>,
    rim: Vec<Option<usize>>,
}

impl Grid {
    fn idx(&self, x: usize, y: usize) -> usize {
        y * (self.width + 1) + x
    }

    fn cells(&self) -> impl Iterator<Item = [usize; 4]> + '_ {
        (0..self.height).flat_map(move |y| {
            (0..self.width).map(move |x| {
                [
                    self.idx(x, y),
                    self.idx(x + 1, y),
                    self.idx(x + 1, y + 1),
                    self.idx(x, y + 1),
                ]
            })
        })
    }

    fn sides(&self, x: usize, y: usize) -> [usize; 4] {
        [
            self.idx(x, 0),
            self.idx(x, self.height),
            self.idx(0, y),
            self.idx(self.width, y),
        ]
    }

    fn append(&self, source: &Mesh, mesh: &mut Mesh) {
        let mut vertices = vec![0; self.points.len()];
        for y in 0..=self.height {
            for x in 0..=self.width {
                let i = self.idx(x, y);
                vertices[i] = self.rim[i].unwrap_or_else(|| {
                    let u = x as f32 / self.width as f32;
                    let v = y as f32 / self.height as f32;
                    // Average the two opposite-side attribute interpolations.
                    let weights = [1. - v, v, 1. - u, u];
                    let sides = self.sides(x, y);
                    let blend = std::array::from_fn::<_, 4, _>(|k| {
                        (self.rim[sides[k]].unwrap(), 0.5 * weights[k])
                    });
                    mesh.append_blend(source, &blend, self.points[i])
                });
            }
        }
        for cell in self.cells() {
            mesh.push_polygon(&cell.map(|i| vertices[i]), 0, false);
        }
    }
}

fn layout(
    source: &Mesh,
    cycle: &[usize],
    start: usize,
    width: usize,
    height: usize,
    normal: Vec3,
    scale: f32,
) -> Option<Grid> {
    let size = (width + 1) * (height + 1);
    let mut grid = Grid {
        width,
        height,
        points: vec![Vec3::default(); size],
        rim: vec![None; size],
    };
    let count = cycle.len();
    for y in 0..=height {
        for x in 0..=width {
            let offset = if y == 0 {
                x
            } else if x == width {
                width + y
            } else if y == height {
                2 * width + height - x
            } else if x == 0 {
                count - y
            } else {
                continue;
            };
            let i = grid.idx(x, y);
            let vertex = cycle[(start + offset) % count];
            grid.rim[i] = Some(vertex);
            grid.points[i] = source.vertices[vertex];
        }
    }
    let corners = [
        grid.idx(0, 0),
        grid.idx(width, 0),
        grid.idx(0, height),
        grid.idx(width, height),
    ];
    let origin = grid.points[corners[0]];
    let lerp = |a: Vec3, b: Vec3, t: f32| a + (b - a) * t;
    let [a, b, c, d] = corners.map(|i| grid.points[i] - origin);
    for y in 1..height {
        for x in 1..width {
            let u = x as f32 / width as f32;
            let v = y as f32 / height as f32;
            let [bottom, top, left, right] = grid.sides(x, y).map(|i| grid.points[i] - origin);
            // Discrete Coons patch. The bilinear corner surface is present in
            // both side interpolations, so subtract it once.
            let i = grid.idx(x, y);
            grid.points[i] = origin + lerp(bottom, top, v) + lerp(left, right, u)
                - lerp(lerp(a, b, u), lerp(c, d, u), v);
        }
    }
    let min_area = scale * scale * 1e-10;
    let valid = grid.cells().all(|cell| {
        let points = cell.map(|i| grid.points[i]);
        (0..4).all(|i| {
            let ab = points[(i + 1) % 4] - points[i];
            let bc = points[(i + 2) % 4] - points[(i + 1) % 4];
            ab.cross(bc).dot(normal) > min_area
        })
    });
    valid.then_some(grid)
}

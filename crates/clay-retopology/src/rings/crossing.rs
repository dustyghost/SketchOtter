//! Additional conservative screen for proper intersections on the actual
//! render triangles. Shared vertices and coplanar contact are out of scope.
use super::*;

fn pierces(a: [V; 3], b: [V; 3]) -> bool {
    let normal = (b[1] - b[0]).cross(b[2] - b[0]);
    let d = a.map(|p| normal.dot(p - b[0]));
    (0..3).any(|i| {
        let j = (i + 1) % 3;
        if d[i] * d[j] >= 0. {
            return false;
        }
        let p = a[i].lerp(a[j], d[i] / (d[i] - d[j]));
        (0..3).all(|k| (b[(k + 1) % 3] - b[k]).cross(p - b[k]).dot(normal) > 0.)
    })
}

pub(super) fn screen(layout: &Layout, cancel: &dyn Fn() -> bool) -> Result<()> {
    let mut boxes: Vec<_> = layout
        .triangles
        .iter()
        .map(|&f| {
            let [a, b, c] = f.map(|j| layout.positions[j]);
            (a.min(b).min(c), a.max(b).max(c), f)
        })
        .collect();
    boxes.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
    let mut work = 0;
    for (i, &(lo, hi, f)) in boxes.iter().enumerate() {
        if i % 128 == 0 {
            check(cancel)?;
        }
        for &(a, b, g) in &boxes[i + 1..] {
            if a.x > hi.x {
                break;
            }
            work += 1;
            if work % 4096 == 0 {
                check(cancel)?;
            }
            ensure(
                work <= 20_000_000,
                "Loop crossing check exceeded work limit",
            )?;
            if a.y > hi.y
                || a.z > hi.z
                || b.y < lo.y
                || b.z < lo.z
                || f.iter().any(|j| g.contains(j))
            {
                continue;
            }
            let x = f.map(|j| layout.positions[j]);
            let y = g.map(|j| layout.positions[j]);
            ensure(
                !pierces(x, y) && !pierces(y, x),
                "Loop patch intersects another surface",
            )?;
        }
    }
    Ok(())
}

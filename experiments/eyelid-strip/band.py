"""Annular patches around closed surface guides, using local mesh units."""

import itertools
from dataclasses import dataclass

import numpy as np
from numpy.linalg import norm
from scipy.sparse import csr_matrix
from scipy.sparse.csgraph import breadth_first_order, dijkstra, maximum_flow
from scipy.spatial import cKDTree
from strip import Source, quality, sample, unit
from study import crossings


def graph(q):
    a, b = q.ravel(), np.roll(q, -1, axis=1).ravel()
    key = a * (q.max() + 1) + b
    rev = b * (q.max() + 1) + a
    ids = key.argsort()
    opp = ids[np.searchsorted(key[ids], rev)]
    require(
        np.array_equal(key[opp], rev) and len(np.unique(key)) == len(key),
        "Non-manifold edges",
    )
    return opp.reshape(-1, 4) // 4


def cut(v, q, g, mirrored):
    c = v[q].mean(1)
    adj = graph(q)
    tree = cKDTree(c)
    seeds = tree.query(g)[1]
    h = np.median(norm(np.roll(v[q[seeds]], -1, axis=1) - v[q[seeds]], axis=2))
    require(
        h > 0 and norm(np.roll(g, 1, axis=0) - g, axis=1).sum() / h <= 300,
        "Outside local sampling range",
    )
    path = sample(
        g, int(np.ceil(norm(np.roll(g, 1, axis=0) - g, axis=1).sum() / h * 5))
    )
    ids = tree.query(path)[1]
    # Edge-connected face distances, seeded using sub-edge samples.
    L = len(q)
    i = np.arange(L).repeat(4)
    j = adj.ravel()
    d = norm(c[i] - c[j], axis=1) / h
    seeds = np.unique(ids)
    edges = csr_matrix(
        (
            np.r_[d, cKDTree(path).query(c[seeds])[0] / h],
            (np.r_[i, np.full(len(seeds), L)], np.r_[j, seeds]),
        ),
        shape=(L + 1, L + 1),
    )
    distance, _ = dijkstra(edges, indices=L, limit=8, return_predecessors=True)
    dist = distance[:-1]
    tangent = unit(np.roll(path, -1, axis=0) - np.roll(path, 1, axis=0))
    k = cKDTree(path).query(c)[1]
    normal = unit(np.cross(v[q[:, 2]] - v[q[:, 0]], v[q[:, 3]] - v[q[:, 1]]))
    left = unit(np.cross(normal[ids], tangent))
    if (left * (path.mean(0) - path)).sum() < 0:
        left *= -1
    inside = ((c - path[k]) * left[k]).sum(1) > 0
    # Remove a narrow guide corridor, then classify its two sides.
    from scipy.sparse.csgraph import connected_components

    clear = dist > 0.8
    keep = clear[i] & clear[j]
    shell = csr_matrix((d[keep], (i[keep], j[keep])), shape=(L, L))
    labels = connected_components(shell, directed=False)[1]
    disk = len(np.unique(labels[clear])) > 1
    rim = clear & ~clear[adj].all(1)
    depth = dijkstra(shell, indices=np.where(rim & inside)[0], limit=7, min_only=True)
    width = max(1.6, min(4.8, len(path) / 5 / (2 * np.pi) * 1.15)) if not disk else 1.75
    score = np.clip(np.maximum(1.75 - dist, width - 1.3 - depth), -4, 3)
    if disk:
        # Preserve the central fan on the smaller side even on coarse meshes.
        parts, sizes = np.unique(labels[clear], return_counts=True)
        island = labels == parts[sizes.argmin()]
        center = np.where(island, dist, -1).argmax()
        if dist[center] < 3.5:
            corners = q[center]
            anchor = corners[norm(v[corners] - path.mean(0), axis=1).argmin()]
            score[(q == anchor).any(1)] = -10
    if mirrored:
        score[c[:, 0] <= 0] = -10
    cap = csr_matrix(
        (
            np.r_[np.full(len(i), 70), np.abs(score) * 100].astype(np.int32),
            (
                np.r_[i, np.where(score > 0, L, np.arange(L))],
                np.r_[j, np.where(score > 0, np.arange(L), L + 1)],
            ),
        ),
        shape=(L + 2, L + 2),
    )
    residual = cap - maximum_flow(cap, L, L + 1).flow
    residual.eliminate_zeros()
    mask = np.isin(
        np.arange(L), breadth_first_order(residual, L, return_predecessors=False)
    )
    mask = straighten(q, mask, score)
    # Absorb malformed adjacent quads instead of sliding one of their corners.
    touching = np.isin(q, q[mask]).any(1)
    mask |= touching & (quality(v[q]).min(1) <= 0) & (score > -4)
    return mask, h, disk


def straighten(q, mask, score):
    # Parallel edges along an exposed grid line can slide by a single cell as
    # a unit. Only accept a strict decrease in both turns and weighted energy.
    adj = graph(q)
    degree = np.bincount(q.ravel())

    def penalties(m):
        count = np.bincount(q[~m].ravel(), minlength=len(degree))
        return np.where((count > 0) & (count < degree), abs(count - 2), 0)

    initial = mask.copy()
    for adding in (True, False):
        boundary = np.where((mask == adding)[:, None] & (mask[adj] != adding))
        side = adj[boundary] if adding else boundary[0]
        runs = {}
        for a, b, id in zip(q[boundary], q[boundary[0], (boundary[1] + 1) % 4], side):
            runs[a] = (b, id)
        outside = np.bincount(q[~mask].ravel(), minlength=len(degree))
        for start in runs:
            if outside[start] == 2:
                continue
            cells = []
            a = start
            seen = set()
            while a in runs:
                require(a not in seen, "Pinched boundary run")
                seen.add(a)
                a, id = runs[a]
                cells.append(id)
                if outside[a] != 2 or a == start:
                    break
            ids = np.unique(cells)
            if np.any(mask[ids] == adding) or np.any(abs(score[ids]) > 1.25):
                continue
            candidate = mask.copy()
            candidate[ids] = adding
            gain = penalties(mask).sum() - penalties(candidate).sum()
            if (
                gain > 0
                and gain + np.sum(score[ids] * (1 if adding else -1)) > 0
                and np.all(initial[ids] != adding)
            ):
                mask = candidate
    return mask


def section(src, start, tangent, inward, reach):
    # Follow the source intersection, in order from the guide toward the inner boundary.
    dist = (src.tri - start) @ tangent
    i, j = np.where((dist > 0) & (np.roll(dist, -1, axis=1) <= 0))
    k = ((dist[i] <= 0) & (np.roll(dist[i], -1, axis=1) > 0)).argmax(1)

    def crossing(column):
        nxt = (column + 1) % 3
        t = dist[i, column] / (dist[i, column] - dist[i, nxt])
        return src.tri[i, column] * (1 - t[:, None]) + src.tri[i, nxt] * t[:, None]

    a, b = crossing(j), crossing(k)
    link = cKDTree(a).query(b)[1]
    u = norm(a - start, axis=1).argmin()
    seq = []
    visited = set()
    while u not in visited:
        visited.add(u)
        seq.append(u)
        u = link[u]
    require(u == seq[0] and len(seq) >= 3, "Ambiguous source section")
    p = a[seq]
    if (p[1] - p[-1]) @ inward < 0:
        p = np.vstack([p[0], p[:0:-1]])
    length = np.r_[0, norm(np.diff(p, axis=0), axis=1).cumsum()]
    require(length[-1] > reach, "Short source section")
    at = np.linspace(0, reach, 25)
    return np.array([np.interp(at, length, y) for y in p.T]).T


def boundaries(q, mask):
    adj = graph(q)
    i, j = np.where(mask[:, None] & ~mask[adj])
    links = dict(zip(q[i, j], q[i, (j + 1) % 4]))
    require(len(links) == len(i) == len(set(links.values())), "Pinched band")
    cycles = []
    while links:
        u = next(iter(links))
        cycle = []
        while u in links:
            cycle.append(u)
            u = links.pop(u)
        require(u == cycle[0], "Open band")
        cycles.append(np.array(cycle))
    require(len(cycles) == 2, "Guide needs two separate boundaries")
    inner, outer = sorted(cycles, key=len)
    inner = inner[::-1]
    return inner, outer


def build(src, g, v, q, target, mirrored, plan=None):
    mask, h, disk = cut(v, q, g, mirrored) if plan is None else plan.region
    inner, outer = boundaries(q, mask)
    center = g.mean(0)
    if (
        np.dot(
            np.cross(v[outer] - center, np.roll(v[outer], -1, axis=0) - center).sum(0),
            np.cross(g - center, np.roll(g, -1, axis=0) - center).sum(0),
        )
        < 0
    ):
        g = g[::-1]
    length = norm(np.roll(g, 1, axis=0) - g, axis=1).sum()
    budget = (
        mask.sum()
        + (target - len(q)) // (2 if mirrored else 1)
        - (len(inner) + len(outer)) // 2
    )
    count = 3 if disk else 2 + round(min(4.8, length / h / (2 * np.pi) * 1.15) * 0.65)
    desired = length / h
    if plan is not None:
        count, desired = plan.dimensions(count, desired, budget)
    n = min(round(desired), budget // count)
    n -= (n - len(inner)) % 2

    require(
        6 <= n <= 256 and n * h >= length * 0.52,
        "Insufficient or excessive segment count",
    )
    if plan is not None and plan.shared:
        points = plan.bridge(src, v, outer, inner, n)
    else:
        points = single_rows(src, v, q, g, n, h, disk, count, plan)
    return assemble(src, v, q, mask, inner, outer, mirrored, points, plan)


def single_rows(src, v, q, g, n, h, disk, count, plan):
    length = norm(np.roll(g, 1, axis=0) - g, axis=1).sum()
    guide = sample(g, n) if plan is None else plan.sample(g, n)
    t = unit(np.roll(guide, -1, axis=0) - np.roll(guide, 1, axis=0))
    near = cKDTree(v[q].mean(1)).query(guide)[1]
    normal = unit(
        np.cross(v[q[near, 2]] - v[q[near, 0]], v[q[near, 3]] - v[q[near, 1]])
    )
    inward = unit(np.cross(normal, t))
    points = [src.project(guide - 0.7 * h * inward), guide]
    reach = (1.5 if disk else min(4.0, length / h / (2 * np.pi))) * h
    profiles = []
    for p, a, b in zip(guide, t, inward):
        line = section(src, p, a, b, reach)
        bend = norm(np.cross(line - line[0], line[-1] - line[0]), axis=1)
        peak = np.clip(bend.argmax(), 7, 14)
        at = {
            3: [11],
            4: [peak, (24 + peak) // 2],
            5: [peak // 2, peak, (24 + peak) // 2],
        }[count]
        profiles.append(line[at])
    for p in np.array(profiles).transpose(1, 0, 2):
        fair = 0.5 * p + 0.25 * (np.roll(p, 1, axis=0) + np.roll(p, -1, axis=0))
        points.append(0.7 * fair + 0.3 * src.project(fair))
    return points if plan is None else plan.support(points)


def assemble(src, v, q, mask, inner, outer, mirrored, points, plan):
    count, n = len(points), len(points[0])
    rows = np.arange(count * n).reshape(-1, n) + len(v)
    w = np.vstack([v, *points])
    outside = np.bincount(q[~mask].ravel(), minlength=len(v))
    outside = np.r_[outside, np.full(rows.size, 2)]
    patch = list(stitch(w, outer, rows[0], outside, mirrored))
    for a, b in itertools.pairwise(rows):
        patch.extend(np.stack([a, np.roll(a, -1), np.roll(b, -1), b], 1))
    patch.extend(stitch(w, rows[-1], inner, outside, mirrored))
    patch = np.array(patch)
    if mirrored:
        sign = np.array([-1, 1, 1])
        dist, mirror = cKDTree(v).query(v * sign)
        require(dist.max() == 0, "Asymmetric input")
        twin = cKDTree(v[q].mean(1)).query(v[q[mask]].mean(1) * sign)[1]
        require(not mask[twin].any(), "Overlapping patches")
        mask[twin] = True
        flip = np.r_[mirror, rows.ravel() + rows.size]
        patch = np.vstack([patch, flip[patch[:, ::-1]]])
        w = np.vstack([w, w[len(v) :] * sign])
    faces = np.vstack([q[~mask], patch])
    used, idx = np.unique(faces, return_inverse=True)
    w = w[used]
    f = idx.reshape(-1, 4)
    rows = np.searchsorted(used, rows)
    k = len(patch)
    free = np.setdiff1d(f[-k:], rows[1:-1])
    if mirrored:
        free = free[w[free, 0] >= 0]
        seam = free[w[free, 0] == 0]
        twin = cKDTree(w).query(w[free] * sign)[1]
    a, b = f.ravel(), np.roll(f, -1, axis=1).ravel()
    initial = w[free].copy()
    for _ in range(8):
        avg = np.zeros_like(w)
        np.add.at(avg, a, w[b])
        avg = avg[free] / np.bincount(a)[free, None]
        w[free] = src.project(0.35 * w[free] + 0.55 * avg + 0.1 * initial)
        if mirrored:
            w[seam, 0] = 0
            w[twin] = w[free] * sign
    # The Laplacian can flatten a transition corner. Push only weak corners
    # along the gradient of their signed area, holding constrained rows fixed.
    local = f[np.isin(f, free).any(1)]
    p = w[local]
    normal = unit(np.cross(p[:, 2] - p[:, 0], p[:, 3] - p[:, 1]))
    direction = np.zeros_like(w)
    for j in range(4):
        a, b, c = p[:, j - 1], p[:, j], p[:, (j + 1) % 4]
        area = (np.cross(c - b, a - b) * normal).sum(1)
        goal = 0.2 * (((a - b) ** 2 + (c - b) ** 2).sum(1))
        push = np.maximum(goal - area, 0)[:, None]
        grads = np.array(
            [np.cross(normal, c - b), np.cross(normal, a - c), np.cross(normal, b - a)]
        )
        weight = push / ((grads**2).sum((0, 2))[:, None].clip(1e-14))
        for ids, grad in zip(
            [local[:, j - 1], local[:, j], local[:, (j + 1) % 4]], grads
        ):
            np.add.at(direction, ids, grad * weight)
    w[free] = src.project(w[free] + direction[free])
    if mirrored:
        w[seam, 0] = 0
        w[twin] = w[free] * sign
    fixed = np.setdiff1d(f, f[-k:])
    require(np.array_equal(w[fixed], v[used[fixed]]), "Exterior moved")
    if plan is not None:
        plan.used = used
    return w, f, rows, k


def stitch(v, a, b, outside, mirrored):
    """Shortest path across a pair of cycles. Each step consumes two edges."""
    i, j = np.unravel_index(norm(v[a, None] - v[b], axis=-1).argmin(), (len(a), len(b)))
    a, b = np.roll(a, -i), np.roll(b, -j)
    m, n = len(a), len(b)
    scale = norm(np.roll(v[a], 1, axis=0) - v[a], axis=1).mean()
    cost = np.full((m + 1, n + 1), np.inf)
    cost[0, 0] = 0
    prev = {}
    for total in range(0, m + n, 2):
        for di, dj in [(1, 1), (2, 0), (0, 2)]:
            if (di - dj) * (m - n) < 0:
                continue
            i = np.arange(max(0, total - n + dj), min(m - di, total) + 1)
            if not len(i):
                continue
            j = total - i
            f = np.stack(
                [a[(i + k) % m] for k in range(di + 1)]
                + [b[(j + k) % n] for k in range(dj, -1, -1)],
                1,
            )
            s = quality(v[f]).min(1)
            span = norm(v[f[:, 0]] - v[f[:, -1]], axis=1) / scale
            # A two-edge turn removes one incident face on the longer
            # cycle and adds one on the shorter cycle.
            turn = np.zeros(len(i))
            if di != dj:
                lose, gain = (f[:, 1], f[:, 3]) if di == 2 else (f[:, 2], f[:, 0])
                turn = outside[gain] - outside[lose]
                if mirrored:
                    turn = np.where((v[lose, 0] == 0) & (outside[lose] >= 3), -3, turn)
                s[outside[lose] < 2] = -np.inf
                if mirrored:
                    s[(v[lose, 0] == 0) & (outside[lose] < 3)] = -np.inf
            val = (
                cost[i, j]
                + (1 - s) ** 2
                + 3 * np.minimum(s, 0) ** 2
                + 0.25 * span**2
                + 1.5 * turn
            )
            for x, y, face, c in zip(i, j, f, val):
                dest = x + di, y + dj
                if c < cost[dest]:
                    cost[dest] = c
                    prev[dest] = ((x, y), face)
    node = (m, n)
    while node != (0, 0):
        node, face = prev[node]
        yield face


class Unsupported(ValueError):
    pass


def require(ok, message):
    if not ok:
        raise Unsupported(message)


@dataclass
class Result:
    vertices: np.ndarray
    quads: np.ndarray
    rings: np.ndarray | None = None
    reason: str = ""
    patch_faces: int = 0


def validate(w, f, r, k, mirror):
    require(np.isfinite(w).all(), "Nonfinite coordinates")
    neighbors = graph(f)
    require(
        len(
            breadth_first_order(
                csr_matrix(
                    (np.ones(f.size), (np.arange(len(f)).repeat(4), neighbors.ravel())),
                    shape=(len(f), len(f)),
                ),
                0,
                return_predecessors=False,
            )
        )
        == len(f),
        "Disconnected mesh",
    )
    fan = [{} for _ in w]
    for a, b, c in zip(np.roll(f, 1, axis=1).flat, f.flat, np.roll(f, -1, axis=1).flat):
        fan[b][a] = c
    for adj in fan:
        require(len(adj) >= 3, "Collapsed fan")
        u = start = next(iter(adj))
        for step in range(len(adj)):
            u = adj[u]
            require((u == start) == (step == len(adj) - 1), "Split fan")
    for row in r:
        for a, b, c in zip(np.roll(row, 1), row, np.roll(row, -1)):
            require(len(fan[b]) == 4 and fan[b][fan[b][a]] == c, "Broken ring")
    if mirror:
        d, flip = cKDTree(w).query(w * [-1, 1, 1])
        require(d.max() == 0 and len(np.unique(flip)) == len(w), "Mirror mismatch")

        def keys(q):
            a = (q.argmin(1)[:, None] + np.arange(4)) % 4
            return set(map(tuple, np.take_along_axis(q, a, axis=1)))

        require(keys(f) == keys(flip[f[:, ::-1]]), "Unpaired faces")
    touched = np.isin(f, f[-k:]).any(1)
    require(quality(w[f[touched]]).min() > 0.05, "Weak transition corner")
    require(crossings(w, f) == 0, "Proper triangle crossing")


def prepare_path(src, g, v, q, mirror_x):
    g = np.asarray(g, dtype=float)
    if g.ndim == 2 and len(g) > 1 and np.array_equal(g[0], g[-1]):
        g = g[:-1]
    require(
        g.ndim == 2 and g.shape[1] == 3 and len(g) >= 4 and np.isfinite(g).all(),
        "Invalid stroke",
    )
    length = norm(np.roll(g, 1, axis=0) - g, axis=1)
    require(length.min() > 0, "Duplicate samples")
    if mirror_x:
        require(
            np.all(g[:, 0] > 0) or np.all(g[:, 0] < 0), "Guide touches mirror plane"
        )
        if g[0, 0] < 0:
            g = g * [-1, 1, 1]
    h = np.median(norm(v[q[:, 0]] - v[q[:, 1]], axis=1))
    require(0 < h and 6 <= length.sum() / h <= 300, "Outside sampling range")
    dense = sample(g, round(length.sum() / h * 8))
    pairs = cKDTree(dense).query_pairs(0.32 * h, output_type="ndarray")
    delta = np.abs(pairs[:, 0] - pairs[:, 1])
    require(
        not np.any(np.minimum(delta, len(dense) - delta) > 6),
        "Crossing or pinched guide",
    )
    require(norm(src.project(dense) - dense, axis=1).max() < 0.5 * h, "Off surface")
    return g


def apply(m, g, v, q, target, mirror_x=False):
    """One ordered closed polyline. On rejection return the untouched input."""
    try:
        require(__debug__, "Checks require Python assertions")
        src = Source(m)
        g = prepare_path(src, g, v, q, mirror_x)
        w, f, r, k = build(src, g, v, q, target, mirror_x)
        require(
            len(f) <= target and len(w) - len(f) == len(v) - len(q),
            "Budget or Euler mismatch",
        )
        validate(w, f, r[1:-1], k, mirror_x)
        return Result(w, f, r[1:-1], patch_faces=k)
    except (
        ValueError,
        KeyError,
        IndexError,
        FloatingPointError,
        AssertionError,
    ) as exc:
        return Result(
            v,
            q,
            reason=str(exc)
            if isinstance(exc, Unsupported)
            else "Invalid local geometry",
        )

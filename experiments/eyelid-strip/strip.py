import itertools
import json
from collections import Counter

import numpy as np
from numpy.linalg import norm
from scipy.spatial import cKDTree


def read(path, case):
    d = json.loads((path / "soft/open.clay").read_text())
    g = np.array([p["position"] for p in d["paths"][0]["points"]])
    lines = [
        l.split() for l in (path / case / "open-unguided.obj").read_text().splitlines()
    ]
    v = np.array([r[1:] for r in lines if r[0] == "v"], float)
    q = np.array([r[1:] for r in lines if r[0] == "f"], int) - 1
    return d["mesh"], g, v, q


def borders(faces):
    e = {(a, b) for f in faces for a, b in zip(f, np.roll(f, -1))}
    nxt = {a: b for a, b in e if (b, a) not in e}
    while nxt:
        g = [next(iter(nxt))]
        while nxt[g[-1]] != g[0]:
            g.append(nxt.pop(g[-1]))
        del nxt[g[-1]]
        yield np.array(g)


def cut(v, q, h):
    x, y, z = v[q].mean(1).T
    depth = z + 0.55 * (x - 0.375) + 0.23 * (y - 0.23)
    radius = np.hypot(
        (x - 0.375 - 0.42 * (depth - 0.78)) / 0.29,
        (y - 0.23 - 0.18 * (depth - 0.78)) / 0.24,
    )
    return (x > 0) & (depth > 0.50) & (radius < 1 + h / 0.27)


def sample(g, n):
    p = np.vstack((g, g[0]))
    t = np.r_[0, norm(np.diff(p, axis=0), axis=1).cumsum()]
    return np.array([np.interp(np.arange(n) * t[-1] / n, t, y) for y in p.T]).T


def unit(a):
    return a / norm(a, axis=-1, keepdims=True).clip(1e-14)


class Source:
    """Local nearest triangle projection. Inspect the closest centroid neighbourhood."""

    def __init__(self, m):
        self.tri = np.array(m["vertices"])[m["triangles"]]
        self.tree = cKDTree(self.tri.mean(1))

    def section(self, start, end, normal, extra_row):
        # Trace the triangle-plane intersection loop containing the guide.
        axis = unit(np.cross(end - start, normal))
        dist = (self.tri - start) @ axis
        i, j = np.where((dist > 0) & (np.roll(dist, -1, axis=1) <= 0))
        k = ((dist[i] <= 0) & (np.roll(dist[i], -1, axis=1) > 0)).argmax(1)

        def cross(col):
            nxt = (col + 1) % 3
            t = dist[i, col] / (dist[i, col] - dist[i, nxt])
            return self.tri[i, col] * (1 - t[:, None]) + self.tri[i, nxt] * t[:, None]

        a, b = cross(j), cross(k)
        link = cKDTree(a).query(b)[1]
        seq = []
        u = norm(a - start, axis=1).argmin()
        while u not in seq:
            seq.append(u)
            u = link[u]
        path = a[seq]
        j = norm(path - end, axis=1).argmin()
        left, right = path[: j + 1], np.vstack([path[0], path[j:][::-1]])

        def lengths(x):
            return np.r_[0, norm(np.diff(x, axis=0), axis=1).cumsum()]

        path = min([left, right], key=lambda x: lengths(x)[-1])
        t = lengths(path)
        assert 0.12 < t[-1] < 0.65
        # Anchor a row at the greatest deviation from the section chord.
        bend = norm(np.cross(path - path[0], path[-1] - path[0]), axis=1)
        peak = np.clip(t[bend.argmax()] / t[-1], 0.28, 0.57)
        at = ([0.52 * peak] if extra_row else []) + [peak, 0.5 * (1 + peak)]
        return np.array([np.interp(np.array(at) * t[-1], t, y) for y in path.T]).T

    def project(self, p):
        t = self.tri[self.tree.query(p, 24)[1]]
        e = np.roll(t, -1, axis=2) - t
        n = unit(np.cross(e[:, :, 0], e[:, :, 1]))
        d = p[:, None, None, :] - t
        inside = ((np.cross(e, d) * n[:, :, None]).sum(-1) >= 0).all(-1)
        edges = t + e * ((d * e).sum(-1) / (e * e).sum(-1)).clip(0, 1)[..., None]
        plane = p[:, None] - n * (d[:, :, 0] * n).sum(-1, keepdims=True)
        candidates = np.concatenate(
            [np.where(inside[:, :, None], plane, edges[:, :, 0])[:, :, None], edges],
            axis=2,
        )
        pts = candidates.reshape(len(p), -1, 3)
        return pts[np.arange(len(p)), norm(p[:, None] - pts, axis=-1).argmin(1)]


def quality(p):
    e = np.roll(p, -1, axis=-2) - p
    corners = np.cross(e, np.roll(e, -1, axis=-2))
    return (
        (corners * unit(corners.sum(-2))[..., None, :]).sum(-1)
        * 2
        / ((e * e).sum(-1) + np.roll((e * e).sum(-1), -1, axis=-1)).clip(1e-12)
    )


def join(v, a, b, blocked=()):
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
            if di == 2:
                s[np.isin(f[:, 1], list(blocked))] = -np.inf
            val = cost[i, j] + (1 - s) ** 2 + 3 * np.minimum(s, 0) ** 2 + 0.25 * span**2
            for x, y, face, c in zip(i, j, f, val):
                dest = x + di, y + dj
                if c < cost[dest]:
                    cost[dest] = c
                    prev[dest] = ((x, y), face)
    node = (m, n)
    while node != (0, 0):
        node, face = prev[node]
        yield face


def construct(src, g, v, q, case):
    # Explicit fixture cut and ring sampling plans, in the saved head coordinates.
    h, n, scale, extra_row = {
        "high": (0.085, 21, 1.19, True),
        "soft": (0.11, 16, 1.22, False),
    }[case]
    mask = cut(v, q, h)
    inner, outer = sorted(borders(q[mask]), key=len)
    inner = inner[::-1]
    assert len(inner) % 2 == len(outer) % 2 == n % 2
    guide = sample(g, n)
    # Interpolate the throat end in the tilted plane of the opening.
    normal = np.linalg.svd(g - g.mean(0))[2][-1]
    normal *= np.sign(normal[2])
    c = g.mean(0)
    radial = guide - c
    throat = c - 0.27 * normal + 0.52 * (radial - np.outer(radial @ normal, normal))
    sections = np.array(
        [src.section(a, b, normal, extra_row) for a, b in zip(guide, throat)]
    )
    points = [src.project(c + scale * radial), guide]
    points.extend(src.project(p) for p in sections.transpose(1, 0, 2))
    # Suppress single-slice spikes while retaining the guide and throat.
    for i in range(2, len(points) - 1):
        p = points[i]
        fair = 0.5 * p + 0.25 * (np.roll(p, 1, axis=0) + np.roll(p, -1, axis=0))
        points[i] = 0.7 * fair + 0.3 * src.project(fair)
    rows = np.arange(len(points) * n).reshape(-1, n) + len(v)
    w = np.vstack([v, *points])
    outside = Counter(q[~mask].flat)
    blocked = [i for i in outer if outside[i] < 2 or v[i, 0] == 0]
    patch = list(join(w, outer, rows[0], blocked))
    for a, b in itertools.pairwise(rows):
        patch.extend(np.stack([a, np.roll(a, -1), np.roll(b, -1), b], 1))
    patch.extend(join(w, rows[-1], inner))
    patch = np.array(patch)
    print("cut", mask.sum(), "borders", len(outer), len(inner), "patch", len(patch))
    return mask, w, patch, rows, h


def assemble(src, g, v, q, case):
    mask, w, f, rows, h = construct(src, g, v, q, case)
    sign = np.array([-1, 1, 1])
    dist, mirror = cKDTree(v).query(v * sign)
    assert dist.max() < 1e-6
    both = mask | cut(v * sign, q, h)
    assert both.sum() == 2 * mask.sum()
    flip = np.r_[mirror, rows.ravel() + rows.size]
    faces = np.vstack([q[~both], f, flip[f[:, ::-1]]])
    pos = np.vstack([w, w[len(v) :] * sign])
    used, idx = np.unique(faces, return_inverse=True)
    return pos[used], idx.reshape(-1, 4), np.searchsorted(used, rows), len(f)


def relax(src, v, q, r, k):
    # A one-ring collar can slide. Hold the path, intermediate support rows and
    # every vertex beyond the cut fixed.
    free = np.setdiff1d(q[-2 * k : -k], r[1:-1])
    free = free[v[free, 0] > 0]
    mirror = cKDTree(v).query(v[free] * [-1, 1, 1])[1]
    local = q[np.isin(q, free).any(1)]
    a, b = local.flatten(), np.roll(local, -1, axis=1).flatten()
    init = v[free].copy()
    for _ in range(8):
        avg = np.zeros_like(v)
        np.add.at(avg, a, v[b])
        avg = avg[free] / np.bincount(a, minlength=len(v))[free, None]
        v[free] = src.project(0.35 * v[free] + 0.55 * avg + 0.1 * init)
    v[mirror] = v[free] * [-1, 1, 1]
    print("moved", len(free), "max", norm(v[free] - init, axis=1).max())

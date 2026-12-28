"""Candidate-only closed path network. The input mesh remains the fallback."""

import itertools

import numpy as np
from band import Source, build, cut, graph, require, sample, unit, validate
from folds import directions
from native import check
from numpy.linalg import norm
from scipy.sparse import csr_matrix
from scipy.sparse.csgraph import connected_components
from scipy.spatial import cKDTree


def align(mesh, src, row):
    # Minimise perpendicular edge components in a single regularised solve.
    # Unknowns are vertex displacements. Explicit guide rows never enter here.
    n = len(row)
    matrix = np.eye(3 * n)
    rhs = np.zeros(3 * n)
    h = np.median(norm(np.roll(row, 1, axis=0) - row, axis=1))
    for i, axis in directions(mesh, row):
        j = (i + 1) % n
        d = row[j] - row[i]
        cos = abs(axis @ unit(d))
        if cos < 0.5:
            continue  # A transverse crease may belong to another feature.
        P = cos**2 * (np.eye(3) - np.outer(axis, axis))
        a, b = slice(3 * i, 3 * i + 3), slice(3 * j, 3 * j + 3)
        matrix[a, a] += P
        matrix[b, b] += P
        matrix[a, b] -= P
        matrix[b, a] -= P
        rhs[a] += P @ d
        rhs[b] -= P @ d
    delta = np.linalg.solve(matrix, rhs).reshape(-1, 3)
    moved = row + delta / np.maximum(1, norm(delta, axis=1)[:, None] / (0.15 * h))
    return src.project(moved)


def perimeter(g):
    return norm(np.roll(g, 1, axis=0) - g, axis=1).sum()


class Plan:
    def __init__(self, mesh, src, paths, region, detail=None, fold=True):
        self.mesh = mesh
        self.src = src
        self.region = region
        self.paths = paths
        self.shared = len(paths) > 1
        self.fold = fold
        self.detail = detail
        self.tree = cKDTree(mesh["vertices"])
        self.guided = [0]
        self.nested = []

    def rates(self, p):
        if self.detail is None:
            return np.ones(len(p))
        d, j = self.tree.query(p, 4)
        w = 1 / np.maximum(1e-10, d)
        return 2 ** (0.5 * (w * self.detail[j]).sum(1) / w.sum(1))

    def dimensions(self, count, desired, budget):
        if not self.shared:
            return count, desired * self.rates(sample(self.paths[0], 64)).mean()
        return self.shared_size()

    def sample(self, g, n):
        if self.detail is None:
            return sample(g, n)
        step = perimeter(g) / (n * 8)
        p = np.vstack(
            [
                np.linspace(a, b, int(np.ceil(norm(a - b) / step)), endpoint=False)
                for a, b in zip(g, np.roll(g, -1, axis=0))
            ]
        )
        t = np.r_[0, np.cumsum(self.rates((p + np.roll(p, -1, axis=0)) * 0.5))]
        p = np.vstack([p, p[0]])
        return np.array([np.interp(np.arange(n) * t[-1] / n, t, y) for y in p.T]).T

    def match(self, reference, g):
        # Register by orientation and phase without moving any stroke samples.
        n = len(reference)
        p = self.sample(g, n)
        dist = ((p[:, None] - reference) ** 2).sum(-1)
        ids = np.arange(n)
        offsets = (ids[:, None, None] + np.array([1, -1])[None, :, None] * ids) % n
        cost = dist[offsets, ids].sum(-1)
        return p[offsets[np.unravel_index(cost.argmin(), cost.shape)]]

    def support(self, points):
        for curve in self.nested:
            require(len(points) > 3, "Insufficient supporting rows")
            row = self.match(points[1], curve)
            index = 1 + np.argmin([norm(p - row, axis=1).mean() for p in points[2:-1]])
            require(index not in self.guided, "Two paths claim the same support row")
            self.guided.append(index)
            points[index + 1] = row

        if self.nested:
            # Re-space free rows between locks. Otherwise a new guide can
            # occupy the old position of an adjacent support.
            anchors = sorted([1 + i for i in self.guided] + [len(points) - 1])
            for a, b in itertools.pairwise(anchors):
                for j in range(a + 1, b):
                    points[j] = self.src.project(
                        points[a] + (points[b] - points[a]) * ((j - a) / (b - a))
                    )
        if self.fold:
            for i in range(1, len(points) - 1):
                if i - 1 not in self.guided:
                    points[i] = align(self.mesh, self.src, points[i])
        return points

    def shared_size(self):
        h = self.region[1]
        pitch = [
            perimeter(g) / h * self.rates(sample(g, 64)).mean() for g in self.paths
        ]
        self.spans = []
        for a, b in zip(self.paths, self.paths[1:]):
            d = cKDTree(sample(a, 128)).query(sample(b, 128))[0]
            require(d.min() > 0.45 * h, "Curves cross or pinch")
            self.spans.append(max(1, round(np.median(d) / h)))
        self.guided = np.r_[0, np.cumsum(self.spans)].tolist()
        return 3 + sum(self.spans), np.mean(pitch)

    def bridge(self, src, v, outer, inner, n):
        a, b = self.paths[0], self.paths[-1]
        if cKDTree(a).query(v[outer])[0].mean() > cKDTree(b).query(v[outer])[0].mean():
            self.paths = self.paths[::-1]
            self.spans = self.spans[::-1]
            self.guided = np.r_[0, np.cumsum(self.spans)].tolist()
        start = sample(v[outer], n)
        rows = [self.match(start, self.paths[0])]
        for path, steps in zip(self.paths[1:], self.spans):
            left = rows[-1]
            right = self.match(left, path)
            for j in range(1, steps):
                rows.append(src.project(left + (right - left) * (j / steps)))
            rows.append(right)

        def collar(p, cycle):
            reference = sample(v[cycle], n)
            phase = np.argmin(
                [
                    norm(p - np.roll(reference, i, axis=0), axis=1).sum()
                    for i in range(n)
                ]
            )
            return src.project((p + np.roll(reference, phase, axis=0)) / 2)

        return self.support([collar(rows[0], outer), *rows, collar(rows[-1], inner)])


def combined(v, q, regions):
    # Enclose small islands trapped between neighbouring bands.
    mask = np.any([r[0] for r in regions], axis=0)
    adj = graph(q)
    i = np.arange(len(q)).repeat(4)
    j = adj.ravel()
    clear = ~mask[i] & ~mask[j]
    labels = connected_components(
        csr_matrix((np.ones(clear.sum()), (i[clear], j[clear])), shape=(len(q), len(q)))
    )[1]
    for part in np.unique(labels[~mask]):
        island = labels == part
        if island.sum() <= mask.sum() // 5 and np.all(
            (mask | mask[adj].any(1))[island]
        ):
            mask[island] = True
    return mask, np.median([r[1] for r in regions]), False


from dataclasses import dataclass
from subprocess import TimeoutExpired

from band import prepare_path
from study import crossings


@dataclass
class Draft:
    vertices: np.ndarray
    quads: np.ndarray
    groups: list
    error: float = 0.0
    reason: str = ""
    triangles: np.ndarray | None = None


def plan_all(mesh, src, paths, v, q, mirror, detail, fold):
    # Plan on immutable topology. Group neighbouring rings by shared footprint.
    regions = [cut(v, q, g, mirror) for g in paths]
    supports = np.array([np.isin(np.arange(len(v)), q[r[0]]) for r in regions], int)
    neighbors = supports @ supports.T > 0
    groups, labels = connected_components(csr_matrix(neighbors), directed=False)
    tree = cKDTree(v[q].mean(1))
    for label in range(groups):
        group = np.flatnonzero(labels == label)
        order = sorted(group, key=lambda i: -perimeter(paths[i]))
        anchor = order[0]
        mask = regions[anchor][0]
        if all(mask[tree.query(paths[i])[1]].all() for i in order[1:]):
            plan = Plan(mesh, src, [paths[anchor]], regions[anchor], detail, fold)
            plan.nested = [paths[i] for i in order[1:]]
        else:
            links = neighbors[group][:, group].copy()
            np.fill_diagonal(links, False)
            ends = np.where(links.sum(1) == 1)[0]
            require(
                len(ends) == 2 and links.sum() == 2 * (len(group) - 1),
                "Branched guide network",
            )
            order = []
            current = ends[0]
            while True:
                order.append(group[current])
                links[:, current] = False
                nxt = np.flatnonzero(links[current])
                if not len(nxt):
                    break
                require(len(nxt) == 1, "Branched guide network")
                current = nxt[0]
            region = combined(v, q, [regions[i] for i in group])
            plan = Plan(mesh, src, [paths[i] for i in order], region, detail, fold)
        yield plan


def preview(
    binary,
    mesh,
    paths,
    v,
    q,
    target,
    mirror=False,
    detail=None,
    fold=True,
    cancel=lambda: False,
):
    """Construct disjoint patches once and validate the whole proposal atomically."""

    def active():
        require(not cancel(), "Cancelled")

    try:
        active()
        require(__debug__ and 1 <= len(paths) <= 32, "Expected 1–32 paths")
        src = Source(mesh)
        if detail is not None:
            detail = np.asarray(detail, float)
            require(
                detail.shape == (len(mesh["vertices"]),) and np.all(abs(detail) <= 1),
                "Invalid density",
            )
            if not detail.any():
                detail = None
        paths = [prepare_path(src, g, v, q, mirror) for g in paths]
        # Sorting makes ownership and budget allocation independent of selection order.
        paths.sort(key=lambda g: tuple(g.mean(0)))
        step = np.median(norm(v[q[:, 1]] - v[q[:, 0]], axis=1))
        dense = [sample(g, int(np.ceil(perimeter(g) * 10 / step))) for g in paths]
        for i, a in enumerate(dense):
            tree = cKDTree(a)
            for b in dense[:i]:
                require(
                    tree.query(b)[0].min() > 0.2 * step, "Crossing or coincident guides"
                )
        active()
        plans = list(plan_all(mesh, src, paths, v, q, mirror, detail, fold))
        loads = np.array(
            [sum(perimeter(g) * p.rates(g).mean() for g in p.paths) for p in plans]
        )
        extra = np.diff(
            np.r_[0, np.rint(np.cumsum(loads) / loads.sum() * (target - len(q)))]
        ).astype(int)
        patches = []
        removed = np.zeros(len(q), bool)
        occupied = np.zeros(len(v), bool)
        pos = v.copy()
        added = []
        groups = []
        offset = len(v)
        for p, slack in zip(plans, extra):
            active()
            w, f, r, k = build(src, p.paths[0], v, q, len(q) + slack, mirror, p)
            mask = p.region[0]
            boundary = np.unique(q[mask])
            require(not occupied[boundary].any(), "Overlapping transitions")
            occupied[boundary] = True
            removed |= mask
            old = p.used < len(v)
            changed = old & np.isin(np.arange(len(w)), f[-k:])
            pos[p.used[changed]] = w[changed]
            mapping = p.used.copy()
            mapping[~old] = np.arange(offset, offset + (~old).sum())
            added.append(w[~old])
            offset += (~old).sum()
            patches.append(mapping[f[-k:]])
            groups.append((mapping[r[1:-1]], p.guided))
        all_faces = np.vstack([q[~removed], *patches])
        used, idx = np.unique(all_faces, return_inverse=True)
        w = np.vstack([pos, *added])[used].astype(np.float32).astype(float)
        f = idx.reshape(-1, 4)
        groups = [(np.searchsorted(used, r), ids) for r, ids in groups]
        require(
            len(f) <= target and len(w) - len(f) == len(v) - len(q),
            "Budget or Euler mismatch",
        )
        active()
        validate(
            w,
            f,
            [ring for r, _ in groups for ring in r],
            sum(map(len, patches)),
            mirror,
        )
        active()
        error, triangles = check(binary, mesh, w, f, target, detail)
        require(crossings(w, f, triangles) == 0, "Intersection on native diagonal")
        active()
        return Draft(w, f, groups, error, triangles=triangles)
    except (
        ValueError,
        IndexError,
        KeyError,
        FloatingPointError,
        AssertionError,
        TimeoutExpired,
    ) as exc:
        return Draft(v, q, [], reason=str(exc) or "Unsupported layout")

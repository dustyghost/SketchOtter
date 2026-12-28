"""Run only on the archived hollow head. Usage in README.md."""

import hashlib
import sys
from collections import Counter, defaultdict
from pathlib import Path
from time import perf_counter

import numpy as np
from scipy.spatial import cKDTree
from strip import Source, assemble, norm, quality, read, relax, sample


def topology(v, q, rings):
    assert np.isfinite(v).all() and len(q) == len(v)
    fan = defaultdict(dict)
    for face in q:
        assert len(set(face)) == 4
        for a, b, c in zip(np.roll(face, 1), face, np.roll(face, -1)):
            assert a not in fan[b]
            fan[b][a] = c
    assert len(fan) == len(v)
    for adj in fan.values():
        assert len(adj) >= 3
        start = a = next(iter(adj))
        for step in range(len(adj)):
            a = adj[a]
            assert (a == start) == (step == len(adj) - 1)
    seen = set()
    stack = [0]
    while stack:
        a = stack.pop()
        if a not in seen:
            seen.add(a)
            stack.extend(fan[a])
    assert len(seen) == len(v)
    dist, flip = cKDTree(v).query(v * [-1, 1, 1])
    assert dist.max() == 0 and len(set(flip)) == len(v)

    def canonical(f):
        return tuple(np.roll(f, -np.argmin(f)))

    assert set(map(canonical, q)) == set(map(canonical, flip[q[:, ::-1]]))
    for ring in rings:
        assert len(set(ring)) == len(ring)
        for a, b, c in zip(np.roll(ring, 1), ring, np.roll(ring, -1)):
            adj = fan[b]
            assert len(adj) == 4 and adj[adj[a]] == c
    print("faces", len(q), "valences", dict(Counter(map(len, fan.values()))))


def crossings(v, q, triangles=None):
    # Proper edge / triangle intersections only, excluding shared vertices.
    ids = (
        q[:, [[0, 1, 2], [2, 3, 0]]].reshape(-1, 3) if triangles is None else triangles
    )
    tri = v[ids]
    lo, hi = tri.min(1), tri.max(1)
    pairs = cKDTree((lo + hi) / 2).query_pairs(
        norm(hi - lo, axis=1).max(), output_type="ndarray"
    )
    i, j = pairs.T
    keep = ((lo[i] <= hi[j]) & (lo[j] <= hi[i])).all(1) & ~(
        ids[i, :, None] == ids[j, None, :]
    ).any((1, 2))
    i, j = i[keep], j[keep]
    a, b, c = tri[np.r_[i, j]].transpose(1, 0, 2)
    p = tri[np.r_[j, i]]
    n = np.cross(b - a, c - a)
    assert (
        np.min(norm(np.cross(tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0]), axis=1))
        > 1e-10
    )
    d = ((p - a[:, None]) * n[:, None]).sum(2)
    e = np.roll(d, -1, axis=1)
    x = (
        p
        + (np.roll(p, -1, axis=1) - p)
        * np.divide(d, d - e, out=np.zeros_like(d), where=d != e)[..., None]
    )
    hit = d * e < 0
    for u, w in [(a, b), (b, c), (c, a)]:
        hit &= (np.cross((w - u)[:, None], x - u[:, None]) * n[:, None]).sum(2) > 0
    return hit.any(1).sum()


def coverage(m, v, q):
    p = np.array(m["vertices"])
    x, y, z = p.T
    p = p[(z > 0.39) & (np.hypot(x - 0.37, y - 0.23) < 0.34)]
    obj = Source(
        {"vertices": v, "triangles": q[:, [[0, 1, 2], [2, 3, 0]]].reshape(-1, 3)}
    )
    err = norm(obj.project(p) - p, axis=1)
    print("source samples", len(p), "median/p95/max", np.percentile(err, [50, 95, 100]))


def run(root, case):
    m, g, v, q = read(root, case)
    t = perf_counter()
    src = Source(m)
    w, f, r, k = assemble(src, g, v, q, case)
    initial = w.copy()
    relax(src, w, f, r, k)
    outside = np.setdiff1d(f, f[-2 * k :])
    assert np.array_equal(initial[outside], w[outside])
    assert cKDTree(v).query(w[outside])[0].max() == 0
    print("outside fixed vertices", len(outside))
    print("local construction seconds", round(perf_counter() - t, 3))
    assert len(f) <= {"high": 3200, "soft": 1100}[case]
    assert np.allclose(w[r[1]], sample(g, len(r[1])), atol=1e-12, rtol=0)
    topology(v, q, [])
    topology(w, f, r[1:-1])
    print("regular rings per side", len(r) - 2, "segments", r.shape[1])
    for pos, faces in [(v, q), (w, f)]:
        coverage(m, pos, faces)
        hits = crossings(pos, faces)
        bad = faces[quality(pos[faces]).min(1) <= 0]
        if pos is w:
            assert hits == 0 and np.isin(bad, outside).all()
            assert not np.isin(bad, f[-2 * k :]).any()
        print(
            "proper crossings",
            hits,
            "faces with nonpositive corners",
            len(bad),
        )

    print(
        "patch to source sample p95",
        np.percentile(norm(w[r.ravel()] - src.project(w[r.ravel()]), axis=1), 95),
    )
    print("patch minimum corner quality", quality(w[f[-2 * k :]]).min())
    assert quality(w[f[-2 * k :]]).min() > 0
    with (root / case / "strip.obj").open("w") as out:
        for p in w:
            print("v", *p, file=out)
        for face in f:
            print("f", *(face + 1), file=out)
    np.save(root / case / "rings.npy", r[1:-1])
    return v, q, w, f, r


if __name__ == "__main__":
    root = Path(sys.argv[1])
    for file, digest in [
        (
            "soft/open.clay",
            "1f1e6ab797ccf74a853008923aca50fa96958f679d09271167ab88ec2d1b7f95",
        ),
        (
            "high/open-unguided.obj",
            "cf1560bbb2f5ebc4bd778d10bc7ab66234939b8b4a39cffb5e087de60f960694",
        ),
        (
            "soft/open-unguided.obj",
            "dd514190ab2e9c5d2227b0ff3eef4724d281776204f18cc62651f06dc53c5ed7",
        ),
    ]:
        assert hashlib.sha256((root / file).read_bytes()).hexdigest() == digest
    for case in ["high", "soft"]:
        run(root, case)

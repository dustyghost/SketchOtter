"""Independently follow opposite edges around exported guide rows."""

import json
import sys
from pathlib import Path

import numpy as np
from folds import angles
from scipy.spatial import cKDTree
from strip import norm
from study import coverage, crossings
from trial import cases


def regular(f, count):
    fan = [{} for _ in range(count)]
    for face in f:
        for i, b in enumerate(face):
            fan[b][face[i - 1]] = face[(i + 1) % 4]
    seen = set()
    for u, adj in enumerate(fan):
        for v in adj:
            a, b = u, v
            ring = []
            while (a, b) not in seen and len(fan[b]) == 4:
                seen.add((a, b))
                seen.add((b, a))
                ring.append(a)
                a, b = b, fan[b][fan[b][a]]
                if (a, b) == (u, v):
                    if len(set(ring)) == len(ring):
                        yield np.array(ring)
                    break


def inspect(folder, name, data, previous):
    m, paths, _, _, target, mirror, *_ = data
    raw = json.loads((folder / "mesh.json").read_text())
    w, f, t = (np.array(raw[k]) for k in ("vertices", "quads", "triangles"))
    assert len(f) <= target and crossings(w, f, t) == 0
    cycles = list(regular(f, len(w)))

    def miss(p, g):
        a = g[None]
        delta = p[:, None] - a
        e = np.roll(a, -1, axis=1) - a
        param = ((delta * e).sum(2) / (e * e).sum(2)).clip(0, 1)
        return norm(delta - param[:, :, None] * e, axis=2).min(1).max()

    if mirror:
        d, flip = cKDTree(w).query(w * [-1, 1, 1])
        assert d.max() == 0

        def keys(q):
            a = (q.argmin(1)[:, None] + np.arange(4)) % 4
            return set(map(tuple, np.take_along_axis(q, a, axis=1)))

        assert keys(f) == keys(flip[f[:, ::-1]])
    guided = []
    for g in paths:
        d, i = min((miss(w[r], g), i) for i, r in enumerate(cycles))
        assert d < 1e-5 and i not in guided, (name, d)
        guided.append(i)
    rows = [cycles[i] for i in guided]
    print(
        name,
        len(f),
        "segments",
        list(map(len, rows)),
        "poles",
        sum(np.bincount(f.ravel()) != 4),
        "error",
        round(raw["error"], 5),
    )
    if name == "paint":
        p = w[rows[0]]
        lengths = norm(np.roll(p, -1, axis=0) - p, axis=1)
        print(
            "edge lengths + and -",
            lengths[p[:, 2] > 0.2].mean(),
            lengths[p[:, 2] < -0.2].mean(),
        )
    if name in ["arm", "high", "nested", "soft"]:
        links = [set() for _ in w]
        for face in f:
            for j, a in enumerate(face):
                links[a].add(face[j - 1])
        attached = set(guided)
        for row in rows:
            for i, r in enumerate(cycles):
                if i in attached or len(r) != len(row):
                    continue
                rr = set(r)
                if all(links[j] & rr for j in row):
                    attached.add(i)
                    rows.append(r)
        print("connected regular rows", len(rows))
    if name in ["soft", "high"]:
        old = previous / name
        base = np.array(
            [
                l.split()[1:]
                for l in (old / "strip.obj").read_text().splitlines()
                if l.startswith("v ")
            ],
            float,
        )
        for row in np.load(old / "rings.npy")[1:]:
            p = base[row]
            r = min(rows, key=lambda r: cKDTree(w[r]).query(p)[0].mean())
            # Align phase and orientation to compare the same column indices.
            options = [
                np.roll(w[k], i, axis=0) for k in (r, r[::-1]) for i in range(len(r))
            ]
            aligned = min(options, key=lambda candidate: norm(candidate - p))
            a, b = dict(angles(m, p)), dict(angles(m, aligned))
            common = sorted(a.keys() & b.keys())
            print(
                "matched fold edges",
                len(common),
                "of",
                len(r),
                "median",
                *[round(float(np.median([d[i] for i in common])), 2) for d in (a, b)],
            )
        coverage(m, w, f)
    np.save(folder / "rings.npy", np.array(rows))
    (folder / "guided.json").write_text(json.dumps(list(range(len(guided)))))


if __name__ == "__main__":
    root = Path(sys.argv[1])
    for name, data in cases(root / "input"):
        inspect(root / "rust" / name, name, data, root / "previous")

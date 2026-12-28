"""Closed-loop app fixtures and independent checks on the saved applied projects."""

import itertools
import json
import math
import struct
import sys
from pathlib import Path


def signature(m, path=None):
    # Same byte layout as sculpt::paths::mesh_signature for a fully visible mesh.
    value = 0xCBF29CE484222325

    def add(x):
        nonlocal value
        for b in struct.pack("<Q", x):
            value = ((value ^ b) * 0x100000001B3) & ((1 << 64) - 1)

    if path is not None:
        assert path["mode"] == "Surface" and path["smoothing"] == 0
        for key in [0, 0, int(path["closed"]), path["seam"]]:
            add(key)
        for point in path["points"]:
            for x in point["position"] + point["normal"]:
                add(struct.unpack("<I", struct.pack("<f", x))[0])
        return value
    add(len(m["vertices"]))
    add(len(m["triangles"]))
    for p in m["vertices"]:
        for x in p:
            add(struct.unpack("<I", struct.pack("<f", x))[0])
    for t in m["triangles"]:
        for i in t:
            add(i)
        add(1)
    return value


def circle(n):
    for i in range(n):
        t = 2 * math.pi * i / n
        yield math.cos(t), math.sin(t)


def make(root, name):
    doc = json.loads((root / "input/soft/open.clay").read_text())
    path = doc["paths"][0]
    path.pop("attached_route")
    sym = doc["symmetry"]
    sym["enabled"] = False
    if name == "box":
        v = [
            [x, y, z] for z in [-1, 1] for x, y in [(-1, -1), (1, -1), (1, 1), (-1, 1)]
        ]
        q = [
            [0, 3, 2, 1],
            [4, 5, 6, 7],
            [0, 1, 5, 4],
            [3, 7, 6, 2],
            [0, 4, 7, 3],
            [1, 2, 6, 5],
        ]
        f = [t for a, b, c, d in q for t in [[a, b, c], [a, c, d]]]
        path["points"] = [
            {"position": [0.48 * x, 0.48 * y, 1.0], "normal": [0.0, 0.0, 1.0]}
            for x, y in circle(48)
        ]
        path["name"] = "Panel loop"
    else:
        n = 24
        v = [[x, y, z] for z in [-1, 1] for x, y in circle(n)] + [
            [0.0, 0.0, -1.0],
            [0.0, 0.0, 1.0],
        ]
        f = []
        for i in range(n):
            j = (i + 1) % n
            f.extend(
                [
                    [i, j, j + n],
                    [i, j + n, i + n],
                    [2 * n, j, i],
                    [2 * n + 1, i + n, j + n],
                ]
            )
        path["points"] = [
            {"position": [x, y, 0.0], "normal": [x, y, 0.0]} for x, y in circle(n)
        ]
        path["name"] = "Barrel loop"
    doc["mesh"] = {"vertices": v, "triangles": f, "mask": [0.0] * len(v)}
    path["surface_signature"] = signature(doc["mesh"])
    (root / (name + ".clay")).write_text(json.dumps(doc))


def offset(root, axis):
    doc = json.loads((root / "input/soft/open.clay").read_text())

    def transform(p, offset):
        q = p[-axis:] + p[:-axis]
        q[axis] += offset
        return q

    for p in doc["mesh"]["vertices"]:
        p[:] = transform(p, 0.25)
    for path in doc["paths"]:
        assert signature(None, path) == path["attached_route"]["shape_signature"]
        for points in [path["points"], path["attached_route"]["points"]]:
            for p in points:
                p["position"] = transform(p["position"], 0.25)
                p["normal"] = transform(p["normal"], 0)
        path["surface_signature"] = signature(doc["mesh"])
        path["attached_route"]["shape_signature"] = signature(None, path)
    doc["symmetry"].update(
        mirror=[i == axis for i in range(3)], center=transform([0.0, 0.0, 0.0], 0.25)
    )
    (root / ("head-" + "xyz"[axis] + ".clay")).write_text(json.dumps(doc))


def inspect(root, name):
    import numpy as np
    from inspect_output import regular
    from scipy.spatial import cKDTree
    from study import crossings

    doc = json.loads((root / ("sharp-" + name) / "applied.clay").read_text())
    m = doc["mesh"]
    p, q, t = [np.array(m[k]) for k in ("vertices", "quads", "triangles")]
    assert not crossings(p, q, t)
    edges = {tuple(sorted((a, b))) for row in q for a, b in zip(row, np.roll(row, 1))}
    assert len(edges) == 2 * len(q)
    if name == "box":
        for axis in range(3):
            for i, j in [(-1, -1), (1, -1), (-1, 1), (1, 1)]:
                ids = np.flatnonzero(
                    (p[:, (axis + 1) % 3] == i) & (p[:, (axis + 2) % 3] == j)
                )
                ids = ids[np.argsort(p[ids, axis])]
                assert len(ids) >= 2 and p[ids[0], axis] == -1 and p[ids[-1], axis] == 1
                assert all(
                    tuple(sorted(pair)) in edges for pair in itertools.pairwise(ids)
                )
        print("all twelve sharp edges intact")
    elif name == "cylinder":
        for z in [-1, 1]:
            ids = np.flatnonzero(
                (abs(p[:, 2] - z) < 1e-6) & (np.linalg.norm(p[:, :2], axis=1) > 0.98)
            )
            ids = ids[np.argsort(np.arctan2(p[ids, 1], p[ids, 0]))]
            assert len(ids) >= 6 and all(
                tuple(sorted(pair)) in edges for pair in zip(ids, np.roll(ids, 1))
            )
            print("protected rim", z, len(ids))
    else:
        axis = 0 if name == "head" else "xyz".index(name[-1])
        flip = p.copy()
        flip[:, axis] = (0 if axis == 0 else 0.5) - p[:, axis]
        d, pair = cKDTree(p).query(flip)
        assert max(d) < 2e-7 and np.array_equal(pair[pair], np.arange(len(p)))

        def faces(f):
            return {tuple(np.roll(row, -row.argmin())) for row in f}

        assert faces(q) == faces(pair[q[:, ::-1]])
        print("mirror", axis, max(d))
    src = root / ("input/soft/open.clay" if name == "head" else name + ".clay")
    g = np.array(
        [x["position"] for x in json.loads(src.read_text())["paths"][0]["points"]]
    )

    def miss(row):
        a = np.roll(g, -1, axis=0) - g
        u = p[row, None, :] - g
        s = ((u * a).sum(2) / (a * a).sum(1)).clip(0, 1)
        return np.linalg.norm(u - s[:, :, None] * a, axis=2).min(1).max()

    row = min(regular(q, len(p)), key=miss)
    print(name, len(q), "guide edges", len(row), "max distance to guide", miss(row))
    assert miss(row) < 0.01


if __name__ == "__main__":
    root = Path(sys.argv[1])
    if len(sys.argv) == 2:
        for name in ("box", "cylinder"):
            make(root, name)
        for axis in (1, 2):
            offset(root, axis)
    else:
        for name in sys.argv[2:]:
            inspect(root, name)

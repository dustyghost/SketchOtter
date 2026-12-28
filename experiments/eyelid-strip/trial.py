"""Replay the archived targets. Do not modify any source project."""

import json
import sys
from pathlib import Path

import numpy as np
from compare import save
from folds import angles
from network import preview
from strip import norm, read
from study import coverage

from examples import torus


def elbow(root):
    data = json.loads((root / "elbow.clay").read_text())
    b = json.loads((root / "mesh1.json").read_text())
    paths = [np.array([x["position"] for x in p["points"]]) for p in data["paths"]]
    return data["mesh"], paths, np.array(b["vertices"]), np.array(b["quads"])


def cases(root):
    for name, target in [("high", 3200), ("soft", 1100), ("solid", 1100)]:
        m, g, v, q = read(
            root / "solid" if name == "solid" else root,
            "soft" if name == "solid" else name,
        )
        yield name, (m, [g], v, q, target, True)
        if name == "high":
            yield "nested", (m, [g, np.loadtxt(root / "crest.txt")], v, q, target, True)
    yield "arm", (*elbow(root), 1000, False)
    m, g, v, q = torus(False)
    yield "separate", (m, [g, g * [-1, -1, 1]], v, q, 3200, False)
    m, g, v, q = torus(True)
    for name, sign in [("less", -1), ("neutral", 0), ("more", 1)]:
        yield name, (m, [g], v, q, 3200, False, np.full(len(m["vertices"]), sign))
    yield "paint", (m, [g], v, q, 3200, False, np.tanh(m["vertices"][:, 2] * 6))


def report(name, data, out, root):
    m, _paths, v, q = data[:4]
    print(
        name,
        out.reason
        or (len(out.quads), [(r.shape, ids) for r, ids in out.groups], out.error),
        flush=True,
    )
    if out.reason:
        return
    dest = root / name
    dest.mkdir(exist_ok=True, parents=True)
    save(dest / "strip.obj", out.vertices, out.quads)
    save(dest / "open-unguided.obj", v, q)
    r, ids = out.groups[0]
    np.save(dest / "rings.npy", r)
    (dest / "guided.json").write_text(json.dumps(list(map(int, ids))))
    if name in ("soft", "high", "nested"):
        coverage(m, out.vertices, out.quads)
        for row in r[1:]:
            a = [x for _, x in angles(m, out.vertices[row])]
            if a:
                print("fold", len(a), np.percentile(a, [50, 90]))
    if name == "paint":
        p = out.vertices[r[0]]
        lengths = norm(np.roll(p, -1, axis=0) - p, axis=1)
        print(
            "mean edge length + and -",
            lengths[p[:, 2] > 0.2].mean(),
            lengths[p[:, 2] < -0.2].mean(),
        )


if __name__ == "__main__":
    root = Path(sys.argv[1])
    for name, data in cases(root / "input"):
        if len(sys.argv) > 2 and name not in sys.argv[2:]:
            continue
        out = preview(root / "check_native", *data)
        report(name, data, out, root)

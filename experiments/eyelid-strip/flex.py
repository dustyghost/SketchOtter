"""Bend the same circular centreline on both elbow meshes without skin weights."""

import json
import sys
from pathlib import Path

import numpy as np
from strip import norm
from study import crossings


def rotate(v, t):
    x, y, z = v.T
    c, s = np.cos(t), np.sin(t)
    return np.column_stack((x * c + y * s, y * c - x * s, z))


def pose(v, degrees):
    # Preserve centreline arc length and each radial offset. Rigid ends.
    x, y = v[:, 0] - 0.48, v[:, 1] + 0.12
    angle = np.where(x <= 0, 0.0, np.arctan2(x, y).clip(0, np.pi / 2))

    def center(t, r):
        return np.column_stack(
            (0.48 + r * np.sin(t), 0.38 + r * (np.cos(t) - 1), np.zeros_like(t))
        )

    ratio = degrees / 90.0
    turn = (ratio - 1) * angle
    return center(angle * ratio, 0.5 / ratio) + rotate(
        v - center(angle, 0.5), turn
    ), turn


def corners(v, q):
    p = v[q]
    return np.cross(np.roll(p, -1, axis=1) - p, np.roll(p, 1, axis=1) - p)


def check(name, v, q, triangles):
    src = corners(v, q)
    zone = (v[q].mean(1)[:, 0] > 0.4) & (v[q].mean(1)[:, 1] > -0.2)
    for degrees in (60, 120):
        w, turn = pose(v, degrees)
        predicted = rotate(src.reshape(-1, 3), turn[q].ravel()).reshape(src.shape)
        actual = corners(w, q)
        flipped = ((predicted * actual).sum(2) <= 0).sum()
        ratio = norm(actual[zone], axis=2) / norm(src[zone], axis=2)
        print(
            name,
            degrees,
            "corner flips",
            flipped,
            "crossings",
            crossings(w, q, triangles),
            "min corner area ratio",
            round(float(ratio.min()), 3),
        )


if __name__ == "__main__":
    root = Path(sys.argv[1])
    for name, path in [("base", "input/mesh1.json"), ("guided", "rust/arm/mesh.json")]:
        raw = json.loads((root / path).read_text())
        check(name, *(np.array(raw[k]) for k in ("vertices", "quads", "triangles")))

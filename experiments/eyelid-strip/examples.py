"""Independent analytic torus with two different closed strokes."""

import numpy as np


def torus(wrap):
    def point(u, v):
        radius = 2 + 0.72 * np.cos(v)
        return np.stack([radius * np.cos(u), radius * np.sin(u), 0.72 * np.sin(v)], -1)

    def grid(m, n):
        i = np.arange(m * n).reshape(m, n)
        v = point(2 * np.pi * (i // n) / m, 2 * np.pi * (i % n) / n)
        q = np.stack(
            [i, np.roll(i, -1, 0), np.roll(i, (-1, -1), (0, 1)), np.roll(i, -1, 1)], -1
        )
        return v.reshape(-1, 3), q.reshape(-1, 4)

    v, q = grid(96, 32)
    p, f = grid(192, 64)
    m = {"vertices": p, "triangles": f[:, [[0, 1, 2], [2, 3, 0]]].reshape(-1, 3)}
    t = np.linspace(0, 2 * np.pi, 96, endpoint=False)
    if wrap:
        g = point(0.14 + 0.09 * np.cos(t) + 0.032 * np.sin(2 * t), t)
    else:
        g = point(
            0.13 + 0.34 * np.cos(t), 0.28 + 0.93 * np.sin(t) * (1 + 0.24 * np.cos(t))
        )
    return m, g, v, q

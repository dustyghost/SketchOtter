import sys
from pathlib import Path
from time import perf_counter

import numpy as np
from band import apply, norm, quality, sample
from strip import read
from study import coverage

from examples import torus


def save(path, v, q):
    with path.open("w") as stream:
        for p in v:
            print("v", *p, file=stream)
        for face in q:
            print("f", *(face + 1), file=stream)


def run(case, data, target, mirror, folder):
    m, g, v, q = data
    before = v.copy(), q.copy()
    t = perf_counter()
    out = apply(m, g, v, q, target, mirror)
    print(case, round(perf_counter() - t, 3), out.reason)
    assert np.array_equal(before[0], v) and np.array_equal(before[1], q)
    if out.reason:
        return False
    w, f, r = out.vertices, out.quads, out.rings
    assert (
        min(norm(w[r[0]] - sample(x, len(r[0])), axis=1).max() for x in (g, g[::-1]))
        < 1e-9
    )
    print(
        "quads",
        len(f),
        "irregular",
        sum(np.bincount(f.ravel()) != 4),
        "max degree",
        np.bincount(f.ravel()).max(),
        "rings",
        r.shape,
        "min patch quality",
        quality(w[f[-out.patch_faces :]]).min(),
    )
    if mirror:
        coverage(m, w, f)
    folder.mkdir(exist_ok=True, parents=True)
    save(folder / "open-unguided.obj", v, q)
    save(folder / "strip.obj", w, f)
    np.save(folder / "rings.npy", r)
    return True


def guards(data):
    m, g, v, q = data
    old = (v.copy(), q.copy())
    for name, path, target in [
        ("pinch", np.vstack([g[:10], g[20:30], g[10:20], g[30:]]), 3200),
        ("budget", g, 100),
        ("mirror plane", g - g.mean(0), 3200),
        ("off surface", g + [0, 0, 1], 3200),
        ("duplicate", np.vstack([g[0], g]), 3200),
    ]:
        result = apply(m, path, v, q, target, True)
        print(name, result.reason)
        assert result.reason and result.rings is None
        assert result.vertices is v and result.quads is q
        assert np.array_equal(v, old[0]) and np.array_equal(q, old[1])
    result = apply(m, g[::-1] * [-1, 1, 1], v, q, 3200, True)
    assert not result.reason, result.reason
    print("reversed guide on negative side", result.rings.shape)


def transformed(data):
    m, g, v, q = data
    rotation = np.array([[0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]])

    def transform(x):
        return (x @ rotation) * 3.7 + [2.0, -3.0, 1.0]

    result = apply(
        {"vertices": transform(m["vertices"]), "triangles": m["triangles"]},
        transform(g),
        transform(v),
        q,
        3200,
    )
    assert not result.reason, result.reason
    print("translated, rotated and scaled oval", result.rings.shape)


if __name__ == "__main__":
    source, root = map(Path, sys.argv[1:])
    cases = [
        ("high", read(source, "high"), 3200, True),
        ("soft", read(source, "soft"), 1100, True),
        ("solid", read(source / "solid", "soft"), 1100, True),
        ("oval", torus(False), 3200, False),
        ("wrap", torus(True), 3200, False),
    ]
    passed = [
        run(name, data, target, mirror, root / name)
        for name, data, target, mirror in cases
    ]
    assert all(passed)
    guards(cases[0][1])
    transformed(cases[-2][1])

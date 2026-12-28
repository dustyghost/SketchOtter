"""Local fold direction diagnostic, independent of patch construction."""

import sys
from pathlib import Path

import numpy as np
from scipy.spatial import cKDTree
from strip import norm, read, unit


def deviation(edges, tangents):
    cosine = np.abs((unit(edges) * unit(tangents)).sum(-1))
    return np.degrees(np.arccos(cosine.clip(0, 1)))


def directions(mesh, points):
    # Face normals around a crease span two directions. The direction
    # perpendicular to both is the local fold tangent.
    a, b, c = np.array(mesh["vertices"])[mesh["triangles"]].transpose(1, 0, 2)
    centers = (a + b + c) / 3
    normals = np.cross(b - a, c - a)
    areas = norm(normals, axis=1)
    n = unit(normals)
    edge = np.roll(points, -1, axis=0) - points
    mid = points + 0.5 * edge
    radius = np.median(norm(edge, axis=1))
    answers = []
    for u, ids in enumerate(cKDTree(centers).query_ball_point(mid, radius)):
        if len(ids) < 4:
            continue
        # Restrict to the connected neighbourhood around the closest triangle.
        start = ids[norm(centers[ids] - mid[u], axis=1).argmin()]
        faces = {}
        edges = {}
        for i in ids:
            x, y, z = mesh["triangles"][i]
            edges[i] = [tuple(sorted(e)) for e in [(x, y), (y, z), (z, x)]]
            for e in edges[i]:
                faces.setdefault(e, []).append(i)
        patch = set()
        stack = [start]
        while stack:
            i = stack.pop()
            if i in patch:
                continue
            patch.add(i)
            for e in edges[i]:
                stack.extend(faces[e])
        local = sorted(patch)
        if len(local) < 4:
            continue
        weights = areas[local] * (
            1 - (norm(centers[local] - mid[u], axis=1) / radius) ** 2
        )
        if weights.sum() <= 0:
            continue
        M = (n[local].T * weights) @ n[local] / weights.sum()
        values, vectors = np.linalg.eigh(M)
        if values[1] > 0.025 and values[1] > 4 * values[0]:
            answers.append((u, vectors[:, 0]))
    return answers


def angles(mesh, points):
    edge = np.roll(points, -1, axis=0) - points
    return [(u, deviation(edge[u], axis)) for u, axis in directions(mesh, points)]


def report(mesh, folder):
    v = np.array(
        [
            l.split()[1:]
            for l in (folder / "strip.obj").read_text().splitlines()
            if l.startswith("v ")
        ],
        float,
    )
    for i, r in enumerate(np.load(folder / "rings.npy")):
        pairs = angles(mesh, v[r])
        a = np.array([angle for _, angle in pairs])
        print(
            folder.name,
            i,
            "scored",
            len(a),
            "of",
            len(r),
            "median/p90",
            np.round(np.percentile(a, [50, 90]), 1) if len(a) else None,
            "over 30",
            [(int(u), round(float(angle), 1)) for u, angle in pairs if angle > 30],
        )


def calibration():
    # Two perpendicular strips meeting at X. Top and side share crease vertices.
    x = np.linspace(-1, 1, 17)
    vertices = [[u, y, z] for u in x for y, z in ((0, 0.2), (0, 0), (0.2, 0))]
    triangles = []
    for i in range(len(x) - 1):
        for j in (3 * i, 3 * i + 1):
            triangles.extend([[j, j + 3, j + 4], [j, j + 4, j + 1]])
    mesh = {"vertices": vertices, "triangles": triangles}
    for delta, expected in [([0.2, 0, 0], 0), ([0, 0.2, 0], 90)]:
        a = np.array(delta)
        result = dict(
            angles(mesh, np.array([-a, a, a + [0, 0, 0.4], -a + [0, 0, 0.4]]))
        )
        assert abs(result[0] - expected) < 1e-6
    mesh["vertices"] = [[u, y - z, 0.0] for u, y, z in vertices]
    assert not angles(
        mesh, np.array([[-0.2, 0, 0], [0.2, 0, 0], [0.2, 0.4, 0], [-0.2, 0.4, 0]])
    )


if __name__ == "__main__":
    calibration()
    source, previous, current = map(Path, sys.argv[1:])
    assert np.allclose(
        deviation(np.array([[1, 0, 0], [-1, 0, 0], [0, 1, 0]]), np.array([1, 0, 0])),
        [0, 0, 90],
    )
    m = read(source, "soft")[0]
    for folder in [previous, current]:
        print(folder)
        for case in ["high", "soft"]:
            report(m, folder / case)
    report(read(source / "solid", "soft")[0], current / "solid")

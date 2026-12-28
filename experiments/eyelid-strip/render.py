"""Render OBJ geometry and actual edge cycles with a common orthographic camera."""

import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont
from strip import norm, unit


def render(folder, after, angle=False, view=None):
    lines = (
        (folder / ("strip.obj" if after else "open-unguided.obj"))
        .read_text()
        .splitlines()
    )
    v = np.array([l.split()[1:] for l in lines if l.startswith("v ")], float)
    q = np.array([l.split()[1:] for l in lines if l.startswith("f ")], int) - 1
    colors = {}
    if after:
        rings = np.load(folder / "rings.npy")
        manifest = folder / "guided.json"
        guided = json.loads(manifest.read_text()) if manifest.exists() else [0]
        from scipy.spatial import cKDTree

        flip = cKDTree(v).query(v * [-1, 1, 1])[1]
        for rows in (rings, flip[rings]) if view is None else (rings,):
            for n, r in enumerate(rows):
                for a, b in zip(r, np.roll(r, 1)):
                    colors[min(a, b), max(a, b)] = (
                        (255, 184, 60) if n in guided else (87, 255, 215)
                    )
    if view == "arm":
        v -= np.array([0.30, 0.185, 0])
    elif view == "oval":
        v -= np.array([2.55, 0.34, 0.18])
        v = v @ np.array(
            [[-0.13, -0.276, 0.952], [0.992, -0.036, 0.125], [0, 0.96, 0.28]]
        )
    elif view == "wrap":
        v -= np.array([1.98, 0.28, 0])
        v = v @ np.array([[0.0, 1.0, 0.0], [0.8, 0.0, 0.6], [0.6, 0.0, -0.8]])
    elif angle:
        v -= np.array([0.37, 0.23, 0.78])
        v = v @ np.array([[0.8, 0, 0.6], [0, 1, 0], [-0.6, 0, 0.8]])
    else:
        v -= np.array([0, 0.23, 0.78])
    w, h = 2200, 940
    scale = 1260 if not angle else 1370
    if view:
        scale = {"oval": 530, "wrap": 410, "arm": 970}[view]
    v = v * [scale, -scale, scale] + [w / 2, h / 2, 0]
    zbuf = np.full((h, w), -np.inf)
    rgb = np.full((h, w, 3), [18, 24, 32], np.uint8)
    tri = q[:, [[0, 1, 2], [2, 3, 0]]].reshape(-1, 3)
    if after and (folder / "mesh.json").exists():
        tri = np.array(json.loads((folder / "mesh.json").read_text())["triangles"])
    p = v[tri]
    normals = -np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0])
    n = np.zeros_like(v)
    for ids in tri.T:
        np.add.at(n, ids, normals)
    shade = (
        0.26
        + 0.67 * np.maximum(0, unit(n) @ unit(np.array([-0.3, -0.64, 0.74])))
        + 0.14 * unit(n)[:, 2]
    )
    for ids, (a, b, c) in zip(tri, p):
        x, y, _ = np.maximum(0, np.floor([a, b, c]).min(0)).astype(int)
        X, Y, _ = np.minimum([w, h, np.inf], np.ceil([a, b, c]).max(0) + 1).astype(int)
        if x >= X or y >= Y:
            continue
        u, b2 = b - a, c - a
        det = u[0] * b2[1] - u[1] * b2[0]
        if abs(det) < 1e-9:
            continue
        j, i = np.ogrid[y:Y, x:X]
        s = ((i - a[0]) * b2[1] - (j - a[1]) * b2[0]) / det
        t = ((j - a[1]) * u[0] - (i - a[0]) * u[1]) / det
        z = a[2] + s * u[2] + t * b2[2]
        buf = zbuf[y:Y, x:X]
        ok = (s >= 0) & (t >= 0) & (s + t <= 1) & (z > buf)
        buf[ok] = z[ok]
        l, m, r = shade[ids]
        light = (l + (m - l) * s[ok] + (r - l) * t[ok]) * np.clip(
            1 + z[ok] * 0.0007, 0.55, 1
        )
        rgb[y:Y, x:X][ok] = np.clip(light[:, None] * [121, 181, 199], 0, 255)
    img = Image.fromarray(rgb)
    draw = ImageDraw.Draw(img)
    edges = {tuple(sorted(pair)) for f in q for pair in zip(f, np.roll(f, 1))}
    for edge in sorted(edges, key=lambda e: e in colors):
        a, b = v[list(edge)]
        if np.any(np.maximum(a, b)[:2] < 0) or np.any(np.minimum(a, b)[:2] >= [w, h]):
            continue
        xy = np.linspace(a, b, int(norm(a - b)) + 2)
        i, j, z = xy.T
        x, y = np.rint(xy[:, :2]).astype(int).T
        seen = (
            (x >= 0)
            & (y >= 0)
            & (x < w)
            & (y < h)
            & (z >= zbuf[y.clip(0, h - 1), x.clip(0, w - 1)] - 2)
        )
        for start, end in np.flatnonzero(np.diff(np.r_[False, seen, False])).reshape(
            -1, 2
        ):
            draw.line(
                [tuple(xy[start, :2]), tuple(xy[end - 1, :2])],
                fill=colors.get(edge, (15, 36, 46)),
                width=6 if edge in colors else 2,
            )
    return img.resize((1100, 470), Image.Resampling.LANCZOS), len(q)


def sheet(root, case, angle, previous=None, view=None, label="Guide-driven patch"):
    out = Image.new("RGB", (1100, 1040), (18, 24, 32))
    draw = ImageDraw.Draw(out)
    font = ImageFont.load_default(size=21)
    for i in range(2):
        img, count = render(
            (previous if not i and previous else root) / case,
            bool(i or previous),
            angle,
            view,
        )
        out.paste(img, (0, 520 * i + 50))
        draw.text(
            (20, 520 * i + 12),
            (
                label
                if i
                else ("Original prototype" if previous else "Unguided baseline")
            )
            + f"   /   {count:,} quads",
            font=font,
        )
    draw.text((660, 532), "Guide ring", font=font, fill=(255, 184, 60))
    draw.text(
        (840, 532),
        "Support rings" if len(np.load(root / case / "rings.npy")) > 1 else "",
        font=font,
        fill=(87, 255, 215),
    )
    out.save(root / (case + ("-angle" if angle else "") + ".png"))


def comparisons(root, previous):
    for case in ["high", "soft"]:
        sheet(root, case, False, previous)
    sheet(root, "solid", False)
    for case in ["oval", "wrap"]:
        sheet(root, case, False, view=case)


if __name__ == "__main__":
    root = Path(sys.argv[1])
    if len(sys.argv) > 2 and sys.argv[2] == "native":
        sheet(root, "nested", False, label="Two eyelid guides per eye")
        sheet(root, "arm", False, view="arm", label="Three arm guides")
        sys.exit()
    if len(sys.argv) > 2:
        comparisons(root, Path(sys.argv[2]))
        sys.exit()
    sheet(root, "high", False)
    sheet(root, "soft", False)
    sheet(root, "high", True)

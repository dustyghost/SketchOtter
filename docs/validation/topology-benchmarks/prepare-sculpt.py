"""Write a closed sculpt-like head or seed pod from Blender's Python."""

import json
import math
from pathlib import Path
import sys

import bpy
from mathutils import Vector


def shape_head(mesh):
    features = [
        ((.12, -.98, .02), .24, .17),  # Nose
        ((.09, -.98, -.18), .15, -.07),  # Philtrum
        ((.09, -.94, -.35), .27, .11),  # Mouth
        ((.10, -.94, -.48), .26, .07),  # Chin
        ((-.41, -.84, .26), .22, -.13),  # Eye sockets
        ((.51, -.83, .30), .20, -.12),
        ((-.41, -.80, .45), .28, .11),  # Brows
        ((.43, -.81, .48), .27, .11),
        ((-.59, -.68, -.10), .37, .17),  # Cheeks
        ((.59, -.67, -.09), .36, .14),
        ((-.97, .03, .05), .20, .18),  # Ears
        ((.97, .06, .05), .21, .16),
    ]
    bumps = [(Vector(center).normalized(), width, strength)
             for center, width, strength in features]
    for vertex in mesh.vertices:
        point = vertex.co.copy()
        scale = 1 + sum(
            strength * math.exp(-(point - center).length_squared / (width * width))
            for center, width, strength in bumps
        )
        x, y, z = point * scale
        vertex.co = (x * .76 * (.98 + .13 * z), z * 1.10, -y * .85)

def shape_seed_pod(mesh):
    # Oblique ribs spiral around a closed, tapered silhouette. The polar
    # envelope keeps the rib displacement smooth where the rings converge.
    for vertex in mesh.vertices:
        x, y, z = vertex.co
        angle = math.atan2(y, x)
        radial = (1 - .24 * z) * (
            1 + .09 * (1 - z * z) * math.cos(5 * angle + 2.4 * z)
        )
        vertex.co = (.72 * radial * x + .14 * z * z, 1.23 * z, -.68 * radial * y)


def main():
    args = sys.argv[sys.argv.index("--") + 1:]
    output = Path(args[0])
    fixture = args[1] if len(args) > 1 else "head"
    shape = {"head": shape_head, "seed-pod": shape_seed_pod}[fixture]
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.delete(use_global=False)
    bpy.ops.mesh.primitive_uv_sphere_add(segments=80, ring_count=48)
    mesh = bpy.context.object.data
    shape(mesh)
    mesh.calc_loop_triangles()
    triangles = [list(triangle.vertices) for triangle in mesh.loop_triangles]
    if fixture == "seed-pod":
        # Blender can enumerate triangles in different orders. Preserve winding
        # and use a stable face order for the matched solver runs.
        for index, triangle in enumerate(triangles):
            start = triangle.index(min(triangle))
            triangles[index] = triangle[start:] + triangle[:start]
        triangles.sort()
    surface = {
        "vertices": [list(vertex.co) for vertex in mesh.vertices],
        "triangles": triangles,
        "mask": [0] * len(mesh.vertices),
    }
    project = {
        "version": 7,
        "mesh": surface,
        "brushes": [{
            "name": "Standard",
            "kind": "Standard",
            "alpha": "Soft",
            "radius": 60,
            "strength": .25,
            "falloff": 1.5,
            "spacing": .15,
            "rotation": 0,
            "subtract": False,
            "pressure": True,
            "pressure_radius": False,
            "pressure_curve": 1,
        }],
        "mesh_settings": {"resolution": 24},
    }
    with output.open("x") as file:
        json.dump(project, file)


if __name__ == "__main__":
    main()

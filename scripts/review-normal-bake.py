#!/usr/bin/env python3
"""Manual Blender comparison for exports from detail_bake_manual_review.

  blender --background --factory-startup --threads 1 --python-exit-code 1 --python \
    scripts/review-normal-bake.py -- /absolute/review/directory

Not routine CI. Imports the exported triangles, UVs, and explicit normals;
compares shader normals with the analytic source z = .1x + .2y. This planar
fixture checks PNG/data decoding, both Y conventions and mirrored UV handedness,
not curved seams, antialiasing, silhouettes or studio asset acceptance.
"""
import json
import math
import sys
from pathlib import Path
import bpy
from mathutils import Vector

root = Path(sys.argv[sys.argv.index("--") + 1]).resolve()
expected = [-0.1, -0.2, 1.0]
length = math.sqrt(sum(v*v for v in expected))
expected = [v/length for v in expected]


def mesh_from_obj(path, source=False):
    positions, uvs, normals, faces, corners = [], [], [], [], []
    for line in path.read_text().splitlines():
        fields = line.split()
        if not fields:
            continue
        if fields[0] == "v":
            p = list(map(float, fields[1:4]))
            if source:
                p[2] = .1*p[0] + .2*p[1]
            positions.append(p)
        elif fields[0] == "vt":
            uvs.append(list(map(float, fields[1:3])))
        elif fields[0] == "vn":
            normals.append(list(map(float, fields[1:4])))
        elif fields[0] == "f":
            indices = [[int(v)-1 for v in corner.split("/")] for corner in fields[1:]]
            faces.append([corner[0] for corner in indices])
            corners.extend(indices)
    mesh = bpy.data.meshes.new("source" if source else "target")
    mesh.from_pydata(positions, [], faces)
    mesh.update()
    uv_layer = mesh.uv_layers.new(name="BakeUV")
    for loop, corner in zip(mesh.loops, corners):
        uv_layer.data[loop.index].uv = uvs[corner[1]]
    if not source:
        for polygon in mesh.polygons:
            polygon.use_smooth = True
        mesh.normals_split_custom_set([normals[c[2]] for c in corners])
    obj = bpy.data.objects.new(mesh.name, mesh)
    bpy.context.collection.objects.link(obj)
    return obj


def material(directory, source=False):
    mat = bpy.data.materials.new("analytic-source" if source else "decoded-normal")
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    nodes.clear()
    output = nodes.new("ShaderNodeOutputMaterial")
    emission = nodes.new("ShaderNodeEmission")
    bias = nodes.new("ShaderNodeVectorMath")
    bias.operation = "MULTIPLY_ADD"
    bias.inputs[1].default_value = (.5, .5, .5)
    bias.inputs[2].default_value = (.5, .5, .5)
    if source:
        geometry = nodes.new("ShaderNodeNewGeometry")
        links.new(geometry.outputs["Normal"], bias.inputs[0])
    else:
        texture = nodes.new("ShaderNodeTexImage")
        texture.image = bpy.data.images.load(str(directory / "normal.png"), check_existing=False)
        texture.image.colorspace_settings.name = "Non-Color"
        texture.interpolation = "Closest"
        normal = nodes.new("ShaderNodeNormalMap")
        normal.space = "TANGENT"
        normal.uv_map = "BakeUV"
        convention = json.loads((directory / "bake.json").read_text())["normal"]["orientation"]
        if convention.startswith("DirectX"):
            flip = nodes.new("ShaderNodeVectorMath")
            flip.operation = "MULTIPLY_ADD"
            flip.inputs[1].default_value = (1, -1, 1)
            flip.inputs[2].default_value = (0, 1, 0)
            links.new(texture.outputs["Color"], flip.inputs[0])
            links.new(flip.outputs["Vector"], normal.inputs["Color"])
        else:
            links.new(texture.outputs["Color"], normal.inputs["Color"])
        links.new(normal.outputs["Normal"], bias.inputs[0])
    links.new(bias.outputs["Vector"], emission.inputs["Color"])
    links.new(emission.outputs[0], output.inputs["Surface"])
    return mat


def render(directory, source):
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.delete(use_global=False)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 1
    scene.render.threads_mode = "FIXED"
    scene.render.threads = 1
    scene.render.resolution_x = scene.render.resolution_y = 64
    scene.render.resolution_percentage = 100
    scene.render.film_transparent = True
    scene.render.image_settings.file_format = "OPEN_EXR"
    scene.render.image_settings.color_depth = "32"
    obj = mesh_from_obj(directory / "target.obj", source)
    mat = material(directory, source)
    obj.data.materials.append(mat)
    analytic_error = None
    if not source:
        obj.data.calc_tangents(uvmap="BakeUV")
        loop = obj.data.loops[0]
        tangent = loop.tangent
        normal = obj.data.corner_normals[0].vector
        bitangent = normal.cross(tangent) * loop.bitangent_sign
        image_node = next(node for node in mat.node_tree.nodes if node.type == "TEX_IMAGE")
        image = image_node.image
        sample = list(image.pixels)[(32*64+32)*4:(32*64+32)*4+3]
        decoded = [v*2-1 for v in sample]
        if directory.name.endswith("directx"):
            decoded[1] *= -1
        reconstructed = (tangent*decoded[0]+bitangent*decoded[1]+normal*decoded[2]).normalized()
        analytic_error = max(abs(reconstructed[c]-expected[c]) for c in range(3))
    camera = bpy.data.cameras.new("review-camera")
    camera.type = "ORTHO"
    camera.ortho_scale = 1.2
    camera_obj = bpy.data.objects.new("review-camera", camera)
    bpy.context.collection.objects.link(camera_obj)
    camera_obj.location = (.5, .5, 3)
    scene.camera = camera_obj
    path = directory / ("source-normal.exr" if source else "baked-normal.exr")
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
    image = bpy.data.images.load(str(path), check_existing=False)
    pixels = list(image.pixels)
    values = [[pixels[(y*64+x)*4+c]*2-1 for c in range(3)] for y in range(16, 48) for x in range(16, 48)]
    return values, analytic_error


results = []
for directory in sorted(root.glob("slope-*")):
    source, _ = render(directory, True)
    baked, analytic_error = render(directory, False)
    rendered_error = max(abs(a[c]-b[c]) for a,b in zip(source, baked) for c in range(3))
    result = dict(fixture=directory.name, max_component_error_against_analytic=analytic_error,
                  max_rendered_emission_component_error_against_source=rendered_error)
    results.append(result)
    assert analytic_error < .001, result
    assert rendered_error < .001, result
assert len(results) == 4, "Expected both orientations with plain and mirrored UVs"
report = dict(blender=bpy.app.version_string, engine="Cycles CPU", samples=1,
              comparison="Blender tangent decode vs analytic; rendered normal emission vs source at centre 32x32 pixels", threshold=.001,
              expected_model_normal=expected, fixtures=results)
(root / "blender-normal-review.json").write_text(json.dumps(report, indent=2)+"\n")
print(json.dumps(report, indent=2))

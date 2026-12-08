#!/usr/bin/env python3
"""Read SketchOtter's generated complete test set in Blender.

  blender --background --factory-startup --threads 1 --python-exit-code 1 \
      --python scripts/review-texture-set.py -- /absolute/fixture/root

The ignored app test texture_set_blender_review_fixture makes these files
through the Bake Details → Export bake + texture set command entry point.
This is an analytic integration fixture, not a studio model review.
"""
import json
from pathlib import Path
import sys

import bpy
from mathutils import Vector

ROOT = Path(sys.argv[sys.argv.index("--") + 1]).resolve()
EXPECTED_NORMAL = Vector((-.10, -.20, 1.)).normalized()
BASE = (.20, .40, .80)
SIZE = 64


def metadata(path):
    return json.loads(path.read_text())


def load(path, space):
    image = bpy.data.images.load(str(path), check_existing=False)
    image.colorspace_settings.name = space
    return image


def pixels(image):
    width, height = image.size
    raw = list(image.pixels)

    def sample(x, y):
        n = (y * width + x) * 4
        return raw[n:n + 4]
    return (width, height), sample


def target_from_obj(path):
    coords, uv, normals, face = [], [], [], []
    for line in path.read_text().splitlines():
        fields = line.split()
        if not fields:
            continue
        if fields[0] in ("v", "vt", "vn"):
            {"v": coords, "vt": uv, "vn": normals}[fields[0]].append(
                tuple(map(float, fields[1:])))
        if fields[0] == "f":
            face.append([tuple(int(k) - 1 for k in v.split("/")) for v in fields[1:]])
    mesh = bpy.data.meshes.new("Frozen target")
    mesh.from_pydata(coords, [], [[v[0] for v in row] for row in face])
    mesh.update()
    layer = mesh.uv_layers.new(name="BakeUV")
    corner = [v for row in face for v in row]
    for loop, point in zip(mesh.loops, corner):
        layer.data[loop.index].uv = uv[point[1]]
    for polygon in mesh.polygons:
        polygon.use_smooth = True
    mesh.normals_split_custom_set([normals[p[2]] for p in corner])
    obj = bpy.data.objects.new("Frozen target", mesh)
    bpy.context.collection.objects.link(obj)
    return obj


def render(obj, name, map_image, *, flip_y=False, ambient=None):
    material = bpy.data.materials.new(name)
    obj.data.materials.clear()
    obj.data.materials.append(material)
    material.use_nodes = True
    nodes, links = material.node_tree.nodes, material.node_tree.links
    nodes.clear()
    output = nodes.new("ShaderNodeOutputMaterial")
    emit = nodes.new("ShaderNodeEmission")
    links.new(emit.outputs[0], output.inputs["Surface"])
    tex = nodes.new("ShaderNodeTexImage")
    tex.image = map_image
    tex.interpolation = "Closest"
    if ambient is None:
        colour = tex.outputs["Color"]
        if flip_y:
            adjust = nodes.new("ShaderNodeVectorMath")
            adjust.operation = "MULTIPLY_ADD"
            adjust.inputs[1].default_value = (1, -1, 1)
            adjust.inputs[2].default_value = (0, 1, 0)
            links.new(colour, adjust.inputs[0])
            colour = adjust.outputs["Vector"]
        decode = nodes.new("ShaderNodeNormalMap")
        decode.space = "TANGENT"
        decode.uv_map = "BakeUV"
        links.new(colour, decode.inputs["Color"])
        encode = nodes.new("ShaderNodeVectorMath")
        encode.operation = "MULTIPLY_ADD"
        encode.inputs[1].default_value = (.5, .5, .5)
        encode.inputs[2].default_value = (.5, .5, .5)
        links.new(decode.outputs["Normal"], encode.inputs[0])
        links.new(encode.outputs["Vector"], emit.inputs["Color"])
    else:
        # Controlled lighting split: a 60% direct contribution is unchanged;
        # the Non-Color AO map modulates only the remaining 40% indirect light.
        ao_tex = nodes.new("ShaderNodeTexImage")
        ao_tex.interpolation = "Closest"
        ao_tex.image = ambient
        factor = nodes.new("ShaderNodeMath")
        factor.operation = "MULTIPLY_ADD"
        factor.inputs[1].default_value = .4
        factor.inputs[2].default_value = .6
        links.new(ao_tex.outputs["Color"], factor.inputs[0])
        multiply = nodes.new("ShaderNodeVectorMath")
        multiply.operation = "SCALE"
        links.new(tex.outputs["Color"], multiply.inputs[0])
        links.new(factor.outputs[0], multiply.inputs["Scale"])
        links.new(multiply.outputs["Vector"], emit.inputs["Color"])

    scene = bpy.context.scene
    scene.render.filepath = str(ROOT / (name + ".exr"))
    bpy.ops.render.render(write_still=True)
    return pixels(load(Path(scene.render.filepath), "Non-Color"))[1]


def review(case):
    directory = ROOT / case
    manifest = metadata(directory / "textures.json")
    assert manifest["complete"] and manifest["tile"] == 1001
    contract = directory / manifest["detail_manifest"]
    bake = metadata(contract)
    assert bake["complete"] and bake["report"]["valid"] == SIZE * SIZE
    size, orm = pixels(load(directory / "Review_orm.png", "Non-Color"))
    assert size == (16, 32)
    for y in range(32):
        for x in range(16):
            pixel = orm(x, y)
            assert [round(p * 65535) for p in pixel] == [13107, 26214, 52428, 65535], pixel
    base_image = load(directory / "Review_base_colour.exr", "Linear Rec.709")
    size, colour = pixels(base_image)
    assert size == (32, 32)
    base_error = max(abs(colour(x, y)[c] - BASE[c])
                     for y in range(32) for x in range(32) for c in range(3))
    assert base_error < 0.00004, base_error
    normal = load(contract.parent / bake["normal"]["file"], "Non-Color")
    size, height = pixels(load(contract.parent / bake["displacement"]["file"], "Non-Color"))
    encoding = bake["displacement"]["encoding"]
    assert size == (SIZE, SIZE) and bake["displacement"]["units"] == "model units"
    height_error = max(
        abs((height(x, y)[0] - encoding["midlevel"]) * encoding["scale"]
            - (.05 + .10 * ((x + .5) / SIZE) + .20 * ((y + .5) / SIZE)))
        for y in range(SIZE) for x in range(SIZE)
    )
    assert height_error < .00004, height_error
    ambient = load(contract.parent / bake["ambient_occlusion"]["file"], "Non-Color")
    size, ao = pixels(ambient)
    left, right = ao(16, 32)[0], ao(48, 32)[0]
    assert size == (SIZE, SIZE) and 0.0 <= left < .55 and right > .98, (left, right)
    assert bake["ambient_occlusion"]["occluder_models"] == 1
    assert bake["normal"]["orientation"].lower().startswith(case)
    obj = target_from_obj(contract.parent / bake["target"]["file"])
    normal_render = render(obj, case + "-normal-review", normal, flip_y=case == "directx")
    normal_error = max(abs(normal_render(x, y)[c] * 2 - 1 - EXPECTED_NORMAL[c])
                       for x in range(16, 48) for y in range(16, 48) for c in range(3))
    assert normal_error < .001, normal_error
    ao_render = render(obj, case + "-ao-review", base_image, ambient=ambient)
    direct_min, open_max = ao_render(16, 32)[2], ao_render(48, 32)[2]
    assert .46 <= direct_min < .66 and abs(open_max - BASE[2]) < .001, (direct_min, open_max)
    bpy.data.objects.remove(obj, do_unlink=True)
    return dict(normal_max_component_error=normal_error, displacement_max_model_unit_error=height_error,
                ao_left=left, ao_right=right, blended_blue_left=direct_min,
                blended_blue_right=open_max, base_colour_max_linear_error=base_error)


bpy.ops.object.select_all(action="SELECT")
bpy.ops.object.delete(use_global=False)
scene = bpy.context.scene
scene.render.engine = "CYCLES"
scene.cycles.device = "CPU"
scene.cycles.samples = 1
scene.cycles.use_denoising = False
scene.render.threads_mode = "FIXED"
scene.render.threads = 1
scene.render.resolution_x = scene.render.resolution_y = SIZE
scene.render.resolution_percentage = 100
scene.render.film_transparent = True
scene.render.image_settings.file_format = "OPEN_EXR"
scene.render.image_settings.color_depth = "32"
camera = bpy.data.cameras.new("Review camera")
camera.type = "ORTHO"
camera.ortho_scale = 1.
eye = bpy.data.objects.new("Review camera", camera)
bpy.context.collection.objects.link(eye)
eye.location = (.5, .5, 3.)
scene.camera = eye
report = dict(blender=bpy.app.version_string, renderer="Cycles CPU",
              width=SIZE, height=SIZE, cases={case: review(case) for case in ("opengl", "directx")})
(ROOT / "blender-texture-set-review.json").write_text(json.dumps(report, indent=2) + "\n")
print(json.dumps(report, indent=2))

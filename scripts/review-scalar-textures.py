"""Check SketchOtter scalar exports as Blender Non-Color maps and node inputs."""
import bpy
import json
import pathlib
import sys

directory = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
material = bpy.data.materials.new("Exported SketchOtter scalar maps")
material.use_nodes = True
nodes = material.node_tree.nodes
links = material.node_tree.links
bsdf = next(node for node in nodes if node.type == "BSDF_PRINCIPLED")
report = {}
for name, suffix, socket, expected in [
    ("roughness", "png", "Roughness", 0.81),
    ("metallic", "exr", "Metallic", 0.61),
]:
    path = directory / f"{name}.{suffix}"
    image = bpy.data.images.load(str(path), check_existing=False)
    image.colorspace_settings.name = "Non-Color"
    node = nodes.new("ShaderNodeTexImage")
    node.image = image
    links.new(node.outputs["Color"], bsdf.inputs[socket])
    pixels = list(image.pixels)
    opaque = [pixels[i] for i in range(0, len(pixels), 4) if pixels[i + 3] > 0.99]
    assert opaque, path
    error = max(abs(value - expected) for value in opaque)
    assert error <= 2e-5, (name, error, expected, opaque[:4])
    report[name] = {"images": str(path.name), "socket": socket, "linear_sample": opaque[0],
                    "maximum_error": error, "opaque_count": len(opaque)}
print(json.dumps(report, indent=2))

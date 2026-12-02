#!/usr/bin/env python3
"""Check exported hard-edge/mirrored normal maps using Blender's tangent basis.
Run with Blender --background --factory-startup --threads 1 --python-exit-code 1
--python scripts/review-hard-edge-bake.py -- /absolute/fixture-directory.
No producer math or tangent implementation is imported.
"""
import bpy
import json
import math
import sys
from pathlib import Path
from mathutils import Vector

root = Path(sys.argv[sys.argv.index('--') + 1]).resolve()


def read_obj(path):
    positions, normals, uvs, faces = [], [], [], []
    for line in path.read_text().splitlines():
        p = line.split()
        if not p: continue
        if p[0] == 'v': positions.append(tuple(map(float, p[1:4])))
        elif p[0] == 'vn': normals.append(tuple(map(float, p[1:4])))
        elif p[0] == 'vt': uvs.append(tuple(map(float, p[1:3])))
        elif p[0] == 'f': faces.append([tuple(int(x)-1 for x in c.split('/')) for c in p[1:]])
    return positions, normals, uvs, faces


reports = []
for directory in sorted(root.glob('hard-*')):
    manifest = json.loads((directory/'bake.json').read_text())
    positions, normals, uvs, faces = read_obj(directory/'target.obj')
    source, _, _, source_faces = read_obj(directory/'source-review.obj')
    mesh = bpy.data.meshes.new(directory.name)
    mesh.from_pydata(positions, [], [[c[0] for c in face] for face in faces]); mesh.update()
    layer = mesh.uv_layers.new(name='BakeUV')
    corners = [c for face in faces for c in face]
    for loop, c in zip(mesh.loops, corners): layer.data[loop.index].uv = uvs[c[1]]
    for face in mesh.polygons: face.use_smooth = True
    mesh.normals_split_custom_set([normals[c[2]] for c in corners])
    mesh.calc_tangents(uvmap='BakeUV')
    image = bpy.data.images.load(str(directory/'normal.png'), check_existing=False)
    image.colorspace_settings.name = 'Non-Color'
    width, height = image.size; pixels = list(image.pixels)
    def sample(uv):
        x, y = uv[0]*width-.5, uv[1]*height-.5
        ix, iy = math.floor(x), math.floor(y); fx, fy = x-ix, y-iy
        value = Vector((0,0,0))
        for dx,dy,w in [(0,0,(1-fx)*(1-fy)),(1,0,fx*(1-fy)),(0,1,(1-fx)*fy),(1,1,fx*fy)]:
            offset = (max(0,min(height-1,iy+dy))*width+max(0,min(width-1,ix+dx)))*4
            assert pixels[offset+3] > .999, 'sample must be valid'
            value += Vector(pixels[offset:offset+3])*w
        result = value*2-Vector((1,1,1))
        if manifest['normal']['orientation'].startswith('DirectX'): result.y *= -1
        return result.normalized()
    errors = []; signs = set()
    for face, source_face in zip(mesh.polygons, source_faces):
        a,b,c = [Vector(source[v[0]]) for v in source_face]
        expected = (b-a).cross(c-a).normalized()
        loops = [mesh.loops[i] for i in face.loop_indices]
        for weights in [(.2,.3,.5),(.6,.2,.2),(.25,.5,.25)]:
            uv = sum((layer.data[l.index].uv*w for l,w in zip(loops,weights)),Vector((0,0)))
            n = sample(uv)
            basis_n = sum((mesh.corner_normals[l.index].vector*w for l,w in zip(loops,weights)),Vector((0,0,0)))
            tangent = sum((l.tangent*w for l,w in zip(loops,weights)),Vector((0,0,0)))
            bitangent = sum((mesh.corner_normals[l.index].vector.cross(l.tangent)*l.bitangent_sign*w for l,w in zip(loops,weights)),Vector((0,0,0)))
            signs.update(l.bitangent_sign for l in loops)
            decoded = (tangent*n.x+bitangent*n.y+basis_n*n.z).normalized()
            errors.append(math.degrees(math.atan2(decoded.cross(expected).length,decoded.dot(expected))))
    report = dict(fixture=directory.name,samples=len(errors),maximum_degrees=max(errors),rms_degrees=math.sqrt(sum(e*e for e in errors)/len(errors)),bitangent_signs=sorted(signs),custom_cage=manifest['projection']['cage'] is not None)
    assert max(errors) < .05, report
    assert signs == {-1.,1.}, report
    reports.append(report)
assert len(reports) == 4, reports
result = dict(blender=bpy.app.version_string,contract='explicit split normals, Blender MikkTSpace, bilinear linear-data UNORM16, four subpixel capture samples',measurements=reports)
(root/'blender-hard-edge-review.json').write_text(json.dumps(result,indent=2)+'\n')
print(json.dumps(result,indent=2))

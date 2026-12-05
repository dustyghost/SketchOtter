#!/usr/bin/env python3
"""Independent Blender data reconstruction and rendered silhouette checks.

blender --background --factory-startup --threads 1 --python-exit-code 1 \
  --python scripts/review-displacement-bake.py -- /absolute/review-directory

Reads exported reference normals, UVs, file precision and scalar encoding; does
not use producer-side mesh code. Planar ramp and signed constants check sign,
image orientation and scale. A rounded dome checks reconstruction and silhouette.
"""
import json
import math
import sys
from pathlib import Path
import bpy
from mathutils import Vector

root = Path(sys.argv[sys.argv.index('--') + 1]).resolve()


def obj_data(path):
    positions, normals, uvs, faces, corners = [], [], [], [], []
    valid = True
    for line in path.read_text().splitlines():
        parts = line.split()
        if not parts:
            continue
        if parts[0] == 'v': positions.append(tuple(map(float, parts[1:4])))
        elif parts[0] == 'vn': normals.append(tuple(map(float, parts[1:4])))
        elif parts[0] == 'vt': uvs.append(tuple(map(float, parts[1:3])))
        elif parts[0] == 'g': valid = parts[1] != 'invalid_kept_original'
        elif parts[0] == 'f':
            face = [tuple(int(i)-1 for i in p.split('/')) for p in parts[1:]]
            faces.append(([p[0] for p in face], valid))
            corners.extend(face)
    return positions, normals, uvs, faces, corners


def sampler(directory, manifest):
    info = manifest['displacement']
    image = bpy.data.images.load(str(directory / info['file']), check_existing=False)
    image.colorspace_settings.name = 'Non-Color'
    width, height = image.size
    pixels = list(image.pixels)
    encoding = info['encoding']
    def sample(uv):
        # Blender exposes the image buffer bottom row first.
        x, y = uv[0]*width-.5, uv[1]*height-.5
        lo_x, lo_y = math.floor(x), math.floor(y)
        fx, fy = x-lo_x, y-lo_y
        value = 0.
        for px, py, weight in [(lo_x,lo_y,(1-fx)*(1-fy)),(lo_x+1,lo_y,fx*(1-fy)),(lo_x,lo_y+1,(1-fx)*fy),(lo_x+1,lo_y+1,fx*fy)]:
            px, py = max(0,min(width-1,px)), max(0,min(height-1,py))
            value += pixels[(py*width+px)*4] * weight
        return (value-encoding['midlevel'])*encoding['scale']
    return sample


def reconstruct(directory):
    manifest = json.loads((directory/'bake.json').read_text())
    assert manifest['complete']
    data = obj_data(directory/'reference.obj')
    positions, normals, uvs, faces, corners = data
    sample = sampler(directory, manifest)
    moved = [list(p) for p in positions]
    errors = []
    for indices, valid in faces:
        for i in indices:
            if not valid: continue
            # Exported reference uses one position/UV/normal per corner.
            h = sample(uvs[i])
            moved[i] = [positions[i][k]+normals[i][k]*h for k in range(3)]
            x,y,_ = positions[i]
            if directory.name.startswith('dome'): expected = .45*math.exp(-4*(x*x+y*y))
            elif directory.name.startswith('ramp'): expected = .05+.1*x+.2*y
            elif directory.name.startswith('negative'): expected = -.12345
            else: expected = .1875
            errors.append(abs(moved[i][2]-expected))
    preview = obj_data(directory/'displaced-preview.obj')[0]
    producer_error = max(abs(a[k]-b[k]) for a,b in zip(moved,preview) for k in range(3))
    errors.sort()
    report = dict(fixture=directory.name, precision=manifest['displacement']['precision'], vertices=len(errors),
                  rms=math.sqrt(sum(e*e for e in errors)/len(errors)), p95=errors[int(.95*(len(errors)-1))],
                  maximum=max(errors), producer_mesh_max_component_error=producer_error)
    assert producer_error < .00001, report
    limit = .0015 if directory.name.startswith('dome') else (.003 if directory.name.startswith('ramp') else .0001)
    assert report['maximum'] < limit, report
    return report, data, moved


def mesh_object(name, data, positions=None):
    verts, normals, uvs, faces, corners = data
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(positions if positions is not None else verts, [], [indices for indices, _ in faces])
    mesh.update()
    layer = mesh.uv_layers.new(name='BakeUV')
    for loop, corner in zip(mesh.loops, corners): layer.data[loop.index].uv = uvs[corner[1]]
    obj = bpy.data.objects.new(name,mesh); bpy.context.collection.objects.link(obj)
    return obj


def dome_data(n=128):
    vertices, faces = [], []
    for y in range(n+1):
        for x in range(n+1):
            a,b = x/n*2-1, y/n*2-1
            vertices.append((a,b,.45*math.exp(-4*(a*a+b*b))))
    for y in range(n):
        for x in range(n):
            a = y*(n+1)+x; b=a+1; d=a+n+1; c=d+1
            faces.extend([([a,b,c],True),([a,c,d],True)])
    # Dummy UV corners are unnecessary for the material on this source.
    return vertices, [(0,0,1)]*len(vertices), [(0,0)]*len(vertices), faces, [(i,i,i) for face,_ in faces for i in face]


def render(directory, kind, data, moved):
    bpy.ops.object.select_all(action='SELECT'); bpy.ops.object.delete(use_global=False)
    scene=bpy.context.scene
    scene.render.engine='CYCLES';scene.cycles.device='CPU';scene.cycles.samples=16
    scene.render.threads_mode='FIXED';scene.render.threads=1
    scene.render.resolution_x=scene.render.resolution_y=256;scene.render.resolution_percentage=100
    scene.render.film_transparent=True
    if kind=='source': obj=mesh_object(kind,dome_data())
    elif kind=='displacement': obj=mesh_object(kind,data,moved)
    else: obj=mesh_object(kind,obj_data(directory/'target.obj'))
    mat=bpy.data.materials.new(kind);mat.use_nodes=True
    nodes,links=mat.node_tree.nodes,mat.node_tree.links
    shader=nodes.get('Principled BSDF');shader.inputs['Base Color'].default_value=(.45,.45,.45,1);shader.inputs['Roughness'].default_value=.6
    if kind in ('normal','bump'):
        texture=nodes.new('ShaderNodeTexImage')
        texture.image=bpy.data.images.load(str(directory/('normal.png' if kind=='normal' else 'displacement.exr')),check_existing=False)
        texture.image.colorspace_settings.name='Non-Color'
        if kind=='normal':
            effect=nodes.new('ShaderNodeNormalMap');effect.uv_map='BakeUV';links.new(texture.outputs['Color'],effect.inputs['Color'])
        else:
            effect=nodes.new('ShaderNodeBump');effect.inputs['Strength'].default_value=1;effect.inputs['Distance'].default_value=1
            links.new(texture.outputs['Color'],effect.inputs['Height'])
        links.new(effect.outputs['Normal'],shader.inputs['Normal'])
    obj.data.materials.append(mat)
    camera=bpy.data.cameras.new('camera');camera.type='ORTHO';camera.ortho_scale=2.8
    camera_obj=bpy.data.objects.new('camera',camera);bpy.context.collection.objects.link(camera_obj)
    camera_obj.location=(3.,-.1,.85);look=Vector((0,0,.15));camera_obj.rotation_euler=(look-camera_obj.location).to_track_quat('-Z','Y').to_euler();scene.camera=camera_obj
    light=bpy.data.lights.new('review-sun','SUN');light.energy=2
    light_obj=bpy.data.objects.new('review-sun',light);bpy.context.collection.objects.link(light_obj);light_obj.rotation_euler=(.4,-.5,.3)
    scene.world.color=(.1,.1,.1)
    scene.render.image_settings.file_format='OPEN_EXR';scene.render.image_settings.color_depth='32'
    path=directory/(kind+'-render.exr');scene.render.filepath=str(path);bpy.ops.render.render(write_still=True)
    image=bpy.data.images.load(str(path),check_existing=False);pixels=list(image.pixels)
    mask={i//4 for i in range(0,len(pixels),4) if pixels[i+3]>.5}
    scene.render.image_settings.file_format='PNG';scene.render.image_settings.color_depth='8'
    image.filepath_raw=str(directory/(kind+'-render.png'));image.save_render(image.filepath_raw,scene=scene)
    return mask


reports=[]; dome=None
for directory in sorted(root.iterdir()):
    if not directory.is_dir() or not (directory/'bake.json').exists(): continue
    if not directory.name.startswith(('dome-','ramp-','positive-','negative-')): continue
    report,data,moved=reconstruct(directory);reports.append(report)
    if directory.name=='dome-full': dome=(directory,data,moved)
assert reports and dome, 'Generate displacement fixtures first'
directory,data,moved=dome
masks={kind:render(directory,kind,data,moved) for kind in ('source','target','normal','bump','displacement')}
def iou(a,b): return len(a&b)/len(a|b)
silhouette=dict(source_vs_displacement_iou=iou(masks['source'],masks['displacement']),
                target_vs_normal_iou=iou(masks['target'],masks['normal']),target_vs_bump_iou=iou(masks['target'],masks['bump']),
                target_vs_displacement_iou=iou(masks['target'],masks['displacement']))
assert silhouette['source_vs_displacement_iou']>.98,silhouette
assert silhouette['target_vs_normal_iou']>.999,silhouette
assert silhouette['target_vs_bump_iou']>.999,silhouette
assert silhouette['target_vs_displacement_iou']<.95,silhouette
result=dict(blender=bpy.app.version_string, reference='explicit triangulated reference, explicit welded normal direction, no renderer subdivision',
            units='model units',measurements=reports,silhouette=silhouette)
(root/'blender-displacement-review.json').write_text(json.dumps(result,indent=2)+'\n')
print(json.dumps(result,indent=2))

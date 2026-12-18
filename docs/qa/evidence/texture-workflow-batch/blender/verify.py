import bpy,json,sys
from pathlib import Path
p=Path(sys.argv[sys.argv.index('--')+1])
bpy.ops.wm.open_mainfile(filepath=str(p))
material=bpy.data.materials['Clay painted surface'];tree=material.node_tree
images={n.image.name:n for n in tree.nodes if n.type=='TEX_IMAGE'}
assert any(n.image.colorspace_settings.name=='sRGB' and n.outputs['Color'].is_linked for n in images.values() if 'emission' in n.image.name)
assert any(n.image.colorspace_settings.name=='Non-Color' and n.outputs['Color'].is_linked for n in images.values() if 'opacity' in n.image.name)
cut=next(n for n in tree.nodes if n.label=='Cutout below 0.5')
assert cut.operation=='LESS_THAN' and cut.inputs[1].default_value==0.5
surface=next(n for n in tree.nodes if n.type=='BSDF_PRINCIPLED')
assert surface.inputs['Emission Color'].is_linked
assert surface.inputs['Emission Strength'].default_value==1
# Render a frontal orthographic view: left half cut out, right visibly emissive.
scene=bpy.context.scene
scene.render.engine='CYCLES';scene.cycles.samples=8;scene.cycles.use_denoising=False
scene.render.resolution_x=128;scene.render.resolution_y=128;scene.render.resolution_percentage=100
scene.render.film_transparent=True
camera=scene.camera;camera.location=(0,0,4)
from mathutils import Vector
camera.rotation_euler=(Vector((0,0,0))-camera.location).to_track_quat('-Z','Y').to_euler();camera.data.ortho_scale=2.5
scene.render.filepath=str(p.parent/'emission-cutout.png')
bpy.ops.render.render(write_still=True)
# Reload saved pixels because background render result buffers vary by version.
im=bpy.data.images.load(scene.render.filepath,check_existing=False)
left=list(im.pixels[(64*128+32)*4:(64*128+32)*4+4]);right=list(im.pixels[(64*128+96)*4:(64*128+96)*4+4])
assert left[3]<0.01,(left,right)
assert right[3]>0.99 and right[0]>right[1]*1.5,(left,right)
(p.parent/'verification.json').write_text(json.dumps({'blender':bpy.app.version_string,'left_rgba':left,'right_rgba':right,'result':'passed'},indent=2))

// Shared packed inputs retain CPU mesh indexing without optional primitive-index features.
struct Uniforms {
 right: vec4f, up: vec4f, view: vec4f, projection: vec4f, perspective: vec4f,
 brush_center: vec4f, brush_normal: vec4f, brush_color: vec4f, brush_shape: vec4f,
 guide_center: vec4f, flags: vec4f, light_position: array<vec4f,8>, light_colour: array<vec4f,8>, light_info: vec4f, material_info: vec4f,
 wire_scope: vec4f,
 guide_normals: array<vec4f,32>, guide_sides: array<vec4f,32>, guide_colors: array<vec4f,32>,
}
@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var alpha_image: texture_2d<f32>;
@group(0) @binding(2) var<storage,read> vertices: array<f32>;
@group(0) @binding(3) var<storage,read> indices: array<u32>;
@group(0) @binding(4) var<storage,read> groups: array<vec4f>;
@group(0) @binding(5) var<storage,read> uv_corners: array<vec4f>;
@group(0) @binding(6) var texture_pixels: texture_2d_array<u32>;
@group(0) @binding(7) var<storage,read> texture_info: array<vec4u>;
fn project(p: vec3f) -> vec4f {
 let z=dot(p,u.view.xyz);
 let w=1.-z*u.perspective.x;
 var depth=-z*u.perspective.w;
 if u.perspective.x>0. { depth=u.perspective.y*w+u.perspective.z; }
 // OpenGL [-w,w] depth becomes WebGPU [0,w]. Y stays up in clip space.
 return vec4f(dot(p,u.right.xyz)*u.projection.x+u.projection.z*w,
 dot(p,u.up.xyz)*u.projection.y+u.projection.w*w,(depth+w)*0.5,w);
}
struct Surface {
 @location(11) @interpolate(linear) wire_bary: vec3f,
 @location(9) uv: vec3f,
 @location(10) @interpolate(flat) texture_ids:vec3u,
 @location(12) @interpolate(flat) extra_texture_ids:vec2u,
 @location(13) opacity: f32,
 @location(14) @interpolate(flat) transparent: f32,
 @builtin(position) clip: vec4f,
 @location(0) normal: vec3f, @location(1) color: vec3f, @location(2) position: vec3f,
 @location(6) material: vec2f,
 @location(7) bary: vec3f, @location(8) @interpolate(flat) ids: vec3u,
 @location(3) mask: f32, @location(4) is_active: f32, @location(5) @interpolate(flat) group: vec4f,
}
@vertex fn surface_vertex(@builtin(vertex_index) index: u32) -> Surface {
 let i=indices[index]*u32(u.material_info.x);
 let p=vec3f(vertices[i],vertices[i+1u],vertices[i+2u]);
 let mask=vertices[i+9u];
 var out: Surface;
 // Both vertex paths need opacity, including basic inspections of extended records.
 out.opacity=1.;if u.material_info.x>12. {out.opacity=vertices[i+77u];}
 out.uv=vec3f(uv_corners[index].xy,uv_corners[index/3u*3u].z);
 let uv_face=index/3u*3u;out.extra_texture_ids=vec2u(u32(uv_corners[uv_face+1u].z),u32(uv_corners[uv_face+2u].z));out.texture_ids=vec3u(u32(uv_corners[uv_face].w),u32(uv_corners[uv_face+1u].w),u32(uv_corners[uv_face+2u].w));
 let face=index/3u*3u; out.ids=vec3u(indices[face],indices[face+1u],indices[face+2u]);
 out.bary=vec3f(select(0.,1.,index%3u==0u),select(0.,1.,index%3u==1u),select(0.,1.,index%3u==2u));
 out.clip=project(p); out.position=p;
 out.normal=vec3f(vertices[i+3u],vertices[i+4u],vertices[i+5u]);
 out.color=vec3f(vertices[i+6u],vertices[i+7u],vertices[i+8u]);
 out.material=vec2f(vertices[i+10u],vertices[i+11u]);
 out.mask=max(mask,0.); out.is_active=step(0.,mask); out.group=groups[index/3u];out.transparent=floor(out.group.a*0.5);out.group.a-=2.*out.transparent;
 return out;
}
// Plain surfaces have no per-corner inputs. An indexed draw lets shared
// shading vertices reuse vertex-shader results across adjacent triangles.
fn basic_surface(index: u32) -> Surface {
 let i=index*u32(u.material_info.x);
 let p=vec3f(vertices[i],vertices[i+1u],vertices[i+2u]);
 let mask=vertices[i+9u];
 var out: Surface;
 // Both vertex paths need opacity, including basic inspections of extended records.
 out.opacity=1.;if u.material_info.x>12. {out.opacity=vertices[i+77u];}
 out.clip=project(p); out.position=p;
 out.normal=vec3f(vertices[i+3u],vertices[i+4u],vertices[i+5u]);
 out.color=vec3f(vertices[i+6u],vertices[i+7u],vertices[i+8u]);
 out.material=vec2f(vertices[i+10u],vertices[i+11u]);
 out.mask=max(mask,0.); out.is_active=step(0.,mask);
 return out;
}
@vertex fn basic_surface_vertex(@builtin(vertex_index) index: u32) -> Surface {
 return basic_surface(index);
}
@vertex fn wire_surface_vertex(@builtin(vertex_index) index: u32) -> Surface {
 var out=basic_surface(indices[index]);
 let corner=index%3u;
 out.wire_bary=vec3f(select(0.,1.,corner==0u),select(0.,1.,corner==1u),select(0.,1.,corner==2u));
 // Subdivision emits [a,b,c] and [a,c,d]. The shared diagonal is
 // opposite b in the first triangle and d in the second.
 if u.up.w>0. {
  if index/3u%2u==0u {out.wire_bary.y=1.;} else {out.wire_bary.z=1.;}
 }
 out.group=groups[index/3u];out.transparent=floor(out.group.a*0.5);out.group.a-=2.*out.transparent;
 return out;
}
// Bilinear R32Float sampling without requiring FLOAT32_FILTERABLE.
fn image_weight(q: vec2f) -> f32 {
 let size=vec2i(textureDimensions(alpha_image));
 let xy=vec2f(q.x+1.,1.-q.y)*0.5*vec2f(size-vec2i(1));
 let lo=vec2i(floor(xy)); let hi=min(lo+vec2i(1),size-vec2i(1)); let t=fract(xy);
 let a=textureLoad(alpha_image,lo,0).r; let b=textureLoad(alpha_image,vec2i(hi.x,lo.y),0).r;
 let c=textureLoad(alpha_image,vec2i(lo.x,hi.y),0).r; let d=textureLoad(alpha_image,hi,0).r;
 return mix(mix(a,b,t.x),mix(c,d,t.x),t.y);
}
fn alpha_weight(input: vec2f) -> f32 {
 let q=vec2f(input.x*u.brush_shape.w-input.y*u.brush_shape.z,input.x*u.brush_shape.z+input.y*u.brush_shape.w);
 let r=length(q);
 if r>=1. { return 0.; }
 let fade=pow(clamp((1.-r)/max(1.-u.brush_shape.x,0.0001),0.,1.),u.brush_shape.y);
 if u.brush_color.w==0. { return fade; }
 if u.brush_color.w==1. { return 1.; }
 if u.brush_color.w==2. { return select(0.,1.,max(abs(q.x),abs(q.y))<0.7); }
 return image_weight(q)*fade;
}
fn display_rgb(linear: vec3f) -> vec3f {
 let c=max(linear,vec3f(0.));
 return select(1.055*pow(c,vec3f(1./2.4))-0.055,12.92*c,c<=vec3f(0.0031308));
}
// Isotropic GGX metallic/roughness, dielectric IOR 1.5. Adjustable viewport illumination.
fn material_light(base: vec3f, roughness: f32, metallic: f32, ior: f32, specular: f32, subsurface: f32, radius: vec3f, scale: f32, n: vec3f, eye: vec3f, light: vec3f, radiance: vec3f) -> vec3f {
 let halfway=light+eye; let h=halfway/max(length(halfway),0.000001);
 let nl=max(dot(n,light),0.); let nv=max(dot(n,eye),0.001);
 let nh=max(dot(n,h),0.); let vh=max(dot(eye,h),0.);
 let a=pow(max(roughness,0.045),2.); let a2=a*a;
 let d=a2/(3.14159265*pow(nh*nh*(a2-1.)+1.,2.));
 let gv=2.*nv/(nv+sqrt(a2+(1.-a2)*nv*nv));
 let gl=2.*nl/max(nl+sqrt(a2+(1.-a2)*nl*nl),0.00001);
 let f0=mix(vec3f(pow((ior-1.)/(ior+1.),2.)*specular*2.),base,metallic);
 let f=f0+(vec3f(1.)-f0)*pow(1.-vh,5.);
 let spec=d*gv*gl*f/max(4.*nv*max(nl,0.001),0.00001);
 let diffuse=(vec3f(1.)-f)*(1.-metallic)*base/3.14159265;
 // Broad neutral fill keeps dark sides and metals readable; no scene reflections.
 let wrap=clamp(radius*scale*10.,vec3f(0.),vec3f(1.));
 let scattered=max((vec3f(dot(n,light))+wrap)/(vec3f(1.)+wrap),vec3f(0.))/(vec3f(1.)+wrap);
 let diffuse_light=mix(vec3f(nl),scattered,subsurface);
 return (diffuse*diffuse_light+spec*nl)*radiance;
}
fn surface_lighting(base: vec3f, roughness: f32, metallic: f32, ior: f32, specular: f32, subsurface: f32, radius: vec3f, scale: f32, n: vec3f, eye: vec3f, position: vec3f) -> vec3f {
 var result=base*(0.10*(1.-metallic)+0.16*metallic)*u.light_info.y;
 for(var i=0u;i<u32(u.light_info.x);i++) {
  let delta=u.light_position[i].xyz-position*u.light_position[i].w;
  let light=delta/max(length(delta),0.000001);
  let attenuation=select(1.,16./max(dot(delta,delta),0.01),u.light_position[i].w==1.);
  result+=material_light(base,roughness,metallic,ior,specular,subsurface,radius,scale,n,eye,light,u.light_colour[i].xyz*attenuation);
 }
 return result;
}
fn channel(v: Surface, offset: u32) -> f32 {
 if u.material_info.x==12. {if offset==12u {return 1.5;} if offset==13u {return 0.5;} if offset==77u {return 1.;} return 0.;}
 let stride=u32(u.material_info.x);
 return dot(vec3f(vertices[v.ids.x*stride+offset],vertices[v.ids.y*stride+offset],vertices[v.ids.z*stride+offset]),v.bary);
}
fn channels(v: Surface, offset: u32) -> vec3f { return vec3f(channel(v,offset),channel(v,offset+1u),channel(v,offset+2u)); }
fn image_words(index:u32)->vec2u {
 return textureLoad(texture_pixels,vec2i(i32(index%1024u),i32((index/1024u)%1024u)),i32(index/1048576u),0).xy;
}
fn image_pixel(index:u32, encoding:u32)->vec4f {
 let packed=image_words(index);
 var raw:vec4f;
 if encoding==2u { raw=bitcast<vec4f>(vec4u(packed,image_words(index+1u))); }
 else { raw=vec4f(f32(packed.x&65535u),f32(packed.x>>16u),f32(packed.y&65535u),f32(packed.y>>16u))/65535.; }
 var rgb=raw.rgb;
 if encoding==1u { rgb=select(pow((rgb+0.055)/1.055,vec3f(2.4)),rgb/12.92,rgb<=vec3f(0.04045)); }
 return vec4f(rgb*raw.a,raw.a);
}
fn texture_sample(id:u32,uv:vec2f)->vec4f {
 if id==0u {return vec4f(0.);}
 let info=texture_info[id];let size=info.xy;let xy=clamp(vec2f(uv.x,1.-uv.y),vec2f(0.),vec2f(1.))*vec2f(size)-0.5;let lo=vec2u(clamp(floor(xy),vec2f(0.),vec2f(size)-1.));let hi=vec2u(clamp(floor(xy)+1.,vec2f(0.),vec2f(size)-1.));let t=fract(xy);let first=info.z;let stride=select(1u,2u,info.w==2u);
 let a=image_pixel(first+(lo.y*size.x+lo.x)*stride,info.w);let b=image_pixel(first+(lo.y*size.x+hi.x)*stride,info.w);let c=image_pixel(first+(hi.y*size.x+lo.x)*stride,info.w);let d=image_pixel(first+(hi.y*size.x+hi.x)*stride,info.w);let result=mix(mix(a,b,t.x),mix(c,d,t.x),t.y);return vec4f(result.rgb/max(result.a,0.000001),result.a);
}
fn shade_surface(v: Surface) -> vec4f {
 let delta=u.light_position[0].xyz-v.position*u.light_position[0].w;
 let light=delta/max(length(delta),0.000001);
 var normal=normalize(v.normal)*select(1.,-1.,u.flags.z==1.);
 if u.material_info.w==1. {
  // Screen Y points down. This order faces the eye in both front and back passes.
  let face=cross(dpdy(v.position),dpdx(v.position));
  if dot(face,face)>0. { normal=normalize(face); }
 }
 let shade=0.25+0.75*max(dot(normal,light),0.);
 let eye=normalize(u.view.xyz-v.position*u.perspective.x);
 let emission_map=texture_sample(v.extra_texture_ids.x,v.uv.xy);let opacity_map=texture_sample(v.extra_texture_ids.y,v.uv.xy);
 let colour_map=texture_sample(v.texture_ids.x,v.uv.xy);let rough_map=texture_sample(v.texture_ids.y,v.uv.xy);let metal_map=texture_sample(v.texture_ids.z,v.uv.xy);
 var linear=surface_lighting(mix(v.color,colour_map.rgb,colour_map.a),clamp(mix(v.material.x,rough_map.r,rough_map.a),0.,1.),clamp(mix(v.material.y,metal_map.r,metal_map.a),0.,1.),channel(v,12u),channel(v,13u),channel(v,18u),channels(v,19u),channel(v,22u),normal,eye,v.position)+mix(channels(v,14u)*channel(v,17u),emission_map.rgb,emission_map.a);
 for(var i=0u;i<3u;i++) {
  let start=23u+i*18u; let weight=channel(v,start+16u); let add=channel(v,start+17u);
  if weight>0. {
   let layer=surface_lighting(mix(channels(v,start),colour_map.rgb,colour_map.a),mix(channel(v,start+3u),rough_map.r,rough_map.a),mix(channel(v,start+4u),metal_map.r,metal_map.a),channel(v,start+5u),channel(v,start+6u),channel(v,start+11u),channels(v,start+12u),channel(v,start+15u),normal,eye,v.position)+channels(v,start+7u)*channel(v,start+10u);
   linear=linear*(1.-weight*(1.-add))+layer*weight;
  }
 }
 var rgb=display_rgb(linear*exp2(u.material_info.z));
 if u.material_info.y==1. { rgb=display_rgb(mix(v.color,colour_map.rgb,colour_map.a)*exp2(u.material_info.z)); }
 if u.material_info.y==2. { rgb=vec3f(clamp(mix(v.material.x,rough_map.r,rough_map.a),0.,1.)); }
 if u.material_info.y==3. { rgb=vec3f(clamp(mix(v.material.y,metal_map.r,metal_map.a),0.,1.)); }
 if u.material_info.y==4. && v.uv.z>0.5 {let cell=vec2i(floor(v.uv.xy*16.));rgb=vec3f(select(0.15,0.85,(cell.x+cell.y)%2==0))*shade;}
 if u.material_info.y==0. && u.flags.x==1. && v.group.a>0.5 { rgb=mix(rgb,v.group.rgb*shade,mix(0.5,1.,v.is_active)); }
 if u.material_info.y==0. { rgb*=1.-v.mask*0.75; }
 // Derivatives must be evaluated uniformly, before per-fragment conditions.
 var widths: array<f32,32>;
 for(var i=0u;i<u32(u.right.w);i++) { widths[i]=fwidth(dot(v.position-u.guide_center.xyz,u.guide_normals[i].xyz)); }
 // Modes 0/1 are cutout/blended. Modes 2/3 add X-ray to each.
 var opacity=clamp(mix(v.opacity,opacity_map.r,opacity_map.a),0.,1.);
 let blended=(u32(v.transparent) & 1u)!=0u;
 if (!blended && opacity<0.5) || opacity<=0. { discard; }
 if v.transparent>=2. {
  let rim=pow(1.-clamp(abs(dot(normal,eye)),0.,1.),2.);
  rgb=mix(rgb,vec3f(0.88,0.95,1.),0.28+0.72*rim);
  opacity=select(1.,opacity,blended)*(0.13+0.78*rim);
 }
 if u.flags.z==1. { return vec4f(rgb,u.flags.w*select(1.,opacity,v.transparent>0.5)); }
 if v.is_active>0.5 {
  for(var i=0u;i<u32(u.right.w);i++) {
   let offset=v.position-u.guide_center.xyz;
   let distance=dot(offset,u.guide_normals[i].xyz); let width=widths[i];
   if u.guide_normals[i].w>0. && width>0.000001 && (u.guide_sides[i].w<0.5 || dot(offset,u.guide_sides[i].xyz)>=0.) {
    let guide=1.-smoothstep(0.3,1.,abs(distance)/width);
    rgb=mix(rgb,u.guide_colors[i].xyz,guide*u.guide_center.w);
   }
  }
  let offset=v.position-u.brush_center.xyz;
  if u.brush_normal.w==1. && length(offset)<=u.brush_center.w*1.5 && dot(normalize(v.normal),u.brush_normal.xyz)>=0.1 {
   let weight=alpha_weight(vec2f(dot(offset,u.right.xyz),dot(offset,u.up.xyz))/u.brush_center.w);
   // Lift faint image details for placement without changing sculpt strength.
   let opacity=select(weight*(90./255.),sqrt(clamp(weight,0.,1.))*0.75,u.brush_color.w==3.);
   rgb=mix(rgb,u.brush_color.xyz,opacity);
  }
 }
 return vec4f(rgb,select(1.,opacity,v.transparent>0.5));
}
// Transparent wire removes only the active fill when references stay shaded.
fn hide_wire_fill(v: Surface) -> bool {
 return u.wire_scope.x>0.5 && u.flags.y==1. && v.is_active>0.5;
}
@fragment fn surface_fragment(v: Surface) -> @location(0) vec4f {
 let surface=shade_surface(v);
 if hide_wire_fill(v) { discard; }
 if v.transparent>0.5 && (surface.a<0.999999 || u.flags.z==1.) { discard; }
 return surface;
}
@fragment fn wire_surface_fragment(v: Surface) -> @location(0) vec4f {
 let dx=dpdx(v.wire_bary);
 let dy=dpdy(v.wire_bary);
 let dist=v.wire_bary/max(sqrt(dx*dx+dy*dy),vec3f(0.000001));
 let edge=min(dist.x,min(dist.y,dist.z));
 let coverage=1.-smoothstep(0.1,0.9,edge);
 let surface=shade_surface(v);
 if v.transparent>0.5 && surface.a<0.999999 { discard; }
 return vec4f(surface.rgb*(1.-0.43*coverage*select(1.,v.is_active,u.wire_scope.x>0.5)),surface.a);
}
struct Transparency { @location(0) accumulated:vec4f, @location(1) reveal:vec4f }
fn accumulate(v:Surface,colour:vec4f)->Transparency {
 if hide_wire_fill(v) { discard; }
 if v.transparent<0.5 || colour.a>=0.999999 { discard; }
 // Match the viewport's existing LDR exposure/clipping, then blend in linear light.
 let c=clamp(colour.rgb,vec3f(0.),vec3f(1.));
 let linear=select(pow((c+0.055)/1.055,vec3f(2.4)),c/12.92,c<=vec3f(0.04045));
 let near=1.-clamp(v.clip.z,0.,1.);let weight=0.01+8.*near*near*near;
 var out:Transparency;out.accumulated=vec4f(linear*colour.a,colour.a)*weight;out.reveal=vec4f(colour.a);return out;
}
@fragment fn transparent_fragment(v:Surface)->Transparency { return accumulate(v,shade_surface(v)); }
@fragment fn transparent_wire_fragment(v:Surface)->Transparency {
 let dx=dpdx(v.wire_bary);let dy=dpdy(v.wire_bary);
 let dist=v.wire_bary/max(sqrt(dx*dx+dy*dy),vec3f(0.000001));
 let coverage=1.-smoothstep(0.1,0.9,min(dist.x,min(dist.y,dist.z)));
 let c=shade_surface(v);return accumulate(v,vec4f(c.rgb*(1.-0.43*coverage*select(1.,v.is_active,u.wire_scope.x>0.5)),c.a));
}
struct Line { @builtin(position) clip: vec4f, @location(0) front: f32, @location(1) color: vec3f }
@vertex fn line_vertex(@location(0) p: vec3f, @location(1) normal: vec3f, @location(2) other: vec3f, @location(3) color: vec3f) -> Line {
 var out: Line; out.clip=project(p);
 let toward_eye=u.view.xyz-p*u.perspective.x;
 out.front=max(dot(normal,toward_eye),dot(other,toward_eye)); out.color=color; return out;
}
@fragment fn line_fragment(v: Line) -> @location(0) vec4f {
 if u.flags.y==0. && v.front<=0. { discard; }
 if v.color.r>=0. { return vec4f(v.color,1.); }
 if u.flags.y==1. { return vec4f(170./255.,185./255.,200./255.,1.); }
 return vec4f(0.,0.,0.,0.43);
}

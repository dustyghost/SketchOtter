struct Uniforms {right:vec4f,up:vec4f,view:vec4f,centre:vec4f,options:vec4f,light:vec4f,pan:vec4f}
@group(0) @binding(0) var<uniform> u:Uniforms;
@group(0) @binding(1) var normal_map:texture_2d<u32>;
@group(0) @binding(2) var validity:texture_2d<u32>;
struct Surface {@builtin(position) clip:vec4f,@location(0) normal:vec3f,@location(1) tangent:vec3f,@location(2) bitangent:vec3f,@location(3) uv:vec2f}
@vertex fn vertex(@location(0) position:vec3f,@location(1) normal:vec3f,@location(2) tangent:vec3f,@location(3) bitangent:vec3f,@location(4) uv:vec2f)->Surface {
 let p=(position-u.centre.xyz)/u.centre.w;
 var out:Surface;
 out.clip=vec4f(dot(p,u.right.xyz)*u.options.w/u.options.z+u.pan.x*2.,dot(p,u.up.xyz)*u.options.w+u.pan.y*2.,0.5-dot(p,u.view.xyz)*0.24,1.);
 out.normal=normal;out.tangent=tangent;out.bitangent=bitangent;out.uv=uv;return out;
}
fn diagnostic(status:u32)->vec3f {
 switch status {case 255u:{return vec3f(0.15,0.75,0.3);}case 32u:{return vec3f(0.95,0.15,0.15);}case 64u:{return vec3f(1.,0.5,0.08);}case 96u:{return vec3f(0.85,0.2,0.85);}case 128u:{return vec3f(1.,0.85,0.1);}case 160u:{return vec3f(0.1,0.7,0.95);}default:{return vec3f(0.35,0.18,0.18);}}
}
fn pixel(p:vec2i)->vec3f {return vec3f(textureLoad(normal_map,p,0).xyz)/65535.*2.-1.;}
@fragment fn fragment(v:Surface,@builtin(front_facing) front:bool)->@location(0) vec4f {
 var normal=normalize(v.normal);
 if u.options.y>1.5 {
  if any(v.uv<vec2f(0.))||any(v.uv>vec2f(1.)) {return vec4f(diagnostic(0u),1.);}
  let size=vec2i(textureDimensions(normal_map));let last=size-vec2i(1);
  let xy=vec2f(v.uv.x,1.-v.uv.y)*vec2f(size)-0.5;
  let nearest=clamp(vec2i(floor(xy+0.5)),vec2i(0),last);
  let status=textureLoad(validity,nearest,0).r;
  if u.light.w>0.5||(status!=255u&&status!=1u) {return vec4f(diagnostic(status),1.);}
  let lo=clamp(vec2i(floor(xy)),vec2i(0),last);let hi=clamp(vec2i(floor(xy)+1.),vec2i(0),last);let f=fract(xy);
  let positions=array<vec2i,4>(lo,vec2i(hi.x,lo.y),vec2i(lo.x,hi.y),hi);
  let weights=array<f32,4>((1.-f.x)*(1.-f.y),f.x*(1.-f.y),(1.-f.x)*f.y,f.x*f.y);
  for(var i=0u;i<4u;i++) {
   let support=textureLoad(validity,positions[i],0).r;
   if weights[i]>0.00001&&support!=255u&&support!=1u {return vec4f(diagnostic(support),1.);}
  }
  let local=mix(mix(pixel(lo),pixel(vec2i(hi.x,lo.y)),f.x),mix(pixel(vec2i(lo.x,hi.y)),pixel(hi),f.x),f.y);
  let candidate=v.tangent*local.x+v.bitangent*(local.y*u.options.x)+v.normal*local.z;
  if dot(candidate,candidate)<1e-12 {return vec4f(diagnostic(160u),1.);}
  normal=normalize(candidate);
 }
 normal*=select(-1.,1.,front);
 let light=normalize(u.light.xyz);
 let half_direction=normalize(light+u.view.xyz);
 let diffuse=max(dot(normal,light),0.);
 let spec=pow(max(dot(normal,half_direction),0.),48.)*0.2;
 let linear=vec3f(0.38,0.42,0.48)*(0.16+0.84*diffuse)+vec3f(spec);
 return vec4f(pow(linear,vec3f(1./2.2)),1.);
}

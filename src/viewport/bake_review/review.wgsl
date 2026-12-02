struct Uniforms {right:vec4f,up:vec4f,view:vec4f,centre:vec4f,options:vec4f,light:vec4f,pan:vec4f,extra:vec4f}
@group(0) @binding(0) var<uniform> u:Uniforms;
@group(0) @binding(1) var normal_map:texture_2d<u32>;
@group(0) @binding(2) var validity:texture_2d<u32>;
@group(0) @binding(3) var height_map:texture_2d<f32>;
fn scalar(uv:vec2f)->vec2f {
 if any(uv<vec2f(0.))||any(uv>vec2f(1.)) {return vec2f(0.);}
 let size=vec2i(textureDimensions(height_map));let last=size-vec2i(1);
 let xy=vec2f(uv.x,1.-uv.y)*vec2f(size)-0.5;
 let lo=clamp(vec2i(floor(xy)),vec2i(0),last);let hi=clamp(vec2i(floor(xy)+1.),vec2i(0),last);let f=fract(xy);
 var positions=array<vec2i,4>(lo,vec2i(hi.x,lo.y),vec2i(lo.x,hi.y),hi);
 var weights=array<f32,4>((1.-f.x)*(1.-f.y),f.x*(1.-f.y),(1.-f.x)*f.y,f.x*f.y);
 var value=0.;
 for(var i=0u;i<4u;i++) {let support=textureLoad(validity,positions[i],0).r;if weights[i]>0.000001&&support!=255u&&support!=1u {return vec2f(0.);}
 value+=textureLoad(height_map,positions[i],0).r*weights[i];}
 return vec2f(value,1.);
}
struct Surface {@builtin(position) clip:vec4f,@location(0) normal:vec3f,@location(1) tangent:vec3f,@location(2) bitangent:vec3f,@location(3) uv:vec2f,@location(4) position:vec3f,@location(5) support:f32}
fn project(actual:vec3f)->vec4f {
 let p=(actual-u.centre.xyz)/u.centre.w;
 return vec4f(dot(p,u.right.xyz)*u.options.w/u.options.z+u.pan.x*2.,dot(p,u.up.xyz)*u.options.w+u.pan.y*2.,0.5-dot(p,u.view.xyz)*0.24,1.);
}
@vertex fn vertex(@location(0) position:vec3f,@location(1) normal:vec3f,@location(2) tangent:vec3f,@location(3) bitangent:vec3f,@location(4) uv:vec2f)->Surface {
 var actual=position;var support=1.;
 if u.options.y>1.5&&u.extra.x>1.5 {support=0.;if tangent.x>0.5 {let h=scalar(uv);support=h.y;actual+=normalize(normal)*h.x*u.extra.y*support;}}
 var out:Surface;
 out.clip=project(actual);
 out.normal=normal;out.tangent=tangent;out.bitangent=bitangent;out.uv=uv;out.position=actual;out.support=support;return out;
}
fn diagnostic(status:u32)->vec3f {
 switch status {case 255u:{return vec3f(0.15,0.75,0.3);}case 32u:{return vec3f(0.95,0.15,0.15);}case 64u:{return vec3f(1.,0.5,0.08);}case 96u:{return vec3f(0.85,0.2,0.85);}case 128u:{return vec3f(1.,0.85,0.1);}case 160u:{return vec3f(0.1,0.7,0.95);}default:{return vec3f(0.35,0.18,0.18);}}
}
fn pixel(p:vec2i)->vec3f {return vec3f(textureLoad(normal_map,p,0).xyz)/65535.*2.-1.;}
@fragment fn fragment(v:Surface,@builtin(front_facing) front:bool)->@location(0) vec4f {
 let dx=dpdx(v.position);let dy=dpdy(v.position);
 let height=scalar(v.uv);let hx=dpdx(height.x);let hy=dpdy(height.x);
 var normal=normalize(v.normal);
 if u.options.y>1.5 {
  if u.extra.x>1.5&&v.support<0.999 {return vec4f(diagnostic(160u),1.);}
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
  var candidate=v.tangent*local.x+v.bitangent*(local.y*u.options.x)+v.normal*local.z;
  if u.extra.x>1.5 {
    let face=cross(dy,dx);candidate=face*select(-1.,1.,dot(face,v.normal)>=0.);
  } else if u.extra.x>0.5 {
    let r1=cross(dy,normal);let r2=cross(normal,dx);let det=dot(dx,r1);
    if abs(det)>1e-12&&height.y>0.5 {candidate=normal-(r1*hx+r2*hy)*(u.extra.y/det);} else {candidate=normal;}
  }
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

struct Line {@builtin(position) clip:vec4f,@location(0) color:vec3f}
@vertex fn line_vertex(@location(0) position:vec3f,@location(1) color:vec3f)->Line {var out:Line;out.clip=project(position);out.color=color;return out;}
@fragment fn line_fragment(v:Line)->@location(0) vec4f {return vec4f(v.color,1.);}

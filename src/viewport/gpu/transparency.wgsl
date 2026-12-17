// Weighted blended transparency. Resolve against the existing display-RGB
// viewport in linear light, then encode once for the normal viewport composite.
@group(0) @binding(0) var opaque: texture_2d<f32>;
@group(0) @binding(1) var accumulated: texture_2d<f32>;
@group(0) @binding(2) var revealed: texture_2d<f32>;
@vertex fn vertex(@builtin(vertex_index) i:u32) -> @builtin(position) vec4f {
 let uv=vec2f(f32((i<<1u)&2u),f32(i&2u));
 return vec4f(uv*vec2f(2.,-2.)+vec2f(-1.,1.),0.,1.);
}
fn decode(c:vec3f)->vec3f { return select(pow((c+0.055)/1.055,vec3f(2.4)),c/12.92,c<=vec3f(0.04045)); }
fn encode(c:vec3f)->vec3f { let v=max(c,vec3f(0.));return select(1.055*pow(v,vec3f(1./2.4))-0.055,12.92*v,v<=vec3f(0.0031308)); }
@fragment fn fragment(@builtin(position) p:vec4f)->@location(0) vec4f {
 let pixel=vec2i(p.xy);let base=textureLoad(opaque,pixel,0);
 let sum=textureLoad(accumulated,pixel,0);let reveal=clamp(textureLoad(revealed,pixel,0).r,0.,1.);
 if sum.a<=0. { return base; }
 let colour=sum.rgb/max(sum.a,0.000001);
 return vec4f(encode(colour*(1.-reveal)+decode(base.rgb)*reveal),base.a);
}

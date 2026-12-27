struct Grid {
    dims: vec2<u32>, row: u32, unused: u32,
    origin: vec2<f32>, rot: vec2<f32>,
    profile: vec2<f32>, aspect: f32, pad: f32,
    image: vec2<u32>, pad2: vec2<u32>,
}
@group(0) @binding(0) var<uniform> g: Grid;
@group(0) @binding(1) var<storage,read> texels: array<u32>;
@group(0) @binding(2) var<storage,read_write> output: array<f32>;

fn sample_mask(p: vec2<u32>) -> f32 {
    let i = p.y * g.image.x + p.x;
    return f32((texels[i >> 2u] >> ((i & 3u)*8u)) & 255u) / 255.0;
}
fn stamp(p: vec2<f32>) -> f32 {
    let edge = min(clamp(g.profile + 0.5 - abs(p),vec2(0.0),vec2(1.0)),2.0*g.profile);
    if min(edge.x,edge.y) == 0.0 {return 0.0;}
    let top = g.image - vec2(1u);
    let xy = clamp((0.5*p/g.profile+0.5)*vec2<f32>(g.image)-0.5,vec2(0.0),vec2<f32>(top));
    let a = vec2<u32>(xy);
    let b = min(a+vec2(1u),top);
    let f = fract(xy);
    let u = mix(sample_mask(a),sample_mask(vec2(b.x,a.y)),f.x);
    let v = mix(sample_mask(vec2(a.x,b.y)),sample_mask(b),f.x);
    return mix(u,v,f.y)*edge.x*edge.y;
}
fn falloff(p: vec2<f32>) -> f32 {
    let v = vec2(p.x,p.y/g.aspect);
    let d = length(v);
    if d <= g.profile.x {return 1.0;}
    let u = (d - g.profile.x)/max(g.profile.y,0.25);
    var t = max(0.0,1.0-u*u/64.0);
    for(var k=0; k<6; k++) { t *= t; }
    if g.aspect == 1.0 {return t;}
    return min(1.0,t*length(vec2(v.x,v.y/g.aspect))/d);
}
@compute @workgroup_size(16,16)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= g.dims) {return;}
    let d = vec2<f32>(id.xy + vec2(0u,g.row)) + g.origin;
    let p = vec2(dot(d,g.rot), dot(d,vec2(-g.rot.y,g.rot.x)));
    let i = id.y*g.dims.x+id.x;
    if g.image.x != 0u {output[i]=clamp(stamp(p),0.0,1.0);}
    else {output[i]=falloff(p);}
}

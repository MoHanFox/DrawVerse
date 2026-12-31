@group(0) @binding(0) var<storage,read> prior:array<vec4<f32>>;
@group(0) @binding(1) var<storage,read> taps:array<vec4<f32>>;
@group(0) @binding(2) var<storage,read> weights:array<vec4<f32>>;
@group(0) @binding(3) var<uniform> settings:vec4<f32>;
@group(0) @binding(4) var<storage,read_write> carry:array<vec4<f32>>;
@group(0) @binding(5) var<storage,read_write> deposit:array<vec4<f32>>;

fn blend(a:vec4<f32>, b:vec4<f32>, t:f32)->vec4<f32> {
    let value = a*(1.0-t)+b*t;
    return min(value,vec4(value.a));
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id:vec3<u32>) {
    let i=id.x;
    if i>=arrayLength(&carry) {return;}
    let w=weights[i];
    let j=i*4u;
    let top=blend(taps[j],taps[j+1u],w.x);
    let bottom=blend(taps[j+2u],taps[j+3u],w.x);
    let color=blend(top,bottom,w.y);
    let ink=blend(prior[i]*w.w,color,w.z*settings.x);
    carry[i]=ink;
    deposit[i]=blend(ink,color,w.z*settings.y)*settings.z;
}

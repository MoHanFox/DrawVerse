// Each dispatch sees just the requests for one immutable wet page.
@group(0) @binding(0) var<storage,read> page: array<vec4<f32>>;
@group(0) @binding(1) var<storage,read> requests: array<vec2<u32>>;
@group(0) @binding(2) var<storage,read_write> samples: array<vec4<f32>>;

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id:vec3<u32>) {
    if id.x >= arrayLength(&requests) { return; }
    let request=requests[id.x];
    samples[request.y]=page[request.x];
}

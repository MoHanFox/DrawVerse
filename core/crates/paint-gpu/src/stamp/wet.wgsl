
struct Params {
    bounds:vec4<u32>,
    center:vec2<f32>, profile:vec2<f32>,
    rot:vec2<f32>, diameter:vec2<f32>,
    image:vec2<u32>, period:vec2<u32>,
    depth:f32, flow:f32, pressure:f32, opacity:f32,
    white:vec2<u32>, edge:u32, mode:u32,
}
@group(0) @binding(0) var<uniform> g:Params;
@group(0) @binding(1) var<storage,read> tiles:array<vec4<u32>>;
@group(0) @binding(2) var<storage,read> paper:array<u32>;
@group(0) @binding(3) var<storage,read> carrier:array<vec4<f32>>;
@group(0) @binding(4) var<storage,read_write> current:array<vec4<f32>>;
@group(0) @binding(5) var<storage,read_write> ledger:array<vec4<f32>>;
@group(0) @binding(6) var<storage,read> original:array<vec4<f32>>;
fn sample_mask(dims:vec2<u32>,base:u32,p:vec2<u32>) -> f32 {
    let i = p.y * dims.x + p.x;
    return f32((paper[base + (i >> 2u)] >> ((i & 3u)*8u)) & 255u) / 255.0;
}
fn stamp(p: vec2<f32>,profile:vec2<f32>,dims:vec2<u32>,base:u32) -> f32 {
    let edge = min(clamp(profile + 0.5 - abs(p),vec2(0.0),vec2(1.0)),2.0*profile);
    if min(edge.x,edge.y) == 0.0 {return 0.0;}
    let top = dims - vec2(1u);
    let xy = clamp((0.5*p/profile+0.5)*vec2<f32>(dims)-0.5,vec2(0.0),vec2<f32>(top));
    let a = vec2<u32>(xy);
    let b = min(a+vec2(1u),top);
    var f = fract(xy);
    // Avoid losing fractional texel bits before the high-gain burn blend.
    if (g.mode&64u)!=0u {
        let scale=max(profile.x,profile.y);
        let dim=f32(max(dims.x,dims.y));
        if all(abs(profile*dim-vec2<f32>(dims)*scale)<vec2(0.01)){
            f=clamp((p*dim+(vec2<f32>(top)-2.0*vec2<f32>(a))*scale)/(2.0*scale),vec2(0.0),vec2(1.0));
        }
    }
    let u = mix(sample_mask(dims,base,a),sample_mask(dims,base,vec2(b.x,a.y)),f.x);
    let v = mix(sample_mask(dims,base,vec2(a.x,b.y)),sample_mask(dims,base,b),f.x);
    return mix(u,v,f.y)*edge.x*edge.y;
}


fn wet_sample(p:vec2<f32>)->vec4<f32>{
    let q=clamp(p/g.diameter*f32(g.edge)+vec2(f32(g.edge-1u)*0.5),
        vec2(0.0),vec2(f32(g.edge-1u)));
    let a=vec2<u32>(q);
    let b=min(a+vec2(1u),vec2(g.edge-1u));
    let f=fract(q);
    let row=mix(carrier[a.y*g.edge+a.x],carrier[a.y*g.edge+b.x],f.x);
    let below=mix(carrier[b.y*g.edge+a.x],carrier[b.y*g.edge+b.x],f.x);
    return mix(row,below,f.y);
}
@group(0) @binding(7) var<storage,read_write> changed:array<atomic<u32>>;
var<workgroup> modified:atomic<u32>;

fn apply_wet(id:vec3<u32>){
    let tile=tiles[id.z];
    let pos=tile.xy*64u+id.xy;
    let i=id.z*4096u+id.y*64u+id.x;
    let implicit=vec4(select(0.0,1.0,all(pos<g.white)));
    if (tile.z&1u)==0u {current[i]=implicit;}
    if (tile.z&4u)==0u && g.mode==1u {ledger[i]=vec4(0.0);}
    if any(pos<g.bounds.xy) || any(pos>=g.bounds.zw) {return;}
    let d=vec2<f32>(pos)+0.5-g.center;
    let p=vec2(dot(d,g.rot),dot(d,vec2(-g.rot.y,g.rot.x)));
    var shape=0.0;
    if g.image.x!=0u {
        shape=clamp(stamp(p,g.profile,g.image,4194304u),0.0,1.0);
    } else {
        let u=max(0.0,length(d)-g.profile.x)/max(0.25,g.profile.y);
        shape=max(0.0,1.0-u*u/64.0);
        for(var k=0;k<6;k++){shape*=shape;}
    }
    var grain=1.0;
    if g.period.x!=0u {
        let at=pos%g.period;
        grain=1.0-g.depth*(1.0-bitcast<f32>(paper[at.y*g.period.x+at.x]));
    }
    if shape<=0.0 || grain<=0.0 {return;}
    let src=wet_sample(p);
    let coverage=shape*g.flow;
    if g.mode==0u {
        current[i]=mix(current[i],src,coverage*grain);
    } else {
        let prior=ledger[i];
        let cap=max(g.pressure,prior.a);
        let q=coverage*src.a;
        let alpha=clamp(prior.a+q*(cap-prior.a),0.0,1.0);
        let rgb=clamp(prior.rgb*(1.0-q)+src.rgb*coverage*cap,vec3(0.0),vec3(alpha));
        ledger[i]=vec4(rgb,alpha);
        let ink=vec4(rgb,alpha)*(g.opacity*grain);
        var base=implicit;
        if (tile.z&2u)!=0u {base=original[i];}
        let result=ink+base*(1.0-ink.a);
        current[i]=min(result,vec4(result.aaa,1.0));
    }
}

// Include unchanged pixels outside this dab that came from earlier dabs.
@compute @workgroup_size(16,16)
fn main(@builtin(global_invocation_id) id:vec3<u32>, @builtin(local_invocation_index) lane:u32){
    apply_wet(id);
    let pos=tiles[id.z].xy*64u+id.xy;
    let implicit=vec4(select(0.0,1.0,all(pos<g.white)));
    let i=id.z*4096u+id.y*64u+id.x;
    let value=current[i];
    var bits=select(0u,1u,any(value!=implicit)) | select(0u,2u,value.a!=0.0);
    if (tiles[id.z].z&2u)!=0u {
        bits |= select(0u,4u,any(value!=original[i]));
    }
    if bits!=0u { atomicOr(&modified,bits); }
    workgroupBarrier();
    if lane==0u {
        let flags=atomicLoad(&modified);
        // Eight independent 4-bit fields per word, matching Summary::commit.
        if flags!=0u { atomicOr(&changed[id.z >> 3u], flags << ((id.z & 7u)*4u)); }
    }
}

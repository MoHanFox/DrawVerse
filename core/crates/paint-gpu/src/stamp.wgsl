struct Params {
    bounds: vec4<u32>,
    center: vec2<f32>, profile: vec2<f32>,
    color: vec4<f32>,
    flow: f32, pressure: f32, opacity: f32, mode: u32,
    period: vec2<u32>, count: u32, power_of_two: u32,
    image: vec2<u32>, rot: vec2<f32>, mask_offset: u32, depth: f32, canvas: vec2<u32>, delta: vec2<i32>, fraction: vec2<f32>, white:vec2<u32>, tip_origin:vec2<f32>, phase:vec2<f32>, dual_mode:u32, second_offset:u32,
    second_center:vec2<f32>, second_profile:vec2<f32>, second_rot:vec2<f32>,
    second_image:vec2<u32>, flip:vec2<f32>, second_flow:f32,
}
@group(0) @binding(0) var<uniform> g: Params;
@group(0) @binding(1) var<storage,read> tiles: array<vec4<u32>>;
@group(0) @binding(2) var<storage,read_write> current: array<vec4<f32>>;
@group(0) @binding(3) var<storage,read> original: array<vec4<f32>>;
@group(0) @binding(4) var<storage,read_write> ledger: array<f32>;
@group(0) @binding(5) var<storage,read> paper: array<u32>;
@group(0) @binding(6) var<storage,read_write> result: array<vec4<f32>>;
@group(0) @binding(7) var<storage,read_write> pressure_out: array<f32>;
@group(0) @binding(8) var<storage,read_write> flags: array<atomic<u32>>;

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

fn paired(a:f32,pos:vec2<u32>)->f32 {
    if a==0.0{return 0.0;}
    let d=(vec2<f32>(pos)+0.5-g.second_center)*g.flip;
    var b=0.0;
    if g.second_image.x!=0u {
        let p=vec2(dot(d,g.second_rot),dot(d,vec2(-g.second_rot.y,g.second_rot.x)));
        b=stamp(p,g.second_profile,g.second_image,g.second_offset);
    }else{
        let u=max(0.0,length(d)-g.second_profile.x)/max(0.25,g.second_profile.y);
        b=max(0.0,1.0-u*u/64.0);
        for(var k=0;k<6;k++){b*=b;}
    }
    b*=g.second_flow;
    switch g.dual_mode {
        case 2u:{return min(a,b);}
        case 3u:{return max(a,b);}
        case 4u:{return a*(1.0-b);}
        case 5u:{return abs(a-b);}
        case 6u:{return a+b-a*b;}
        case 7u:{return 1.0-min(1.0,(1.0-a)/max(b,1e-20));}
        case 8u:{return a+b-1.0;}
        case 9u:{return a/max(1.0-b,1e-20);}
        case 10u:{return a+b;}
        case 11u:{return select(1.0-2.0*(1.0-a)*(1.0-b),2.0*a*b,a<0.5);}
        case 12u:{
            let v=select(sqrt(a),((16.0*a-12.0)*a+4.0)*a,a<=0.25);
            return select(a+(2.0*b-1.0)*(v-a),a-(1.0-2.0*b)*a*(1.0-a),b<=0.5);
        }
        case 13u:{return select(1.0-2.0*(1.0-a)*(1.0-b),2.0*a*b,b<0.5);}
        case 14u:{return a+b-2.0*a*b;}
        case 15u:{return select(0.0,1.0,a+b>=1.0);}
        case 16u:{return select(a/max(2.0-2.0*b,1e-20),1.0-(1.0-a)/max(2.0*b,1e-20),b<=0.5);}
        case 17u:{return a+2.0*b-1.0;}
        case 18u:{return select(max(a,2.0*b-1.0),min(a,2.0*b),b<0.5);}
        case 19u:{return a/max(b,1e-20);}
        case 20u:{
            let inverse=1.0-0.99;
            let modified=a/inverse-inverse;
            if b<=0.0 {return 1.0;}
            return max(modified/b,modified-b);
        }
        default:{return a*b;}
    }
}
fn source_pixel(slot:u32, offset:u32, pos:vec2<u32>)->vec4<f32>{
    if slot==0xfffffffeu {return vec4(1.0);}
    if slot==0xffffffffu {return vec4(select(0.0,1.0,all(pos<g.white)));}
    // A scalar source restored into an RGBA slot carries its opaque
    // pigment after the 4096 alpha values. Decode only the sampled pixels.
    if (slot & 0x80000000u)!=0u {
        let base=(slot & 0x7fffffffu)*4096u;
        return original[base+1024u]*original[base+(offset>>2u)][offset&3u];
    }
    let i=slot*4096u+offset;
    if (g.mode & 4u)!=0u {return vec4(original[i>>2u][i&3u]);}
    return original[i];
}
fn tap(ids:vec4<u32>, p:vec2<u32>, local:vec2<u32>)->vec4<f32>{
    if any(p>=g.canvas){return vec4(0.0);}
    let slot=ids[(local.x>>6u)+2u*(local.y>>6u)];
    return source_pixel(slot,(local.y&63u)*64u+(local.x&63u),p);
}
fn transport(i:vec3<u32>,pos:vec2<u32>)->vec4<f32>{
    let ids=tiles[g.count+i.z];
    let p=pos-vec2<u32>(g.delta);
    let local=i.xy+((vec2(0u)-vec2<u32>(g.delta))&vec2(63u));
    var a=tap(ids,p,local);
    let x=vec2(1u,0u);
    let y=vec2(0u,1u);
    if g.fraction.x>0.0 {a=mix(a,tap(ids,p+x,local+x),g.fraction.x);}
    if g.fraction.y==0.0 {return a;}
    var b=tap(ids,p+y,local+y);
    if g.fraction.x>0.0 {b=mix(b,tap(ids,p+x+y,local+x+y),g.fraction.x);}
    return mix(a,b,g.fraction.y);
}
var<workgroup> changed: atomic<u32>;
@compute @workgroup_size(16,16)
fn main(@builtin(global_invocation_id) id:vec3<u32>) {
    let tile = tiles[id.z];
    let pos = tile.xy * 64u + id.xy;
    let offset = id.y*64u + id.x;
    let slot = tile.z*4096u + offset;
    let idx = id.z*4096u + offset;
    let compact = (g.mode & 4u)!=0u;
    var old=vec4(0.0);
    let smear=(g.mode & 8u)!=0u;
    let init=tile.w&3u;
    var eraseBase=1.0;
    if compact && (g.mode&3u)==3u && (tile.w&4u)==0u {eraseBase=original[slot>>2u][slot&3u];}
    if smear {old=source_pixel(tile.z,offset,pos);} else if init!=0u {
        if init==2u {old=g.color*eraseBase;}
        ledger[slot*2u]=old.a;
        ledger[slot*2u+1u]=0.0;
    } else if compact {old=g.color*ledger[slot*2u];}
    else if (tile.w & 8u)!=0u {
        old=vec4(select(0.0,1.0,all(pos<g.white)));
        current[slot]=old;
    } else {old=current[slot];}
    let capped = (g.mode & 2u)!=0u;
    var color = old;
    var a = 0.0;
    let li=select(slot,slot*2u+1u,compact);
    if capped && init==0u { a=ledger[li]; }
    var changes=0u;
    if all(pos>=g.bounds.xy) && all(pos<g.bounds.zw) {
        let d=vec2<f32>(pos)+0.5-g.center;
        var shape=0.0;
        if g.image.x!=0u {
            let p=vec2(dot(d,g.rot),dot(d,vec2(-g.rot.y,g.rot.x)));
            shape=clamp(stamp(p,g.profile,g.image,g.mask_offset),0.0,1.0);
        } else {
            let u=max(0.0,length(d)-g.profile.x)/max(0.25,g.profile.y);
            shape=max(0.0,1.0-u*u/64.0);
        for(var k=0;k<6;k++){shape*=shape;}
        }
        if g.dual_mode!=0u {shape=clamp(paired(shape,pos),0.0,1.0);}
        if (g.mode&128u)!=0u {
            let start=select(g.count,2u*g.count,smear);
            shape=min(shape,bitcast<f32>(tiles[start+(idx>>2u)][idx&3u]));
        }
        var grain=1.0;
        if (g.mode&64u)!=0u {
            let q=vec2<f32>(pos)-g.tip_origin;
            let f=g.phase;
            let dims=vec2<f32>(g.period);
            let a=vec2<u32>(floor(q)-floor(floor(q)/dims)*dims)%g.period;
            let b=(a+vec2(1u))%g.period;
            let u=mix(bitcast<f32>(paper[a.y*g.period.x+a.x]),bitcast<f32>(paper[a.y*g.period.x+b.x]),f.x);
            let v=mix(bitcast<f32>(paper[b.y*g.period.x+a.x]),bitcast<f32>(paper[b.y*g.period.x+b.x]),f.x);
            let tex=1.0-g.depth*mix(u,v,f.y);
            if shape<1.0 {shape=select(0.0,max(0.0,1.0-(1.0-shape)/max(tex,1e-20)),tex>0.0);}
        } else if g.period.x>0u {
            var at=pos & (g.period-vec2(1u));
            if g.power_of_two==0u {at=pos % g.period;}
            grain=1.0-g.depth*(1.0-bitcast<f32>(paper[at.y*g.period.x+at.x]));
        }
        if shape>0.0 && grain>0.0 {
            var base=old;
            var amount=shape*g.flow;
            if capped {
                let next=a+amount*max(0.0,g.pressure-a);
                if next!=a {
                    ledger[li]=next;
                    changes=2u;
                }
                a=next;
                amount=a*g.opacity*grain;
                if compact {
                    base=vec4(0.0);
                    if (g.mode & 1u)!=0u {base=g.color*eraseBase;}
                } else if !smear && (tile.w & 16u)!=0u {
                    base=vec4(select(0.0,1.0,all(pos<g.white)));
                } else {base=original[slot];}
            } else {amount*=grain;}
            if smear {
                if tile.w!=0u {amount*=bitcast<f32>(tiles[tile.w+(offset>>2u)][offset&3u]);}
                var dragged=g.color;
                if (g.mode&32u)==0u {dragged=transport(id,pos);}
                amount=clamp(amount,0.0,1.0);
                if (g.mode&16u)!=0u {
                    color=vec4(old.rgb*(1.0-dragged.a*amount)+dragged.rgb*amount*old.a,old.a);
                } else if (g.mode&32u)!=0u {
                    color=dragged*amount+old*(1.0-dragged.a*amount);
                } else {color=mix(old,dragged,amount);}
            } else if (g.mode & 1u)!=0u {
                color=base*(1.0-amount);
            } else {
                let ink=g.color*amount;
                color=min(ink+base*(1.0-ink.a),vec4(1.0));
            }
            color=clamp(color,vec4(0.0),vec4(color.aaa,1.0));
            if any(color!=old){
                if compact {ledger[slot*2u]=color.a;} else if !smear {current[slot]=color;}
                changes|=1u;
            }
        }
    }
    // Deferred pages compare against their base at commit. No workgroup
    // atomics or redundant pigment export on the interactive path.
    if (g.mode & 256u)!=0u {
        if capped {pressure_out[g.count*4096u+idx]=a;}
        else if compact {pressure_out[idx]=color.a;}
        else {result[idx]=color;}
        if (g.mode & 512u)==0u {return;}
        // A later dab can leave previous coverage untouched. Compare final
        // alpha against the original paper, never against the previous dab.
        changes = select(0u, 1u, color.a != select(0.0, 1.0, (g.mode & 1u)!=0u));
    } else if (g.mode & 4u)!=0u {
        pressure_out[idx]=color.a;
        if capped {pressure_out[g.count*4096u+idx]=a;}
    } else {
        result[idx]=color;
        if capped {pressure_out[idx]=a;}
    }
    if changes!=0u {atomicOr(&changed,changes);}
    workgroupBarrier();
    if ((id.x | id.y) & 15u)==0u {
        atomicOr(&flags[id.z],atomicLoad(&changed));
    }
}

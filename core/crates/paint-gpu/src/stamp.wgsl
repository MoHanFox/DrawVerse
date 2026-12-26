struct Params {
    bounds: vec4<u32>,
    center: vec2<f32>, profile: vec2<f32>,
    color: vec4<f32>,
    flow: f32, pressure: f32, opacity: f32, mode: u32,
    period: vec2<u32>, count: u32, power_of_two: u32,
    image: vec2<u32>, rot: vec2<f32>, mask_offset: u32, depth: f32, canvas: vec2<u32>, delta: vec2<i32>, fraction: vec2<f32>, white:vec2<u32>,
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

fn sample_mask(p: vec2<u32>) -> f32 {
    let i = p.y * g.image.x + p.x;
    return f32((paper[g.mask_offset + (i >> 2u)] >> ((i & 3u)*8u)) & 255u) / 255.0;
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
fn source_pixel(slot:u32, offset:u32, pos:vec2<u32>)->vec4<f32>{
    if slot==0xfffffffeu {return vec4(1.0);}
    if slot==0xffffffffu {return vec4(select(0.0,1.0,all(pos<g.white)));}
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
    else {old=current[slot];}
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
            shape=clamp(stamp(p),0.0,1.0);
        } else {
            let u=max(0.0,length(d)-g.profile.x)/max(0.25,g.profile.y);
            shape=max(0.0,1.0-u*u/64.0);
        for(var k=0;k<6;k++){shape*=shape;}
        }
        var grain=1.0;
        if g.period.x>0u {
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
    if (g.mode & 4u)!=0u {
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

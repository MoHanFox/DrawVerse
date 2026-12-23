@group(0) @binding(0) var<storage,read> src:array<vec4f>;
@group(0) @binding(1) var<storage,read_write> dst:array<vec4f>;
@group(0) @binding(2) var<storage,read> params:array<vec4f>;

fn sample_at(p:vec2f,n:u32)->vec4f {
    let pos=clamp(p,vec2f(0.),vec2f(f32(n-1u)));
    let a=vec2u(pos);
    let b=min(a+1u,vec2u(n-1u));
    let f=fract(pos);
    return mix(mix(src[a.y*n+a.x],src[a.y*n+b.x],f.x),
               mix(src[b.y*n+a.x],src[b.y*n+b.x],f.x),f.y);
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid:vec3u){
    let n=u32(params[0].x);
    let r=u32(params[0].y);
    let side=u32(params[0].z);
    let count=u32(params[0].w);
    if count==0u {
        // Run a sliding window along a column; transpose for the next axis.
        let x=gid.x;
        if x>=n {return;}
        let start=gid.y*128u;
        let end=min(n,start+128u);
        var sum=vec4f(0.);
        for(var i=-i32(r);i<=i32(r);i++){
            let y=u32(clamp(i32(start)+i,0,i32(n)-1));
            sum+=src[y*n+x];
        }
        for(var y=start;y<end;y++){
            dst[x*n+y]=sum/f32(2u*r+1u);
            let lo=u32(max(0,i32(y)-i32(r)));
            let hi=min(n-1u,y+r+1u);
            sum+=src[hi*n+x]-src[lo*n+x];
        }
        return;
    }
    if gid.x>=side || gid.y>=side {return;}
    let xy=gid.xy+r;
    let p=vec2f(xy)+params[1].xy+0.5;
    var best=1e30;
    var delta=vec2f(0.);
    for(var i=0u;i<count;i++){
        let line=params[2u+i*2u];
        let d=line.zw-line.xy;
        let v=p-line.xy;
        let t=clamp(dot(v,d)/max(dot(d,d),1e-10),0.,1.);
        let q=v-t*d;
        let distance2=dot(q,q);
        if distance2<best {
            best=distance2;
            delta=d*(params[1].z*params[3u+i*2u].x/max(length(d),1e-5));
        }
    }
    let index=xy.y*n+xy.x;
    if all(delta==vec2f(0.)){dst[index]=src[index];return;}
    let steps=i32(clamp(ceil(max(abs(delta.x),abs(delta.y))),1.,64.));
    var sum=vec4f(0.);
    for(var j=-steps;j<=steps;j++){
        sum+=sample_at(vec2f(xy)+delta*(f32(j)/f32(steps)),n);
    }
    dst[index]=sum/f32(steps*2+1);
}

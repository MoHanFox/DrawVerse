@group(0) @binding(0) var<storage,read> src:array<vec4f>;
@group(0) @binding(1) var<storage,read_write> dst:array<vec4f>;
@group(0) @binding(2) var<storage,read> params:array<vec4f>;
var<workgroup> partial:array<vec4f,64>;

fn random_at(p:vec2u,seed:u32)->f32 {
    var h=(p.x*0x9e3779b9u)^(p.y*0x85ebca6bu)^(seed*0xc2b2ae35u);
    h=(h^(h>>16u))*0x7feb352du;
    h=(h^(h>>15u))*0x846ca68bu;
    return f32((h^(h>>16u))>>8u)/8388608.-1.;
}
fn grain(p:vec2u,seed:u32,mode:u32)->f32 {
    if mode==1u {
        var v=0.;
        for(var j=0u;j<6u;j++){v+=random_at(p,seed+j);}
        return v*0.33;
    }
    if mode==2u {
        let f=smoothstep(vec2f(0.),vec2f(1.),vec2f(p%8u)/8.);
        let q=p/8u;
        return mix(mix(random_at(q,seed),random_at(q+vec2u(1,0),seed),f.x),
                   mix(random_at(q+vec2u(0,1),seed),random_at(q+1u,seed),f.x),f.y);
    }
    return random_at(p,seed);
}
fn white(i:u32)->vec3f {return src[i].rgb+1.-src[i].a;}
fn detail(p:vec4f,i:u32)->vec3f {return p.rgb*src[i].a-src[i].rgb*p.a;}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid:vec3u,
        @builtin(workgroup_id) group:vec3u,@builtin(local_invocation_index) lane:u32){
    let n=u32(params[0].x);
    let r=u32(params[0].y);
    let side=u32(params[0].z);
    let kind=u32(params[0].w);
    let origin=vec2i(params[1].xy);
    let settings=params[2];
    if kind==9u {
        // One lane per small cell, one cooperative reduction per larger cell.
        let wide=r>=8u;
        let cell=select(gid.xy,group.xy,wide);
        let first=origin+vec2i(i32(r));
        let start=(vec2u(max(first,vec2i(0)))/r+cell)*r;
        let dims=vec2u(params[1].zw);
        if any(start>=dims) || any(vec2i(start)>=first+i32(side)){return;}
        let extent=min(vec2u(r),dims-start);
        let base=vec2u(vec2i(start)-origin);
        let count=extent.x*extent.y;
        let stride=select(1u,64u,wide);
        let begin=select(0u,lane,wide);
        var sum=vec4f(0.);
        for(var j=begin;j<count;j+=stride){
            let q=base+vec2u(j%extent.x,j/extent.x);
            sum+=src[q.y*n+q.x];
        }
        if wide {
            partial[lane]=sum;
            for(var k=32u;k>0u;k=k/2u){
                workgroupBarrier();
                if lane<k {partial[lane]+=partial[lane+k];}
            }
            workgroupBarrier();
            sum=partial[0];
        }
        let avg=sum/f32(count);
        for(var j=begin;j<count;j+=stride){
            let q=base+vec2u(j%extent.x,j/extent.x)-r;
            if all(q<vec2u(side)){dst[q.y*side+q.x]=avg;}
        }
        return;
    }
    if any(gid.xy>=vec2u(side)){return;}
    let xy=gid.xy+r;
    let i=xy.y*n+xy.x;
    let o=gid.y*side+gid.x;
    if kind==3u {
        // Twelve stratified Gaussian taps. The phase follows document coordinates.
        let pos=vec2u(origin+vec2i(xy));
        let phase=vec2f((pos*vec2u(12664746u,9560334u)+pos.yx*vec2u(7353269u,5340356u))&vec2u(16777215u))/16777216.;
        let radius=f32(r);
        let sigma=sqrt(radius*(radius+3.))/3.;
        var sum=vec4f(0.);
        for(var k=0u;k<12u;k++){
            let u=fract(phase+vec2f(f32(k)*0.618033989,f32(k)/12.));
            let a=u.x*6.2831853;
            let dist=min(radius,sigma*sqrt(-2.*log(max(0.00001,1.-u.y))));
            let q=vec2u(floor(vec2f(xy)+0.5+vec2f(cos(a),sin(a))*dist));
            sum+=src[q.y*n+q.x];
        }
        dst[o]=sum/12.;
        return;
    }
    let p=src[i];
    let a=p.a;
    if a==0. {dst[o]=vec4f(0.);return;}
    let amount=settings.x/100.;
    var rgb=p.rgb;
    if kind==7u {
        rgb+=amount*(detail(p,i-1u)+detail(p,i+1u)+detail(p,i-n)+detail(p,i+n));
    } else if kind==8u {
        let pos=vec2u(origin+vec2i(xy));
        let mode=u32(settings.y);
        var noise=vec3f(grain(pos,0u,mode));
        if settings.z>0. {
            noise.y=grain(pos,7u,mode);
            noise.z=grain(pos,14u,mode);
        }
        rgb+=a*amount*noise;
    } else {
        let d1=white(i+n+1u)-white(i-n-1u);
        let d2=white(i-n+1u)-white(i+n-1u);
        let gx=d1+d2+2.*(white(i+1u)-white(i-1u));
        let gy=d1-d2+2.*(white(i+n)-white(i-n));
        let ink=max(vec3f(0.),1.-amount*sqrt(gx*gx+gy*gy));
        rgb=a*ink*ink;
    }
    dst[o]=vec4f(clamp(rgb,vec3f(0.),vec3f(a)),a);
}

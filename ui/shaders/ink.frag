#version 440
layout(location=0) in vec2 local;
layout(location=1) flat in vec4 profile;
layout(location=2) flat in vec4 pigment;
layout(location=3) flat in vec4 clipBox;
layout(location=0) out vec4 color;
layout(location=1) out float ledger;
layout(binding=0) uniform sampler2D coverage;
layout(binding=1) uniform sampler2D previousInk;
layout(binding=2) uniform sampler2D pressureDabs;
layout(binding=3) uniform sampler2D previousCoat;
layout(binding=4) uniform sampler2D tipMask;
layout(binding=5) uniform sampler2D tipPaper;
ivec2 commandAt(int i){return ivec2((i%512)*2,i/512);}
float maskAt(vec2 d,vec4 tip,vec2 dims){
    vec2 p=vec2(dot(d,tip.zw),dot(d,vec2(-tip.w,tip.z)));
    vec2 edge=min(clamp(tip.xy+0.5-abs(p),0.0,1.0),2.0*tip.xy);
    if(min(edge.x,edge.y)<=0.0)return 0.0;
    vec2 xy=clamp((0.5*p/tip.xy+0.5)*dims-0.5,vec2(0.0),dims-1.0);
    ivec2 a=ivec2(xy),b=min(a+1,ivec2(dims)-1);
    vec2 f=fract(xy);
    float u=mix(texelFetch(tipMask,a,0).r,texelFetch(tipMask,ivec2(b.x,a.y),0).r,f.x);
    float v=mix(texelFetch(tipMask,ivec2(a.x,b.y),0).r,texelFetch(tipMask,b,0).r,f.x);
    return mix(u,v,f.y)*edge.x*edge.y;
}
void main() {
    ledger=0.0;
    vec2 p=floor(local)+0.5;
    if(profile.z < -1.5) {
        bool overlay=clipBox.w>0.0;
        vec4 prior=profile.w>0.0 ? texelFetch(previousInk,ivec2(profile.xy+p),0) : vec4(profile.w<0.0 ? 0.0 : 1.0);
        float a=overlay || profile.w<=0.0 ? 0.0 : prior.a;
        if(clipBox.z>0.0)a=texelFetch(coverage,ivec2(profile.xy+p),0).r;
        float oldAmount=a;
        int first=int(clipBox.x);
        bool textured=clipBox.w>1.5;
        vec4 dims=vec4(0.0);
        float grain=1.0;
        if(textured){
            ivec2 at=commandAt(first++);
            dims=texelFetch(pressureDabs,at,0);
            vec4 paper=texelFetch(pressureDabs,at+ivec2(1,0),0);
            if(dims.z>0.0){
                ivec2 pos=ivec2(paper.xy+p)%ivec2(dims.zw);
                grain=1.0-paper.z*(1.0-texelFetch(tipPaper,pos,0).r);
            }
        }
        for(int j=0;j<int(clipBox.y);++j) {
            int i=first+j*(textured?2:1);
            ivec2 addr=commandAt(i);
            vec4 box=texelFetch(pressureDabs,addr+ivec2(1,0),0);
            vec2 lo=mod(box.xy,128.0),hi=floor(box.xy/128.0);
            if(any(lessThan(p,lo)) || any(greaterThanEqual(p,hi))) continue;
            vec4 shape=texelFetch(pressureDabs,addr,0);
            vec2 d=p-shape.xy;
            float d2=dot(d,d);
            if(box.w>0.0){
                float r=max(sqrt(d2)-box.w,0.0);
                d2=r*r;
            }
            float g=max(0.0,1.0-d2*shape.z);
            for(int k=0;k<6;++k)g*=g;
            if(dims.x>0.0)g=maskAt(d,texelFetch(pressureDabs,commandAt(i+1),0),dims.xy);
            if(grain>0.0)a+=g*shape.w*max(0.0,box.z-a);
        }
        if(overlay){
            // prior = ink * oldAmount + base * (1 - oldAmount).
            ledger=a;
            oldAmount*=abs(pigment.a)*grain;
            a*=abs(pigment.a)*grain;
            float delta=oldAmount<1.0 ? clamp((a-oldAmount)/(1.0-oldAmount),0.0,1.0) : 0.0;
            color=pigment.a<0.0 ? prior*(1.0-delta) : mix(prior,vec4(pigment.rgb,1.0),delta);
        }else color=vec4(pigment.rgb*a,a);
        return;
    }
    if(profile.z<0.0) {
        float a=clamp(texelFetch(coverage,ivec2(profile.xy+p),0).r,0.0,1.0);
        if(profile.w<0.0){
            // A textured stamp supplies the absolute coat, including pressure
            // and opacity. Only its incremental contribution touches prior ink.
            ivec2 addr=ivec2(profile.xy+p);
            vec4 prior=texelFetch(previousInk,addr,0);
            bool erase=profile.w< -1.5;
            float old=clipBox.x>0.0 ? texelFetch(previousCoat,addr,0).r : 0.0;
            ledger=erase ? 1.0-a : a;
            float delta=old<1.0 ? clamp((ledger-old)/(1.0-old),0.0,1.0) : 0.0;
            color=erase ? prior*(1.0-delta) : mix(prior,pigment,delta);
            return;
        }
        color=pigment*a;
        if(profile.w>0.0)color+=vec4(1.0-color.a);
        return;
    }
    if(any(lessThan(p,clipBox.xy)) || any(greaterThanEqual(p,clipBox.zw))) discard;
    vec2 d=p-profile.xy;
    float g=1.0-dot(d,d)*profile.z;
    for(int i=0;i<6;++i)g*=g;
    color=pigment*(g*profile.w);
}

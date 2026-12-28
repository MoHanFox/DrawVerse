#version 440
layout(location=0) in vec2 local;
layout(location=1) flat in vec4 profile;
layout(location=2) flat in vec4 pigment;
layout(location=3) flat in vec4 clipBox;
layout(location=0) out vec4 color;
layout(binding=0) uniform sampler2D coverage;
layout(binding=1) uniform sampler2D previousInk;
layout(binding=2) uniform sampler2D pressureDabs;
void main() {
    vec2 p=floor(local)+0.5;
    if(profile.z < -1.5) {
        bool overlay=clipBox.w>0.0;
        vec4 prior=profile.w>0.0 ? texelFetch(previousInk,ivec2(profile.xy+p),0) : vec4(1.0);
        float a=overlay || profile.w==0.0 ? 0.0 : prior.a;
        float oldAmount=0.0;
        int first=int(clipBox.x);
        for(int j=0;j<int(clipBox.y);++j) {
            if(j==int(clipBox.z)) oldAmount=a;
            int i=first+j;
            ivec2 addr=ivec2((i%512)*2,i/512);
            vec4 box=texelFetch(pressureDabs,addr+ivec2(1,0),0);
            vec2 lo=mod(box.xy,128.0),hi=floor(box.xy/128.0);
            if(any(lessThan(p,lo)) || any(greaterThanEqual(p,hi))) continue;
            vec4 shape=texelFetch(pressureDabs,addr,0);
            vec2 d=p-shape.xy;
            float g=1.0-dot(d,d)*shape.z;
            for(int k=0;k<6;++k)g*=g;
            a+=g*shape.w*max(0.0,box.z-a);
        }
        if(overlay){
            // prior = ink * oldAmount + base * (1 - oldAmount).
            float delta=oldAmount<1.0 ? clamp((a-oldAmount)/(1.0-oldAmount),0.0,1.0) : 0.0;
            color=mix(prior,vec4(pigment.rgb,1.0),delta);
        }else color=vec4(pigment.rgb*a,a);
        return;
    }
    if(profile.z<0.0) {
        float a=clamp(texelFetch(coverage,ivec2(profile.xy+p),0).r,0.0,1.0);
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

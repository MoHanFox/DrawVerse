#version 440
layout(location=0) in vec2 local;
layout(location=1) flat in vec4 profile;
layout(location=2) flat in vec4 pigment;
layout(location=3) flat in vec4 clipBox;
layout(location=0) out vec4 color;
layout(binding=0) uniform sampler2D coverage;
void main() {
    vec2 p=floor(local)+0.5;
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

#version 440
layout(location=0) in vec4 rect;
layout(location=1) in vec4 shape;
layout(location=2) in vec4 ink;
layout(location=3) in vec4 bounds;
layout(location=0) out vec2 local;
layout(location=1) flat out vec4 profile;
layout(location=2) flat out vec4 pigment;
layout(location=3) flat out vec4 clipBox;
void main() {
    int corners[6]=int[6](0,1,2,0,2,3);
    int n=corners[gl_VertexIndex];
    vec2 p=vec2(n==1 || n==2 ? 1.0 : 0.0,n>=2 ? 1.0 : 0.0);
    local=p*64.0;
    profile=shape;
    pigment=ink;
    clipBox=bounds;
    gl_Position=vec4(rect.xy+p*rect.zw,0.0,1.0);
}

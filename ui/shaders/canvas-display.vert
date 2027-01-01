#version 440
layout(location=0) in vec4 position;
layout(location=1) in vec2 uv;
layout(location=0) out vec2 coord;
layout(std140,binding=0) uniform View { mat4 matrix; float opacity; };
void main() {
    gl_Position = matrix * position;
    coord = uv;
}

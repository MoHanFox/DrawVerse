#version 440
layout(location=0) in vec2 coord;
layout(location=0) out vec4 color;
layout(std140,binding=0) uniform View { mat4 matrix; float opacity; };
layout(binding=1) uniform sampler2D canvas;
void main() {
    vec2 size = vec2(textureSize(canvas, 0));
    vec2 p = coord * size;
    // Blend only the fraction of a screen pixel crossing a texel boundary.
    // At minification this becomes the original UV with its original LOD.
    vec2 footprint = clamp(fwidth(p), vec2(0.00001), vec2(1.0));
    vec2 edge = floor(p + 0.5);
    vec2 samplePos = edge + clamp((p - edge) / footprint, vec2(-0.5), vec2(0.5));
    color = textureGrad(canvas, samplePos / size, dFdx(coord), dFdy(coord)) * opacity;
}

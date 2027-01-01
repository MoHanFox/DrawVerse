layout(binding=8) uniform sampler2D bank1;
layout(binding=9) uniform sampler2D bank2;
layout(binding=10) uniform sampler2D bank3;
vec4 bankPixel(sampler2D imageBank,int index,ivec2 pixel){
    int columns=textureSize(imageBank,0).x/64;
    return texelFetch(imageBank,ivec2(index%columns,index/columns)*64+pixel,0);
}
vec4 atlasPixel(int slot,ivec2 pixel){
    ivec2 extent=textureSize(atlas,0)/64;
    if(slot<extent.x*extent.y)return bankPixel(atlas,slot,pixel);
    if(slot<32768)return bankPixel(bank1,slot-16384,pixel);
    if(slot<49152)return bankPixel(bank2,slot-32768,pixel);
    return bankPixel(bank3,slot-49152,pixel);
}

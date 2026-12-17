#version 440
layout(location=0) in vec2 uv;
layout(location=0) out vec4 color;
layout(std140,binding=0) uniform Parameters {
    ivec4 dimensions; // document width/height, output width/height
    ivec4 sourceInfo; // offset x/y, implicit white width/height
    ivec4 maskInfo;
    ivec4 sourceOrigin;
    ivec4 maskOrigin;
    vec4 factors; // raster opacity*fill, mask density, LOD block, display pass
    layout(offset=224) vec4 adjustmentSettings;
    vec4 adjustmentMode; // enabled, LUT/HSL, reserved
    ivec4 page; // document origin and reusable work extent
};
layout(binding=1) uniform sampler2D backdrop;
layout(binding=2) uniform sampler2D atlas;
layout(binding=3) uniform sampler2D sourceMap;
layout(binding=4) uniform sampler2D maskMap;
layout(binding=5) uniform sampler2D coverageMap;
layout(binding=6) uniform sampler2D adjustmentLut;
layout(binding=7) uniform sampler2D originalMap;
float adjustEncode(float v){return v<=.0031308?v*12.92:1.055*pow(v,1.0/2.4)-.055;}
float adjustDecode(float v){return v<=.04045?v/12.92:pow((v+.055)/1.055,2.4);}
vec4 lutEntry(int i){return texelFetch(adjustmentLut,ivec2(i%1024,i/1024),0);}
vec4 adjustSource(vec4 p){
    if(adjustmentMode.x==0.0 || p.a==0.0)return p;
    vec3 c=clamp(vec3(adjustEncode(p.r/p.a),adjustEncode(p.g/p.a),adjustEncode(p.b/p.a)),0.0,1.0);
    if(adjustmentMode.y<.5){
        for(int k=0;k<3;k++){float x=c[k]*4096.0;int a=min(int(floor(x)),4095);float t=x-float(a);c[k]=lutEntry(a)[k]*(1.0-t)+lutEntry(a+1)[k]*t;}
    }else{
        float originalLight=(max(c.r,max(c.g,c.b))+min(c.r,min(c.g,c.b)))*.5;
        c=adjustmentSettings.z<0.0?c*(1.0+adjustmentSettings.z):c+(1.0-c)*adjustmentSettings.z;
        float hi=max(c.r,max(c.g,c.b)),lo=min(c.r,min(c.g,c.b)),d=hi-lo,l=(hi+lo)*.5,h=0.0,s=0.0;
        if(d>0.0){s=d/max(1.0-abs(2.0*l-1.0),1e-10);if(hi==c.r)h=(c.g-c.b)/d;else if(hi==c.g)h=(c.b-c.r)/d+2.0;else h=(c.r-c.g)/d+4.0;h/=6.0;}
        h=fract(h+adjustmentSettings.x);s=clamp(adjustmentSettings.y>0.0?s/max(1.0-adjustmentSettings.y,1.0/512.0):s*(1.0+adjustmentSettings.y),0.0,1.0);
        if(adjustmentSettings.w==1.0){h=fract(adjustmentSettings.x);s=abs(adjustmentSettings.y);l=adjustmentSettings.z<0.0?originalLight*(1.0+adjustmentSettings.z):originalLight+(1.0-originalLight)*adjustmentSettings.z;}
        float chroma=(1.0-abs(2.0*l-1.0))*s;h*=6.0;float x=chroma*(1.0-abs(mod(h,2.0)-1.0));
        if(h<1.0)c=vec3(chroma,x,0);else if(h<2.0)c=vec3(x,chroma,0);else if(h<3.0)c=vec3(0,chroma,x);else if(h<4.0)c=vec3(0,x,chroma);else if(h<5.0)c=vec3(x,0,chroma);else c=vec3(chroma,0,x);c+=l-chroma*.5;
    }
    c=clamp(c,0.0,1.0);return vec4(vec3(adjustDecode(c.r),adjustDecode(c.g),adjustDecode(c.b))*p.a,p.a);
}
vec4 sampleSource(ivec2 point,ivec4 info,ivec2 origin,sampler2D pageMap){
    ivec2 local=point-info.xy;
    ivec2 tile=ivec2(floor(vec2(local)/64.0));
    ivec2 page=tile-origin;
    int slot=-1;
    if(all(greaterThanEqual(page,ivec2(0))) && all(lessThan(page,textureSize(pageMap,0))))
        slot=int(texelFetch(pageMap,page,0).r)-1;
    if(slot>=0)return texelFetch(atlas,ivec2(slot%(textureSize(atlas,0).x/64),slot/(textureSize(atlas,0).x/64))*64+local-tile*64,0);
    return all(greaterThanEqual(local,ivec2(0))) && all(lessThan(local,info.zw))?vec4(1):vec4(0);
}
// Alpha controls discrete Dissolve decisions in later passes. Keep CPU f32
// operation order through source scaling, masks, over and group interpolation.
// Same linear, premultiplied formulas and branch boundaries as
// paint-core/layers/appearance.rs, including exact integer Dissolve decisions.
float luminance(vec3 c){return c.r*.3+c.g*.59+c.b*.11;}
float saturation(vec3 c){return max(0.0,max(c.r,max(c.g,c.b)))-min(1.0,min(c.r,min(c.g,c.b)));}
vec3 setLum(vec3 c,float l){
    c+=l-luminance(c);float light=luminance(c),lo=min(c.r,min(c.g,c.b)),hi=max(c.r,max(c.g,c.b));
    if(lo<0.0)c=light+(c-light)*light/(light-lo);
    if(hi>1.0)c=light+(c-light)*(1.0-light)/(hi-light);
    return clamp(c,0.0,1.0);
}
vec3 setSat(vec3 c,float s){float lo=min(1.0,min(c.r,min(c.g,c.b))),hi=max(0.0,max(c.r,max(c.g,c.b)));return hi<=lo?vec3(0):(c-lo)*s/(hi-lo);}
float burn(float b,float s){return b>=1.0?1.0:(s<=0.0?0.0:1.0-min((1.0-b)/s,1.0));}
float dodge(float b,float s){return b<=0.0?0.0:(s>=1.0?1.0:min(b/(1.0-s),1.0));}
float hard(float b,float s){return s<=.5?2.0*b*s:1.0-2.0*(1.0-b)*(1.0-s);}
float vivid(float b,float s){return s<=.5?burn(b,2.0*s):dodge(b,2.0*s-1.0);}
float channel(float b,float s,int mode){
    if(mode==2)return min(b,s);if(mode==3)return b*s;
    if(mode==4)return burn(b,s);if(mode==5)return max(b+s-1.0,0.0);
    if(mode==7)return max(b,s);if(mode==8)return b+s-b*s;
    if(mode==9)return dodge(b,s);if(mode==10)return min(b+s,1.0);
    if(mode==12)return hard(s,b);
    if(mode==13){if(s<=.5)return b-(1.0-2.0*s)*b*(1.0-b);float f=b<=.25?((16.0*b-12.0)*b+4.0)*b:sqrt(b);return b+(2.0*s-1.0)*(f-b);}
    if(mode==14)return hard(b,s);if(mode==15)return vivid(b,s);
    if(mode==16)return clamp(b+2.0*s-1.0,0.0,1.0);
    if(mode==17)return s<=.5?min(b,2.0*s):max(b,2.0*s-1.0);
    if(mode==18)return vivid(b,s)<.5?0.0:1.0;
    if(mode==19)return abs(b-s);if(mode==20)return b+s-2.0*b*s;
    if(mode==21)return max(b-s,0.0);if(mode==22)return b==0.0?0.0:(s==0.0?1.0:min(b/s,1.0));
    return s;
}
// 32x32 -> high32 using 16-bit partial products, modulo-64 arithmetic.
uint highProduct(uint a,uint b){
    uint a0=a&65535u,a1=a>>16,b0=b&65535u,b1=b>>16;
    uint w0=a0*b0,t=a1*b0+(w0>>16),w1=t&65535u,w2=t>>16;
    w1+=a0*b1;return a1*b1+w2+(w1>>16);
}
bool dissolveKeeps(ivec2 p,uint seed,float alpha){
    if(alpha>=1.0)return true;if(alpha<=0.0)return false;
    uint x=uint(p.x),y=uint(p.y);
    uint lo=(x*0x9e3779b1u)^(y*0x85ebca77u)^seed;
    uint hi=highProduct(x,0x9e3779b1u)^highProduct(y,0x85ebca77u);
    hi=highProduct(lo,0x1ce4e5b9u)+lo*0xbf58476du+hi*0x1ce4e5b9u;
    lo*=0x1ce4e5b9u;lo^=(lo>>31)|(hi<<1);
    // Compare the uint hash with ceil(exact f32 alpha * 2^32), without
    // rounding the hash to float (which changes decisions near a threshold).
    uint bits=floatBitsToUint(alpha),m=(bits&0x7fffffu)|0x800000u;
    int shift=int((bits>>23)&255u)-127+9;uint threshold;
    if(shift>=0)threshold=m<<uint(shift);
    else if(shift>=-23){uint k=uint(-shift);threshold=(m+((1u<<k)-1u))>>k;}
    else threshold=1u;
    return lo<threshold;
}
vec4 pixelMix(vec4 d,vec4 s,float amount){
    precise float t=clamp(amount,0.0,1.0);precise float a=d.a*(1.0-t)+s.a*t;
    return vec4(min(d.rgb*(1.0-t)+s.rgb*t,vec3(a)),a);
}
vec4 blend(vec4 s,vec4 d,int mode,ivec2 p,uint seed){
    if(mode==0){precise vec4 result=s+d*(1.0-s.a);return result;}
    precise float a=s.a,da=d.a;if(a==0.0)return d;
    vec3 sc=s.rgb/a,dc=da>0.0?d.rgb/da:vec3(0),mixed;
    if(mode==1)return dissolveKeeps(p,seed,a)?vec4(sc,1):d;
    if(mode==23)mixed=setLum(setSat(sc,saturation(dc)),luminance(dc));
    else if(mode==24)mixed=setLum(setSat(dc,saturation(sc)),luminance(dc));
    else if(mode==25)mixed=setLum(sc,luminance(dc));
    else if(mode==26)mixed=setLum(dc,luminance(sc));
    else if(mode==6)mixed=luminance(sc)<luminance(dc)?sc:dc;
    else if(mode==11)mixed=luminance(sc)>luminance(dc)?sc:dc;
    else mixed=vec3(channel(dc.r,sc.r,mode),channel(dc.g,sc.g,mode),channel(dc.b,sc.b,mode));
    precise float alpha=a+da*(1.0-a);
    return vec4(clamp((1.0-a)*d.rgb+(1.0-da)*a*sc+da*a*mixed,0.0,alpha),alpha);
}
float maskSample(ivec2 point){
    if((maskOrigin.w&2)!=0)return texelFetch(maskMap,point-page.xy,0).a;
    return sampleSource(point,maskInfo,maskOrigin.xy,maskMap).a;
}
vec4 rasterSample(ivec2 point){
    if((maskOrigin.w&1)!=0){
        precise vec4 moved=texelFetch(sourceMap,point-page.xy,0);
        if(adjustmentMode.w==0.0)return moved;
        ivec2 q=point-ivec2(adjustmentSettings.xy);
        float coverage=0.0;
        if(all(greaterThanEqual(q,ivec2(0))) && all(lessThan(q,ivec2(adjustmentSettings.zw))))
            coverage=adjustmentMode.w>1.5?1.0:texelFetch(adjustmentLut,q,0).r;
        precise vec4 old=sampleSource(point,sourceInfo,sourceOrigin.xy,originalMap)*(1.0-coverage);
        return moved+old*(1.0-moved.a);
    }
    return adjustSource(sampleSource(point,sourceInfo,sourceOrigin.xy,sourceMap));
}
void main(){
    if(factors.w>4.5){
        ivec2 p=ivec2(uv*vec2(page.zw))+page.xy;vec4 d=texelFetch(backdrop,p-page.xy,0);
        int op=int(factors.w);if(op==5){color=d;return;}
        bool raster=op==8 || op==10;
        precise vec4 s=raster?rasterSample(p):texelFetch(sourceMap,p-page.xy,0);
        precise float mask=1.0-(factors.y>0.0?maskSample(p)*factors.y:0.0);
        if(op==8 || op==9){color=s*mask;return;}
        if(op==6 || op==13){if(op==6)s*=mask;s*=factors.x;color=blend(s,d,sourceOrigin.z,p,uint(sourceOrigin.w));return;}
        if(op==7){color=all(equal(d,s))?d:pixelMix(d,s,factors.x*mask);return;}
        float coverage=maskOrigin.z!=0?texelFetch(coverageMap,p-page.xy,0).a:1.0;
        if(op==12){
            if(all(equal(d,s))){color=d;return;}
            vec4 c=s.a==0.0?vec4(0):vec4((s.rgb/s.a)*d.a,d.a);
            precise float amount=factors.x*mask*coverage;
            color=pixelMix(d,c,amount);return;
        }
        if(d.a==0.0){color=d;return;}
        s*=mask;vec4 next;
        if(sourceOrigin.z==0){
            float remaining=1.0-s.a*factors.x;
            next=vec4(min(d.rgb*remaining+s.rgb*factors.x*d.a,vec3(d.a)),d.a);
        }else{
            vec4 opaque=vec4(clamp(d.rgb/d.a,0.0,1.0),1);
            s*=factors.x;next=blend(s,opaque,sourceOrigin.z,p,uint(sourceOrigin.w))*d.a;
        }
        color=pixelMix(d,next,coverage);return;
    }
    if(factors.w>3.5){ivec2 p=ivec2(uv*vec2(page.zw))+page.xy;vec4 s=texelFetch(atlas,p-page.xy,0);color=s+texelFetch(backdrop,p-page.xy,0)*(1.0-s.a);return;}
    if(factors.w>1.5){color=vec4(0);return;}
    if(factors.w<0.5){
        ivec2 point=ivec2(uv*vec2(page.zw))+page.xy;
        precise vec4 s=rasterSample(point);
        precise float hidden=factors.y>0.0?maskSample(point)*factors.y:0.0;
        s*=1.0-hidden;
        s*=factors.x;
        color=blend(s,texelFetch(backdrop,point-page.xy,0),sourceOrigin.z,point,uint(sourceOrigin.w));
    }else{
        ivec2 outputPoint=ivec2(uv*vec2(dimensions.zw));
        // Axis tables are prepared using the CPU reference's f64 pixel-center
        // mapping. Average the already-composited source, never individual layers.
        ivec2 point=ivec2(int(texelFetch(atlas,ivec2(outputPoint.x,0),0).r),
                         int(texelFetch(sourceMap,ivec2(outputPoint.y,0),0).r));
        if(any(lessThan(point,ivec2(0)))){if(sourceInfo.x==0)discard;color=vec4(0);return;}
        int block=int(factors.z);
        ivec2 begin=(point/block)*block;
        ivec2 end=min(begin+ivec2(block),dimensions.xy);
        if(any(lessThan(begin,page.xy)) || any(greaterThanEqual(begin,page.xy+page.zw)))discard;
        if(maskInfo.z>0 && (any(lessThan(begin,maskInfo.xy)) || any(greaterThanEqual(begin,maskInfo.xy+maskInfo.zw))))discard;
        vec4 s=vec4(0);
        float weight=1.0/float((end.x-begin.x)*(end.y-begin.y));
        for(int y=begin.y;y<end.y;++y)for(int x=begin.x;x<end.x;++x)
            s+=texelFetch(backdrop,ivec2(x,y)-page.xy,0)*weight;
        float a=clamp(s.a,0.0,1.0);
        vec3 v=a>0.0?clamp(s.rgb/a,0.0,1.0):vec3(0);
        vec3 encoded=mix(1.055*pow(v,vec3(1.0/2.4))-0.055,12.92*v,lessThanEqual(v,vec3(0.0031308)));
        color=vec4(encoded*a,a);
    }
}

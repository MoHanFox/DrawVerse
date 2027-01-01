#version 440
#extension GL_GOOGLE_include_directive : require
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
    uvec4 blendFlags;
    uvec4 sourceRanges;
    uvec4 backdropRanges;
};
layout(binding=1) uniform sampler2D backdrop;
layout(binding=2) uniform sampler2D atlas;
layout(binding=3) uniform sampler2D sourceMap;
layout(binding=4) uniform sampler2D maskMap;
layout(binding=5) uniform sampler2D coverageMap;
layout(binding=6) uniform sampler2D adjustmentLut;
layout(binding=7) uniform sampler2D originalMap;
#include "composition_atlas.glsl"
float adjustEncode(float v){return v<=.0031308?v*12.92:1.055*pow(v,1.0/2.4)-.055;}
float adjustDecode(float v){return v<=.04045?v/12.92:pow((v+.055)/1.055,2.4);}
vec4 lutEntry(int i){return texelFetch(adjustmentLut,ivec2(i%1024,i/1024),0);}
vec4 adjustSource(vec4 p){
    if(adjustmentMode.x==0.0 || p.a==0.0)return p;
    vec3 c=clamp(vec3(adjustEncode(p.r/p.a),adjustEncode(p.g/p.a),adjustEncode(p.b/p.a)),0.0,1.0);
    if(adjustmentMode.y>11.5){
        vec3 primary=max(c-max(c.gbr,c.brg),vec3(0));
        vec3 secondary=max(min(c,c.gbr)-c.brg,vec3(0));
        float y=adjustEncode(dot(p.rgb/p.a,vec3(.2126,.7152,.0722)));
        float gray=clamp(y+dot(vec3(primary.r,secondary.r,primary.g),lutEntry(0).rgb)
            +dot(vec3(secondary.g,primary.b,secondary.b),lutEntry(1).rgb),0.0,1.0);
        c=vec3(gray)+min(gray,1.0-gray)*lutEntry(2).rgb;
    }else if(adjustmentMode.y>10.5){
        vec3 weights=vec3(.2126,.7152,.0722);
        float y=dot(c,weights),t=clamp((y-.2)/.6,0.0,1.0);
        c+=mix(mix(lutEntry(0).rgb,lutEntry(1).rgb,t),mix(lutEntry(1).rgb,lutEntry(2).rgb,t),t);
        if(adjustmentSettings.y>0.0){
            c+=y-dot(c,weights);
            float scale=1.0;
            for(int i=0;i<3;i++){
                if(c[i]>1.0)scale=min(scale,(1.0-y)/(c[i]-y));
                if(c[i]<0.0)scale=min(scale,y/(y-c[i]));
            }
            c=mix(vec3(y),c,scale);
        }
    }else if(adjustmentMode.y<.5){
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
    if(slot>=0)return atlasPixel(slot,local-tile*64);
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
// Match document-space noise across tiles, zoom changes and final rendering.
float grainHash(uvec2 p,uint seed){
    uint h=p.x*0x9e3779b9u ^ p.y*0x85ebca6bu ^ seed*0xc2b2ae35u;
    h=(h^(h>>16u))*0x7feb352du;
    h=(h^(h>>15u))*0x846ca68bu;
    return float((h^(h>>16u))>>8u)/8388608.0-1.0;
}
float grainAt(uvec2 p,uint seed){
    if(adjustmentSettings.y==1.0){
        float v=0.0;
        for(uint i=0u;i<6u;i++)v+=grainHash(p,seed+i);
        return v*.33;
    }
    if(adjustmentSettings.y==2.0){
        vec2 f=smoothstep(vec2(0),vec2(1),vec2(p%8u)/8.0);
        p/=8u;
        return mix(mix(grainHash(p,seed),grainHash(p+uvec2(1,0),seed),f.x),
                   mix(grainHash(p+uvec2(0,1),seed),grainHash(p+uvec2(1),seed),f.x),f.y);
    }
    return grainHash(p,seed);
}
vec4 effectPixel(ivec2 p){
    return sampleSource(clamp(p,ivec2(0),dimensions.xy-1),sourceInfo,sourceOrigin.xy,sourceMap);
}
vec3 onWhite(vec4 c){return c.rgb+(1.0-c.a);}
vec4 previewEffect(ivec2 p){
    int kind=int(adjustmentMode.y);
    float amount=adjustmentSettings.x*.01;
    vec4 c=effectPixel(p);
    if(kind==9){
        int cell=max(1,int(adjustmentSettings.x));
        ivec2 start=p/cell*cell;
        ivec2 extent=min(ivec2(cell),dimensions.xy-start);
        ivec2 taps=min(extent,ivec2(6));
        vec4 sum=vec4(0);
        for(int y=0;y<taps.y;y++)for(int x=0;x<taps.x;x++){
            ivec2 offset=(ivec2(x,y)*2+1)*extent/(2*taps);
            sum+=effectPixel(start+offset);
        }
        return sum/float(taps.x*taps.y);
    }
    if(kind==8){
        uvec2 xy=uvec2(p);
        vec3 noise=vec3(grainAt(xy,0u));
        if(adjustmentSettings.z>0.0)noise.yz=vec2(grainAt(xy,7u),grainAt(xy,14u));
        return vec4(clamp(c.rgb+c.a*amount*noise,vec3(0),vec3(c.a)),c.a);
    }
    vec4 l=effectPixel(p-ivec2(1,0)),r=effectPixel(p+ivec2(1,0));
    vec4 t=effectPixel(p-ivec2(0,1)),b=effectPixel(p+ivec2(0,1));
    if(kind==7){
        vec4 s=l+r+t+b;
        return vec4(clamp(c.rgb+amount*(c.rgb*s.a-s.rgb*c.a),vec3(0),vec3(c.a)),c.a);
    }
    vec3 d1=onWhite(effectPixel(p+ivec2(1)))-onWhite(effectPixel(p-ivec2(1)));
    vec3 d2=onWhite(effectPixel(p+ivec2(1,-1)))-onWhite(effectPixel(p+ivec2(-1,1)));
    vec3 gx=d1+d2+2.0*(onWhite(r)-onWhite(l));
    vec3 gy=d1-d2+2.0*(onWhite(b)-onWhite(t));
    vec3 ink=max(vec3(0),1.0-amount*sqrt(gx*gx+gy*gy));
    return vec4(c.a*ink*ink,c.a);
}
// Interactive preview only. Distribute samples over the LOD footprint that
// the display pass already averages, keeping cost bounded as radius grows.
vec4 previewBlur(ivec2 point){
    float radius=adjustmentSettings.x;
    vec2 p=vec2(point)+0.5;
    vec2 size=vec2(dimensions.xy);
    bool pathBlur=adjustmentMode.y==5.0;
    vec2 delta=vec2(0.0);
    if(pathBlur){
        float best=1e30;
        for(int i=0;i<int(adjustmentSettings.y);++i){
            vec4 row=lutEntry(i);
            int parent=int(floor(row.z));
            vec2 b=row.xy*size;
            if(parent<0)continue;
            vec2 a=lutEntry(parent).xy*size;
            vec2 d=b-a;
            if(dot(d,d)<1e-10)continue;
            vec2 prev=a;
            int parts=row.w==0.0 ? 1 : 32;
            for(int j=1;j<=parts;++j){
                float t=float(j)/float(parts);
                vec2 q=a+d*t+vec2(-d.y,d.x)*(4.0*t*(1.0-t)*row.w);
                vec2 edge=q-prev;
                vec2 v=p-prev;
                v-=edge*clamp(dot(v,edge)/max(dot(edge,edge),1e-10),0.0,1.0);
                float dist=dot(v,v);
                if(dist<best){best=dist;delta=edge*(2.0*fract(row.z)/max(length(edge),1e-5));}
                prev=q;
            }
        }
        delta*=radius;
    }
    int taps=int(clamp(48.0/(adjustmentMode.z*adjustmentMode.z),2.0,48.0));
    vec2 phase=fract(vec2(point)*vec2(.754877666,.569840296)+vec2(point.yx)*vec2(.438289,.31831));
    if(adjustmentMode.y==3.0 && adjustmentSettings.z<0.0){
        // Pin the preview grain to document pixels, independently of view LOD.
        taps=12;
        uvec2 xy=uvec2(point);
        phase=vec2((xy*uvec2(12664746u,9560334u)+xy.yx*uvec2(7353269u,5340356u))&uvec2(16777215u))/16777216.0;
    }
    vec4 total=vec4(0.0);
    for(int k=0;k<taps;++k){
        vec2 u=fract(phase+vec2(float(k)*.618033989,float(k)/float(taps)));
        vec2 offset=(u*2.0-1.0)*radius;
        if(pathBlur)offset=delta*(u.y*2.0-1.0);
        else if(adjustmentMode.y==3.0){
            float a=u.x*6.2831853;
            float sigma=sqrt(radius*(radius+3.0))/3.0;
            offset=vec2(cos(a),sin(a))*min(radius,sigma*sqrt(-2.0*log(max(.00001,1.0-u.y))));
        }
        ivec2 pos=clamp(ivec2(floor(p+offset)),ivec2(0),dimensions.xy-1);
        total+=sampleSource(pos,sourceInfo,sourceOrigin.xy,sourceMap);
    }
    return total/float(taps);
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
    if(adjustmentMode.y>=11.0)return adjustSource(sampleSource(point,sourceInfo,sourceOrigin.xy,sourceMap));
    if(adjustmentMode.x>0.0 && adjustmentMode.y>=7.0)return previewEffect(point);
    if(adjustmentMode.x>0.0 && adjustmentMode.y>=3.0)return previewBlur(point);
    return adjustSource(sampleSource(point,sourceInfo,sourceOrigin.xy,sourceMap));
}
float splitEdge(float x,float lo,float hi){
    return lo==hi?step(lo,x+0.0001):clamp((x-lo)/(hi-lo),0.0,1.0);
}
float blendRange(vec4 pixel,uvec4 words){
    if(pixel.a==0.0 || all(equal(words,uvec4(0))))return 1.0;
    vec3 v=clamp(pixel.rgb/pixel.a,0.0,1.0);
    vec3 rgb=255.0*vec3(adjustEncode(v.r),adjustEncode(v.g),adjustEncode(v.b));
    vec4 values=vec4(dot(rgb,vec3(.299,.587,.114)),rgb);
    float weight=1.0;
    for(int i=0;i<4;++i){
        uint w=words[i];
        if(w==0u)continue;
        weight*=splitEdge(values[i],float(w&255u),float((w>>8)&255u))
               *splitEdge(255.0-values[i],float(w>>24),float((w>>16)&255u));
    }
    return weight;
}
vec4 finishBlend(vec4 s,vec4 d,vec4 result){
    uint disabled=blendFlags.x&7u;
    if(disabled==7u)return d;
    if(blendFlags.y!=0u)
        result=pixelMix(d,result,blendRange(s,sourceRanges)*blendRange(d,backdropRanges));
    if(disabled!=0u && result.a>0.0){
        vec3 prior=d.a>0.0?d.rgb/d.a:vec3(0);
        result.rgb=clamp(mix(result.rgb,prior*result.a,notEqual(uvec3(disabled)&uvec3(1,2,4),uvec3(0))),0.0,result.a);
    }
    return result;
}
vec4 compositeLayer(vec4 s,vec4 d,ivec2 point){
    vec4 under=d;
    if((blendFlags.x&24u)!=0u){
        vec4 entry=maskOrigin.z!=0?texelFetch(coverageMap,point-page.xy,0):vec4(0);
        under=pixelMix(d,entry,s.a*factors.z);
    }
    precise vec4 weighted=s*factors.x;
    return finishBlend(s,d,blend(weighted,under,sourceOrigin.z,point,uint(sourceOrigin.w)));
}
void main(){
    if(factors.w>4.5){
        ivec2 p=ivec2(uv*vec2(page.zw))+page.xy;vec4 d=texelFetch(backdrop,p-page.xy,0);
        int op=int(factors.w);if(op==5){color=d;return;}
        bool raster=op==8 || op==10 || op==14;
        precise vec4 s;
        if(blendFlags.z!=0u){
            if(d.a==0.0){color=d;return;}
            s=adjustSource(vec4(clamp(d.rgb/d.a,0.0,1.0),1.0));
        }else s=raster?rasterSample(p):texelFetch(sourceMap,p-page.xy,0);
        precise float mask=1.0-(factors.y>0.0?maskSample(p)*factors.y:0.0);
        if(op==14 || op==15){
            float hole=s.a*factors.z*mask;
            color=vec4(0,0,0,d.a+(1.0-d.a)*hole);return;
        }
        if(op==16){color=d*(1.0-s.a*mask*factors.x);return;}
        if(op==8 || op==9){color=s*mask;if((blendFlags.x&32u)!=0u)color*=factors.x;return;}
        if(op==6 || op==13){if(op==6)s*=mask;color=compositeLayer(s,d,p);return;}
        if(op==7){color=all(equal(d,s))?d:finishBlend(s,d,pixelMix(d,s,factors.x*mask));return;}
        float coverage=maskOrigin.z!=0?texelFetch(coverageMap,p-page.xy,0).a:1.0;
        if(op==12){
            if(all(equal(d,s))){color=d;return;}
            vec4 c=s.a==0.0?vec4(0):vec4((s.rgb/s.a)*d.a,d.a);
            precise float amount=factors.x*mask*coverage;
            color=finishBlend(s,d,pixelMix(d,c,amount));return;
        }
        if(d.a==0.0){color=d;return;}
        s*=mask;vec4 original=s;vec4 next;
        if(sourceOrigin.z==0){
            float remaining=1.0-s.a*factors.x;
            next=vec4(min(d.rgb*remaining+s.rgb*factors.x*d.a,vec3(d.a)),d.a);
        }else{
            vec4 opaque=vec4(clamp(d.rgb/d.a,0.0,1.0),1);
            s*=factors.x;next=blend(s,opaque,sourceOrigin.z,p,uint(sourceOrigin.w))*d.a;
        }
        color=finishBlend(original,d,pixelMix(d,next,coverage));return;
    }
    if(factors.w>3.5){ivec2 p=ivec2(uv*vec2(page.zw))+page.xy;vec4 s=texelFetch(atlas,p-page.xy,0);color=s+texelFetch(backdrop,p-page.xy,0)*(1.0-s.a);return;}
    if(factors.w>1.5){color=vec4(0);return;}
    if(factors.w<0.5){
        ivec2 point=ivec2(uv*vec2(page.zw))+page.xy;
        precise vec4 s=rasterSample(point);
        precise float hidden=factors.y>0.0?maskSample(point)*factors.y:0.0;
        s*=1.0-hidden;
        color=compositeLayer(s,texelFetch(backdrop,point-page.xy,0),point);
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

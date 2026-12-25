.pragma library
// Bradford-adapted sRGB to CIELAB with the D50 reference white.
function linear(v){return v<=0.04045?v/12.92:Math.pow((v+0.055)/1.055,2.4)}
function labF(t){return t>216/24389?Math.pow(t,1/3):841*t/108+4/29}
function labInverse(t){return t>6/29?t*t*t:(t-4/29)*108/841}
function encoded(v){
    return Math.max(0,Math.min(1,v<=0.0031308?12.92*v:1.055*Math.pow(v,1/2.4)-0.055))
}
function fromColor(tint){
    const r=linear(tint.r),g=linear(tint.g),b=linear(tint.b)
    const x=labF((0.4360747*r+0.3850649*g+0.1430804*b)/0.96422)
    const y=labF(0.2225045*r+0.7168786*g+0.0606169*b)
    const z=labF((0.0139322*r+0.0971045*g+0.7141733*b)/0.82521)
    return [116*y-16,500*(x-y),200*(y-z)]
}
function toColor(l,a,b){
    const f=(l+16)/116
    const x=0.96422*labInverse(f+a/500),y=labInverse(f),z=0.82521*labInverse(f-b/200)
    return Qt.rgba(encoded(3.1338561*x-1.6168667*y-0.4906146*z),
                      encoded(-0.9787684*x+1.9161415*y+0.033454*z),
                      encoded(0.0719453*x-0.2289914*y+1.4052427*z),1)
}

function withChannel(lab,index,value){
    return toColor(index===0?value:lab[0],index===1?value:lab[1],index===2?value:lab[2])
}

import QtQuick
import QtQuick.Controls
import "../theme"
import "../preferences"
import "../controls" as Controls

Item {
    id: root
    required property var view
    required property var client
    readonly property QtObject config: Theme.shapePreferences
    property bool settingsOpen:false
    property bool tracking:false
    property bool released:false
    property bool committing:false
    readonly property bool pending: !!client.shapeBusy
    onPendingChanged: if(committing && !pending) reset()
    property bool editing:false
    property var samples:[]
    property var handles:[]
    property var original:[]
    property var pivot
    property var anchor
    property int kind:-1
    property var choices:[]
    readonly property var names:[Theme.t("直线"),Theme.t("弧线"),Theme.t("三角形"),Theme.t("矩形"),Theme.t("椭圆"),Theme.t("折线")]
    readonly property rect frame:view.documentRect
    readonly property real zoom:frame.width/Math.max(1,client.documentWidth)
    readonly property double activeId:client.activeLayer
    onActiveIdChanged:reset()
    onEditingChanged:preview.requestPaint()
    onVisibleChanged:if(!visible){reset();settingsOpen=false}
    onFrameChanged:preview.requestPaint()
    onHandlesChanged:preview.requestPaint()
    function distance(a,b){return Math.hypot(a.x-b.x,a.y-b.y)}
    function point(x,y){return Qt.point(x,y)}
    function reset(){
        hold.stop();committing=false;tracking=false;editing=false;released=false;kind=-1;samples=[];handles=[];original=[]
    }
    function start(p){
        reset();tracking=true;samples=[p]
    }
    function regular(h,index) {
        if(kind===4){
            const c=h[0],i=index===2?2:1,q=h[i]
            const x=q.x-c.x,y=q.y-c.y
            return i===1?[c,q,point(c.x-y,c.y+x)]:[c,point(c.x+y,c.y-x),q]
        }
        if(kind===3){
            const i=index<0?0:index,p=h[i],q=h[(i+2)%4]
            const x=(p.x+q.x)/2,y=(p.y+q.y)/2,dx=p.x-x,dy=p.y-y
            const r=h.slice()
            r[(i+1)%4]=point(x-dy,y+dx)
            r[(i+3)%4]=point(x+dy,y-dx)
            return r
        }
        if(kind===2){
            const i=index<0?0:index,p=h[i],a=h[(i+1)%3],b=h[(i+2)%3]
            const x=(a.x+b.x)/2,y=(a.y+b.y)/2
            const s=((a.x-x)*(p.y-y)-(a.y-y)*(p.x-x)>0?1:-1)/Math.sqrt(3)
            const dx=(p.y-y)*s,dy=(x-p.x)*s,r=h.slice()
            r[(i+1)%3]=point(x+dx,y+dy)
            r[(i+2)%3]=point(x-dx,y-dy)
            return r
        }
        return h
    }
    function move(p,shift,ctrl){
        if(!tracking)return
        if(kind<0){
            if(distance(samples[samples.length-1],p)*zoom<2)return
            samples.push(p)
            if(samples.length>4096)samples=samples.filter((_,i)=>i%2===0)
            hold.restart()
        }else{
            const a=anchor,b=pivot
            let angle=Math.atan2(p.y-b.y,p.x-b.x)-Math.atan2(a.y-b.y,a.x-b.x)
            const scale=distance(p,b)/Math.max(.001,distance(a,b))
            if(shift){
                const base=Math.atan2(original[1].y-original[0].y,original[1].x-original[0].x)
                angle=Math.round((angle+base)*12/Math.PI)*Math.PI/12-base
            }
            if(ctrl)angle=0
            const u=Math.cos(angle)*scale,v=Math.sin(angle)*scale
            let source=original
            if(shift && kind===2)source=regular(original,0)
            else if(shift && kind===4){
                const r=Math.max(distance(b,original[1]),distance(b,original[2]))
                source=[b,point(b.x+r,b.y),point(b.x,b.y+r)]
            }else if(shift && kind===3){
                const a=original[0],c=original[1],d=original[3]
                const w=distance(a,c),h=distance(a,d),r=Math.max(w,h)/2
                if(w>0 && h>0)source=[[-1,-1],[1,-1],[1,1],[-1,1]].map(z=>point(
                    b.x+r*(z[0]*(c.x-a.x)/w+z[1]*(d.x-a.x)/h),
                    b.y+r*(z[0]*(c.y-a.y)/w+z[1]*(d.y-a.y)/h)))
            }
            handles=source.map(q=>point(b.x+u*(q.x-b.x)-v*(q.y-b.y),b.y+v*(q.x-b.x)+u*(q.y-b.y)))
        }
    }
    function end(){
        hold.stop();tracking=false
        if(kind<0){reset();return}
        released=true
    }
    function commit(){
        if(kind<0 || !released || committing)return
        if(view.paintShape(path())){
            editing=false
            committing=pending
            if(!committing)reset()
        }
    }
    Timer {id:hold;interval:root.config.delay;onTriggered:root.recognize()}
    function simplify(points,tolerance,depth){
        const a=points[0],b=points[points.length-1],dx=b.x-a.x,dy=b.y-a.y
        let best=tolerance,idx=-1
        for(let i=1;i<points.length-1;++i){
            const p=points[i],t=Math.max(0,Math.min(1,((p.x-a.x)*dx+(p.y-a.y)*dy)/(dx*dx+dy*dy||1)))
            const d=Math.hypot(p.x-a.x-t*dx,p.y-a.y-t*dy)
            if(d>best){best=d;idx=i}
        }
        if(idx<0||depth>8)return [a,b]
        return simplify(points.slice(0,idx+1),tolerance,depth+1).slice(0,-1).concat(simplify(points.slice(idx),tolerance,depth+1))
    }
    property var fit
    function recognize(){
        if(!tracking||!client.drawing||samples.length<2||!config.enabled)return
        const p=samples,a=p[0],b=p[p.length-1]
        let x=a.x,y=a.y,r=x,s=y,length=0
        for(let i=1;i<p.length;++i){
            x=Math.min(x,p[i].x);y=Math.min(y,p[i].y);r=Math.max(r,p[i].x);s=Math.max(s,p[i].y)
            length+=distance(p[i],p[i-1])
        }
        const size=Math.hypot(r-x,s-y)
        if(size*zoom<12 || length>size*4.8)return
        const closed=distance(a,b)<size*.25 && length>size*1.6
        let corners=simplify(p,size*.065,0)
        if(closed){
            corners.pop()
            if(corners.length>3 && simplify([corners[corners.length-1],a,corners[1]],size*.08,0).length===2)corners.shift()
        }
        let opts=closed?(corners.length===3?[2,3,4]:corners.length===4?[3,4,2]:[4,3,2])
                       :(corners.length===2?[0,1]:corners.length<7?[1,5,0]:[5,1,0])
        if(!closed && corners.length>14)return
        choices=opts.filter(i=>config.allowed[i])
        if(!choices.length)return
        fit={x:x,y:y,r:r,s:s,corners:corners,closed:closed}
        anchor=b
        choose(choices[0])
        view.acceptShapePreview()
    }
    function choose(k){
        const f=fit,c=point((f.x+f.r)/2,(f.y+f.s)/2),a=samples[0],b=samples[samples.length-1]
        kind=k
        pivot=f.closed?c:a
        if(k===0)original=[a,b]
        else if(k===1)original=[a,samples[Math.floor(samples.length/2)],b]
        else if(k===2)original=f.corners.length===3?f.corners:[point(c.x,f.y),point(f.r,f.s),point(f.x,f.s)]
        else if(k===3){
            let angle=0
            if(f.corners.length===4){
                const p=f.corners
                angle=Math.atan2(p[1].y-p[0].y,p[1].x-p[0].x)
            }
            const u=Math.cos(angle),v=Math.sin(angle)
            let w=0,h=0
            for(const p of samples){w=Math.max(w,Math.abs((p.x-c.x)*u+(p.y-c.y)*v));h=Math.max(h,Math.abs((p.y-c.y)*u-(p.x-c.x)*v))}
            original=[[-w,-h],[w,-h],[w,h],[-w,h]].map(z=>point(c.x+z[0]*u-z[1]*v,c.y+z[1]*u+z[0]*v))
        }else if(k===4)original=[c,point(f.r,c.y),point(c.x,f.s)]
        else original=f.corners
        handles=original.slice()
    }
    function path(){
        const h=handles
        if(h.length<2)return []
        if(kind===2||kind===3)return h.concat([h[0]])
        if(kind!==1 && kind!==4)return h
        const a=h[0],b=h[1],c=h[2],result=[]
        for(let i=0;i<=96;++i){
            const t=i/96,u=1-t
            if(kind===1){
                const v=2*u*t
                result.push(point(a.x*u*u+(2*b.x-(a.x+c.x)/2)*v+c.x*t*t,a.y*u*u+(2*b.y-(a.y+c.y)/2)*v+c.y*t*t))
            }else{
                const dx=Math.cos(t*2*Math.PI),dy=Math.sin(t*2*Math.PI)
                result.push(point(a.x+(b.x-a.x)*dx+(c.x-a.x)*dy,a.y+(b.y-a.y)*dx+(c.y-a.y)*dy))
            }
        }
        return result
    }
    Canvas {
        id:preview;anchors.fill:parent;visible:root.kind>=0
        onVisibleChanged:if(visible)requestPaint()
        onPaint:{
            const c=getContext("2d"),p=root.path(),f=root.frame
            c.reset();if(!p.length)return
            c.save();c.beginPath();c.rect(f.x,f.y,f.width,f.height);c.clip()
            c.beginPath()
            for(let i=0;i<p.length;++i){
                const x=f.x+p[i].x*root.zoom,y=f.y+p[i].y*root.zoom
                if(!i)c.moveTo(x,y);else c.lineTo(x,y)
            }
            c.strokeStyle=root.client.eraser?"#80aaaaaa":root.client.brushColor
            c.lineWidth=Math.max(1,root.client.brushRadius*2*root.zoom);c.lineCap="round";c.lineJoin="round";c.stroke()
            if(root.editing){c.lineWidth=1;c.strokeStyle="#548fff";c.stroke()}
            c.restore()
        }
    }
    MouseArea {
        anchors.fill:parent;visible:root.released;cursorShape:Qt.ArrowCursor
        property int hit:-1
        property var startPoint
        property var base
        function localPoint(m){return root.point((m.x-root.frame.x)/root.zoom,(m.y-root.frame.y)/root.zoom)}
        onPressed:m=>{
            hit=-1;startPoint=localPoint(m);base=root.handles.slice()
            if(root.committing)return
            if(root.editing){
                hit=base.findIndex(q=>root.distance(q,startPoint)*root.zoom<12)
                if(hit<0 && root.simplifyHit(startPoint))hit=-2
            }
            if(hit===-1)root.commit()
        }
        onPositionChanged:m=>{
            if(!pressed||hit===-1)return
            const a=base.slice(),p=localPoint(m)
            const shift=!!(m.modifiers & Qt.ShiftModifier)
            if(hit===-2 || ((m.modifiers & Qt.ControlModifier) && !(root.kind===4 && hit===0))){
                const o=root.kind===4?base[0]:root.point(base.reduce((s,q)=>s+q.x,0)/base.length,base.reduce((s,q)=>s+q.y,0)/base.length)
                const k=root.distance(o,p)/Math.max(.01,root.distance(o,startPoint))
                const next=a.map(q=>root.point(o.x+k*(q.x-o.x),o.y+k*(q.y-o.y)))
                root.handles=shift?root.regular(next,hit):next
            }else if(root.kind===4 && hit===0){
                root.handles=a.map(q=>root.point(q.x+p.x-base[0].x,q.y+p.y-base[0].y))
                root.pivot=p
            }else{a[hit]=p;root.handles=shift?root.regular(a,hit):a}
        }
    }
    function simplifyHit(p){
        const line=path()
        for(let i=1;i<line.length;++i){
            const a=line[i-1],b=line[i],dx=b.x-a.x,dy=b.y-a.y
            const t=Math.max(0,Math.min(1,((p.x-a.x)*dx+(p.y-a.y)*dy)/(dx*dx+dy*dy||1)))
            if(Math.hypot(p.x-a.x-t*dx,p.y-a.y-t*dy)*zoom<10)return true
        }
        return false
    }
    Repeater {
        model:root.editing?root.handles:[]
        Rectangle {
            required property var modelData
            x:root.frame.x+modelData.x*root.zoom-6;y:root.frame.y+modelData.y*root.zoom-6
            width:12;height:12;radius:6;color:"white";border.width:2;border.color:"#528fff"
        }
    }
    Rectangle {
        anchors.horizontalCenter:parent.horizontalCenter;y:14;height:46;width:bar.implicitWidth+24
        visible:!root.committing && (root.released||root.settingsOpen);radius:7;color:Theme.surface;border.color:Theme.controlEdge
        scale:Math.min(1,(parent.width-8)/width)
        MouseArea{anchors.fill:parent}
        Row {
            id:bar;anchors.centerIn:parent;spacing:5
            SettingsButton {visible:root.released&&!root.editing;text:Theme.t("编辑形状");onClicked:root.editing=true}
            Repeater {
                model:root.settingsOpen?[0,1,2,3,4,5]:root.editing?root.choices:[]
                SettingsButton {
                    required property int modelData
                    flatAction:true;text:root.names[modelData]
                    checked:root.settingsOpen?root.config.allowed[modelData]:root.kind===modelData
                    onClicked:{
                        if(root.settingsOpen){const a=root.config.allowed.slice();a[modelData]=!a[modelData];root.config.allowed=a}
                        else root.choose(modelData)
                    }
                }
            }
            Controls.CompactSlider {visible:root.settingsOpen;from:200;to:900;stepSize:50;width:100;height:28;value:root.config.delay;onMoved:root.config.delay=Math.round(value)}
            Label {visible:root.settingsOpen;text:root.config.delay+" ms";height:28;verticalAlignment:Text.AlignVCenter;color:Theme.text}
            SettingsButton {visible:root.released;text:Theme.t("取消");onClicked:root.reset()}
            SettingsButton {text:Theme.t("完成");primary:true;onClicked:if(root.settingsOpen)root.settingsOpen=false;else root.commit()}
        }
    }
    Shortcut {sequence:"Escape";enabled:root.visible&&!root.committing&&(root.released||root.settingsOpen);onActivated:{root.settingsOpen=false;root.reset()}}
    Shortcut {sequence:"Return";enabled:root.visible&&root.released;onActivated:root.commit()}
}

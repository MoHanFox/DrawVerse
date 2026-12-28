import QtQuick
import QtQuick.Controls
import "../theme"
import "../preferences"
import "../tools"
import "../controls" as Controls

Item {
    id: root
    required property var client
    required property var view
    readonly property alias shapes:shapeEditor
    ShapeAssist {id:shapeEditor;anchors.fill:parent;view:root.view;client:root.client;z:4}
    property double editingId: 0
    property bool useReference: false
    readonly property bool available:visible && client.ready && !client.layerEditBusy && !panel && !client.drawing
    readonly property var focused:client.layers.find(l=>l.id===client.activeLayer)
    readonly property bool canManage:available && !!focused?.lettering?.perspective && !focused.effectiveLocks
    readonly property var references:{
        const result=[]
        for (const layer of client.layers) {
            const d=layer.lettering
            if (d?.reference && d.perspective?.length) {
                for (const point of d.perspective) result.push(point)
            }
        }
        return result
    }
    property int panel: 0
    property int selected: -1
    property var nodes: []
    property var axis: null
    property point origin
    readonly property rect frame: view.documentRect
    readonly property real scaleFactor: frame.width / Math.max(1,client.documentWidth)
    readonly property bool canDraw: visible && !panel && !client.moveTool &&
        !client.bucketTool && !client.eyedropperTool && !client.selectionTool
    readonly property rect controlRect: !visible ? Qt.rect(0,0,0,0) :
        panel ? Qt.rect(0,0,width,height) : Qt.rect(0,0,0,0)
    readonly property var current: nodes[selected] || null
    property int mode:0
    readonly property real radius: Math.min(client.documentWidth,client.documentHeight)/2
    function manage() {
        if (!canManage) return
        editingId=focused.id
        useReference=!!focused.lettering.reference
        nodes=focused.lettering.perspective.slice()
        selected=nodes.length ? 0 : -1
        mode=current?.fish ? 2 : nodes.some(n=>n.paired) ? 1 : 0
        panel=1
        client.configureBlending(editingId,focused.blendMode,0,focused.fill,focused.ranges,true)
        view.forceActiveFocus()
    }
    function toggleReference() {
        if (canManage) client.commitPerspective(focused.lettering.perspective,!focused.lettering.reference,4)
    }
    function setMode(next) {
        mode=next
        if (next===1) {
            const i=nodes.findIndex(n=>n.paired)
            if (i>=0) { selected=i;return }
            const w=client.documentWidth,y=client.documentHeight/2
            if (nodes.length===1 && !nodes[0].fish && !editingId && !nodes[0].moved) nodes=[]
            add(Qt.point(.18*w,y),true)
            add(Qt.point(.82*w,y),true)
        } else if (current && !current.paired) change("fish",next===2)
        else if (next===2) add(Qt.point(client.documentWidth/2,client.documentHeight/2),false)
        else selected=-1
    }
    function save() {
        if (panel===1) {
            if (!nodes.length || (editingId && editingId!==client.activeLayer)) return
            if (!client.commitPerspective(nodes,useReference,editingId?3:2)) return
        }
        closeBar()
    }
    function openSettings() {
        if (client.drawing) return
        editingId=0;useReference=false;nodes=[];mode=0
        add(Qt.point(client.documentWidth/2,client.documentHeight/2),false)
        panel=1
        view.forceActiveFocus()
    }
    function add(p,paired) {
        nodes=nodes.concat([{x:p.x,y:p.y,fish:mode===2,paired:!!paired,density:16,color:"#528fff"}])
        selected=nodes.length-1
    }
    function change(key,value) {
        if (!current) return
        const a=nodes.slice()
        a[selected]=Object.assign({},current)
        a[selected][key]=value
        nodes=a
    }
    function removeNode() {
        if (!current) return
        const a=nodes.slice()
        a.splice(selected,1)
        if (current.paired) {
            for (let i=0;i<a.length;++i)
                if (a[i].paired) a[i]=Object.assign({},a[i],{paired:false})
            mode=0
        }
        selected=-1
        nodes=a
    }
    function doc(x,y) { return Qt.point((x-frame.x)/scaleFactor,(y-frame.y)/scaleFactor) }
    function begin(p) {
        origin=p
        axis=null
    }
    // A fisheye family passes through opposite poles. The circle through
    // the pen-down point has its centre on the perpendicular bisector.
    function choose(p) {
        const dx=p.x-origin.x, dy=p.y-origin.y
        if (Math.hypot(dx,dy)*scaleFactor<2) return
        let best=-1
        function consider(x,y,circle) {
            const len=Math.hypot(x,y)
            if (!len) return
            const u=x/len,v=y/len
            const score=Math.abs(circle ? dx*v-dy*u : dx*u+dy*v)
            if (score>best) { best=score; axis={u:u,v:v,r:circle?len:0} }
        }
        for (const n of references) {
            const x=origin.x-n.x,y=origin.y-n.y
            if (!n.fish) {
                if (Math.hypot(x,y)*scaleFactor<2) consider(dx,dy,false)
                else consider(x,y,false)
            } else {
                const k=(x*x+y*y-radius*radius)/2
                if (Math.abs(y)<0.001) consider(1,0,false)
                else consider(x,y-k/y,true)
                if (Math.abs(x)<0.001) consider(0,1,false)
                else consider(x-k/x,y,true)
            }
        }
    }
    function move(p) {
        if (!axis) choose(p)
        const a=axis
        if (!a) { view.projectPoint(origin); return }
        const dx=p.x-origin.x,dy=p.y-origin.y
        if (a.r) {
            const x=dx+a.u*a.r,y=dy+a.v*a.r
            const f=a.r/Math.max(0.00001,Math.hypot(x,y))-1
            view.projectPoint(Qt.point(p.x+x*f,p.y+y*f))
        } else {
            const t=dx*a.u+dy*a.v
            view.projectPoint(Qt.point(origin.x+t*a.u,origin.y+t*a.v))
        }
    }
    function closeBar() {
        if (editingId) client.clearLayerBlendPreview()
        panel=0;nodes=[];selected=-1;editingId=0
        view.forceActiveFocus()
    }
    onFocusedChanged:if (editingId && focused?.id!==editingId) closeBar()
    onVisibleChanged:if (!visible) {
        if (editingId) client.clearLayerBlendPreview()
        editingId=0;panel=0
    }
    onFrameChanged: { grid.requestPaint() }
    onNodesChanged:grid.requestPaint()
    onSelectedChanged:grid.requestPaint()
    onPanelChanged:grid.requestPaint()
    Canvas {
        id:grid
        anchors.fill:parent
        visible:root.panel===1
        onVisibleChanged:if (visible) requestPaint()
        onPaint: {
            const c=getContext("2d"),f=root.frame,k=root.scaleFactor
            c.reset()
            if (k<=0) return
            c.save()
            c.beginPath();c.rect(0,0,width,height);c.clip()
            for (let i=0;i<root.nodes.length;++i) {
                const n=root.nodes[i],x=f.x+k*n.x,y=f.y+k*n.y,r=k*root.radius
                c.save();c.translate(x,y)
                c.strokeStyle=n.color;c.globalAlpha=root.panel===1 && i===root.selected ? .85 : .46
                c.beginPath()
                if (!n.fish) {
                    const length=Math.hypot(Math.max(Math.abs(x),Math.abs(width-x)),Math.max(Math.abs(y),Math.abs(height-y)))+2
                    for (let j=0;j<n.density;++j) {
                        const a=j*Math.PI/n.density,u=length*Math.cos(a),v=length*Math.sin(a)
                        c.moveTo(-u,-v);c.lineTo(u,v)
                    }
                } else {
                    c.arc(0,0,r,0,2*Math.PI)
                    // Draw only the two halves inside the lens, in local coordinates.
                    // A transformed clip on a full circle clips the wrong quadrant on Qt.
                    for (let side=0;side<2;++side) {
                        if (side) {c.moveTo(0,-r);c.lineTo(0,r)}
                        else {c.moveTo(-r,0);c.lineTo(r,0)}
                        for (let j=1;j<n.density;++j) {
                            const a=j*Math.PI/(2*n.density), k=4*r*Math.tan(a/4)/(3*Math.sin(a))
                            const u=r-k*Math.cos(a)
                            for (const sign of [-1,1]) {
                                const d=sign*r*Math.tan(a/2),v=sign*k*Math.sin(a)
                                if (side) {
                                    c.moveTo(0,-r)
                                    c.bezierCurveTo(v,-u,d,-k,d,0)
                                    c.bezierCurveTo(d,k,v,u,0,r)
                                } else {
                                    c.moveTo(-r,0)
                                    c.bezierCurveTo(-u,v,-k,d,0,d)
                                    c.bezierCurveTo(k,d,u,v,r,0)
                                }
                            }
                        }
                    }
                }
                c.stroke();c.restore()
            }
            c.restore()
        }
    }
    MouseArea {
        anchors.fill:parent
        visible:root.panel!==0
        enabled:!root.view.spacePanning
        cursorShape:Qt.ArrowCursor
        property int dragIndex:-1
        onPressed:mouse=>{
            dragIndex=-1
            const list=root.nodes
            const p=root.doc(mouse.x,mouse.y)
            for (let i=list.length-1;i>=0;--i) {
                if (Math.hypot(p.x-list[i].x,p.y-list[i].y)*root.scaleFactor<12) {
                    dragIndex=i
                    break
                }
            }
            root.selected=dragIndex
            if (root.current) root.mode=root.current.fish ? 2 : root.current.paired ? 1 : 0
        }
        onDoubleClicked:mouse=>{
            if (root.panel===1 && dragIndex<0 && mouse.x>=root.frame.x && mouse.x<=root.frame.x+root.frame.width &&
                    mouse.y>=root.frame.y && mouse.y<=root.frame.y+root.frame.height) {
                root.add(root.doc(mouse.x,mouse.y),false)
                dragIndex=root.selected
            }
        }
        onPositionChanged:mouse=>{
            if (!pressed || dragIndex<0) return
            const p=root.doc(mouse.x,mouse.y)
            if (!root.current || root.selected!==dragIndex) return
            const a=root.nodes.slice()
            const dy=p.y-root.current.y
            a[dragIndex]=Object.assign({},root.current,{x:p.x,y:p.y,moved:true})
            if (root.current.paired && !(mouse.modifiers & Qt.ControlModifier)) {
                for (let i=0;i<a.length;++i) {
                    if (i!==dragIndex && a[i].paired) a[i]=Object.assign({},a[i],{y:a[i].y+dy})
                }
            }
            root.nodes=a
        }
    }
    Repeater {
        model:root.panel===1 ? root.nodes : []
        Rectangle {
            required property int index
            required property var modelData
            x:root.frame.x+modelData.x*root.scaleFactor-width/2
            y:root.frame.y+modelData.y*root.scaleFactor-height/2
            width:14;height:14;radius:7
            color:"white";border.width:2;border.color:modelData.color || "#327afa"
            Rectangle {
                anchors.centerIn:parent;width:6;height:6;radius:3;color:parent.border.color
                visible:parent.index===root.selected
            }
        }
    }
    Rectangle {
        visible:root.panel!==0
        anchors.horizontalCenter:parent.horizontalCenter;y:14
        height:46;width:row.implicitWidth+24;radius:7;color:Theme.surface;border.color:Theme.controlEdge
        scale:Math.min(1,(parent.width-8)/width)
        MouseArea { anchors.fill:parent; acceptedButtons:Qt.AllButtons;hoverEnabled:true }
        Row {
            id:row; anchors.centerIn:parent;spacing:7
            Repeater {
                model:[Theme.t("散点透视"),Theme.t("二点透视"),Theme.t("鱼眼透视")]
                SettingsButton {
                    required property int index
                    required property string modelData
                    text:modelData;flatAction:true
                    checked:root.mode===index
                    onClicked:root.setMode(index)
                }
            }
            Row {
                visible:root.panel===1 && !!root.current;spacing:5
                Rectangle {
                    width:36;height:20;radius:3;y:4;border.color:Theme.controlEdge
                    color:root.current?.color ?? "#528fff"
                    MouseArea {anchors.fill:parent;onClicked:picker.openColor(parent.color)}
                }
                Label { text:Theme.t("密度");height:28;verticalAlignment:Text.AlignVCenter;color:Theme.strongText }
                Controls.CompactSlider {
                    width:110;height:28;from:4;to:64;stepSize:1
                    value:root.current?.density ?? 16
                    onMoved:root.change("density",Math.round(value))
                }
                Label { text:root.current?.density ?? 16;height:28;width:20;verticalAlignment:Text.AlignVCenter;color:Theme.strongText }
                SettingsButton {text:Theme.t("删除");flatAction:true;onClicked:root.removeNode()}
            }
            SettingsButton {text:Theme.t("取消");visible:root.panel===1;onClicked:root.closeBar()}
            SettingsButton {text:Theme.t("完成");primary:true;enabled:root.nodes.length>0;onClicked:root.save()}
        }
    }
    Rectangle {
        visible:root.panel===1
        anchors.horizontalCenter:parent.horizontalCenter;anchors.bottom:parent.bottom;anchors.bottomMargin:18
        width:hint.implicitWidth+24;height:34;color:Theme.surface;radius:6
        Label {
            id:hint;anchors.centerIn:parent;color:Theme.strongText
            text:Theme.t("双击空白处添加透视点")
        }
    }
    SharedColorPicker {
        id:picker
        transientParent:root.Window.window
        onPreviewChanged:(enabled,value)=>{
            if (root.panel===1 && root.current) root.change("color",enabled ? value.toString() : original.toString())
        }
        onAcceptedColor:value=>root.change("color",value.toString())
    }
    Shortcut {
        sequence:"Delete"
        enabled:root.visible && root.panel===1 && !picker.visible
        onActivated:root.removeNode()
    }
    Shortcut {sequence:"Escape";enabled:root.visible && (root.panel!==0);onActivated:root.closeBar()}
}

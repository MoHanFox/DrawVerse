import QtQuick
import QtQuick.Controls
import "../theme"

Item {
    id:tool
    required property var canvas
    required property var controller
    property bool active:false
    property bool drafting:false
    property bool replacing:false
    property int boxWidth:0
    property int boxHeight:0
    property var pending:null
    readonly property bool hasText: drafting && (input.length>0 || input.inputMethodComposing)
    function resumeInput(){if(visible)(drafting?input:tool).forceActiveFocus()}
    property bool spaceHeld:false
    property bool insertSpace:false
    function navigationKey(e){
        if(e.key!==Qt.Key_Space || input.inputMethodComposing)return
        e.accepted=true
        if(!e.isAutoRepeat && !spaceHeld){
            spaceHeld=true
            insertSpace=drafting && input.activeFocus
        }
    }
    function releaseSpace(e){
        if(e.key!==Qt.Key_Space || !spaceHeld)return
        e.accepted=true
        if(e.isAutoRepeat)return
        spaceHeld=false
        if(insertSpace && drafting && input.activeFocus){
            input.remove(input.selectionStart,input.selectionEnd)
            input.insert(input.cursorPosition," ")
        }
        insertSpace=false
    }
    onVisibleChanged:spaceHeld=false
    onActiveFocusChanged:if(!activeFocus && !input.activeFocus)spaceHeld=false
    Keys.onPressed:e=>navigationKey(e)
    Keys.onReleased:e=>releaseSpace(e)
    MouseArea {
        anchors.fill:parent;z:100
        acceptedButtons:tool.spaceHeld || pressed ? Qt.LeftButton|Qt.MiddleButton : Qt.MiddleButton
        hoverEnabled:tool.spaceHeld
        cursorShape:pressed?Qt.ClosedHandCursor:tool.spaceHeld?Qt.OpenHandCursor:Qt.IBeamCursor
        property point last
        onPressed:m=>{tool.insertSpace=false;last=Qt.point(m.x,m.y)}
        onPositionChanged:m=>{
            if(!pressed)return
            tool.canvas.panBy(m.x-last.x,m.y-last.y)
            last=Qt.point(m.x,m.y)
        }
        onWheel:w=>{
            tool.insertSpace=false
            const delta=w.angleDelta.y || w.pixelDelta.y
            tool.canvas.zoomAt(Math.pow(1.15,delta/120),Qt.point(w.x,w.y))
            w.accepted=true
        }
    }
    function editLayer(id,x,y){
        if(drafting || controller.drawing)return
        activate()
        pending={id:id,x:x,y:y}
        if(controller.activeLayer!==id)controller.selectLayer(id)
        else openPending()
    }
    onSelectedChanged:if(pending)Qt.callLater(openPending)
    function openPending(){
        if(!pending || !editable || pending.id!==selected.id)return
        const hit=pending
        pending=null
        begin(0,0,true)
        if(hit.x!==undefined)Qt.callLater(()=>{
            const p=input.mapFromItem(tool,hit.x,hit.y)
            input.cursorPosition=input.positionAt(p.x,p.y)
            input.deselect()
        })
    }
    property var sourceId:0
    property real docX:0
    property real docY:0
    property int pixels:64
    property string family:Qt.application.font.family
    property bool previewingInk:false
    property color previewInk
    property int previewCursor:-1
    function previewColor(show,c){
        previewInk=c
        previewingInk=show && drafting && input.length>0
        if(previewingInk && input.selectionStart===input.selectionEnd){
            previewCursor=input.cursorPosition
            input.selectAll()
        }else if(!previewingInk && previewCursor>=0){
            input.deselect()
            input.cursorPosition=previewCursor
            previewCursor=-1
        }
    }
    property color ink:controller.brushColor
    property int alignment:0
    property int vertical:0
    property int tracking:0
    property int leading:0
    property int baseSize:64
    property string baseFamily:family
    property color baseColor:ink
    function spacing(h,v){
        tracking=h;leading=v
        if(drafting)controller.textSpacing(input.textDocument,h,v)
    }
    readonly property var selected:controller.layers.find(l=>l.id===controller.activeLayer)
    readonly property bool editable:!!selected && !!selected.lettering && !!selected.lettering.body
    visible:active && enabled
    clip:true
    function activate(){
        controller.activateBrush()
        active=true
        tool.forceActiveFocus()
        if(drafting) input.forceActiveFocus()
    }
    function begin(x,y,existing){
        if(!existing)ink=controller.brushColor
        replacing=existing
        sourceId=controller.activeLayer
        const data=existing?selected.lettering:null
        docX=existing?data.x+selected.offsetX:Math.round((x-canvas.documentRect.x)/canvas.zoom)
        docY=existing?data.y+selected.offsetY:Math.round((y-canvas.documentRect.y)/canvas.zoom)
        boxWidth=existing?(data.boxWidth||0):0
        boxHeight=existing?(data.boxHeight||0):0
        alignment=existing?data.alignment:alignment
        vertical=existing?(data.vertical||0):vertical
        tracking=existing?(data.tracking||0):tracking
        leading=existing?(data.leading||0):leading
        baseSize=pixels;baseFamily=family;baseColor=ink
        drafting=true
        input.clear()
        if(existing)controller.loadText(input.textDocument,data)
        spacing(tracking,leading)
        input.forceActiveFocus()
        if(existing)input.selectAll()
    }
    function apply(key,value){
        if(drafting && input.length)controller.formatText(input.textDocument,input.selectionStart,input.selectionEnd,key,value)
        if(key==="size")pixels=value
        if(key==="family")family=value
        if(key==="color")ink=value
        if(drafting && !input.length){baseSize=pixels;baseFamily=family;baseColor=ink}
        if(drafting)input.forceActiveFocus()
    }
    function finish(save){
        if(save && drafting)Qt.inputMethod.commit()
        if(save && drafting && input.length){
            if(sourceId!==controller.activeLayer || !controller.commitText(input.textDocument,docX,docY,replacing,alignment,vertical,tracking,leading,boxWidth,boxHeight))return
        }
        pending=null
        drafting=false
        active=true
        input.clear()
        tool.forceActiveFocus()
    }
    function leave(){
        if(drafting)finish(true)
        active=false
        canvas.forceActiveFocus()
    }
    Keys.onEscapePressed:if(tool.drafting)tool.finish(true);else tool.leave()
    MouseArea {
        anchors.fill:parent;hoverEnabled:true;cursorShape:panning?Qt.ClosedHandCursor:Qt.IBeamCursor
        property point start
        property bool panning:false
        property bool dragging:false
        onPressed:m=>{
            start=Qt.point(m.x,m.y)
            dragging=false
            panning=tool.spaceHeld || tool.canvas.spaceDown() || m.button===Qt.MiddleButton
            if(panning)tool.insertSpace=false
            else if(!tool.drafting)tool.forceActiveFocus()
        }
        onPositionChanged:m=>{
            if(pressed && (panning || tool.spaceHeld || tool.canvas.spaceDown())){
                panning=true;dragging=false;tool.insertSpace=false
                tool.canvas.panBy(m.x-start.x,m.y-start.y)
                start=Qt.point(m.x,m.y)
                return
            }
            if(pressed && !tool.drafting && Math.hypot(m.x-start.x,m.y-start.y)>5)dragging=true}
        onCanceled:{dragging=false;panning=false}
        Rectangle {
            visible:parent.dragging;color:"transparent";border.color:Theme.primaryButton
            x:Math.min(parent.start.x,parent.mouseX);y:Math.min(parent.start.y,parent.mouseY)
            width:Math.abs(parent.mouseX-parent.start.x);height:Math.abs(parent.mouseY-parent.start.y)
        }
        onReleased:m=>{
            if(panning || tool.spaceHeld || tool.canvas.spaceDown()){dragging=false;panning=false;return}
            const drag=dragging
            dragging=false
            if(tool.drafting){tool.finish(true);return}
            const r=tool.canvas.documentRect,z=tool.canvas.zoom
            const x=(start.x-r.x)/z,y=(start.y-r.y)/z
            if(x<0 || y<0 || x>=tool.controller.documentWidth || y>=tool.controller.documentHeight)return
            if(drag){
                tool.begin(Math.min(start.x,m.x),Math.min(start.y,m.y),false)
                tool.boxWidth=Math.max(8,Math.round(Math.abs(m.x-start.x)/z))
                tool.boxHeight=Math.max(8,Math.round(Math.abs(m.y-start.y)/z))
                return
            }
            if(!(m.modifiers&Qt.ShiftModifier)){
                for(const layer of tool.controller.layers){
                    const d=layer.lettering
                    if(!layer.visible || !d || !d.body || layer.effectiveLocks)continue
                    const dx=x-d.x-layer.offsetX,dy=y-d.y-layer.offsetY
                    if(dx>=0 && dy>=0 && dx<(d.width||100)*d.scale && dy<(d.height||tool.pixels)*d.scale){
                        tool.editLayer(layer.id,m.x,m.y);return
                    }
                }
            }
            tool.begin(start.x,start.y,false)
        }

    }
    Item {
        id:box;visible:tool.drafting
        x:tool.canvas.documentRect.x+tool.docX*tool.canvas.zoom-(tool.replacing || tool.boxWidth?0:input.contentWidth*tool.canvas.zoom*tool.alignment/2)
        y:tool.canvas.documentRect.y+tool.docY*tool.canvas.zoom-(tool.replacing || tool.boxWidth?0:input.contentHeight*tool.canvas.zoom*tool.vertical/2)
        width:tool.boxWidth?(tool.boxWidth+4)*tool.canvas.zoom:Math.max(70,Math.ceil(input.contentWidth*tool.canvas.zoom)+10)
        height:tool.boxWidth?(tool.boxHeight+4)*tool.canvas.zoom:Math.max(22,Math.ceil(input.contentHeight*tool.canvas.zoom)+8)
        Rectangle {
            anchors.fill:parent;color:tool.replacing?Theme.surface:"transparent"
            border.color:Theme.primaryButton;border.width:1
        }
        TextEdit {
            id:input;x:2*tool.canvas.zoom;y:x
            width:tool.boxWidth || implicitWidth
            height:tool.boxWidth?tool.boxHeight:implicitHeight
            clip:!!tool.boxWidth
            wrapMode:tool.boxWidth?TextEdit.Wrap:TextEdit.NoWrap
            verticalAlignment:[Text.AlignTop,Text.AlignVCenter,Text.AlignBottom][tool.vertical]
            scale:tool.canvas.zoom;transformOrigin:Item.TopLeft
            textFormat:TextEdit.RichText;renderType:Text.QtRendering
            font.family:tool.baseFamily;font.pixelSize:tool.baseSize;font.letterSpacing:tool.tracking
            color:tool.baseColor;selectByMouse:true;persistentSelection:true
            selectionColor:tool.previewingInk?"transparent":Theme.primaryButton;selectedTextColor:tool.previewingInk?tool.previewInk:"white"
            horizontalAlignment:[Text.AlignLeft,Text.AlignHCenter,Text.AlignRight][tool.alignment]
            onSelectionStartChanged:{
                if(tool.previewingInk || selectionStart===selectionEnd || !length)return
                const style=tool.controller.textStyle(textDocument,selectionStart)
                if(style.family) {tool.family=style.family;tool.pixels=style.size;tool.ink=style.color}
            }
            cursorDelegate:Rectangle {width:Math.max(1,1/tool.canvas.zoom);color:Theme.primaryButton}
            Keys.onEscapePressed:e=>{if(!input.inputMethodComposing)tool.finish(true)}
            Keys.onReleased:e=>tool.releaseSpace(e)
            onActiveFocusChanged:if(!activeFocus)tool.spaceHeld=false
            Keys.onPressed:e=>{
                tool.navigationKey(e)
                if((e.key===Qt.Key_Return || e.key===Qt.Key_Enter) && (e.modifiers&Qt.ControlModifier)){
                    e.accepted=true;tool.finish(true)
                }
            }
        }
        Rectangle {
            anchors.right:parent.right;anchors.bottom:parent.bottom
            width:9;height:9;color:Theme.strongText;border.color:Theme.primaryButton
            MouseArea {
                anchors.fill:parent;anchors.margins:-4;cursorShape:Qt.SizeFDiagCursor
                property real start
                property int initial
                onPressed:m=>{start=mapToItem(tool,m.x,m.y).y;initial=tool.pixels}
                onPositionChanged:m=>{if(pressed && tool.boxWidth){const p=mapToItem(box,m.x,m.y);tool.boxWidth=Math.max(8,Math.round(p.x/tool.canvas.zoom));tool.boxHeight=Math.max(8,Math.round(p.y/tool.canvas.zoom))}else if(pressed)tool.apply("size",Math.max(1,Math.min(8192,Math.round(initial+(mapToItem(tool,m.x,m.y).y-start)/tool.canvas.zoom))))}
            }
        }
    }
}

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
    property var sourceId:0
    property real docX:0
    property real docY:0
    property int pixels:64
    property string family:Qt.application.font.family
    property color ink:controller.brushColor
    property int alignment:0
    readonly property var selected:controller.layers.find(l=>l.id===controller.activeLayer)
    readonly property bool editable:!!selected && !!selected.lettering && !!selected.lettering.body
    visible:active && enabled
    clip:true
    function activate(){
        controller.activateBrush()
        active=true
        canvas.forceActiveFocus()
        if(drafting) input.forceActiveFocus()
    }
    function begin(x,y,existing){
        replacing=existing
        sourceId=controller.activeLayer
        const data=existing?selected.lettering:null
        docX=existing?data.x+selected.offsetX:Math.round((x-canvas.documentRect.x)/canvas.zoom)
        docY=existing?data.y+selected.offsetY:Math.round((y-canvas.documentRect.y)/canvas.zoom)
        alignment=existing?data.alignment:alignment
        drafting=true
        input.clear()
        if(existing)controller.loadText(input.textDocument,data)
        input.forceActiveFocus()
        if(existing)input.selectAll()
    }
    function apply(key,value){
        if(drafting && input.length)controller.formatText(input.textDocument,input.selectionStart,input.selectionEnd,key,value)
        if(key==="size")pixels=value
        if(key==="family")family=value
        if(key==="color")ink=value
        if(drafting)input.forceActiveFocus()
    }
    function finish(save){
        if(save && drafting){
            Qt.inputMethod.commit()
            if(sourceId!==controller.activeLayer || !controller.commitText(input.textDocument,docX,docY,replacing,alignment))return
        }
        drafting=false
        active=false
        input.clear()
        canvas.forceActiveFocus()
    }
    Shortcut {
        sequence:"T";context:Qt.WindowShortcut
        enabled:tool.canvas.visible && tool.enabled && !tool.controller.textInputFocused && !tool.controller.drawing
        onActivated:tool.activate()
    }
    MouseArea {
        anchors.fill:parent;cursorShape:Qt.IBeamCursor
        onClicked:m=>{
            if(tool.drafting)tool.finish(true)
            else if(tool.canvas.documentRect.contains(Qt.point(m.x,m.y)))tool.begin(m.x,m.y,false)
        }
        onWheel:w=>tool.canvas.zoomBy(w.angleDelta.y>0?1.12:1/1.12)
    }
    Item {
        id:box;visible:tool.drafting
        x:tool.canvas.documentRect.x+tool.docX*tool.canvas.zoom
        y:tool.canvas.documentRect.y+tool.docY*tool.canvas.zoom
        width:Math.max(70,Math.ceil(input.contentWidth*tool.canvas.zoom)+10)
        height:Math.max(22,Math.ceil(input.contentHeight*tool.canvas.zoom)+8)
        Rectangle {
            anchors.fill:parent;color:tool.replacing?Theme.surface:"transparent"
            border.color:Theme.primaryButton;border.width:1
        }
        TextEdit {
            id:input;x:2*tool.canvas.zoom;y:x
            scale:tool.canvas.zoom;transformOrigin:Item.TopLeft
            textFormat:TextEdit.RichText;renderType:Text.QtRendering
            font.family:tool.family;font.pixelSize:tool.pixels
            color:tool.ink;selectByMouse:true;persistentSelection:true
            selectionColor:Theme.primaryButton;selectedTextColor:"white"
            horizontalAlignment:[Text.AlignLeft,Text.AlignHCenter,Text.AlignRight][tool.alignment]
            onSelectionStartChanged:{
                if(selectionStart===selectionEnd || !length)return
                const style=tool.controller.textStyle(textDocument,selectionStart)
                if(style.family) {tool.family=style.family;tool.pixels=style.size;tool.ink=style.color}
            }
            Keys.onEscapePressed:e=>tool.finish(false)
            Keys.onPressed:e=>{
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
                onPositionChanged:m=>{if(pressed)tool.apply("size",Math.max(1,Math.min(8192,Math.round(initial+(mapToItem(tool,m.x,m.y).y-start)/tool.canvas.zoom))))}
            }
        }
    }
}

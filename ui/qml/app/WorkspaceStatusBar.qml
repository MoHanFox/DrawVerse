import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../controls"
import "../theme"
Rectangle {
    id:root;objectName:"workspaceStatusBar"
    required property var client
    required property var canvasView
    property bool hasDocument:true
    property real cornerRadius:0
    property string notice:""
    readonly property string toolName:client.transformActive?"自由变换":client.liquifyActive?"液化":canvasView && canvasView.typeEditor && canvasView.typeEditor.active?"文字工具":client.selectionTool?(client.selectionTool===5?"魔棒工具":client.selectionTool===4?"多边形套索":client.selectionTool===3?"套索":client.selectionTool===2?"椭圆选框":"矩形选框"):client.moveTool?"移动工具":client.eyedropperTool?"吸色工具":client.bucketTool?"油漆桶工具":client.smudgeTool?"涂抹工具":client.eraser?"橡皮擦工具":"画笔工具"
    readonly property string operation:client.closing?"正在关闭核心…":""
    implicitHeight:26;color:Theme.surface;radius:cornerRadius;border.color:Theme.line
    Rectangle {x:1;y:1;width:parent.width-2;height:parent.height/2;color:parent.color}
    RowLayout {
        anchors.fill:parent;anchors.leftMargin:12;anchors.rightMargin:12;spacing:12
        Label {objectName:"statusTool";text:"工具  "+root.toolName;font.pixelSize:Theme.controlSize;color:Theme.text}
        Label {objectName:"statusBrush";text:"画笔  "+root.client.brushLibrary.selectedName;font.pixelSize:Theme.controlSize;color:Theme.text;elide:Text.ElideRight;Layout.maximumWidth:190}
        Label {objectName:"statusCanvas";text:"画布  "+(root.hasDocument?root.client.documentWidth+" × "+root.client.documentHeight:"—");font.pixelSize:Theme.controlSize;color:Theme.text}
        Label {objectName:"statusLayers";text:"图层  "+(root.hasDocument?root.client.layers.filter(l=>!l.mask).length:0);font.pixelSize:Theme.controlSize;color:Theme.text}
        RowLayout {
            visible:root.notice.length>0
            Layout.fillWidth:true; Layout.minimumWidth:0; spacing:4
            Icon {name:"warning"; color:warningText.color; Layout.preferredWidth:13; Layout.preferredHeight:13}
            Label {
                id:warningText; objectName:"statusWarning"
                text:root.notice; textFormat:Text.PlainText; color:"#ff7979"; font.pixelSize:10
                Layout.fillWidth:true; Layout.minimumWidth:0; elide:Text.ElideRight
                HoverHandler {id:warningHover}
                ToolTip.visible:truncated && warningHover.hovered
                ToolTip.text:text
            }
        }
        RowLayout {
            visible:!root.notice.length && Workspace.hueDrag>0
            spacing:5
            Label {
                visible:Workspace.hueDrag===1;text:"Ctrl";font.pixelSize:10;color:Theme.text
                leftPadding:4;rightPadding:4;topPadding:1;bottomPadding:1
                background:Rectangle {radius:3;color:Theme.raised;border.color:Theme.controlEdge}
            }
            Icon {visible:Workspace.hueDrag===2;name:"layerLock";width:12;height:12;color:"#75adff"}
            Label {text:Workspace.hueDrag===2?"已锁定视觉明度":"保持视觉明度";color:Workspace.hueDrag===2?"#75adff":Theme.text;font.pixelSize:10}
        }
        Label {text:root.operation;visible:!root.notice.length && text.length>0;font.pixelSize:Theme.controlSize;color:Theme.muted;elide:Text.ElideRight;Layout.fillWidth:visible}
        ToolButton {text:"取消文件任务";font.pixelSize:Theme.controlSize;implicitHeight:22;visible:root.client.fileBusy;onClicked:root.client.cancelFile()}
        Item {visible:!root.notice.length;Layout.fillWidth:true}
        RowLayout {
            spacing:4
            IconButton {objectName:"statusZoomOut";glyph:"zoomOut";tooltip:"缩小";implicitWidth:20;implicitHeight:20;padding:6;enabled:root.hasDocument && root.canvasView;onClicked:root.canvasView.zoomBy(1/1.15)}
            Label {objectName:"statusZoom";font.family:Theme.numberFamily;text:root.hasDocument && root.canvasView?(root.canvasView.zoom*100).toFixed(1)+"%":"—";font.pixelSize:Theme.controlSize;color:Theme.text;horizontalAlignment:Text.AlignHCenter;Layout.preferredWidth:46;background:Rectangle {color:Theme.raised;radius:2}}
            IconButton {objectName:"statusZoomIn";glyph:"zoomIn";tooltip:"放大";implicitWidth:20;implicitHeight:20;padding:6;enabled:root.hasDocument && root.canvasView;onClicked:root.canvasView.zoomBy(1.15)}
            ToolButton {objectName:"statusFit";text:"适配";font.pixelSize:Theme.controlSize;implicitHeight:20;padding:3;enabled:root.hasDocument && root.canvasView;onClicked:root.canvasView.fitToView();background:Rectangle {color:parent.hovered?Theme.hover:"transparent";radius:2}}
        }
    }
}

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
    readonly property string toolName:client.transformActive?Theme.t("自由变换"):client.liquifyActive?Theme.t("液化"):canvasView && canvasView.typeEditor && canvasView.typeEditor.active?Theme.t("文字工具"):client.selectionTool?(client.selectionTool===5?Theme.t("魔棒工具"):client.selectionTool===4?Theme.t("多边形套索"):client.selectionTool===3?Theme.t("套索"):client.selectionTool===2?Theme.t("椭圆选框"):Theme.t("矩形选框")):client.moveTool?Theme.t("移动工具"):client.eyedropperTool?Theme.t("吸色工具"):client.bucketTool?Theme.t("油漆桶工具"):client.smudgeTool?Theme.t("涂抹工具"):client.eraser?Theme.t("橡皮擦工具"):Theme.t("画笔工具")
    readonly property string operation:client.closing?Theme.t("正在关闭核心…"):""
    implicitHeight:26;color:Theme.surface;radius:cornerRadius;border.color:Theme.line
    Rectangle {x:1;y:1;width:parent.width-2;height:parent.height/2;color:parent.color}
    RowLayout {
        anchors.fill:parent;anchors.leftMargin:12;anchors.rightMargin:12;spacing:12
        Label {objectName:"statusTool";text:Theme.t("工具  ")+root.toolName;font.pixelSize:Theme.controlSize;color:Theme.text}
        Label {objectName:"statusBrush";text:Theme.t("画笔  ")+root.client.brushLibrary.selectedName;font.pixelSize:Theme.controlSize;color:Theme.text;elide:Text.ElideRight;Layout.maximumWidth:190}
        Label {objectName:"statusCanvas";text:Theme.t("画布  ")+(root.hasDocument?root.client.documentWidth+" × "+root.client.documentHeight:"—");font.pixelSize:Theme.controlSize;color:Theme.text}
        Label {objectName:"statusLayers";text:Theme.t("图层  ")+(root.hasDocument?root.client.layers.filter(l=>!l.mask).length:0);font.pixelSize:Theme.controlSize;color:Theme.text}
        Label {text:root.operation;visible:text.length>0;font.pixelSize:Theme.controlSize;color:Theme.muted;elide:Text.ElideRight;Layout.fillWidth:visible}
        ToolButton {text:Theme.t("取消文件任务");font.pixelSize:Theme.controlSize;implicitHeight:22;visible:root.client.fileBusy;onClicked:root.client.cancelFile()}
        Item {Layout.fillWidth:true}
        RowLayout {
            spacing:4
            IconButton {objectName:"statusZoomOut";glyph:"zoomOut";tooltip:Theme.t("缩小");implicitWidth:20;implicitHeight:20;padding:6;enabled:root.hasDocument && root.canvasView;onClicked:root.canvasView.zoomBy(1/1.15)}
            Label {objectName:"statusZoom";font.family:Theme.numberFamily;text:root.hasDocument && root.canvasView?(root.canvasView.zoom*100).toFixed(1)+"%":"—";font.pixelSize:Theme.controlSize;color:Theme.text;horizontalAlignment:Text.AlignHCenter;Layout.preferredWidth:46;background:Rectangle {color:Theme.raised;radius:2}}
            IconButton {objectName:"statusZoomIn";glyph:"zoomIn";tooltip:Theme.t("放大");implicitWidth:20;implicitHeight:20;padding:6;enabled:root.hasDocument && root.canvasView;onClicked:root.canvasView.zoomBy(1.15)}
            ToolButton {objectName:"statusFit";text:Theme.t("适配");font.pixelSize:Theme.controlSize;implicitHeight:20;padding:3;enabled:root.hasDocument && root.canvasView;onClicked:root.canvasView.fitToView();background:Rectangle {color:parent.hovered?Theme.hover:"transparent";radius:2}}
        }
    }
}

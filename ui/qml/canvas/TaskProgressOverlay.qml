import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../theme"
import "../controls"

Item {
    id:root
    required property var controller
    property bool brushOnly:false
    property int packages:1
    property int current:1
    objectName:brushOnly?"brushImportProgress":"longTaskProgress"
    readonly property var progress:controller ? controller.computationProgress : ({})
    readonly property string packageName:controller ? controller.importingBrushName : ""
    readonly property string transfer:!brushOnly && controller ? controller.transferTask : ""
    property bool delayed:false
    Component.onCompleted:if(transfer.length)delay.restart()
    onTransferChanged:{
        if(!delay)return
        delay.stop()
        delayed=false
        if(transfer.length)delay.start()
    }
    Timer {id:delay;interval:root.controller?root.controller.longTaskDelay:1000;onTriggered:root.delayed=true}
    readonly property bool computing:!brushOnly && controller && controller.longTaskVisible
    readonly property bool measured:computing && progress.total>0
    readonly property real fraction:measured?Math.min(1,(progress.completed||0)/progress.total):brushOnly?(current-1)/Math.max(1,packages):0
    readonly property var task:brushOnly?["importBrush",Theme.t("正在导入笔刷   ")+packageName]:
        computing?([[],["transform",Theme.t("正在应用变换")],["liquify",Theme.t("正在应用液化")],["photo",Theme.t("正在翻转图像")]][progress.kind] || ["settings",Theme.t("正在处理")]):
        (({perspective:["settings",Theme.t("正在生成透视辅助图层")],filter:["settings",Theme.t("正在应用滤镜")],create:["newPage",Theme.t("正在创建画布")],open:["folder",Theme.t("正在打开文件")],place:["imageImport",Theme.t("正在置入图片")],save:["saveFile",Theme.t("正在保存文件")],
           copy:["copyLayers",Theme.t("正在复制图层")],cut:["cutLayers",Theme.t("正在剪切图层")],paste:["clipboard",Theme.t("正在粘贴图层")]})[transfer] || ["photo",Theme.t("正在处理")])
    visible:brushOnly?packageName.length>0:!packageName.length && (computing || (delayed && !!transfer))
    MouseArea {anchors.fill:parent;enabled:root.computing;acceptedButtons:Qt.AllButtons}
    Rectangle {
        anchors.horizontalCenter:parent.horizontalCenter
        anchors.bottom:parent.bottom;anchors.bottomMargin:root.brushOnly?44:16
        width:Math.min(340,Math.max(0,parent.width-24));height:64;radius:8
        color:Theme.surface;border.color:Theme.controlEdge
        RowLayout {
            anchors {left:parent.left;right:parent.right;top:parent.top;margins:14;topMargin:10}
            spacing:9
            Rectangle {
                implicitWidth:28;implicitHeight:28;radius:6;color:Theme.hover
                Icon {anchors.centerIn:parent;name:root.task[0];width:17;height:17;color:Theme.strongText}
            }
            Label {Layout.fillWidth:true;Layout.minimumWidth:0;elide:Text.ElideMiddle;text:root.task[1];textFormat:Text.PlainText;color:Theme.strongText;font.pixelSize:12}
            Label {objectName:"longTaskPhase";visible:root.computing && !!text;text:root.computing?([Theme.t("准备计算"),Theme.t("生成图像"),Theme.t("更新选区"),"",Theme.t("保存撤销记录")][root.progress.phase] || ""):"";color:Theme.muted;font.pixelSize:10}
            Label {visible:!!text;text:root.measured?Math.floor(root.fraction*100)+"%":root.brushOnly && root.packages>1?root.current+" / "+root.packages:"";color:Theme.muted}
        }
        Rectangle {
            objectName:"longTaskBar"
            x:15;y:48;width:Math.max(0,parent.width-30);height:3;radius:1.5;clip:true;color:Theme.controlEdge
            Rectangle {id:completed;width:parent.width*root.fraction;height:3;color:Theme.primaryButton}
            Item {
                visible:!root.measured
                x:completed.width;width:parent.width/Math.max(1,root.packages);height:3;clip:true
                Rectangle {
                    id:pulse;width:Math.max(6,parent.width*.34);height:3;color:"#76aaff"
                    NumberAnimation on x {from:-pulse.width;to:pulse.parent.width;duration:1050;loops:Animation.Infinite;running:root.visible && !root.measured}
                }
            }
        }
    }
}

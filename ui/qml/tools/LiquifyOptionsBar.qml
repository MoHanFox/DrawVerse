import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../controls"
import "../theme"
import "../preferences"

RowLayout {
    id:root;objectName:"liquifyOptionsBar"
    required property var controller
    readonly property bool canAct:!controller.liquifyBusy && !controller.drawing
    spacing:8
    Flickable {
        id:scroller
        Layout.fillWidth:true;Layout.fillHeight:true;Layout.minimumWidth:0
        implicitWidth:content.implicitWidth
        contentWidth:content.implicitWidth;contentHeight:height;clip:true
        WheelHandler {
            target:null;enabled:scroller.contentWidth>scroller.width
            onWheel:event=>{
                const d=event.pixelDelta.x || event.pixelDelta.y || (event.angleDelta.x || event.angleDelta.y)*.65
                scroller.contentX=Math.max(0,Math.min(scroller.contentWidth-scroller.width,scroller.contentX-d))
                event.accepted=true
            }
        }
        flickableDirection:Flickable.HorizontalFlick;boundsBehavior:Flickable.StopAtBounds
        RowLayout {
            id:content;height:root.height;spacing:5
            Repeater {
                model:[{key:"Push",title:Theme.t("推拉"),icon:"liquifyPush",tool:0},{key:"Bloat",title:Theme.t("膨大"),icon:"liquifyBloat",tool:1},{key:"Twirl",title:Theme.t("扭曲"),icon:"liquifyTwirl",tool:2},{key:"Reconstruct",title:Theme.t("重建"),icon:"liquifyReconstruct",tool:3}]
                delegate:ToolButton {
                    id:toolButton;required property var modelData
                    objectName:"liquify"+modelData.key;implicitWidth:52;implicitHeight:26;padding:4
                    enabled:root.canAct;checkable:true;checked:root.controller.liquifyTool===modelData.tool
                    background:Rectangle {radius:4;color:toolButton.checked?Theme.selected:toolButton.hovered?Theme.hover:"transparent"}
                    contentItem:RowLayout {spacing:3;Icon {name:toolButton.modelData.icon;Layout.preferredWidth:14;Layout.preferredHeight:14;color:toolButton.enabled?Theme.text:Theme.disabled}Label {text:toolButton.modelData.title;color:toolButton.enabled?Theme.text:Theme.disabled;font.pixelSize:10}}
                    onClicked:root.controller.liquifyTool=modelData.tool
                    ToolTip.delay:1000;ToolTip.visible:hovered
                    ToolTip.text:modelData.tool===0?Theme.t("拖动像素，强度控制推动量"):modelData.tool===1?Theme.t("按住使像素向外膨大，速度控制持续变化"):modelData.tool===2?Theme.t("按住顺时针扭曲，速度控制旋转"):Theme.t("局部恢复原始形状，强度控制恢复比例")
                }
            }
            Rectangle {Layout.preferredWidth:1;Layout.preferredHeight:22;color:Theme.line}
            Repeater {
                model:[{key:"Size",title:Theme.t("尺寸"),property:"liquifySize",max:15000,unit:"px",tip:Theme.t("液化笔刷直径（像素）")},{key:"Strength",title:Theme.t("强度"),property:"liquifyStrength",max:100,unit:"%",tip:Theme.t("每次推动、膨大、扭曲或重建的幅度")},{key:"Density",title:Theme.t("密度"),property:"liquifyDensity",max:100,unit:"%",tip:Theme.t("中心影响区域与边缘衰减；越高中心影响区域越宽、边缘更硬")},{key:"Speed",title:Theme.t("速度"),property:"liquifySpeed",max:100,unit:"%",tip:Theme.t("按住膨大、扭曲时每秒变化的速度")}]
                delegate:RowLayout {
                    id:parameter;required property var modelData;spacing:3
                    readonly property bool usable:!root.controller.liquifyBusy && !root.controller.drawing && (modelData.key!=="Speed" || root.controller.liquifyTool===1 || root.controller.liquifyTool===2)
                    Label {id:valueCaption; text:parameter.modelData.title;Layout.preferredWidth:24;color:parameter.usable?Theme.text:Theme.disabled;font.pixelSize:10}
                    CompactSpinBox {
                        visible:parameter.modelData.unit==="px"; enabled:visible && parameter.usable
                        scrubLabel:visible ? valueCaption : null
                        objectName:visible ? "liquifySizeInput" : ""
                        Layout.preferredWidth:66; implicitHeight:20; editable:true
                        from:1; to:parameter.modelData.max; value:root.controller[parameter.modelData.property]
                        onValueModified:root.controller[parameter.modelData.property]=value
                        tooltip:parameter.modelData.tip
                    }
                    Label {visible:parameter.modelData.unit==="px";text:"px";color:Theme.muted;font.pixelSize:9}
                    LayerPercent {
                        visible:parameter.modelData.unit==="%"; enabled:visible && parameter.usable
                        objectName:visible ? "liquify"+parameter.modelData.key : ""
                        Layout.preferredWidth:60; minimumPercent:1; scrubLabel:visible ? valueCaption : null
                        fraction:root.controller[parameter.modelData.property]/100
                        onCommitted:amount=>root.controller[parameter.modelData.property]=Math.round(amount*100)
                        tooltip:parameter.modelData.tip
                    }
                }
            }
            IconButton {objectName:"liquifyPressure";glyph:"pressure";implicitWidth:24;implicitHeight:24;padding:3;enabled:!root.controller.liquifyBusy && !root.controller.drawing;checkable:true;checked:root.controller.liquifyPressure;tooltip:checked?Theme.t("压感已开启：压力控制液化强度"):Theme.t("压感已关闭：点击开启");onToggled:root.controller.liquifyPressure=checked}
            CompactCheckBox {objectName:"liquifyFocus";text:Theme.t("隐藏其他图层");enabled:!root.controller.liquifyBusy && !root.controller.drawing;checked:root.controller.liquifyFocus;font.pixelSize:10;onClicked:{const value=checked;Qt.callLater(()=>root.controller.liquifyFocus=value)}
                tooltip:Theme.t("临时隐藏其他图层；退出液化后恢复原来的图层显示")}
        }
        ScrollBar.horizontal:ScrollBar {height:3;policy:ScrollBar.AsNeeded}
    }
    SettingsButton {
        objectName:"liquifyReset";text:Theme.t("重置");flatAction:true;enabled:root.canAct
        onClicked:root.controller.resetLiquify()
        ToolTip.delay:1000;ToolTip.visible:hovered;ToolTip.text:Theme.t("恢复本次全部变形，继续液化")
    }
    SettingsButton {
        objectName:"liquifyCancel";text:Theme.t("取消");enabled:root.canAct
        onClicked:root.controller.finishLiquify(false)
        ToolTip.delay:1000;ToolTip.visible:hovered;ToolTip.text:Theme.t("丢弃本次液化并退出")
    }
    SettingsButton {
        objectName:"liquifyCommit";text:Theme.t("确定");primary:true;enabled:root.canAct
        onClicked:root.controller.finishLiquify(true)
        ToolTip.delay:1000;ToolTip.visible:hovered;ToolTip.text:Theme.t("提交为一条液化历史并退出")
    }
}

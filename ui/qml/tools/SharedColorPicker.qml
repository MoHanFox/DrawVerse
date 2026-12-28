import QtQuick
import QtQuick.Controls
import QtQuick.Window
import QtQuick.Layouts
import DrawVerse 1.0
import "../theme"
import "../color/Lab.js" as Lab
import "../controls"
import "../preferences"
import "../windows"

PanelWindow {
    id:picker
    signal previewChanged(bool enabled,color value)
    signal acceptedColor(color value)
    readonly property bool previewEnabled:preview.checked
    function openColor(c) {
        original=c
        readColor(original)
        show()
        requestActivate()
        contentItem.forceActiveFocus()
    }
    property color original:"white"
    ColorWheel {id:hueSolver;visible:false}
    property real hue:0
    property real sat:0
    property real value:1
    readonly property color tint:Qt.hsva(hue,sat,value,1)
    readonly property var channels:[hue*360,sat*100,value*100,tint.r*255,tint.g*255,tint.b*255].concat(Lab.fromColor(tint))
    function readColor(c){
        if(c.hsvHue>=0)hue=c.hsvHue
        sat=c.hsvSaturation
        value=c.hsvValue
    }
    function change(i,n){
        if(i===0)hue=n/360
        else if(i===1)sat=n/100
        else if(i===2)value=n/100
        else if(i>=6)readColor(Lab.withChannel(channels.slice(6),i-6,n))
        else readColor(Qt.rgba(i===3?n/255:tint.r,i===4?n/255:tint.g,i===5?n/255:tint.b,1))
    }
    flags:Qt.Dialog|Qt.FramelessWindowHint;modality:Qt.ApplicationModal
    width:542;height:470;color:"transparent";title:Theme.t("拾色器")
    function updatePreview(){
        previewChanged(visible && preview.checked,tint)
    }
    onVisibleChanged:updatePreview()
    onTintChanged:if(visible)updatePreview()
    Rectangle {y:28;width:parent.width;height:parent.height-28;color:Theme.surface}
    Rectangle {
        width:parent.width;height:28;color:Theme.floatingPanelBar
        Label {anchors.left:parent.left;anchors.leftMargin:12;anchors.verticalCenter:parent.verticalCenter;text:picker.title;color:Theme.text;font.pixelSize:Theme.controlSize}
        MouseArea {anchors.fill:parent;anchors.rightMargin:28;onPressed:picker.startSystemMove()}
        ToolButton {
            id:closeButton;anchors.right:parent.right;width:28;height:28;hoverEnabled:true
            background:Rectangle {color:closeButton.hovered?"#e81123":"transparent"}
            contentItem:Text {text:"×";color:closeButton.hovered?"white":Theme.text;font.pixelSize:16;horizontalAlignment:Text.AlignHCenter;verticalAlignment:Text.AlignVCenter}
            onClicked:picker.hide()
        }
    }
    ColumnLayout {
        anchors.fill:parent;anchors.margins:14;anchors.topMargin:40;spacing:12
        RowLayout {
            spacing:15
            Rectangle {
                Layout.preferredWidth:348;Layout.preferredHeight:348
                gradient:Gradient {
                    orientation:Gradient.Horizontal
                    GradientStop {position:0;color:"white"}
                    GradientStop {position:1;color:Qt.hsva(picker.hue,1,1,1)}
                }
                Rectangle {
                    anchors.fill:parent
                    gradient:Gradient {
                        GradientStop {position:0;color:"#00000000"}
                        GradientStop {position:1;color:"black"}
                    }
                }
                Rectangle {
                    x:picker.sat*parent.width-6;y:(1-picker.value)*parent.height-6
                    width:12;height:12;radius:6;color:"transparent";border.color:"black"
                    Rectangle {anchors.fill:parent;anchors.margins:1;radius:5;color:"transparent";border.color:"white"}
                }
                MouseArea {
                    anchors.fill:parent;cursorShape:Qt.CrossCursor
                    function pick(m){
                        picker.contentItem.forceActiveFocus()
                        const saturation=Math.max(0,Math.min(1,m.x/width))
                        if(m.modifiers & Qt.ControlModifier){
                            const next=hueSolver.shiftSaturation(picker.tint,picker.hue,saturation)
                            picker.sat=next.hsvSaturation
                            picker.value=next.hsvValue
                        }else{
                            hueSolver.endHueDrag()
                            picker.sat=saturation
                            picker.value=Math.max(0,Math.min(1,1-m.y/height))
                        }
                    }
                    onPressed:m=>{hueSolver.endHueDrag();pick(m)}
                    onReleased:hueSolver.endHueDrag()
                    onCanceled:hueSolver.endHueDrag()
                    onPositionChanged:m=>{if(pressed)pick(m)}
                }
            }
            Rectangle {
                Layout.preferredWidth:18;Layout.preferredHeight:348
                gradient:Gradient {
                    GradientStop {position:0;color:"#ff0000"}
                    GradientStop {position:1/6;color:"#ff00ff"}
                    GradientStop {position:2/6;color:"#0000ff"}
                    GradientStop {position:0.5;color:"#00ffff"}
                    GradientStop {position:4/6;color:"#00ff00"}
                    GradientStop {position:5/6;color:"#ffff00"}
                    GradientStop {position:1;color:"#ff0000"}
                }
                Label {x:-10;y:(1-picker.hue)*parent.height-height/2;text:"▶";color:Theme.strongText;font.pixelSize:Theme.controlSize}
                Label {x:parent.width+2;y:(1-picker.hue)*parent.height-height/2;text:"◀";color:Theme.strongText;font.pixelSize:Theme.controlSize}
                MouseArea {
                    anchors.fill:parent
                    function pick(m){
                        picker.contentItem.forceActiveFocus()
                        const h=Math.max(0,Math.min(1,1-m.y/height))
                        const lock=!!(m.modifiers & Qt.ControlModifier)
                        const next=hueSolver.shiftHue(picker.tint,h,lock)
                        picker.hue=h
                        if(lock){
                            picker.sat=next.hsvSaturation
                            picker.value=next.hsvValue
                        }
                    }
                    onPressed:m=>{hueSolver.endHueDrag();pick(m)}
                    onReleased:hueSolver.endHueDrag()
                    onCanceled:hueSolver.endHueDrag()
                    onPositionChanged:m=>{if(pressed)pick(m)}
                }
            }
            ColumnLayout {
                Layout.fillWidth:true;spacing:3
                Label {text:Theme.t("新的");color:Theme.muted;Layout.alignment:Qt.AlignHCenter}
                Column {
                    Layout.alignment:Qt.AlignHCenter
                    Rectangle {width:76;height:24;color:picker.tint}
                    Rectangle {width:76;height:24;color:picker.original
                        MouseArea {anchors.fill:parent;onClicked:{picker.contentItem.forceActiveFocus();picker.readColor(picker.original)}}
                    }
                }
                Label {text:Theme.t("当前");color:Theme.muted;Layout.alignment:Qt.AlignHCenter}
                Repeater {
                    model:9
                    delegate:RowLayout {
                        required property int index
                        Label {text:"HSBRGBLab"[index];color:Theme.text;Layout.preferredWidth:16}
                        TextField {
                            id:channel
                            Layout.preferredHeight:23;Layout.preferredWidth:58
                            padding:2;horizontalAlignment:Text.AlignHCenter;selectByMouse:true;color:Theme.strongText
                            validator:IntValidator {bottom:index>=7?-128:0;top:index===0?360:index<3 || index===6?100:index>=7?127:255}
                            function refresh(){text=String(Math.round(picker.channels[index]))}
                            Component.onCompleted:refresh()
                            Connections {target:picker;function onChannelsChanged(){if(!channel.activeFocus)channel.refresh()}}
                            onTextEdited:if(acceptableInput)picker.change(index,Number(text))
                            onEditingFinished:refresh()
                            background:Rectangle {radius:3;color:Theme.field;border.color:channel.activeFocus?Theme.primaryButton:Theme.controlEdge}
                        }
                        Label {text:index===0?"°":index<3?"%":"";color:Theme.muted}
                    }
                }
                RowLayout {
                    Label {text:"#";color:Theme.text;Layout.preferredWidth:16}
                    TextField {
                        id:hexField
                        Layout.preferredWidth:78;Layout.preferredHeight:23
                        padding:2;horizontalAlignment:Text.AlignHCenter;color:Theme.strongText;selectByMouse:true
                        validator:RegularExpressionValidator {regularExpression:/[a-fA-F0-9]{6}/}
                        function refresh(){text=String(picker.tint).slice(1).toUpperCase()}
                        Component.onCompleted:refresh()
                        Connections {target:picker;function onTintChanged(){if(!hexField.activeFocus)hexField.refresh()}}
                        onTextEdited:if(acceptableInput){
                            const rgb=parseInt(text,16)
                            picker.readColor(Qt.rgba((rgb>>16)/255,((rgb>>8)&255)/255,(rgb&255)/255,1))
                        }
                        onEditingFinished:refresh()
                        background:Rectangle {radius:3;color:Theme.field;border.color:hexField.activeFocus?Theme.primaryButton:Theme.controlEdge}
                    }
                }
            }
        }
        RowLayout {
            Layout.fillWidth:true;spacing:6
            CompactCheckBox {id:preview;text:Theme.t("预览");checked:true;onToggled:picker.updatePreview()}
            Item {Layout.fillWidth:true}
            SettingsButton {text:Theme.t("重置");flatAction:true;Layout.preferredWidth:66;Layout.preferredHeight:28;onClicked:picker.readColor(picker.original)}
            SettingsButton {text:Theme.t("取消");Layout.preferredWidth:66;Layout.preferredHeight:28;onClicked:picker.hide()}
            SettingsButton {text:Theme.t("确定");primary:true;Layout.preferredWidth:66;Layout.preferredHeight:28;onClicked:{picker.hide();picker.acceptedColor(picker.tint)}}
        }
    }
    Shortcut {sequence:"Escape";enabled:picker.active;onActivated:picker.hide()}
}

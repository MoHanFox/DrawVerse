import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../windows"
import "../controls"
import "../preferences"
import "../theme"

PanelWindow {
    id: dialog
    title: Theme.t("混合设置")
    flags: Qt.Dialog | Qt.FramelessWindowHint
    modality: Qt.ApplicationModal
    color: "transparent"
    width: 426
    height: body.implicitHeight + 58
    onHeightChanged:if(visible && screen)y=Math.max(screen.virtualY,Math.min(y,screen.virtualY+screen.height-height-40))
    property var target: null
    property int mode: 0
    property real opacityValue: 1
    property real fillValue: 1
    property var words: [0,0,0,0,0,0,0,0,0]
    property bool preview: true
    readonly property var regularModes: [Theme.t("正常"),Theme.t("溶解"),Theme.t("变暗"),Theme.t("正片叠底"),Theme.t("颜色加深"),Theme.t("线性加深"),Theme.t("深色"),Theme.t("变亮"),Theme.t("滤色"),Theme.t("颜色减淡"),Theme.t("线性减淡（添加）"),Theme.t("浅色"),Theme.t("叠加"),Theme.t("柔光"),Theme.t("强光"),Theme.t("亮光"),Theme.t("线性光"),Theme.t("点光"),Theme.t("实色混合"),Theme.t("差值"),Theme.t("排除"),Theme.t("减去"),Theme.t("划分"),Theme.t("色相"),Theme.t("饱和度"),Theme.t("颜色"),Theme.t("明度")]
    function openFor(layer) {
        target=layer
        mode=layer.blendMode
        opacityValue=layer.opacity
        fillValue=layer.fill
        words=Array.from(layer.ranges)
        blend.model=layer.group?[Theme.t("穿透")].concat(regularModes):regularModes
        blend.currentIndex=layer.group?(mode===27?0:mode+1):mode
        channel.currentIndex=0
        knockout.currentIndex=(words[0]>>3)&3
        preview=true
        const owner=transientParent
        if(owner){
            x=Math.round(owner.x+(owner.width-width)/2)
            y=Math.round(owner.y+(owner.height-height)/2)
        }
        show()
        requestActivate()
    }
    function setWord(i,v) {
        const copy=words.slice()
        copy[i]=v>>>0
        words=copy
        changed()
    }
    function changed(){if(visible && preview && !refresh.running)refresh.start()}
    function send(temp){
        return PaintClient.configureBlending(target.id,mode,opacityValue,fillValue,words,temp)
    }
    function apply(){
        refresh.stop()
        if((mode===target.blendMode && opacityValue===target.opacity && fillValue===target.fill &&
            words.every((v,i)=>v===target.ranges[i])) || send(false))hide()
    }
    onVisibleChanged:if(!visible && target){refresh.stop();PaintClient.clearLayerBlendPreview();target=null}
    Timer {id:refresh;interval:32;onTriggered:if(dialog.visible && dialog.preview)dialog.send(true)}
    Shortcut {sequence:"Escape";enabled:dialog.active;onActivated:dialog.hide()}
    Rectangle {anchors.fill:parent;color:Theme.surface;border.color:Theme.controlEdge}
    Rectangle {
        width:parent.width;height:30;color:Theme.floatingPanelBar
        Label {x:14;anchors.verticalCenter:parent.verticalCenter;text:Theme.t("混合设置    ")+(dialog.target?dialog.target.name:"");width:parent.width-55;elide:Text.ElideRight;color:Theme.strongText;font.bold:true}
        MouseArea {anchors.fill:parent;anchors.rightMargin:32;onPressed:dialog.startSystemMove()}
        IconButton {anchors.right:parent.right;width:30;height:30;glyph:"close";onClicked:dialog.hide()}
    }
    component Section: RowLayout {
        property alias text:caption.text
        Layout.fillWidth:true;spacing:10
        Label {id:caption;color:Theme.strongText;font.bold:true;font.pixelSize:11}
        Rectangle {Layout.fillWidth:true;height:1;color:Theme.controlEdge}
    }
    component PercentRow: RowLayout {
        id:percent
        required property string label
        required property real fraction
        signal edited(real n)
        Layout.fillWidth:true
        Label {text:percent.label;Layout.preferredWidth:78;color:Theme.text}
        CompactSlider {Layout.fillWidth:true;value:percent.fraction;onMoved:percent.edited(value)}
        LayerPercent {Layout.preferredWidth:65;fraction:percent.fraction;onCommitted:n=>percent.edited(n)}
    }
    component Flag: CompactCheckBox {
        required property int bit
        checked:!(dialog.words[0]&bit)
        onToggled:dialog.setWord(0,dialog.words[0]^bit)
    }
    component Ramp: ColumnLayout {
        id:row
        required property int side
        readonly property int slot:1+channel.currentIndex*2+side
        readonly property int code:dialog.words[slot]|0
        readonly property var ends:[code&255,(code>>>8)&255,255-((code>>>16)&255),255-(code>>>24)]
        spacing:4
        Layout.fillWidth:true
        function change(x){
            const a=ends.slice(), k=drag.handle
            const v=Math.max(0,Math.min(255,Math.round(x/track.width*255)))
            if(drag.split){
                a[k]=Math.max(k?a[k-1]:0,Math.min(k<3?a[k+1]:255,v))
            }else if(k<2){
                a[0]=a[1]=Math.min(v,a[2])
            }else{
                a[2]=a[3]=Math.max(v,a[1])
            }
            dialog.setWord(slot,a[0]|(a[1]<<8)|((255-a[2])<<16)|((255-a[3])<<24))
        }
        RowLayout {
            Layout.fillWidth:true
            Label {text:row.side?Theme.t("下一图层"):Theme.t("当前图层");color:Theme.text;Layout.fillWidth:true}
            Label {text:row.ends[0]===row.ends[1]?row.ends[0]:row.ends[0]+" / "+row.ends[1];color:Theme.muted;font.family:Theme.numberFamily}
            Label {text:row.ends[2]===row.ends[3]?row.ends[3]:row.ends[2]+" / "+row.ends[3];Layout.preferredWidth:85;horizontalAlignment:Text.AlignRight;color:Theme.text;font.family:Theme.numberFamily}
        }
        Item {
            id:track
            Layout.fillWidth:true;Layout.preferredHeight:26;Layout.leftMargin:6;Layout.rightMargin:6
            Rectangle {
                width:parent.width;height:13
                gradient:Gradient {
                    orientation:Gradient.Horizontal
                    GradientStop {position:0;color:"black"}
                    GradientStop {position:1;color:["white","red","lime","blue"][Math.max(0,channel.currentIndex)]}
                }
            }
            Repeater {
                model:4
                delegate:Canvas {
                    required property int index
                    x:row.ends[index]*track.width/255-6;y:12;width:12;height:13
                    onPaint:{
                        const c=getContext("2d")
                        c.reset();c.beginPath();c.moveTo(6,1);c.lineTo(index%2?11:1,8)
                        c.lineTo(index%2?11:1,12);c.lineTo(6,12);c.closePath()
                        c.fillStyle=index<2?"#18191b":"#eeeeee";c.fill()
                        c.strokeStyle=index<2?"#acafb5":"#46484c";c.stroke()
                    }
                }
            }
            MouseArea {
                id:drag
                anchors.fill:parent;anchors.margins:-6;cursorShape:Qt.SizeHorCursor
                property int handle:0
                property bool split:false
                onPressed:m=>{
                    const x=m.x-6,v=x/track.width*255
                    const distances=row.ends.map(n=>Math.abs(n-v))
                    handle=distances.indexOf(Math.min(...distances))
                    const tied=row.ends[handle]===row.ends[handle^1]
                    split=!!(m.modifiers&Qt.AltModifier) || !tied
                    if(tied && split)handle=handle<2?1:2
                    row.change(x)
                }
                onPositionChanged:m=>{if(pressed)row.change(m.x-6)}
                onDoubleClicked:dialog.setWord(row.slot,0)
            }
        }
    }
    ColumnLayout {
        id:body
        x:16;y:42;width:parent.width-32;spacing:9
        Section {text:Theme.t("常规混合")}
        RowLayout {
            Label {text:Theme.t("混合模式");Layout.preferredWidth:78;color:Theme.text}
            CompactComboBox {
                id:blend;Layout.fillWidth:true
                onActivated:i=>{dialog.mode=dialog.target.group?(i===0?27:i-1):i;dialog.changed()}
            }
        }
        PercentRow {label:Theme.t("不透明度");fraction:dialog.opacityValue;onEdited:n=>{dialog.opacityValue=n;dialog.changed()}}
        Section {text:Theme.t("高级混合")}
        PercentRow {label:Theme.t("填充不透明度");fraction:dialog.fillValue;onEdited:n=>{dialog.fillValue=n;dialog.changed()}}
        RowLayout {
            spacing:12
            Label {text:Theme.t("通道");Layout.preferredWidth:71;color:Theme.text}
            Flag {text:Theme.t("红 R");bit:1}
            Flag {text:Theme.t("绿 G");bit:2}
            Flag {text:Theme.t("蓝 B");bit:4}
        }
        RowLayout {
            Label {text:Theme.t("挖空");Layout.preferredWidth:78;color:Theme.text}
            CompactComboBox {
                id:knockout;model:[Theme.t("无"),Theme.t("浅"),Theme.t("深")];Layout.preferredWidth:110
                onActivated:i=>dialog.setWord(0,(dialog.words[0]&~24)|(i<<3))
            }
        }
        Flag {text:Theme.t("将剪贴图层混合成组");bit:32;Layout.leftMargin:83}
        Section {text:Theme.t("混合颜色带")}
        RowLayout {
            CompactComboBox {id:channel;model:[Theme.t("灰色"),Theme.t("红"),Theme.t("绿"),Theme.t("蓝")];Layout.preferredWidth:96;currentIndex:0}
            Item {Layout.fillWidth:true}
            Label {text:Theme.t("Alt 拆分滑块    双击重置当前色带");color:Theme.muted}
        }
        Ramp {side:0}
        Ramp {side:1}
        Rectangle {Layout.fillWidth:true;height:1;color:Theme.controlEdge}
        RowLayout {
            Layout.fillWidth:true
            CompactCheckBox {text:Theme.t("预览");checked:dialog.preview;onToggled:{dialog.preview=checked;if(checked)dialog.changed();else PaintClient.clearLayerBlendPreview()}}
            Item {Layout.fillWidth:true}
            SettingsButton {text:Theme.t("重置");flatAction:true;onClicked:{
                dialog.mode=dialog.target.group?27:0;blend.currentIndex=0
                dialog.fillValue=1;dialog.opacityValue=1;knockout.currentIndex=0
                dialog.words=[0,0,0,0,0,0,0,0,0];dialog.changed()
            }}
            SettingsButton {text:Theme.t("取消");onClicked:dialog.hide()}
            SettingsButton {text:Theme.t("确定");primary:true;onClicked:dialog.apply()}
        }
    }
}

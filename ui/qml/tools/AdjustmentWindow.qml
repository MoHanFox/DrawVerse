import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window
import "../windows"
import "../preferences"
import "../controls"
import "../brushes"
import "../theme"

PanelWindow {
    id: root
    objectName: "adjustmentWindow"
    flags: Qt.Dialog | Qt.FramelessWindowHint
    modality: Qt.NonModal
    color: "transparent"
    readonly property int preferredHeight: kind===0?380:kind===1?430:kind===11?336:kind===12?636:280
    readonly property int panelWidth:kind===1 || kind>=11?370:330
    width: panelWidth; height: preferredHeight
    minimumWidth: panelWidth; maximumWidth: panelWidth
    minimumHeight: preferredHeight; maximumHeight: preferredHeight
    property int kind: 0
    property int channel: 0
    property var curves: [[[0,0],[1,1]],[[0,0],[1,1]],[[0,0],[1,1]],[[0,0],[1,1]]]
    property var modes: [[],[],[],[]]
    property real black: 0
    property real white: 255
    property real gamma: 1
    property real outputBlack: 0
    property real outputWhite: 255
    property real hue: 0
    property real saturation: 0
    property real lightness: 0
    property bool preview: true
    property bool colorize: false
    property var histogram: PaintClient.adjustmentHistogram
    readonly property var bins: histogram.length===4 ? histogram[channel] : []
    property bool dirty: false
    property int ending: 0
    property bool opened: false
    property var tones: []
    property int zone:1
    property bool preserve:true
    readonly property var sketch:[51,92,75,83,32,58]
    function changeTone(i,v){
        let next=tones.slice();next[i]=v;tones=next;presetIndex=1;dirty=true
    }
    property var presets:[]
    property int presetIndex:0
    property string presetAction:""
    readonly property bool managing:presetAction!==""
    readonly property bool editablePreset:presetIndex>=2 && presetIndex-2<presets.length
    readonly property var presetNames:[Theme.t("默认设置"),Theme.t("自定义")].concat(presets.map(p=>p.name))
    function loadPresets(){
        try {
            const data=JSON.parse(PaintClient.blackWhitePresets())
            presets=data.filter(p=>p && typeof p.name==="string" && Array.isArray(p.tones) && p.tones.length===6)
        } catch(e){presets=[]}
    }
    function selectPreset(i){
        if(i===0){reset();return}
        if(i>=2){
            const p=presets[i-2]
            if(!p)return
            tones=p.tones.slice();hue=p.hue;saturation=p.saturation;colorize=p.colorize
        }
        presetIndex=i;dirty=true
    }
    function manage(action){
        if(action!=="add" && !editablePreset)return
        presetAction=action
        let n=1
        while(presetNames.includes(Theme.t("黑白 ")+n))++n
        nameField.text=action==="add"?Theme.t("黑白 ")+n:presetNames[presetIndex]
        if(action!=="delete"){nameField.forceActiveFocus();nameField.selectAll()}
    }
    function savePreset(){
        if(!managing || (presetAction!=="add" && !editablePreset))return
        const name=nameField.text.trim()
        if(presetAction!=="delete" && (!name || presetNames.includes(name)))return
        let list=presets.slice()
        if(presetAction==="delete"){
            list.splice(presetIndex-2,1)
            presetIndex=1
        }else if(presetAction==="rename"){
            list[presetIndex-2]=Object.assign({},list[presetIndex-2],{name:name})
        }else{
            list.push({name:name,tones:tones.slice(),colorize:colorize,hue:hue,saturation:saturation})
        }
        if(!PaintClient.saveBlackWhitePresets(JSON.stringify(list)))return
        presets=list
        if(presetAction==="add")presetIndex=list.length+1
        presetAction="";body.forceActiveFocus()
    }
    title: kind===11?Theme.t("色彩平衡"):kind===12?Theme.t("黑白"):kind===0?Theme.t("曲线"):kind===1?Theme.t("色阶"):Theme.t("色相 / 饱和度 / 明度")
    function reset() {
        presetAction="";presetIndex=0;zone=1;preserve=true
        tones=kind===12?sketch.slice():[0,0,0,0,0,0,0,0,0]
        curves=[[[0,0],[1,1]],[[0,0],[1,1]],[[0,0],[1,1]],[[0,0],[1,1]]];modes=[[],[],[],[]]
        black=0;white=255;gamma=1;outputBlack=0;outputWhite=255;hue=0;saturation=0;lightness=0;colorize=false
        if(kind===12){hue=36;saturation=20}
        dirty=true
    }
    function values(neutral){
        return {neutral:neutral,tones:tones,preserve:preserve,curves:curves,modes:modes,
                levels:[black,white,gamma,outputBlack,outputWhite],hue:hue,saturation:saturation,
                lightness:lightness,colorize:colorize}
    }
    function filterRequest(value,target,editId,controls){
        if(opened || PaintClient.adjustmentActive)return
        if(!editId){
            kind=value;reset()
            const base=title.replace(/ /g,"")
            let number=1
            while(PaintClient.layers.some(l=>l.name===base+" "+number))++number
            PaintClient.createFilterLayer(target,kind,base+" "+number,values(false))
            return
        }
        openEditor(value,editId,controls)
    }
    function openFor(value){openEditor(value,0,{})}
    function openEditor(value,editId,controls) {
        if(value===12)loadPresets()
        kind=value;channel=0;preview=true;ending=0;reset()
        if(editId){
            if(!PaintClient.beginFilterEdit(editId))return
            if(controls.curves && controls.curves.length===4)curves=controls.curves
            if(controls.modes && controls.modes.length===4)modes=controls.modes
            if(controls.levels && controls.levels.length===5){
                black=controls.levels[0];white=controls.levels[1];gamma=controls.levels[2]
                outputBlack=controls.levels[3];outputWhite=controls.levels[4]
            }
            if(controls.tones && controls.tones.length===tones.length)tones=controls.tones
            hue=controls.hue||0;saturation=controls.saturation||0;lightness=controls.lightness||0
            preserve=controls.preserve!==false;colorize=!!controls.colorize
            if(kind===12 && (colorize || tones.join()!==sketch.join()))presetIndex=1
        }else if(!PaintClient.beginAdjustment(kind))return
        opened=true
        const owner=transientParent
        if(owner){x=owner.x+(owner.width-width)/2;y=owner.y+(owner.height-height)/2}
        show();requestActivate()
    }
    function process() {
        if(!opened || PaintClient.adjustmentBusy)return
        if(!PaintClient.adjustmentActive){opened=false;hide();return}
        if(ending===3){PaintClient.finishAdjustment(false);return}
        if(dirty) {
            const neutral=!preview && ending!==2
            if(PaintClient.updateAdjustmentControls(kind,values(neutral))){dirty=false;if(ending===2)Qt.callLater(process)}
            return
        }
        if(ending===2) {
            if(PaintClient.adjustmentFailed){ending=0;return}
            PaintClient.finishAdjustment(true)
        }
    }
    onDirtyChanged:if(dirty)Qt.callLater(process)
    onOpenedChanged:if(opened)Qt.callLater(process)
    Shortcut {sequence:"Escape";enabled:root.visible;onActivated:{if(root.managing){root.presetAction="";return}root.ending=3;root.process()}}
    Shortcut {sequence:"Return";enabled:root.visible && root.ending===0 && !root.managing;onActivated:{root.ending=2;root.dirty=true;root.process()}}
    onVisibleChanged:if(visible)body.forceActiveFocus()
    onClosing: event=>{event.accepted=false;ending=3;process()}
    onBlackChanged:dirty=true
    onWhiteChanged:dirty=true
    onGammaChanged:dirty=true
    onOutputBlackChanged:dirty=true
    onOutputWhiteChanged:dirty=true
    onPreserveChanged:dirty=true
    onHueChanged:dirty=true
    onSaturationChanged:dirty=true
    onLightnessChanged:dirty=true
    onPreviewChanged:dirty=true
    onColorizeChanged:dirty=true
    Connections {target:PaintClient;property bool wasGpu:false
        function onStateChanged(){const gpu=PaintClient.adjustmentGpuPreview;if(wasGpu && !gpu && root.opened && root.ending===0)root.dirty=true;wasGpu=gpu;if(root.opened && (root.dirty || root.ending!==0))Qt.callLater(root.process)}
    }
    // Like a floating panel, only the title has glass; no docking controller owns this window.
    Rectangle {x:0;y:28;width:parent.width;height:parent.height-28;color:Theme.surface}
    Rectangle {
        id:titleBar;x:0;y:0;width:parent.width;height:28;color:Theme.floatingPanelBar
        Label {anchors.left:parent.left;anchors.leftMargin:12;anchors.verticalCenter:parent.verticalCenter;text:root.title;color:Theme.text;font.pixelSize:Theme.controlSize}
        MouseArea {
            objectName:"adjustmentTitleDrag";anchors.fill:parent;anchors.rightMargin:32;preventStealing:true
            property point origin
            property point windowOrigin
            onPressed:mouse=>{origin=mapToGlobal(mouse.x,mouse.y);windowOrigin=Qt.point(root.x,root.y)}
            onPositionChanged:mouse=>{if(pressed){const p=mapToGlobal(mouse.x,mouse.y);root.x=Math.round(windowOrigin.x+p.x-origin.x);root.y=Math.round(windowOrigin.y+p.y-origin.y)}}
        }
        ToolButton {
            id:closeButton;objectName:"adjustmentClose";anchors.right:parent.right;width:28;height:28;text:"×";hoverEnabled:true
            background:Rectangle {objectName:"adjustmentCloseBackground";color:closeButton.hovered?"#e81123":"transparent"}
            contentItem:Text {text:closeButton.text;color:closeButton.hovered?"white":Theme.text;font.pixelSize:16;horizontalAlignment:Text.AlignHCenter;verticalAlignment:Text.AlignVCenter}
            onClicked:{root.ending=3;root.process()}
        }
    }
    ColumnLayout {
        id:body;objectName:"adjustmentBody";focus:true
        x:12;y:36;width:parent.width-24;spacing:8
        ColumnLayout {
            Layout.fillWidth:true;enabled:root.ending===0;visible:root.kind===0;spacing:8
            CompactComboBox {objectName:"adjustmentChannel";Layout.fillWidth:true;model:["RGB",Theme.t("红"),Theme.t("绿"),Theme.t("蓝")];currentIndex:root.channel;onActivated:root.channel=currentIndex}
            AdjustmentCurve {
                Layout.fillWidth:true;Layout.preferredHeight:260
                points:root.curves[root.channel];modes:root.modes[root.channel];bins:root.bins
                lineColor:root.channel===1?"#e98d8d":root.channel===2?"#97d697":root.channel===3?"#9292e9":"#d7d7d7"
                onEdited:(points,modes)=>{let c=root.curves.slice(),m=root.modes.slice();c[root.channel]=points;m[root.channel]=modes;root.curves=c;root.modes=m;root.dirty=true}
            }
        }
        ColumnLayout {
            visible:root.kind>=11;enabled:root.ending===0;Layout.fillWidth:true;spacing:7
            RowLayout {
                visible:root.kind===11;Layout.fillWidth:true
                Repeater {
                    model:[Theme.t("阴影"),Theme.t("中间调"),Theme.t("高光")]
                    SettingsButton {Layout.fillWidth:true;Layout.preferredHeight:28;text:modelData;primary:root.zone===index;onClicked:root.zone=index}
                }
            }
            RowLayout {
                visible:root.kind===12;Layout.fillWidth:true
                spacing:3
                Label {visible:!root.managing;text:Theme.t("预设");color:Theme.text}
                CompactComboBox {
                    visible:!root.managing;Layout.fillWidth:true;model:root.presetNames;currentIndex:root.presetIndex
                    onActivated:index=>root.selectPreset(index)
                }
                IconButton {visible:!root.managing;glyph:"plus";tooltip:Theme.t("保存为预设");onClicked:root.manage("add")}
                IconButton {visible:!root.managing;glyph:"trash";tooltip:Theme.t("删除此预设");enabled:root.editablePreset;onClicked:root.manage("delete")}
                IconButton {visible:!root.managing;glyph:"renamePreset";tooltip:Theme.t("重命名预设");enabled:root.editablePreset;onClicked:root.manage("rename")}
                TextField {
                    id:nameField;objectName:"bwPresetName";Layout.fillWidth:true;Layout.preferredHeight:28
                    visible:root.managing && root.presetAction!=="delete"
                    maximumLength:64;selectByMouse:true;color:Theme.text
                    background:Rectangle {color:"#1c1d20";border.color:"#4285df";radius:4}
                    onAccepted:root.savePreset()
                }
                Label {
                    visible:root.presetAction==="delete";Layout.fillWidth:true;elide:Text.ElideMiddle
                    text:Theme.t("删除「")+nameField.text+"」？";color:Theme.text
                }
                SettingsButton {visible:root.managing;text:Theme.t("取消");flatAction:true;onClicked:root.presetAction=""}
                SettingsButton {
                    visible:root.managing;primary:true
                    text:root.presetAction==="delete"?Theme.t("删除"):root.presetAction==="rename"?Theme.t("改名"):Theme.t("保存")
                    enabled:root.presetAction==="delete" || (nameField.text.trim().length>0 && !root.presetNames.includes(nameField.text.trim()))
                    onClicked:root.savePreset()
                }
            }
            Repeater {
                model:root.kind===12?6:root.kind===11?3:0
                AdjustmentColorSlider {
                    Layout.fillWidth:true
                    readonly property bool bw:root.kind===12
                    readonly property int slot:bw?index:root.zone*3+index
                    enabled:!root.managing;name:"tone"+index
                    caption:bw?[Theme.t("红色"),Theme.t("黄色"),Theme.t("绿色"),Theme.t("青色"),Theme.t("蓝色"),Theme.t("洋红")][index]:[Theme.t("青色 — 红色"),Theme.t("洋红 — 绿色"),Theme.t("黄色 — 蓝色")][index]
                    spectrum:3;from:bw?-200:-100;to:bw?300:100;unit:bw?"%":""
                    opposite:bw?"black":["#4adada","#ed6ad6","#ffda58"][index]
                    tint:bw?["#ed5757","#ffda58","#50d483","#4adada","#548cff","#ed6ad6"][index]:["#ed5757","#50d483","#548cff"][index]
                    value:root.tones[slot] || 0
                    onEdited:number=>root.changeTone(slot,number)
                }
            }
            CompactCheckBox {visible:root.kind===11;text:Theme.t("保持明度");checked:root.preserve;onToggled:root.preserve=checked}
            CompactCheckBox {visible:root.kind===12;enabled:!root.managing;text:Theme.t("色调");checked:root.colorize;onToggled:{root.colorize=checked;root.presetIndex=1}}
            AdjustmentColorSlider {Layout.fillWidth:true;visible:root.kind===12;enabled:root.colorize && !root.managing;opacity:enabled?1:.45;caption:Theme.t("色相");unit:"°";from:0;to:360;value:root.hue;onEdited:number=>{root.hue=number;root.presetIndex=1}}
            AdjustmentColorSlider {Layout.fillWidth:true;visible:root.kind===12;enabled:root.colorize && !root.managing;opacity:enabled?1:.45;caption:Theme.t("饱和度");from:0;spectrum:1;tint:Qt.hsla(root.hue/360,1,.5,1);value:root.saturation;onEdited:number=>{root.saturation=number;root.presetIndex=1}}
        }
        AdjustmentLevels {Layout.fillWidth:true;visible:root.kind===1;enabled:root.ending===0;settings:root;bins:root.histogram.length===4?root.histogram[0]:[]}
        ColumnLayout {
            Layout.fillWidth:true;enabled:root.ending===0;visible:root.kind===2;spacing:9
            AdjustmentColorSlider {Layout.fillWidth:true;name:"adjustHue";caption:Theme.t("色相");unit:"°";from:root.colorize?0:-180;to:root.colorize?360:180;value:root.hue;spectrum:0;onEdited:number=>root.hue=number}
            AdjustmentColorSlider {Layout.fillWidth:true;name:"adjustSaturation";caption:Theme.t("饱和度");from:root.colorize?0:-100;value:root.saturation;spectrum:1;tint:Qt.hsla(((root.hue%360)+360)%360/360,1,.5,1);onEdited:number=>root.saturation=number}
            AdjustmentColorSlider {Layout.fillWidth:true;name:"adjustLightness";caption:Theme.t("明度");value:root.lightness;spectrum:2;tint:Qt.hsla(((root.hue%360)+360)%360/360,1,.5,1);onEdited:number=>root.lightness=number}
            CompactCheckBox {objectName:"adjustmentColorize";text:Theme.t("着色");checked:root.colorize;onToggled:{root.colorize=checked;root.hue=0;root.saturation=checked?25:0}}
        }
    }
    ColumnLayout {
        anchors.left:parent.left;anchors.right:parent.right;anchors.bottom:parent.bottom;anchors.margins:12;spacing:4
        Label {Layout.fillWidth:true;visible:PaintClient.adjustmentFailed;text:PaintClient.lastError;wrapMode:Text.Wrap;color:"#e49a85"}
        RowLayout {
            Layout.fillWidth:true;spacing:6
            CompactCheckBox {text:Theme.t("预览");checked:root.preview;enabled:root.ending===0;onToggled:root.preview=checked}
            Item {Layout.fillWidth:true}
            SettingsButton {text:Theme.t("重置");flatAction:true;Layout.preferredWidth:66;Layout.preferredHeight:28;enabled:root.ending===0;onClicked:root.reset()}
            SettingsButton {objectName:"adjustmentCancel";text:Theme.t("取消");enabled:root.ending===0;Layout.preferredWidth:66;Layout.preferredHeight:28;onClicked:{root.ending=3;root.process()}}
            SettingsButton {objectName:"adjustmentApply";text:PaintClient.adjustmentBusy && root.ending===2?Theme.t("应用中…"):Theme.t("确定");primary:true;Layout.preferredWidth:66;Layout.preferredHeight:28;enabled:root.ending===0 && !root.managing;onClicked:{root.ending=2;root.dirty=true;root.process()}}
        }
    }
}

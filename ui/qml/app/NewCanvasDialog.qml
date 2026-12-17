import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../controls"
import "../preferences"
import "../theme"

Dialog {
    id: root
    required property var manager
    signal createRequested()
    modal: true
    parent: Overlay.overlay
    anchors.centerIn: parent
    width: Math.min(1010, parent ? parent.width-24 : 1010)
    height: Math.min(630, parent ? parent.height-24 : 630)
    padding: 0
    font.pixelSize: 12
    background: Rectangle { color: Theme.surface; radius: 10; border.color: Theme.controlEdge }
    property int category: 0
    property int selected: -1
    property bool saving: false
    property string error: ""
    property var recent: []
    property var saved: []
    property var clipboard: []
    readonly property var tabs: ["最近使用项","已保存","照片","打印","图稿和插图","Web","移动设备","影片和视频"]
    function preset(name,w,h,ppi=72,transparent=false) {
        return {name:name,w:w,h:h,ppi:ppi,transparent:transparent}
    }
    readonly property var defaults: [
        preset("默认画布",960,640),preset("高清画布",1920,1080),preset("方形画布",2048,2048,300)]
    readonly property var groups: [
        clipboard.concat(recent.length ? recent : defaults),saved,
        [preset("6 英寸照片",1800,1200,300),preset("肖像",2400,3000,300),preset("全画幅",6000,4000,300)],
        [preset("A4",2480,3508,300),preset("A3",3508,4961,300),preset("A5",1748,2480,300),preset("Letter",2550,3300,300)],
        [preset("插画",3000,4000,300),preset("方形插画",3000,3000,300,true),preset("图标",1024,1024,144,true)],
        [preset("桌面",1440,900),preset("网页",1920,1080),preset("横幅",1200,628)],
        [preset("手机",1080,2400),preset("平板",2048,2732),preset("竖屏",1170,2532)],
        [preset("HD",1280,720),preset("Full HD",1920,1080),preset("4K UHD",3840,2160),preset("竖版视频",1080,1920)]
    ]
    readonly property var items: groups[category]
    readonly property real pixelsPerUnit: [1,ppi.value/2.54,ppi.value/25.4,ppi.value][units.currentIndex] || 1
    property int pixelWidth: 960
    property int pixelHeight: 640
    function applyPreset(i) {
        const p=items[i]
        if (!p) return
        units.currentIndex=0
        ppi.previous=p.ppi
        ppi.value=p.ppi
        pixelWidth=p.w
        pixelHeight=p.h
        backgroundChoice.currentIndex=p.transparent ? 1 : 0
        selected=i
        error=""
    }
    function rotate(landscape) {
        if ((pixelWidth>pixelHeight)===landscape) return
        const w=pixelWidth
        pixelWidth=pixelHeight
        pixelHeight=w
        selected=-1
    }
    function current(name) {
        return preset(name,pixelWidth,pixelHeight,ppi.value,backgroundChoice.currentIndex===1)
    }
    function store(nextSaved,nextRecent) {
        if (!manager.storePresetData(JSON.stringify({saved:nextSaved,recent:nextRecent}))) {
            error="无法写入预设设置"
            return false
        }
        saved=nextSaved
        recent=nextRecent
        return true
    }
    function savePreset() {
        const name=presetName.text.trim()
        if (!name || saved.some(p=>p.name===name)) { error="请填写未使用的预设名称"; return }
        if (!store([current(name)].concat(saved),recent)) return
        saving=false
        category=1
        selected=0
        error=""
    }
    function createDocument() {
        if (!manager.newCanvas(pixelWidth,pixelHeight,backgroundChoice.currentIndex===1,docName.text,ppi.value)) {
            error="当前无法创建画布，请先结束编辑"
            return
        }
        const p=current("自定")
        store(saved,[p].concat(recent.filter(r=>r.w!==p.w || r.h!==p.h || r.ppi!==p.ppi || r.transparent!==p.transparent)).slice(0,16))
        close()
    }
    onAboutToShow: {
        saving=false
        error=""
        category=0
        docName.text="未标题-"+(manager.documents.length+1)
        const size=manager.clipboardPixels()
        clipboard=size.width>0 && size.height>0 ? [preset("剪贴板",size.width,size.height)] : []
        try {
            const data=JSON.parse(manager.presetData() || "{}")
            const valid=p=>p && typeof p.name==="string" && [p.w,p.h,p.ppi].every(n=>Number.isInteger(n) && n>=1 && n<=1000000) && p.ppi<=9600
            saved=(data.saved || []).filter(valid)
            recent=(data.recent || []).filter(valid)
        } catch(e) { error="无法读取预设" }
        applyPreset(0)
    }
    component Caption: Label { color: Theme.text; font.pixelSize: 11 }
    component Field: CompactSpinBox {
        editable: true; from: 1; to: 1000000
        implicitWidth: 96; implicitHeight: 29
        font.pixelSize: 12
        background: Rectangle { radius: 4; color: Theme.input; border.color: Theme.controlEdge }
    }
    component Dimension: Field {
        id: dimension
        required property int pixels
        signal changedPixels(int n)
        readonly property int factor: units.currentIndex ? 100 : 1
        to: Math.min(1000000000,Math.floor(1000000*factor/root.pixelsPerUnit))
        value: Math.max(1,Math.round(pixels*factor/root.pixelsPerUnit))
        stepSize: factor===1 ? 1 : 10
        validator: DoubleValidator { bottom: 0.01; top: dimension.to/dimension.factor; decimals: dimension.factor===1 ? 0 : 2; locale:"C"; notation:DoubleValidator.StandardNotation }
        textFromValue: function(v) { return String(v/factor) }
        valueFromText: function(t) { return Math.round(Number(t)*factor) }
        onValueModified: { changedPixels(Math.max(1,Math.round(value*root.pixelsPerUnit/factor))); root.selected=-1 }
    }
    component Choice: CompactComboBox {
        Layout.fillWidth: true; implicitHeight: 29; font.pixelSize: 11; leftPadding: 9
        background: Rectangle { radius: 4; color: Theme.surface; border.color: Theme.controlEdge }
    }
    component NameField: CompactTextField {
        Layout.fillWidth: true; Layout.minimumWidth: 0; implicitHeight: 32
        horizontalAlignment: Text.AlignLeft; maximumLength: 100
        font.pixelSize: 13
        background: Rectangle { color:"transparent"; Rectangle { width: parent.width; height: 1; y: parent.height-1; color: Theme.muted } }
    }
    contentItem: ColumnLayout {
        spacing: 0
        Rectangle {
            Layout.fillWidth: true; implicitHeight: 44; color: Theme.raised; radius: 10
            Row {
                x: 18; height: parent.height; spacing: 19
                Repeater {
                    model: root.tabs
                    ToolButton {
                        required property string modelData
                        required property int index
                        objectName: "canvasTab:"+index
                        height: 44; padding: 0
                        text: modelData
                        onClicked: { root.category=index; root.selected=-1; grid.positionViewAtBeginning() }
                        contentItem: Label { text: parent.text; color: root.category===index || parent.hovered ? Theme.strongText : Theme.text; verticalAlignment: Text.AlignVCenter }
                        background: Item { Rectangle { anchors.bottom: parent.bottom; height: 2; width: parent.width; visible: root.category===index; color: Theme.strongText } }
                    }
                }
            }
        }
        RowLayout {
            spacing: 0
            ColumnLayout {
                Layout.fillWidth: true; Layout.fillHeight: true; Layout.margins: 18
                spacing: 12
                Caption { text: root.tabs[root.category]+"  ("+grid.count+")" }
                GridView {
                    id: grid
                    Layout.fillWidth: true; Layout.fillHeight: true
                    cellWidth: width/Math.max(1,Math.floor(width/157)); cellHeight: 148
                    clip: true; model: root.items
                    ScrollBar.vertical: ScrollBar {}
                    Label { anchors.centerIn: parent; visible: !grid.count; color: Theme.muted; text: "点击文档名右侧的保存图标，添加预设" }
                    delegate: Rectangle {
                        required property var modelData
                        required property int index
                        objectName: "canvasPreset:"+index
                        width: grid.cellWidth-8; height: grid.cellHeight-8; radius: 4
                        color: root.selected===index ? Theme.selected : hit.containsMouse ? Theme.hover : "transparent"
                        border.width: 2; border.color: root.selected===index ? "#377eda" : "transparent"
                        MouseArea {
                            id: hit
                            anchors.fill: parent; hoverEnabled: true
                            onClicked: root.applyPreset(index)
                            onDoubleClicked: { root.applyPreset(index); if (!root.saving) root.createRequested() }
                        }
                        Column {
                            anchors.centerIn: parent; width: parent.width-8; spacing: 5
                            Icon { width: 56; height: 56; anchors.horizontalCenter: parent.horizontalCenter; name: modelData.name==="剪贴板" ? "clipboard" : root.category===2 ? "photo" : "newPage"; color: Theme.text }
                            Label { width: parent.width; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight; textFormat: Text.PlainText; text: modelData.name; color: Theme.strongText }
                            Caption { width: parent.width; horizontalAlignment: Text.AlignHCenter; font.pixelSize: 10; elide: Text.ElideRight; text: modelData.w+" × "+modelData.h+" px @ "+modelData.ppi+" ppi" }
                        }
                        IconButton {
                            visible: root.category===1; anchors.right: parent.right; anchors.top: parent.top; anchors.margins: 4
                            glyph: "trash"; tooltip:"删除预设"; padding: 7
                            onClicked: if (root.store(root.saved.filter((p,i)=>i!==index),root.recent)) root.selected=-1
                        }
                    }
                }
            }
            Rectangle {
                Layout.preferredWidth: 286; Layout.fillHeight: true; color: Theme.raised; radius: 10
                ColumnLayout {
                    anchors.fill: parent; anchors.margins: 18; spacing: 12
                    ScrollView {
                        id: scroll
                        Layout.fillWidth: true; Layout.fillHeight: true
                        clip: true; contentWidth: availableWidth
                        ColumnLayout {
                            width: scroll.availableWidth; spacing: 9
                            Caption { text: root.saving ? "保存文档预设" : "预设详细信息" }
                            RowLayout {
                                visible: !root.saving
                                NameField { id: docName; objectName:"canvasName" }
                                IconButton {
                                    objectName:"savePresetMode"; glyph:"savePreset"; tooltip:"保存预设"
                                    onClicked: { root.saving=true; presetName.text="已保存 "+(root.saved.length+1); presetName.forceActiveFocus(); presetName.selectAll() }
                                }
                            }
                            NameField { id: presetName; objectName:"presetName"; visible:root.saving; onAccepted: root.savePreset() }
                            RowLayout {
                                visible: root.saving; Layout.alignment: Qt.AlignRight
                                SettingsButton { objectName:"saveCanvasPreset"; text:"保存预设"; primary:true; onClicked:root.savePreset() }
                                SettingsButton { text:"取消"; onClicked:{root.saving=false;root.error=""} }
                            }
                            Caption { id: widthTitle; text:"宽度" }
                            RowLayout {
                                Dimension { objectName:"canvasWidth"; scrubLabel:widthTitle; pixels:root.pixelWidth; onChangedPixels:n=>root.pixelWidth=n }
                                Choice { id: units; objectName:"canvasUnits"; model:["像素","厘米","毫米","英寸"] }
                            }
                            RowLayout {
                                Caption { id: heightTitle; text:"高度"; Layout.preferredWidth:96 }
                                Caption { text:"方向" }
                            }
                            RowLayout {
                                Dimension { objectName:"canvasHeight"; scrubLabel:heightTitle; pixels:root.pixelHeight; onChangedPixels:n=>root.pixelHeight=n }
                                Repeater {
                                    model:["竖向","横向"]
                                    SettingsButton {
                                        required property int index
                                        required property string modelData
                                        text:modelData; checked:index ? root.pixelWidth>root.pixelHeight : root.pixelHeight>root.pixelWidth
                                        actionStyle:false; onClicked:root.rotate(index===1)
                                    }
                                }
                            }
                            Caption { id: resolution; text:"分辨率" }
                            RowLayout {
                                Field {
                                    id: ppi; objectName:"canvasPpi"; scrubLabel:resolution; to:9600; value:72
                                    property int previous:72
                                    onValueModified: {
                                        if (units.currentIndex) {
                                            root.pixelWidth=Math.max(1,Math.round(root.pixelWidth*value/previous))
                                            root.pixelHeight=Math.max(1,Math.round(root.pixelHeight*value/previous))
                                        }
                                        previous=value
                                        root.selected=-1
                                    }
                                }
                                Caption { text:"像素 / 英寸" }
                            }
                            Caption { text:"颜色模式" }
                            Caption { text:"RGB 颜色   ·   32 位浮点" }
                            Caption { text:"背景内容" }
                            Choice { id:backgroundChoice; objectName:"canvasBackground"; model:["白色","透明"]; onActivated:root.selected=-1 }
                            SettingsButton { id:advanced; flatAction:true; checkable:true; checked:true; text:checked?"⌄  高级选项":"›  高级选项" }
                            Caption { visible:advanced.checked; text:"线性 sRGB    ·    方形像素" }
                            Caption { text:root.pixelWidth+" × "+root.pixelHeight+" 像素" }
                        }
                    }
                    Caption { visible:!!root.error; text:root.error; color:"#eda58c"; Layout.fillWidth:true; wrapMode:Text.Wrap }
                    RowLayout {
                        visible:!root.saving; Layout.alignment:Qt.AlignRight; spacing:12
                        SettingsButton { objectName:"createCanvas"; text:"创建"; primary:true; implicitWidth:82; implicitHeight:32; enabled:root.pixelWidth<=1000000 && root.pixelHeight<=1000000; onClicked:root.createRequested() }
                        SettingsButton { text:"关闭"; implicitWidth:82; implicitHeight:32; onClicked:root.close() }
                    }
                }
            }
        }
    }
}

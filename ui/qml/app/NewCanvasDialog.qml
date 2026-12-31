import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../controls"
import "../preferences"
import "../theme"
import "../windows"

ModalWindow {
    id: root
    required property var manager
    signal createRequested()
    title: Theme.t("新建画布")
    preferredWidth: 1010
    preferredHeight: 630
    font.pixelSize: 12
    property int category: 0
    property int selected: -1
    property bool saving: false
    property string error: ""
    property var recent: []
    property var saved: []
    property var clipboard: []
    readonly property var tabs: [Theme.t("最近使用项"),Theme.t("已保存"),Theme.t("图稿和插图")]
    readonly property int channelBits: [8,16,32][depthChoice.currentIndex] || 32
    function preset(name,w,h,ppi=72,transparent=false,bits=32) {
        return {name:name,w:w,h:h,ppi:ppi,transparent:transparent,bits:bits}
    }
    readonly property var defaults: [
        preset(Theme.t("默认画布"),960,640),preset(Theme.t("高清画布"),1920,1080),preset(Theme.t("方形画布"),2048,2048,300)]
    readonly property var groups: [
        clipboard.concat(recent.length ? recent : defaults),saved,
        [preset(Theme.t("插画"),3000,4000,300),preset(Theme.t("方形插画"),3000,3000,300,true),preset(Theme.t("图标"),1024,1024,144,true)]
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
        depthChoice.currentIndex=p.bits===8 ? 0 : p.bits===16 ? 1 : 2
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
        return preset(name,pixelWidth,pixelHeight,ppi.value,backgroundChoice.currentIndex===1,channelBits)
    }
    function store(nextSaved,nextRecent) {
        if (!manager.storePresetData(JSON.stringify({saved:nextSaved,recent:nextRecent}))) {
            error=Theme.t("无法写入预设设置")
            return false
        }
        saved=nextSaved
        recent=nextRecent
        return true
    }
    function savePreset() {
        const name=presetName.text.trim()
        if (!name || saved.some(p=>p.name===name)) { error=Theme.t("请填写未使用的预设名称"); return }
        if (!store([current(name)].concat(saved),recent)) return
        saving=false
        category=1
        selected=0
        error=""
    }
    function createDocument() {
        if (!manager.newCanvas(pixelWidth,pixelHeight,backgroundChoice.currentIndex===1,docName.text,ppi.value,channelBits)) {
            error=Theme.t("当前无法创建画布，请先结束编辑")
            return
        }
        const p=current(Theme.t("自定"))
        store(saved,[p].concat(recent.filter(r=>r.w!==p.w || r.h!==p.h || r.ppi!==p.ppi || r.transparent!==p.transparent || (r.bits || 32)!==p.bits)).slice(0,16))
        close()
    }
    onAboutToShow: {
        saving=false
        error=""
        category=0
        docName.text=Theme.t("未标题-")+(manager.documents.length+1)
        const size=manager.clipboardPixels()
        clipboard=size.width>0 && size.height>0 ? [preset(Theme.t("剪贴板"),size.width,size.height)] : []
        try {
            const data=JSON.parse(manager.presetData() || "{}")
            const valid=p=>p && typeof p.name==="string" && [p.w,p.h,p.ppi].every(n=>Number.isInteger(n) && n>=1 && n<=1000000) && p.ppi<=9600
            saved=(data.saved || []).filter(valid)
            recent=(data.recent || []).filter(valid)
        } catch(e) { error=Theme.t("无法读取预设") }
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
        selectedTextColor: Theme.primaryButton; selectionColor: Theme.input
        font.pixelSize: 13
        background: Rectangle { color:"transparent"; Rectangle { width: parent.width; height: 1; y: parent.height-1; color: Theme.muted } }
    }
    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 1
        spacing: 0
        Rectangle {
            Layout.fillWidth: true; implicitHeight: 44; color: Theme.raised
            topLeftRadius: 9; topRightRadius: 9
            MouseArea {
                anchors.fill: parent
                onPressed: root.startSystemMove()
            }
            Rectangle {
                anchors.bottom: parent.bottom
                width: parent.width; height: 1
                color: Theme.controlEdge
            }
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
                RowLayout {
                    spacing: 5
                    Caption { text: root.tabs[root.category]+"  ("+grid.count+")" }
                    IconButton {
                        objectName: "clearRecentCanvasPresets"
                        visible: root.category===0
                        enabled: root.recent.length>0
                        implicitWidth: 20; implicitHeight: 20; padding: 3
                        glyph: "trash"; tooltip: Theme.t("清空最近使用的画布预设")
                        onClicked: {
                            if (!root.store(root.saved, [])) return
                            if (root.selected>=root.clipboard.length) root.selected=-1
                            grid.positionViewAtBeginning()
                        }
                    }
                }
                GridView {
                    id: grid
                    Layout.fillWidth: true; Layout.fillHeight: true
                    cellWidth: width/Math.max(1,Math.floor(width/157)); cellHeight: 148
                    clip: true; model: root.items
                    ScrollBar.vertical: ScrollBar {}
                    Label { anchors.centerIn: parent; visible: !grid.count; color: Theme.muted; text: Theme.t("点击文档名右侧的保存图标，添加预设") }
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
                            Icon { width: 56; height: 56; anchors.horizontalCenter: parent.horizontalCenter; name: modelData.name===Theme.t("剪贴板") ? "clipboard" : root.category===2 ? "photo" : "newPage"; color: Theme.text }
                            Label { width: parent.width; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight; textFormat: Text.PlainText; text: root.category===0 && ["自定","Custom"].includes(modelData.name) ? Theme.t("自定") : modelData.name; color: Theme.strongText }
                            Caption { width: parent.width; horizontalAlignment: Text.AlignHCenter; font.pixelSize: 10; elide: Text.ElideRight; text: modelData.w+" × "+modelData.h+" px @ "+modelData.ppi+" ppi" }
                            Caption { width:parent.width; horizontalAlignment:Text.AlignHCenter; font.pixelSize:10; color:Theme.muted; text:"RGB  ·  "+(modelData.bits===8 ? Theme.t("8 位") : modelData.bits===16 ? Theme.t("16 位") : Theme.t("32 位浮点")) }
                        }
                        IconButton {
                            visible: root.category===1; anchors.right: parent.right; anchors.top: parent.top; anchors.margins: 4
                            glyph: "trash"; tooltip:Theme.t("删除预设"); padding: 7
                            onClicked: if (root.store(root.saved.filter((p,i)=>i!==index),root.recent)) root.selected=-1
                        }
                    }
                }
            }
            Rectangle {
                Layout.preferredWidth: 286; Layout.fillHeight: true; color: Theme.raised
                bottomRightRadius: 9
                ColumnLayout {
                    anchors.fill: parent; anchors.margins: 18; spacing: 12
                    ScrollView {
                        id: scroll
                        Layout.fillWidth: true; Layout.fillHeight: true
                        clip: true; contentWidth: availableWidth
                        ColumnLayout {
                            width: scroll.availableWidth; spacing: 9
                            Caption { text: root.saving ? Theme.t("保存文档预设") : Theme.t("预设详细信息") }
                            RowLayout {
                                visible: !root.saving
                                NameField { id: docName; objectName:"canvasName" }
                                IconButton {
                                    objectName:"savePresetMode"; glyph:"savePreset"; tooltip:Theme.t("保存预设")
                                    onClicked: { root.saving=true; presetName.text=Theme.t("已保存 ")+(root.saved.length+1); presetName.forceActiveFocus(); presetName.selectAll() }
                                }
                            }
                            NameField { id: presetName; objectName:"presetName"; visible:root.saving; onAccepted: root.savePreset() }
                            RowLayout {
                                visible: root.saving; Layout.alignment: Qt.AlignRight
                                SettingsButton { objectName:"saveCanvasPreset"; text:Theme.t("保存预设"); primary:true; onClicked:root.savePreset() }
                                SettingsButton { text:Theme.t("取消"); onClicked:{root.saving=false;root.error=""} }
                            }
                            Caption { id: widthTitle; text:Theme.t("宽度") }
                            RowLayout {
                                Dimension { objectName:"canvasWidth"; scrubLabel:widthTitle; pixels:root.pixelWidth; onChangedPixels:n=>root.pixelWidth=n }
                                Choice { id: units; objectName:"canvasUnits"; model:[Theme.t("像素"),Theme.t("厘米"),Theme.t("毫米"),Theme.t("英寸")] }
                            }
                            RowLayout {
                                Caption { id: heightTitle; text:Theme.t("高度"); Layout.preferredWidth:96 }
                                Caption { text:Theme.t("方向") }
                            }
                            RowLayout {
                                Dimension { objectName:"canvasHeight"; scrubLabel:heightTitle; pixels:root.pixelHeight; onChangedPixels:n=>root.pixelHeight=n }
                                Repeater {
                                    model:[Theme.t("竖向"),Theme.t("横向")]
                                    SettingsButton {
                                        required property int index
                                        required property string modelData
                                        text:modelData; checked:index ? root.pixelWidth>root.pixelHeight : root.pixelHeight>root.pixelWidth
                                        actionStyle:false; onClicked:root.rotate(index===1)
                                    }
                                }
                            }
                            Caption { id: resolution; text:Theme.t("分辨率") }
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
                                Caption { text:Theme.t("像素 / 英寸") }
                            }
                            Caption { text:Theme.t("颜色模式") }
                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 6
                                Caption { text:Theme.t("RGB 颜色"); Layout.preferredWidth:96 }
                                Choice {
                                    id:depthChoice
                                    objectName:"canvasBitDepth"
                                    model:[Theme.t("8 位"),Theme.t("16 位"),Theme.t("32 位浮点")]
                                    currentIndex:2
                                    onActivated:root.selected=-1
                                }
                            }
                            Caption { text:Theme.t("背景内容") }
                            Choice { id:backgroundChoice; objectName:"canvasBackground"; model:[Theme.t("白色"),Theme.t("透明")]; onActivated:root.selected=-1 }
                            ToolButton {
                                id:advanced
                                Layout.fillWidth:true
                                implicitHeight:28
                                checkable:true
                                text:Theme.t("高级选项")
                                background:Rectangle {
                                    radius:4
                                    color:advanced.hovered || advanced.down ? Theme.hover : "transparent"
                                }
                                contentItem:RowLayout {
                                    spacing:8
                                    Item {
                                        Layout.preferredWidth:12; Layout.preferredHeight:12
                                        rotation:advanced.checked ? 90 : 0
                                        Behavior on rotation { NumberAnimation { duration:140; easing.type:Easing.OutCubic } }
                                        Rectangle { x:4; y:4; width:6; height:1.4; radius:0.7; rotation:45; color:Theme.text }
                                        Rectangle { x:4; y:8; width:6; height:1.4; radius:0.7; rotation:-45; color:Theme.text }
                                    }
                                    Caption { text:advanced.text }
                                    Rectangle { Layout.fillWidth:true; implicitHeight:1; color:Theme.controlEdge }
                                }
                            }
                            Rectangle {
                                Layout.fillWidth:true
                                implicitHeight:advanced.checked ? 64 : 0
                                visible:implicitHeight>0
                                clip:true
                                radius:5
                                color:Theme.surface
                                Behavior on implicitHeight { NumberAnimation { duration:150; easing.type:Easing.OutCubic } }
                                GridLayout {
                                    x:10; y:9; width:parent.width-20; columns:2; rowSpacing:9
                                    Caption { text:Theme.t("颜色配置文件"); color:Theme.muted }
                                    Caption { text:root.channelBits===32 ? Theme.t("线性 sRGB") : "sRGB"; Layout.alignment:Qt.AlignRight }
                                    Caption { text:Theme.t("像素长宽比"); color:Theme.muted }
                                    Caption { text:Theme.t("方形像素"); Layout.alignment:Qt.AlignRight }
                                }
                            }
                            Caption { text:root.pixelWidth+" × "+root.pixelHeight+Theme.t(" 像素") }
                        }
                    }
                    Caption { visible:!!root.error; text:root.error; color:"#eda58c"; Layout.fillWidth:true; wrapMode:Text.Wrap }
                    RowLayout {
                        visible:!root.saving; Layout.alignment:Qt.AlignRight; spacing:12
                        SettingsButton { objectName:"createCanvas"; text:Theme.t("创建"); primary:true; implicitWidth:82; implicitHeight:32; enabled:root.pixelWidth<=1000000 && root.pixelHeight<=1000000; onClicked:root.createRequested() }
                        SettingsButton { text:Theme.t("关闭"); implicitWidth:82; implicitHeight:32; onClicked:root.close() }
                    }
                }
            }
        }
    }
}

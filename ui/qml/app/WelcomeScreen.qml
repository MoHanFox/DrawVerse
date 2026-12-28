import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../theme"
import "../controls"
import "../preferences"

Item {
    id:root
    property bool ready:false
    property string stage:""
    property string error:""
    signal newCanvasRequested()
    signal openRequested()
    property var manager:null
    signal recentRequested(url file)
    readonly property var files: visible && manager ? manager.recentFiles : []
    QtObject {
        id: preferences
        property bool byDate: root.manager ? root.manager.recentByDate : false
    }
    Column {
        visible: !root.files.length
        anchors.centerIn:parent
        spacing:26
        width:Math.min(520,parent.width-48)
        Label {
            objectName:"welcomeTitle"
            width:parent.width
            text:"DrawVerse"
            horizontalAlignment:Text.AlignHCenter
            color:"#eeeeee";font.pixelSize:36;font.weight:Font.Medium
        }
        Item {
            width:parent.width;height:44
            Label {
                objectName:"welcomeLoadingStatus"
                anchors.centerIn:parent
                visible:!root.ready
                text:root.error.length?root.error:root.stage
                color:root.error.length?"#efb2ab":Theme.muted
                font.pixelSize:12
                width:parent.width;wrapMode:Text.Wrap
                horizontalAlignment:Text.AlignHCenter
                Accessible.role:Accessible.StaticText
                Accessible.name:text
            }
            Row {
                objectName:"welcomeActions"
                anchors.centerIn:parent;spacing:14
                visible:root.ready
                Repeater {
                    model:[Theme.t("新建画布..."),Theme.t("打开...")]
                    delegate:Button {
                        id:actionButton
                        required property int index
                        required property string modelData
                        objectName:index===0?"welcomeNewCanvas":"welcomeOpen"
                        text:modelData
                        width:126;height:34
                        enabled:root.ready
                        hoverEnabled:true
                        contentItem:Text {
                            text:actionButton.text;color:"#ffffff";font.pixelSize:13
                            horizontalAlignment:Text.AlignHCenter;verticalAlignment:Text.AlignVCenter
                        }
                        background:Rectangle {
                            radius:height/2
                            color:actionButton.index===0?(actionButton.down?"#2459a8":actionButton.hovered?"#4288eb":"#3276d6"):(actionButton.down?Theme.hover:actionButton.hovered?"#36393e":"#282b30")
                            border.width:actionButton.index===1 || actionButton.visualFocus?1:0
                            border.color:actionButton.visualFocus?"#9ecbff":"#eeeeee"
                        }
                        onClicked: index===0?root.newCanvasRequested():root.openRequested()
                    }
                }
            }
        }
        Label {
            visible:root.ready && root.error.length>0
            width:parent.width;text:root.error;color:"#efb2ab";font.pixelSize:12
            wrapMode:Text.Wrap;horizontalAlignment:Text.AlignHCenter
        }
    }

    Item {
        anchors.fill: parent
        visible: root.files.length > 0
        Rectangle {
            id: sidebar
            width: Math.min(350, Math.max(190, parent.width * .24))
            height: parent.height
            color: Theme.field
            Rectangle { anchors.right:parent.right; height:parent.height; width:1; color:Theme.categorySeparator }
            Column {
                anchors.centerIn: parent
                anchors.verticalCenterOffset: -Math.min(48, parent.height * .04)
                width: Math.min(190, sidebar.width*.74)
                spacing: 12
                Image {
                    source: "../assets/logo.png"
                    width: 54; height:54; mipmap:true; fillMode:Image.PreserveAspectFit
                    anchors.horizontalCenter:parent.horizontalCenter
                }
                Label {
                    anchors.horizontalCenter:parent.horizontalCenter
                    text:"DrawVerse"; font.pixelSize:24; font.weight:Font.DemiBold; color:Theme.strongText
                }
                Rectangle {
                    anchors.horizontalCenter:parent.horizontalCenter
                    width:parent.width*.54; height:1/Screen.devicePixelRatio
                    color:"#ffffff"; opacity:.43
                }
                SettingsButton {
                    text:Theme.t("新建文件"); primary:true; enabled:root.ready
                    width:parent.width; height:35; font.pixelSize:13
                    onClicked:root.newCanvasRequested()
                }
                SettingsButton {
                    id:openRecentFile
                    text:Theme.t("打开文件"); enabled:root.ready
                    width:parent.width; height:35; font.pixelSize:13
                    onClicked:root.openRequested()
                }
                Label {
                    width:parent.width
                    horizontalAlignment:Text.AlignHCenter
                    text:root.error || (!root.ready ? root.stage : "")
                    color:root.error ? "#efb2ab" : Theme.muted
                    wrapMode:Text.Wrap
                }
            }
        }
        ColumnLayout {
            anchors { left:sidebar.right; right:parent.right; top:parent.top; bottom:parent.bottom
                      leftMargin:Math.min(80,parent.width*.055); rightMargin:Math.min(80,parent.width*.055); bottomMargin:16 }
            spacing:12
            Label {
                Layout.fillWidth:true
                topPadding:Math.min(56,root.height*.06); bottomPadding:12
                horizontalAlignment:Text.AlignHCenter
                text:Theme.t("欢迎使用 DrawVerse"); font.pixelSize:24; font.weight:Font.Medium; color:Theme.strongText
            }
            RowLayout {
                Layout.fillWidth:true
                Label { text:Theme.t("最近使用"); font.pixelSize:14; color:Theme.text; Layout.fillWidth:true }
                ToolButton {
                    id: order
                    text:preferences.byDate ? Theme.t("修改时间") : Theme.t("最近打开")
                    background:null
                    contentItem:Row {
                        spacing:6
                        Label {
                            id:orderLabel
                            text:order.text; font.pixelSize:12
                            color:order.hovered || options.opened ? Theme.strongText : Theme.muted
                        }
                        Icon {
                            anchors.verticalCenter:parent.verticalCenter
                            name:"down"; width:14; height:14; color:orderLabel.color
                            rotation:options.opened ? 180 : 0
                        }
                    }
                    onClicked:options.open()
                    Menu {
                        id:options
                        x:order.width-width; y:order.height; width:132; padding:4
                        background:Rectangle { color:Theme.raised; radius:6; border.color:Theme.controlEdge }
                        Repeater {
                            model:[Theme.t("最近打开"),Theme.t("修改时间")]
                            delegate:MenuItem {
                                id:choice
                                required property int index
                                required property string modelData
                                height:30
                                contentItem:Label {
                                    text:choice.modelData; verticalAlignment:Text.AlignVCenter
                                    color:choice.index===Number(preferences.byDate) ? Theme.strongText : Theme.text
                                }
                                background:Rectangle { radius:3; color:choice.highlighted ? Theme.hover : "transparent" }
                                onTriggered:root.manager.recentByDate=index===1
                            }
                        }
                    }
                }
            }
            ListView {
                id: history
                Layout.fillWidth:true; Layout.fillHeight:true; clip:true
                readonly property int columns: Math.max(1,Math.floor((width+6)/206))
                readonly property real tileWidth: Math.min(238,Math.floor((width-12+18)/columns)-18)
                model: {
                    const rows=[]
                    const items=root.files.slice()
                    const dated=preferences.byDate
                    if (dated) items.sort((a,b)=>b.modified-a.modified)
                    let last="", row
                    for (const file of items) {
                        const day=dated ? (file.modified ? Qt.formatDate(new Date(file.modified),Theme.t("yyyy年M月d日")) : Theme.t("时间未知")) : ""
                        if (!row || last!==day || row.entries.length>=columns) {
                            row={heading:last!==day ? day : "", entries:[]}
                            rows.push(row)
                        }
                        row.entries.push(file)
                        last=day
                    }
                    return rows
                }
                onModelChanged:positionViewAtBeginning()
                ScrollBar.vertical:ScrollBar {}
                delegate:Column {
                    id:line
                    required property var modelData
                    width:history.width
                    Label {
                        visible:text.length>0; text:line.modelData.heading
                        color:Theme.muted; font.pixelSize:12; topPadding:6; bottomPadding:12
                    }
                    Row {
                        spacing:18
                        Repeater {
                            model:line.modelData.entries
                            delegate:Item {
                                id:tile
                                required property var modelData
                                readonly property int extensionAt:modelData.name.lastIndexOf(".")
                                width:history.tileWidth; height:openFile.height+18
                                AbstractButton {
                                    id:openFile
                                    width:parent.width; height:preview.height+68
                                    enabled:root.ready; hoverEnabled:true
                                    Accessible.name:tile.modelData.name
                                    ToolTip.visible:hovered; ToolTip.delay:700; ToolTip.text:tile.modelData.path
                                    onClicked:root.recentRequested(tile.modelData.url)
                                    background:Rectangle {
                                        radius:6
                                        color:openFile.hovered ? Theme.hover : Theme.raised
                                    }
                                }
                                Rectangle {
                                    id:preview
                                    width:parent.width; height:Math.round(width*.74); radius:6
                                    bottomLeftRadius:0; bottomRightRadius:0
                                    color:Theme.field
                                    Image {
                                        id:picture
                                        anchors.fill:parent; anchors.topMargin:6; anchors.bottomMargin:6
                                        source:tile.modelData.preview; asynchronous:true; cache:false
                                        fillMode:Image.PreserveAspectFit; mipmap:true
                                    }
                                    Icon {
                                        visible:picture.status===Image.Error; anchors.centerIn:parent
                                        width:34; height:34; name:"photo"; color:Theme.muted
                                    }
                                }
                                Rectangle {
                                    x:11; y:preview.height-height/2
                                    width:22; height:22; radius:5; color:Theme.panelBar
                                    readonly property bool project: /[.](ora|dvs)$/i.test(tile.modelData.name)
                                    Image { visible:parent.project; anchors.centerIn:parent; width:18; height:18; source:"../assets/logo.png"; mipmap:true }
                                    readonly property bool photoshop: /[.]psd$/i.test(tile.modelData.name)
                                    Rectangle { visible:parent.photoshop; anchors.centerIn:parent;width:19;height:19;radius:4;color:"#001e36"
                                        Text {anchors.centerIn:parent;text:"Ps";font.bold:true;font.pixelSize:13;color:"#31a8ff"}
                                    }
                                    Icon { visible:!parent.project && !parent.photoshop; anchors.centerIn:parent; width:16; height:16; name:"photo"; color:Theme.text }
                                }
                                RowLayout {
                                    anchors.top:preview.bottom; anchors.topMargin:10
                                    x:12; width:parent.width-20; height:54; spacing:2
                                    ColumnLayout {
                                        Layout.fillWidth:true; Layout.minimumWidth:0
                                        spacing:3
                                        Label {
                                            Layout.fillWidth:true; Layout.minimumWidth:0
                                            text:tile.extensionAt>0 ? tile.modelData.name.slice(0,tile.extensionAt) : tile.modelData.name
                                            textFormat:Text.PlainText; elide:Text.ElideMiddle; font.pixelSize:12
                                            font.weight:Font.Medium; color:Theme.strongText
                                        }
                                        Label {
                                            text:tile.extensionAt>0 ? tile.modelData.name.slice(tile.extensionAt+1).toUpperCase() : Theme.t("文件")
                                            font.pixelSize:11; color:Theme.muted
                                        }
                                    }
                                    IconButton {
                                        glyph:"folder"; tooltip:Theme.t("在文件夹中显示"); implicitWidth:24; implicitHeight:24
                                        onClicked:if(!root.manager.revealRecent(tile.modelData.url)) missing.open()
                                    }
                                    IconButton {
                                        glyph:"trash"; tooltip:Theme.t("清除这条记录"); implicitWidth:24; implicitHeight:24
                                        onClicked:{confirmRemoval.file=tile.modelData;confirmRemoval.open()}
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    Popup {
        id:missing
        anchors.centerIn:parent; padding:16
        background:Rectangle { color:Theme.raised; radius:6 }
        contentItem:Label { text:Theme.t("无法打开所在文件夹"); color:Theme.strongText }
        Timer { running:missing.opened; interval:2400; onTriggered:missing.close() }
    }
    Popup {
        id:confirmRemoval
        property var file:null
        anchors.centerIn:parent; modal:true; focus:true; padding:20; width:360
        background:Rectangle { color:Theme.surface; radius:10; border.color:Theme.controlEdge }
        contentItem:ColumnLayout {
            spacing:12
            Label { text:Theme.t("清除这条访问记录？"); font:Theme.dialogTitleFont; color:Theme.strongText }
            Label { Layout.fillWidth:true; text:confirmRemoval.file ? confirmRemoval.file.name : ""; elide:Text.ElideMiddle; color:Theme.text }
            Label { text:Theme.t("仅从主页移除，磁盘上的文件将保留。"); color:Theme.muted }
            RowLayout {
                Layout.alignment:Qt.AlignRight; Layout.topMargin:10; spacing:10
                SettingsButton { text:Theme.t("取消"); onClicked:confirmRemoval.close() }
                SettingsButton {
                    text:Theme.t("清除记录"); primary:true
                    onClicked:{confirmRemoval.close();root.manager.removeRecent(confirmRemoval.file.url)}
                }
            }
        }
    }
}

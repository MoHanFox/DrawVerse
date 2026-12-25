import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window
import DrawVerse 1.0
import "../brushes"
import "../canvas"
import "../color"
import "../color/Lab.js" as Lab
import "../controls"
import "../layers"
import "../theme"

Item {
    id: root
    property string panelId
    property var canvasView
    readonly property var definition: Workspace.panelDefinition(panelId)
    readonly property string kind: definition.kind || ""
    // Panel components can register independent menu toggles with stable, namespaced keys.
    readonly property var menuOptions:content.item && content.item.panelMenuOptions || []
    function optionEnabled(option){
        const enabled=Workspace.panelOptions[option.key]
        return enabled===undefined ? option.initial : !!enabled
    }
    Component.onDestruction: {
        // Category replacement can destroy this item before requested changes.
        // Complete deferred controls while their creation context still exists.
        if(content.status===Loader.Loading)content.asynchronous=false
        content.active=false
    }
    Loader {
        id:content
        // Loader is a focus scope, including asynchronously created panel content.
        focus: true
        objectName: "panelContentLoader:"+root.panelId
        anchors.fill: parent
        anchors.margins: 5
        // Hiding a native window does not hide its content item's visible property.
        // Cancel pending incubation for hidden windows and closing clients as well.
        readonly property bool requested:root.visible && root.Window.window !== null && root.Window.window.visible && !PaintClient.closing
        readonly property Component requestedComponent:root.kind === "color" || root.kind === "palette" ? colorPanel : root.kind === "brush-settings" || (root.kind === "brush" && root.definition.custom) ? brushPanel : root.kind === "brush" ? brushLibrary : root.kind === "layers" ? layersPanel : root.kind === "history" ? historyPanel : root.kind === "navigator" ? navigatorPanel : null
        active:false
        function synchronizeContent() {
            if(status===Loader.Loading && (!requested || sourceComponent!==requestedComponent))asynchronous=false
            if(!requested) {active=false;return}
            asynchronous=root.kind==="layers"
            sourceComponent=requestedComponent
            active=true
        }
        onRequestedChanged:synchronizeContent()
        onRequestedComponentChanged:synchronizeContent()
        Component.onCompleted:synchronizeContent()
    }
    Component {
        id: colorPanel
        ColumnLayout {
            id:colors
            readonly property var panelMenuOptions:[
                {key:"color.hsv",title:"HSV 滑块",initial:true},
                {key:"color.lab",title:"Lab 滑块",initial:false}
            ]
            readonly property bool showHsv:root.optionEnabled(panelMenuOptions[0])
            readonly property bool showLab:root.optionEnabled(panelMenuOptions[1])
            readonly property var lab:showLab?Lab.fromColor(PaintClient.brushColor):null
            function pickLab(channels,index,n){
                PaintClient.brushColor=Lab.withChannel(channels,index,n)
            }
            spacing: 3
            RowLayout {
                Layout.fillWidth: true; spacing: 6
                Item {
                    Layout.preferredWidth: 36; Layout.preferredHeight: 48
                    Rectangle {objectName:"secondaryColorSwatch";x:9;y:14;width:25;height:25;color:PaintClient.secondaryBrushColor;border.color:Theme.line
                        MouseArea {anchors.fill:parent;onClicked:PaintClient.swapBrushColors()}
                    }
                    Rectangle {objectName:"foregroundColorSwatch";width:25;height:25;color:PaintClient.brushColor;border.color:Theme.line
                        MouseArea {anchors.fill:parent;onClicked:PaintClient.swapBrushColors()}
                    }
                }
                ColumnLayout {
                    Layout.fillWidth: true; spacing: 0
                    Repeater {
                        model: colors.showHsv?["H","S","B"]:[]
                        RowLayout {
                            required property string modelData
                            required property int index
                            Layout.fillWidth: true; spacing: 3
                            Label {id:valueCaption; text:modelData;color:Theme.muted;font.pixelSize:8;Layout.preferredWidth:7}
                            HsvSlider {
                                Layout.fillWidth: true; Layout.minimumWidth: 24
                                axis:index;hue:wheel.hue;saturation:wheel.saturation;brightness:wheel.value
                                value:index===0?wheel.hue:index===1?wheel.saturation:wheel.value
                                ToolTip.delay:500
                                ToolTip.visible:index<2 && hovered && !pressed
                                ToolTip.text:"按住 Ctrl 保持视觉明度"
                                onPressedChanged:if(index<2 && !pressed){wheel.endHueDrag();Workspace.hueDrag=0}
                                onMoved:{
                                    if(index===2){wheel.pickHsv(wheel.hue,wheel.saturation,value);return}
                                    if(index===0)wheel.pickHue(value)
                                    else wheel.pickSaturation(value)
                                    if(pressed)Workspace.hueDrag=wheel.locked?2:1
                                    else wheel.endHueDrag()
                                }
                            }
                            CompactSpinBox {scrubLabel: valueCaption;
                                objectName:"hsvValue:"+modelData
                                Layout.preferredWidth:34;implicitHeight:16;leftPadding:2;rightPadding:2;topPadding:0;bottomPadding:0;font.pixelSize:8
                                from:0;to:index===0?360:100;editable:true
                                value:Math.round((index===0?wheel.hue:index===1?wheel.saturation:wheel.value)*to)

                                onValueModified:{
                                    wheel.endHueDrag()
                                    if(index===0)wheel.pickHue(value/360)
                                    else if(index===1)wheel.pickSaturation(value/100)
                                    else wheel.pickHsv(wheel.hue,wheel.saturation,value/100)
                                    wheel.endHueDrag()
                                }
                            }
                        }
                    }
                    Rectangle {visible:colors.showHsv && colors.showLab;Layout.fillWidth:true;Layout.topMargin:5;Layout.bottomMargin:5;Layout.preferredHeight:1;color:Theme.line}
                    Repeater {
                        model:colors.showLab?["L","a","b"]:[]
                        RowLayout {
                            required property int index
                            required property string modelData
                            Layout.fillWidth:true;spacing:3
                            Label {id:labCaption;text:modelData;color:Theme.muted;font.pixelSize:8;Layout.preferredWidth:7}
                            HsvSlider {
                                id:labSlider
                                Layout.fillWidth:true;Layout.minimumWidth:24
                                axis:index;from:index===0?0:-128;to:index===0?100:127
                                property var dragStart:null
                                labChannels:dragStart || colors.lab
                                value:colors.lab?colors.lab[index]:0
                                onPressedChanged:dragStart=pressed?colors.lab:null
                                onMoved:colors.pickLab(labChannels,index,value)
                            }
                            CompactSpinBox {
                                scrubLabel:labCaption;objectName:"labValue:"+modelData
                                Layout.preferredWidth:34;implicitHeight:16;leftPadding:2;rightPadding:2;topPadding:0;bottomPadding:0;font.pixelSize:8
                                from:labSlider.from;to:labSlider.to;editable:true
                                value:colors.lab?Math.round(colors.lab[index]):0
                                onValueModified:colors.pickLab(colors.lab,index,value)
                            }
                        }
                    }
                }
            }
            ColorWheel {
                id:wheel;objectName:"colorWheel"
                Layout.fillWidth:true;Layout.fillHeight:true;Layout.preferredHeight:145;Layout.minimumHeight:colors.showLab && colors.showHsv?48:100;Layout.maximumHeight:190
                onHueGesture:state=>Workspace.hueDrag=state
                onVisibleChanged:if(!visible)Workspace.hueDrag=0
                HoverHandler {id:ringHover}
                ToolTip.delay:500
                ToolTip.visible:ringHover.hovered && !Workspace.hueDrag && inRing
                ToolTip.text:"按住 Ctrl 保持视觉明度"
                readonly property bool inRing:{
                    const p=ringHover.point.position
                    const d=Math.hypot(p.x-width/2,p.y-height/2)
                    const r=(Math.min(width,height)-6)/2
                    return d>=r*.85 && d<=r
                }
                Icon {name:"layerLock";anchors.right:parent.right;width:16;height:16;color:Theme.primaryButton;visible:Workspace.hueDrag===2}
                color:PaintClient.brushColor;onPicked:color=>PaintClient.brushColor=color
            }
            GridLayout {
                objectName:"recentColorGrid"
                visible:parent.height>245
                Layout.fillWidth:true;columns:12;rowSpacing:2;columnSpacing:2
                Repeater {
                    // Recently used colours, newest first. Empty on a fresh profile.
                    model:PaintClient.recentColors
                    Rectangle {required property string modelData;Layout.fillWidth:true;Layout.preferredHeight:12;color:modelData;border.color:Theme.line
                        MouseArea {anchors.fill:parent;onClicked:PaintClient.brushColor=modelData}
                    }
                }
            }
        }
    }
    Component { id: brushLibrary; BrushLibraryPanel {canvasView:root.canvasView;panelInset:5} }
    Component { id: brushPanel; BrushSettingsPanel {} }
    Component { id: layersPanel; LayersPanel {canvasView:root.canvasView;panelInset:content.anchors.margins} }
    Component {
        id: historyPanel
        ColumnLayout {
            id: historyContent
            property bool restoringHistory:false
            function restoreHistoryScroll(){restoringHistory=true;Qt.callLater(()=>{historyView.contentY=Math.min(PaintClient.documentHistoryScrollPosition(),Math.max(0,historyView.contentHeight-historyView.height));restoringHistory=false})}
            Component.onCompleted:if(!PaintClient.liquifyActive && !PaintClient.transformActive)restoreHistoryScroll()
            Connections {target:PaintClient;function onHistoryScopeChanging(liquify){if(!liquify)historyContent.restoringHistory=true}function onHistoryChanged(){if(historyContent.restoringHistory)historyContent.restoreHistoryScroll()}}
            spacing: 1
            ListView {
                id:historyView
                objectName:"historyList"
                Layout.fillWidth:true;Layout.fillHeight:true;clip:true
                model:PaintClient.historyEntries
                currentIndex:PaintClient.historyEntries.findIndex(entry=>entry.depth===PaintClient.undoDepth)
                onContentYChanged:if(!historyContent.restoringHistory)PaintClient.rememberDocumentHistoryScroll(contentY)
                onCurrentIndexChanged:if(currentIndex>=0 && !historyContent.restoringHistory)Qt.callLater(()=>{if(!historyContent.restoringHistory)positionViewAtIndex(currentIndex,ListView.Contain)})
                delegate:Rectangle {
                    required property int index
                    required property var modelData
                    property int depth:modelData.depth
                    width:ListView.view.width;height:24
                    objectName:"historyEntry:"+depth
                    readonly property int steps: depth - PaintClient.undoDepth
                    color: steps === 0 ? Theme.selected : jump.containsMouse ? Theme.hover : "transparent"
                    Icon {
                        objectName: "historyIcon:"+depth
                        anchors.verticalCenter: parent.verticalCenter
                        x: 7; width: 12; height: 12
                        name: modelData.icon
                        color: steps === 0 ? Theme.strongText : steps > 0 ? Theme.muted : Theme.text
                    }
                    Text {
                        objectName: "historyTitle:"+depth
                        anchors.verticalCenter: parent.verticalCenter
                        x: 26; width: Math.max(0, parent.width-x-10)
                        text: modelData.title; elide: Text.ElideRight
                        color: steps === 0 ? Theme.strongText : steps > 0 ? Theme.muted : Theme.text
                        font.pixelSize: 10
                    }
                    MouseArea {
                        id: jump
                        anchors.fill: parent
                        enabled: PaintClient.ready && !PaintClient.drawing && !PaintClient.fileBusy && !PaintClient.layerEditBusy && !PaintClient.liquifyBusy && !PaintClient.transformBusy
                        hoverEnabled: true
                        cursorShape: steps === 0 ? Qt.ArrowCursor : Qt.PointingHandCursor
                        ToolTip.delay: 450
                        ToolTip.visible: containsMouse && !pressed
                        ToolTip.text: modelData.title+" · "+(steps === 0 ? "当前状态" : (steps < 0 ? "回退 " : "恢复 ")+Math.abs(steps)+" 步")
                        onClicked: if (steps !== 0) PaintClient.selectHistory(parent.depth)
                    }
                }
                ScrollBar.vertical:ScrollBar {}
            }

        }
    }
    Component {
        id: navigatorPanel
        Rectangle {
            objectName:"navigatorPreview";color:Theme.background;radius:2;clip:true
            TransparencyGrid {objectName:"navigatorTransparency";x:mini.documentRect.x;y:mini.documentRect.y;width:mini.documentRect.width;height:mini.documentRect.height}
            PaintCanvas {id:mini;objectName:"navigatorCanvas";anchors.fill:parent;client:PaintClient;interactive:false}
            Rectangle {
                objectName:"navigatorViewFrame"
                readonly property rect region:root.canvasView?root.canvasView.visibleDocumentRect:Qt.rect(0,0,0,0)
                x:mini.documentRect.x+region.x*mini.zoom;y:mini.documentRect.y+region.y*mini.zoom
                width:region.width*mini.zoom;height:region.height*mini.zoom
                visible:region.width>0 && region.height>0 && root.canvasView && root.canvasView.visible && root.canvasView.client===PaintClient
                color:"transparent";border.color:"#ff3434";border.width:1;radius:2
            }
        }
    }
}

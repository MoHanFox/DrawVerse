import QtQuick
import DrawVerse 1.0
import QtQuick.Window
import QtQuick.Controls
import QtQuick.Layouts
import "../controls"
import "../menus"
import "../theme"

ColumnLayout {
    id: root
    function displayName(layer) {
        return layer.id === 1 && !layer.group && !layer.mask && layer.name === "背景"
            ? Theme.t("背景") : layer.name
    }
    objectName: "layersPanel"
    spacing: 3
    property int panelInset: 0
    component FilterMenu: GlassMenu {
        id:menu
        title:Theme.t("创建滤镜图层")
        property bool clipToTarget:false
        function create(kind){
            PaintClient.filterEditorRequested(kind,clipToTarget?root.control.id:0,0,{})
        }
        GlassMenuItem {text:Theme.t("曲线");onTriggered:menu.create(0)}
        GlassMenuItem {text:Theme.t("色阶");onTriggered:menu.create(1)}
        GlassMenuItem {text:Theme.t("色相 / 饱和度 / 明度");onTriggered:menu.create(2)}
        GlassMenuItem {text:Theme.t("色彩平衡");onTriggered:menu.create(11)}
        GlassMenuItem {text:Theme.t("黑白");onTriggered:menu.create(12)}
    }
    component PanelRule: Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 1
        Layout.leftMargin: -root.panelInset
        Layout.rightMargin: -root.panelInset
        color: Theme.menuRule
    }
    // Do not start a second set of delegate incubators inside an unfinished
    // asynchronous PanelContent. Its cancellation must own all pending work.
    property bool componentReady: false
    Component.onCompleted: { componentReady=true; layerList.synchronizeRows() }
    property var canvasView
    function finishSearch(clear) {
        if(clear) search.clear()
        if(canvasView) { canvasView.forceActiveFocus(); canvasView.Window.window.requestActivate() }
        else root.forceActiveFocus()
    }
    property var selected: {
        return layerIndex.byId[PaintClient.activeLayer] || {id:0,opacity:1,fill:1,locks:0,effectiveLocks:0,blendMode:0,group:false,mask:false,parent:0}
    }
    property var control: selected.mask ? layerIndex.byId[selected.parent] || selected : selected
    property bool editable: !PaintClient.liquifyActive && !PaintClient.transformActive && PaintClient.ready && !PaintClient.drawing && !PaintClient.layerEditBusy && !PaintClient.fileBusy
    function loadThumbnailSelection(id, modifiers) {
        if(!(modifiers & Qt.ControlModifier))return false
        if(root.editable) {
            const add=(modifiers & Qt.ShiftModifier)!==0
            const subtract=(modifiers & Qt.AltModifier)!==0
            PaintClient.selectLayerPixels(id,add ? (subtract ? 3 : 1) : (subtract ? 2 : 0))
        }
        return true
    }
    property bool unlocked: editable && !(control.effectiveLocks & 4)
    property bool parentLocked: {
        let parent=control.parent
        while(parent!==0) {
            const ancestor=layerIndex.byId[parent]
            if(!ancestor) return false
            if((ancestor.locks & 4)!==0) return true
            parent=ancestor.parent
        }
        return false
    }
    // Build once per publication, independent of selection, search and scroll.
    readonly property var layerIndex: {
        const rows = [], byId = {}, masks = {}, bases = {}
        const previous = {}, upper = {}, lower = {}
        for (const layer of PaintClient.layers) {
            byId[layer.id] = layer
            if (layer.clipped && layer.clipBase) bases[layer.clipBase] = true
            if (layer.mask) {
                masks[layer.parent] = layer
                continue
            }
            rows.push(layer)
            const sibling = previous[layer.parent]
            if (sibling) {
                upper[layer.id] = sibling
                lower[sibling.id] = layer
            }
            previous[layer.parent] = layer
        }
        return {rows, byId, masks, bases, upper, lower}
    }
    readonly property var masksByOwner: layerIndex.masks
    readonly property var clippingBases: layerIndex.bases
    function lowerSibling(layer) { return layerIndex.lower[layer.id] || null }
    function canClip(layer) { return layer.clipped || lowerSibling(layer)!==null }
    function upperSibling(layer) { return layerIndex.upper[layer.id] || null }
    function openLayerContext(id, source, x, y, mask) {
        root.forceActiveFocus()
        if(mask)PaintClient.selectLayer(id)
        else if(PaintClient.selectedLayers.indexOf(id)<0)PaintClient.selectLayers(id,0)
        else PaintClient.selectLayer(id)
        const point=source.mapToItem(root,x,y)
        layerContextMenu.popup(point.x,point.y)
    }
    property var dragHovered: null
    property bool draggingLayer: false
    property var draggedLayerIds:[]
    property real dragViewportY: -1
    function dropToRoot(payload) {
        const source=PaintClient.layerDragIds(payload)
        if(source.length===0)return false
        const roots=PaintClient.layers.filter(function(l){return l.parent===0 && !l.mask && source.indexOf(l.id)<0})
        return roots.length ? PaintClient.acceptLayerDrop(payload,roots[roots.length-1].id,2) : PaintClient.acceptLayerDrop(payload,0,0)
    }
    function canMoveInto(group) {
        if((group.effectiveLocks & 4)!==0)return false
        const selection=PaintClient.selectedLayers
        let parent=group.id
        while(parent!==0) {
            if(selection.indexOf(parent)>=0)return false
            const ancestor=layerIndex.byId[parent]
            if(!ancestor)return false
            parent=ancestor.parent
        }
        return selectedRoots.some(layer=>layer.parent!==group.id)
    }
    property var selectedRoots: {
        const selection=PaintClient.selectedLayers
        const byId=layerIndex.byId
        return layerIndex.rows.filter(layer=>{
            if(layer.mask || selection.indexOf(layer.id)<0)return false
            let parent=layer.parent
            while(parent!==0) {
                if(selection.indexOf(parent)>=0)return false
                const ancestor=byId[parent]
                if(!ancestor)return false
                parent=ancestor.parent
            }
            return true
        })
    }
    PanelSearchField {
        id: search
        objectName: "layerSearch"
        Layout.fillWidth: true
        placeholderText: Theme.t("搜索图层名称")
        rowCount: layerRows.count
        onAccepted: root.finishSearch(false)
        Keys.onEscapePressed: event=>{root.finishSearch(true);event.accepted=true}
    }
    RowLayout {
        Layout.fillWidth: true; spacing: 4
        CompactComboBox {
            id: blend
            objectName: "layerBlendMode"
            Layout.fillWidth: true; Layout.minimumWidth: 48; implicitHeight: 20
            enabled: root.unlocked
            readonly property var regularModes: blending.regularModes
            model:root.control.group?[Theme.t("穿透")].concat(regularModes):regularModes
            currentIndex: root.control.group?(root.control.blendMode===27?0:root.control.blendMode+1):root.control.blendMode
            function modeAt(index) {return root.control.group?(index===0?27:index-1):index}
            onOptionHovered:index=>{if(index>=0)PaintClient.previewLayerBlend(root.control.id,modeAt(index));else PaintClient.clearLayerBlendPreview()}
            onMenuClosed:PaintClient.clearLayerBlendPreview()
            onActivated:index=>{PaintClient.clearLayerBlendPreview();PaintClient.setLayerBlend(root.control.id,modeAt(index))}
            ToolTip.delay:1000;ToolTip.visible: hovered; ToolTip.text: root.control.group?Theme.t("组设为穿透时，组内混合模式可以影响组外下方图层；其他模式隔离合成。"):Theme.t("图层混合模式")
        }
        Label { text: Theme.t("不透明度"); color: Theme.muted; font.pixelSize:Theme.controlSize }
        LayerPercent {
            objectName: "layerOpacity"; Layout.preferredWidth: 58
            fraction: root.control.opacity; enabled: root.unlocked
            onCommitted: fraction => PaintClient.setLayerProperties(root.control.id,root.control.visible,fraction)
        }
    }
    RowLayout {
        Layout.fillWidth: true; spacing: 3
        Label { text: Theme.t("锁定："); color: Theme.muted; font.pixelSize:Theme.controlSize }
        LayerLock { objectName: "lockTransparency"; kind: 1; selected: (root.control.locks & 1)!==0; enabled: root.editable && !root.parentLocked && !root.control.group; onClicked: PaintClient.setLayerLocks(root.control.id,root.control.locks ^ 1) }
        LayerLock { objectName: "lockPosition"; kind: 2; selected: (root.control.locks & 2)!==0; enabled: root.editable && !root.parentLocked; onClicked: PaintClient.setLayerLocks(root.control.id,root.control.locks ^ 2) }
        LayerLock { objectName: "lockAll"; kind: 4; selected: (root.control.locks & 4)!==0; enabled: root.editable && !root.parentLocked; onClicked: PaintClient.setLayerLocks(root.control.id,root.control.locks ^ 4) }
        Item { Layout.fillWidth: true }
        Label { text: Theme.t("填充"); color: Theme.muted; font.pixelSize:Theme.controlSize }
        LayerPercent { objectName: "layerFill"; Layout.preferredWidth: 58; enabled: root.unlocked; fraction: root.control.fill; onCommitted: fraction => PaintClient.setLayerFill(root.control.id,fraction) }
    }
    RowLayout {
        visible:root.selected.mask;Layout.fillWidth:true
        Label {text:Theme.t("密度");color:Theme.muted;font.pixelSize:10}
        LayerPercent {objectName:"maskDensity";Layout.preferredWidth:73;fraction:root.selected.opacity;enabled:root.unlocked;onCommitted:fraction=>PaintClient.setLayerProperties(root.selected.id,root.selected.visible,fraction)}
    }
    PanelRule { Layout.topMargin: 2 }
    PanelRowModel {id:layerRows}
    ListView {
        id: layerList
        objectName: "layerList"
        Layout.fillWidth: true; Layout.fillHeight: true; clip: true; spacing: 0; cacheBuffer: 34
        Layout.leftMargin: -root.panelInset
        Layout.rightMargin: -root.panelInset
        Layout.topMargin: -root.spacing
        Layout.bottomMargin: -root.spacing
        Rectangle { parent:layerList;anchors.fill:parent;z:-1;color:Theme.listBase }
        model: root.componentReady ? layerRows : null
        readonly property var visibleRows: {
            const all=root.layerIndex.rows; const query=search.text.trim().toLowerCase()
            if(query.length>0) {
                const byId=root.layerIndex.byId, matches={}, shown={}
                all.forEach(function(layer){if(root.displayName(layer).toLowerCase().indexOf(query)>=0){matches[layer.id]=true;shown[layer.id]=true}})
                all.forEach(function(layer){
                    let parent=layer.parent
                    while(parent && byId[parent]) {
                        if(matches[parent]) shown[layer.id]=true
                        parent=byId[parent].parent
                    }
                })
                all.forEach(function(layer){
                    if(!shown[layer.id]) return
                    let parent=layer.parent
                    while(parent && byId[parent]) {shown[parent]=true;parent=byId[parent].parent}
                })
                return all.filter(function(layer){return !!shown[layer.id]})
            }
            const collapsed=PaintClient.collapsedGroups
            if(collapsed.length===0) return all
            const hiddenParents=new Set()
            for(const id of collapsed) hiddenParents.add(id)
            return all.filter(function(layer) {
                let parent=layer.parent
                while(parent!==0) { if(hiddenParents.has(parent)) return false; parent=root.layerIndex.byId[parent]?.parent || 0 }
                return true
            })
        }
        function synchronizeRows() {
            if(!root.componentReady)return
            layerRows.synchronize(visibleRows)
        }
        onVisibleRowsChanged:synchronizeRows()
        Component.onCompleted:synchronizeRows()
        ScrollBar.vertical: ScrollBar {
            id: layerScroll
            width: 10; padding: 2; z: 5
            policy: layerList.contentHeight>layerList.height ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff
            background: Rectangle { color: Theme.documentStrip }
            contentItem: Rectangle { radius:2; color:layerScroll.pressed || layerScroll.hovered ? Theme.muted : Theme.disabled }
        }
        WheelHandler {
            objectName:"layerListWheel"
            enabled:root.draggingLayer
            onWheel:function(event){const step=event.pixelDelta.y!==0?event.pixelDelta.y:event.angleDelta.y*.5;layerList.contentY=Math.max(0,Math.min(Math.max(0,layerList.contentHeight-layerList.height),layerList.contentY-step));event.accepted=true}
        }
        Label {objectName:"layerSearchEmpty";anchors.centerIn:parent;visible:search.text.trim().length>0 && layerList.count===0;text:Theme.t("没有匹配的图层");color:Theme.muted;font.pixelSize:10}
        currentIndex: {
            const rows=layerList.visibleRows
            for(let i=0;i<rows.length;i++)if(rows[i].id===root.control.id)return i
            return -1
        }
        function ensureSelectedVisible() { if(currentIndex>=0)positionViewAtIndex(currentIndex,ListView.Contain) }
        onCurrentIndexChanged: Qt.callLater(ensureSelectedVisible)
        onHeightChanged: Qt.callLater(ensureSelectedVisible)
        DropArea {
            objectName: "layerEmptyDrop"
            x:0; y:Math.max(0,layerList.contentHeight-layerList.contentY)
            width:layerList.width; height:Math.max(0,layerList.height-y)
            keys:["application/x-drawverse-layer"];enabled:root.editable
            Rectangle {anchors.fill:parent;color:parent.containsDrag?Theme.selected:"transparent"}
            onDropped:d=>{if(root.dropToRoot(d.getDataAsString("application/x-drawverse-layer")))d.acceptProposedAction()}
        }
        delegate:
                Rectangle {
                    id: row
                    required property var entry
                    readonly property var modelData:entry
                    objectName: "layerRow:"+modelData.id
                    width: layerList.width-(layerScroll.visible ? layerScroll.width : 0); height: modelData.group?25:28
                    property var maskNode: root.masksByOwner[modelData.id] || null
                    property bool active: PaintClient.activeLayer===modelData.id || (maskNode!==null && PaintClient.activeLayer===maskNode.id)
                    // Row background shows selection; the thumbnail frame shows the edit target.
                    property bool multiSelected: PaintClient.selectedLayers.indexOf(modelData.id)>=0
                    readonly property bool isFilter:!!modelData.filter && modelData.filter.kind!==undefined
                    function editFilter(){
                        if(isFilter && !(modelData.effectiveLocks&4))PaintClient.filterEditorRequested(modelData.filter.kind,0,modelData.id,modelData.filter)
                    }
                    property bool renaming:false
                    property bool renameRequested:false
                    function beginRename(){if(!PaintClient.ready || PaintClient.drawing || PaintClient.liquifyActive || PaintClient.transformActive || PaintClient.fileBusy)return;renameRequested=true;tryBeginRename()}
                    function tryBeginRename(){if(!root.editable)return;renameRequested=false;renaming=true;nameEditor.text=root.displayName(modelData);nameEditor.forceActiveFocus();nameEditor.selectAll()}
                    function finishRename(commit){if(!renaming)return;renaming=false;if(commit && nameEditor.text !== root.displayName(modelData) && nameEditor.text.trim().length)PaintClient.renameLayer(modelData.id,nameEditor.text);root.forceActiveFocus()}
                    Connections {target:PaintClient;function onStateChanged(){if(row.renameRequested)row.tryBeginRename()}}
                    Component.onCompleted: { if(!modelData.group)PaintClient.requestLayerPreview(modelData.id) }
                    Component.onDestruction: { if(!modelData.group)PaintClient.releaseLayerPreview(modelData.id) }
                    HoverHandler { id: layerHover }
                    color: multiSelected ? Theme.selected : layerHover.hovered ? Theme.hover : Theme.surface
                    Rectangle { anchors.bottom:parent.bottom; width:parent.width;height:1;color:Theme.documentStrip }
                    Rectangle { x:26;width:1;height:parent.height;color:Theme.documentStrip }
                    MouseArea {
                        objectName:"layerDragHandle:"+row.modelData.id
                        anchors.fill:parent;acceptedButtons:Qt.LeftButton | Qt.RightButton;property point origin;property bool clippingGesture:false;property bool dragging:false
                        onPressed:mouse=>{
                            origin=Qt.point(mouse.x,mouse.y);clippingGesture=false;dragging=false
                            if(root.editable && (mouse.modifiers & Qt.AltModifier) && mouse.y<5) {
                                const upper=root.upperSibling(row.modelData)
                                if(upper && !(upper.effectiveLocks & 4)){clippingGesture=true;PaintClient.setLayerClipping(upper.id,!upper.clipped)}
                            }
                        }
                        onPositionChanged:mouse=>{if(pressed && (pressedButtons & Qt.LeftButton) && !dragging && !clippingGesture && root.editable && !row.modelData.mask && Math.abs(mouse.x-origin.x)+Math.abs(mouse.y-origin.y)>10){dragging=true;root.draggingLayer=true;root.draggedLayerIds=PaintClient.layerDragIds(PaintClient.layerDragPayload(row.modelData.id));PaintClient.beginLayerDrag(row.modelData.id);root.draggedLayerIds=[];root.draggingLayer=false;root.dragViewportY=-1}}
                        onClicked:mouse=>{
                            if(mouse.button===Qt.RightButton)root.openLayerContext(row.modelData.id,row,mouse.x,mouse.y,false)
                            else if(!clippingGesture && !dragging){root.forceActiveFocus();PaintClient.selectLayers(row.modelData.id,Number(mouse.modifiers))}
                        }
                        onDoubleClicked:mouse=>{if(mouse.button===Qt.LeftButton && row.isFilter && !nameCell.contains(nameCell.mapFromItem(row,mouse.x,mouse.y)))row.editFilter();else if(mouse.button===Qt.LeftButton && nameCell.contains(nameCell.mapFromItem(row,mouse.x,mouse.y)))row.beginRename()}
                    }
                    MouseArea {
                        id: clippingBoundary
                        objectName:"clippingBoundary:"+row.modelData.id
                        x:0;y:parent.height-5;width:parent.width;height:6;z:5
                        enabled:root.editable && root.canClip(row.modelData) && !(row.modelData.effectiveLocks & 4)
                        hoverEnabled:true
                        cursorShape:Qt.PointingHandCursor
                        onPressed:mouse=>{
                            if(mouse.modifiers & Qt.AltModifier)PaintClient.setLayerClipping(row.modelData.id,!row.modelData.clipped)
                            else mouse.accepted=false
                        }
                        ToolTip.delay:1000;ToolTip.visible:containsMouse
                        ToolTip.text:row.modelData.clipped ? Theme.t("Alt / Option 点击释放剪贴蒙版") : Theme.t("Alt / Option 点击创建剪贴蒙版")
                    }
                    property int dropPlacement: 0
                    property point dropPoint
                    function updateDrop(d) {
                        dropPoint=Qt.point(d.x,d.y);root.dragHovered=row;root.dragViewportY=row.mapToItem(layerList,d.x,d.y).y
                        if(modelData.group) {
                            const expanded=PaintClient.collapsedGroups.indexOf(modelData.id)<0
                            dropPlacement=expanded?(d.y<height/3?1:0):(d.y>height/3 && d.y<height*2/3?0:d.y<height/2?1:2)
                        } else dropPlacement=d.y<height/2?1:2
                    }
                    DropArea {
                        id:layerDrop;objectName:"layerDrop:"+row.modelData.id
                        anchors.fill:parent;keys:["application/x-drawverse-layer"];enabled:root.editable && !row.modelData.mask && root.draggedLayerIds.indexOf(row.modelData.id)<0
                        onEntered:d=>row.updateDrop(d)
                        onPositionChanged:d=>row.updateDrop(d)
                        onExited:{if(root.dragHovered===row)root.dragHovered=null}
                        onDropped:d=>{row.updateDrop(d);root.dragHovered=null;root.dragViewportY=-1;if(PaintClient.acceptLayerDrop(d.getDataAsString("application/x-drawverse-layer"),row.modelData.id,row.dropPlacement))d.acceptProposedAction()}
                    }
                    Rectangle {anchors.fill:parent;color:"transparent";border.width:2;border.color:Theme.accent;visible:layerDrop.containsDrag && row.dropPlacement===0}
                    Rectangle {width:parent.width;height:2;y:row.dropPlacement===1?0:parent.height-2;color:Theme.accent;visible:layerDrop.containsDrag && row.dropPlacement!==0}
                    Timer {interval:600;running:layerDrop.containsDrag && row.dropPlacement===0 && PaintClient.collapsedGroups.indexOf(row.modelData.id)>=0;onTriggered:PaintClient.toggleGroupExpanded(row.modelData.id)}
                    RowLayout {
                        anchors.fill: parent; anchors.rightMargin: 5; spacing: 2
                        ToolButton {
                            objectName: "layerVisibility:"+row.modelData.id
                            id: eyeButton
                            Layout.preferredWidth:26; Layout.minimumWidth:26; Layout.fillHeight:true
                            enabled: root.editable; padding: 0
                            background: Rectangle {color:eyeButton.hovered ? Theme.hover : "transparent"}
                            onClicked: PaintClient.setLayerProperties(row.modelData.id,!row.modelData.visible,row.modelData.opacity)
                            ToolTip.delay:1000;ToolTip.visible: hovered; ToolTip.text: row.modelData.visible ? Theme.t("隐藏图层") : Theme.t("显示图层")
                            contentItem: Item {
                                Icon {anchors.centerIn:parent;width:14;height:14;name:"layerEye";visible:row.modelData.visible;color:Theme.text}
                                Rectangle {anchors.centerIn:parent;width:11;height:11;visible:!row.modelData.visible;color:"transparent";border.color:Theme.controlEdge;radius:1}
                            }
                        }
                        Item {
                            objectName:"layerIndent:"+row.modelData.id
                            Layout.preferredWidth:Math.min(row.modelData.depth*15,Math.max(0,row.width-126-(row.maskNode?46:0)-(row.modelData.clipped?15:0)))
                            Layout.minimumWidth:0
                        }
                        ToolButton {
                            objectName: "groupExpand:"+row.modelData.id
                            implicitWidth: 30; implicitHeight: 22; visible: row.modelData.group
                            padding:0
                            background: null
                            contentItem: Item {
                                Icon {name:"down";width:11;height:11;anchors.verticalCenter:parent.verticalCenter;rotation:PaintClient.collapsedGroups.indexOf(row.modelData.id)>=0?-90:0;color:Theme.muted}
                                Icon {name:"layerFolder";x:12;width:16;height:16;anchors.verticalCenter:parent.verticalCenter}
                            }
                            onClicked: PaintClient.toggleGroupExpanded(row.modelData.id)
                            ToolTip.delay:1000;ToolTip.visible: hovered; ToolTip.text: Theme.t("展开 / 折叠图层组")
                        }
                        Icon {objectName:"clippingArrow:"+row.modelData.id;visible:row.modelData.clipped;name:"layerClip";color:Theme.muted;Layout.preferredWidth:12;Layout.preferredHeight:14}
                        LayerThumbnail {
                            id:contentThumbnail
                            onEditFilter:row.editFilter()
                            Rectangle {
                                anchors.fill:parent;anchors.margins:1;visible:row.isFilter;color:Theme.input
                                Icon {
                                    anchors.centerIn:parent;width:17;height:17
                                    name:row.isFilter?({0:"filterCurves",1:"filterLevels",2:"filterHue",11:"filterBalance",12:"filterLayer"})[row.modelData.filter.kind]:"filterLayer"
                                }
                            }
                            onEditType:if(root.canvasView && root.canvasView.typeEditor && !row.modelData.effectiveLocks)root.canvasView.typeEditor.editLayer(row.modelData.id)
                            objectName:"contentLayerThumbnail:"+row.modelData.id
                            Rectangle {
                                visible:!!row.modelData.lettering?.perspective
                                anchors.fill:parent;anchors.margins:1;color:Theme.input;z:2
                                Label {
                                    anchors.centerIn:parent;text:row.modelData.lettering?.reference?"◎":"⌖"
                                    color:row.modelData.lettering?.reference?"#60bcff":Theme.text
                                    font.pixelSize:18
                                }
                                Rectangle {
                                    visible:!!row.modelData.lettering?.reference
                                    anchors.top:parent.top;anchors.right:parent.right
                                    width:6;height:6;radius:3;color:"#60bcff"
                                }
                            }
                            visible:!row.modelData.group
                            node:row.modelData;selected:PaintClient.activeLayer===row.modelData.id
                            Rectangle {visible:row.modelData.image===true;width:11;height:11;anchors.right:parent.right;anchors.bottom:parent.bottom;color:Theme.surface;border.color:Theme.muted;border.width:1;Icon{anchors.fill:parent;anchors.margins:1;name:row.modelData.lettering && row.modelData.lettering.body?"typeTool":"page"}}
                            onClicked:modifiers=>{root.forceActiveFocus();if(!root.loadThumbnailSelection(row.modelData.id,modifiers))PaintClient.selectLayers(row.modelData.id,modifiers)}
                            onContextRequested:(x,y)=>root.openLayerContext(row.modelData.id,contentThumbnail,x,y,false)
                        }
                        Item {
                            objectName:"maskLink:"+row.modelData.id
                            property bool linked:row.maskNode!==null && row.maskNode.maskLinked!==false
                            visible:row.maskNode!==null
                            enabled:!PaintClient.layerEditBusy
                            Layout.preferredWidth:14;implicitHeight:24
                            Icon {anchors.centerIn:parent;width:14;height:14;name:parent.linked?"link":"layerUnlink";color:parent.linked?Theme.text:Theme.muted;rotation:parent.linked?-45:0}
                            ToolTip.delay:1000;ToolTip.visible:linkHover.containsMouse;ToolTip.text:linked ? Theme.t("蒙版随图层一起移动（点击解除）") : Theme.t("蒙版独立移动（点击链接）")
                            MouseArea{id:linkHover;anchors.fill:parent;hoverEnabled:true;cursorShape:Qt.PointingHandCursor;onClicked:PaintClient.setMaskLinked(row.maskNode.id,!parent.linked)}
                        }
                        LayerThumbnail {
                            id:maskThumbnail
                            objectName:"inlineMask:"+row.modelData.id
                            visible:row.maskNode!==null
                            node:row.maskNode;selected:row.maskNode!==null && PaintClient.activeLayer===row.maskNode.id
                            property var requestedMask: 0
                            onNodeChanged: {
                                const next=node ? node.id : 0
                                if(next===requestedMask)return
                                if(requestedMask)PaintClient.releaseLayerPreview(requestedMask)
                                requestedMask=next
                                if(requestedMask)PaintClient.requestLayerPreview(requestedMask)
                            }
                            Component.onDestruction:if(requestedMask)PaintClient.releaseLayerPreview(requestedMask)
                            onContextRequested:(x,y)=>root.openLayerContext(row.maskNode.id,maskThumbnail,x,y,true)
                            onClicked:modifiers=>{
                                root.forceActiveFocus()
                                if(root.loadThumbnailSelection(row.maskNode.id,modifiers))return
                                if(modifiers & Qt.ShiftModifier)PaintClient.setLayerProperties(row.maskNode.id,!row.maskNode.visible,row.maskNode.opacity)
                                else PaintClient.selectLayer(row.maskNode.id)
                            }
                        }
                        Item {
                            id:nameCell
                            Layout.fillWidth:true;Layout.leftMargin:5;Layout.preferredHeight:20;Layout.minimumWidth:12
                            Label {objectName:"layerName:"+row.modelData.id;anchors.fill:parent;visible:!row.renaming;text:root.displayName(row.modelData);elide:Text.ElideRight;color:row.active?Theme.strongText:Theme.text;font.pixelSize:10;font.underline:root.clippingBases[row.modelData.id]===true;verticalAlignment:Text.AlignVCenter}
                            CompactTextField {id:nameEditor;objectName:"layerNameEditor:"+row.modelData.id;anchors.fill:parent;visible:row.renaming;horizontalAlignment:Text.AlignLeft;maximumLength:1024
                                onAccepted:row.finishRename(true)
                                onActiveFocusChanged:if(!activeFocus && row.renaming)row.finishRename(true)
                                Keys.onEscapePressed:event=>{row.finishRename(false);event.accepted=true}
                            }
                        }
                        LayerLock { kind: (row.modelData.effectiveLocks & 4) ? 4 : (row.modelData.effectiveLocks & 2) ? 2 : 1; passiveIcon: true; selected: true; visible: row.modelData.effectiveLocks!==0; enabled: false; implicitWidth: 16; implicitHeight: 16 }
                    }
                }
    }
    Timer {
        interval:60;repeat:true;running:root.draggingLayer && root.dragViewportY>=0
        onTriggered:{const delta=root.dragViewportY<20?-16:root.dragViewportY>layerList.height-20?16:0;if(delta)layerList.contentY=Math.max(0,Math.min(Math.max(0,layerList.contentHeight-layerList.height),layerList.contentY+delta))}
    }
    DropArea {
        objectName:"layerRootDrop";Layout.fillWidth:true;Layout.preferredHeight:10
        Layout.leftMargin:-root.panelInset;Layout.rightMargin:-root.panelInset;Layout.bottomMargin:-root.spacing
        keys:["application/x-drawverse-layer"];enabled:root.editable
        Rectangle {anchors.fill:parent;color:parent.containsDrag?Theme.selected:Theme.listBase;border.color:parent.containsDrag?Theme.accent:"transparent"}
        Label {anchors.centerIn:parent;text:parent.containsDrag?Theme.t("移出到顶层底部"):"";color:Theme.text;font.pixelSize:10}
        onDropped:d=>{if(root.dropToRoot(d.getDataAsString("application/x-drawverse-layer")))d.acceptProposedAction()}
    }
    PanelRule { color: Theme.input }
    RowLayout {
        Label { text: root.layerIndex.rows.length+Theme.t(" 图层"); font.pixelSize:Theme.controlSize; color: Theme.muted; Layout.fillWidth: true }
        IconButton {
            objectName:"addFilterLayer";glyph:"filterLayer";tooltip:Theme.t("创建滤镜图层")
            implicitHeight:20;implicitWidth:26;padding:2;enabled:root.editable
            onClicked:topFilters.popup()
            FilterMenu {id:topFilters;objectName:"topFilterMenu"}
        }
        IconButton { objectName:"addLayerMask";glyph:"mask";tooltip:Theme.t("添加白色蒙版");implicitHeight:20;padding:2.5;implicitWidth:26;enabled:root.unlocked && !root.selected.mask && !PaintClient.layers.some(function(l){return l.mask && l.parent===root.selected.id});onClicked:PaintClient.addMask(root.selected.id);ToolTip.delay:1000;ToolTip.visible:hovered;ToolTip.text:Theme.t("添加白色蒙版（黑隐藏，白显示）") }
        IconButton { objectName: "groupLayer"; glyph: "layerFolder"; tooltip: Theme.t("新建图层组"); implicitHeight: 20; padding: 2.5; implicitWidth: 26; enabled: root.unlocked && !root.selected.mask; onClicked: PaintClient.groupSelectedLayers(Theme.t("组 ")+(PaintClient.layers.filter(function(layer) { return layer.group }).length+1)); ToolTip.delay:1000;ToolTip.visible: hovered; ToolTip.text: Theme.t("将所选图层或组放入新组") }
        IconButton { objectName: "layerGroupMenu"; glyph: "menu"; tooltip: Theme.t("图层菜单"); implicitWidth: 26; implicitHeight: 20; padding: 2.5; enabled: root.unlocked; onClicked: groupMenu.popup() }
        IconButton { glyph: "layerAdd"; tooltip: Theme.t("新建图层"); implicitWidth: 26; implicitHeight: 20; padding: 2.5; enabled: root.editable; objectName:"addDefaultLayer";onClicked: PaintClient.addDefaultLayer(); ToolTip.delay:1000;ToolTip.visible: hovered; ToolTip.text: Theme.t("新建图层") }
        IconButton { objectName: "deleteLayer"; glyph: "trash"; tooltip: Theme.t("删除图层"); implicitHeight: 20; padding: 2.5; enabled: root.unlocked && PaintClient.layers.length>0; onClicked: PaintClient.requestSelectedLayerRemoval() }
    }
    BlendingWindow {id:blending;transientParent:root.Window.window}
    GlassMenu {
        id: layerContextMenu; objectName: "layerContextMenu"
        GlassMenuItem {
            visible:!!root.selected.lettering?.perspective
            height:visible ? implicitHeight : 0
            enabled:!!root.canvasView?.assist?.canManage
            text:Theme.t("重新设置透视辅助"); icon.name:"settings"
            onTriggered:root.canvasView.assist.manage()
        }
        GlassMenuItem {
            visible:!!root.selected.lettering?.perspective
            height:visible ? implicitHeight : 0
            enabled:!!root.canvasView?.assist?.canManage
            text:Theme.t("使用参考系"); checked:!!root.selected.lettering?.reference
            onTriggered:root.canvasView.assist.toggleReference()
        }
        GlassMenuItem {objectName:"contextBlending";text:Theme.t("混合设置…");shortcutLabel:ShortcutSettings.bindings.blending;enabled:root.unlocked;onTriggered:blending.openFor(root.control)}
        MenuRule {}
        GlassMenuItem {objectName:"contextMergeLayers";text:Theme.t(PaintClient.mergeLayersText);enabled:PaintClient.canMergeLayers;onTriggered:PaintClient.mergeSelectedLayers()}
        MenuRule {}
        GlassMenuItem {objectName:"contextClipLayers";text:root.control.clipped?Theme.t("释放剪切蒙版"):Theme.t("创建剪切蒙版");enabled:root.unlocked && root.canClip(root.control);onTriggered:PaintClient.toggleActiveClipping()}
        FilterMenu {objectName:"contextFilterLayer";clipToTarget:true;cascadeParent:layerContextMenu;enabled:root.editable && !!root.control.id}
        GlassMenuItem {objectName:"contextRasterizeImage";height:PaintClient.activeImage?Theme.menuRowHeight:0;text:root.selected.lettering && root.selected.lettering.body?Theme.t("栅格化文字"):Theme.t("栅格化图片");visible:PaintClient.activeImage;enabled:root.editable;onTriggered:PaintClient.rasterizeImage()}
        GlassMenuItem {objectName:"contextFreeTransform";text:Theme.t("自由变换");enabled:root.editable;onTriggered:PaintClient.beginTransform()}
        GlassMenuItem {objectName:"contextDuplicateLayers";text:Theme.t("复制图层");enabled:root.editable;onTriggered:PaintClient.duplicateSelectedLayers()}
        GlassMenuItem {objectName:"contextDeleteLayers";text:root.selected.mask?Theme.t("删除蒙版"):Theme.t("删除图层");enabled:root.unlocked;onTriggered:PaintClient.requestSelectedLayerRemoval()}
        MenuRule {}
        GlassMenuItem {objectName:"contextGroupLayers";text:Theme.t("从图层创建图层组");enabled:root.unlocked && !root.selected.mask;onTriggered:PaintClient.groupSelectedLayers(Theme.t("组"))}
    }
    GlassMenu {
        id: groupMenu
        objectName: "groupOperationsMenu"
        GlassMenuItem {text:Theme.t("混合设置…");shortcutLabel:ShortcutSettings.bindings.blending;enabled:root.unlocked;onTriggered:blending.openFor(root.control)}
        GlassMenuItem { objectName:"toggleLayerClipping";text:root.control.clipped ? Theme.t("释放剪贴蒙版") : Theme.t("创建剪贴蒙版");enabled:root.unlocked && root.canClip(root.control);onTriggered:PaintClient.setLayerClipping(root.control.id,!root.control.clipped) }
        GlassMenuItem { objectName:"disableLayerMask";text:root.masksByOwner[root.control.id] && root.masksByOwner[root.control.id].visible ? Theme.t("停用图层蒙版") : Theme.t("启用图层蒙版");enabled:root.unlocked && root.masksByOwner[root.control.id]!==undefined;onTriggered:{const m=root.masksByOwner[root.control.id];PaintClient.setLayerProperties(m.id,!m.visible,m.opacity)} }
        GlassMenuItem { objectName:"deleteLayerMask";text:Theme.t("删除图层蒙版");enabled:root.unlocked && root.masksByOwner[root.control.id]!==undefined;onTriggered:PaintClient.removeLayer(root.masksByOwner[root.control.id].id) }
        MenuRule {}
        GlassMenuItem { objectName: "ungroupLayer"; text: Theme.t("解组（移除组属性）"); enabled: root.selected.group && !PaintClient.layers.some(function(l){return l.mask && l.parent===root.selected.id}); onTriggered: PaintClient.ungroupLayer(root.selected.id) }
        GlassMenuItem { objectName: "moveLayerOut"; text: Theme.t("移出到上一级"); enabled: root.selected.parent!==0 && !root.selected.mask; onTriggered: {
            const parent=PaintClient.layers.find(function(layer) { return layer.id===root.selected.parent })
            if(parent) PaintClient.dropSelectedLayers(parent.parent,0)
        } }
        MenuRule {}
        Instantiator {
            model: groupMenu.visible ? PaintClient.layers.filter(function(layer) { return layer.group }) : []
            delegate: GlassMenuItem {
                required property var modelData
                objectName: "moveLayerInto:"+modelData.id
                text: Theme.t("移入：")+modelData.name; enabled: root.selected!==undefined && !root.selected.mask && root.canMoveInto(modelData)
                onTriggered: PaintClient.dropSelectedLayers(modelData.id,0)
            }
            onObjectAdded: (index,object) => groupMenu.insertItem(index+7,object)
            onObjectRemoved: (index,object) => groupMenu.removeItem(object)
        }
    }
}

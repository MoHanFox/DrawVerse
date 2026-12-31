import QtQuick
import QtQuick.Window
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs
import "../controls"
import "../menus"
import "../theme"

ColumnLayout {
    id:root
    objectName:"brushLibraryPanel"
    property bool draggingBrush:false
    property string draggedBrushKey:""
    property var dragHovered:null
    property real dragViewportY:-1
    property var canvasView
    property var collapsedGroups:[]
    function isGroupCollapsed(id) { return collapsedGroups.indexOf(id)>=0 }
    function toggleGroup(id) {
        const next=collapsedGroups.slice(),at=next.indexOf(id)
        if(at>=0) next.splice(at,1)
        else next.push(id)
        collapsedGroups=next
        refreshGroupedItems()
    }
    function finishSearch(clear) {
        if(clear) search.clear()
        if(canvasView) {canvasView.forceActiveFocus();canvasView.Window.window.requestActivate()}
        else root.forceActiveFocus()
    }
    property bool includeExportSource:false
    property bool groupSelectedMode:false
    property string selectionAnchor:""
    function beginSelectionExport() {
        if(library.selectedBrushItems.length===0)return
        includeExportSource=false
        if(library.brushSelectionHasSources){includeOriginal.checked=false;sourceOptions.open()}
        else exportDialog.open()
    }
    function itemKey(kind,id){return kind+":"+id}
    function isBrushItemSelected(kind,id) {
        const items=library.selectedBrushItems
        if(items.length===0)return kind==="preset" && id===library.selectedId
        return items.some(item=>item.kind===kind && item.id===id)
    }
    function handleBrushClick(modelData,modifiers) {
        const key=itemKey(modelData.kind,modelData.id),items=groupedModel
        const shift=(modifiers & Qt.ShiftModifier)!==0,control=(modifiers & (Qt.ControlModifier|Qt.MetaModifier))!==0
        if(shift && selectionAnchor.length>0) {
            const from=items.findIndex(item=>itemKey(item.kind,item.id)===selectionAnchor)
            const to=items.findIndex(item=>itemKey(item.kind,item.id)===key)
            if(from>=0 && to>=0) {
                const range=items.slice(Math.min(from,to),Math.max(from,to)+1).map(item=>({kind:item.kind,id:item.id}))
                library.selectBrushItems(range,modelData.kind==="preset"?modelData.id:"")
                return
            }
        }
        if(control) {
            const selected=library.selectedBrushItems.map(item=>({kind:item.kind,id:item.id}))
            const index=selected.findIndex(item=>itemKey(item.kind,item.id)===key)
            if(index>=0)selected.splice(index,1)
            else selected.push({kind:modelData.kind,id:modelData.id})
            library.selectBrushItems(selected,modelData.kind==="preset"?modelData.id:"")
            selectionAnchor=key
            return
        }
        selectionAnchor=key
        library.selectBrushItems([{kind:modelData.kind,id:modelData.id}],modelData.kind==="preset"?modelData.id:"")
    }
    property string renameKey:""
    property Item nameEditor: null
    property int panelInset: 0
    function commitRename() {
        if (nameEditor) nameEditor.finish(true)
        else clearRename()
    }
    function clearRename() {
        nameEditor = null
        renameKey = ""
    }
    // Observe the press before the ListView can grab it. Blank space does not take focus.
    MouseArea {
        id: renamePressObserver
        parent: root.Window.window ? root.Window.window.contentItem : null
        anchors.fill: parent
        z: 10000
        visible: root.visible && root.renameKey.length > 0
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onPressed: mouse => {
            mouse.accepted = false
            const editor = root.nameEditor
            if (editor) {
                const local = editor.mapFromItem(renamePressObserver, mouse.x, mouse.y)
                if (editor.contains(local)) return
            }
            root.commitRename()
        }
    }
    Connections {
        target: root.Window.window
        enabled: root.renameKey.length > 0
        function onActiveChanged() {
            if (root.Window.window && !root.Window.window.active) root.commitRename()
        }
    }
    function beginRenameGroup(id){renameKey=itemKey("group",id)}
    function createSelectedGroup() {
        const names=groupMenuGroups.map(group=>group.name)
        let number=1
        while(names.indexOf(Theme.t("笔刷组")+number)>=0)number++
        const name=Theme.t("笔刷组")+number
        if(library.selectedBrushItems.length>0)library.groupSelectedItems(name)
        else library.createGroup(name,"")
    }
    readonly property var library:PaintClient.brushLibrary
    readonly property var groupedModel: visibleBrushRows.snapshot
    property string contextGroupId:""
    property string contextGroupName:""
    property string contextPresetId:""
    property string groupParentId:""
    property var catalog: ({})
    readonly property var groupMenuGroups: catalog.groups || []
    readonly property var groupsById: {
        const groups = new Map()
        for (const group of groupMenuGroups) groups.set(group.id, group)
        return groups
    }
    property var presetLookup: ({})
    property var visiblePreviewIds: []
    function cancelVisiblePreviews() {
        if(library)for(const id of visiblePreviewIds)library.cancelPreview(id)
        visiblePreviewIds=[]
    }
    function requestVisiblePreviews() {
        if(!visible || presetList.height<=0) { cancelVisiblePreviews(); return }
        const ids=[]
        for(const row of presetList.contentItem.children) {
            if(!row.modelData || row.modelData.kind!=="preset")continue
            if(row.y+row.height<=presetList.contentY || row.y>=presetList.contentY+presetList.height)continue
            ids.push(row.modelData.id)
        }
        for(const id of visiblePreviewIds) if(!ids.includes(id)) library.cancelPreview(id)
        visiblePreviewIds=ids
        for(const id of ids)library.requestPreview(id)
    }
    function refreshPresets() {
        const lookup={}
        for(const preset of library.presetRows())lookup[preset.id]=Object.assign({},preset)
        catalog=library.organization || {}
        presetLookup=lookup
    }
    function presetById(id) { return presetLookup[id]||({}) }
    readonly property var blockedGroupTargets: {
        const blocked = new Set()
        if (!contextGroupId.length) return blocked
        const groups = groupsById
        const pending = [contextGroupId]
        while (pending.length) {
            const id = pending.pop()
            if (blocked.has(id)) continue
            blocked.add(id)
            const group = groups.get(id)
            if (group) for (const item of group.items || [])
                if (item.kind === "group") pending.push(item.id)
        }
        return blocked
    }
    function groupedItems() {
        const rows=Object.values(presetLookup)
        const organization=catalog
        const groups=groupsById
        const query=search.text.trim().toLowerCase()
        const matches={}; for(const p of rows) matches[p.id]=!query.length||p.name.toLowerCase().indexOf(query)>=0
        function visit(items,out,depth,parent) {
            for(let index=0;index<(items||[]).length;++index) {
                const item=items[index]
                if(item.kind==="preset") { if(matches[item.id]) out.push({kind:"preset",id:item.id,depth:depth,parent:parent,index:index}) }
                else if(item.kind==="group" && groups.has(item.id)) {
                    const groupRow={kind:"group",id:item.id,name:groups.get(item.id).name,depth:depth,parent:parent,index:index}
                    if(!query.length && root.isGroupCollapsed(item.id)) { out.push(groupRow); continue }
                    const children=[]; visit(groups.get(item.id).items,children,depth+1,item.id)
                    if(children.length || !query.length) { out.push(groupRow); out.push(...children) }
                }
            }
        }
        if(!organization.roots) return rows.filter(p=>matches[p.id]).map((p,index)=>({kind:"preset",id:p.id,depth:0,parent:"",index:index}))
        const result=[]; visit(organization.roots,result,0,""); return result
    }
    function refreshGroupedItems() {
        const keepY=search.text.trim().length>0?0:presetList.contentY
        const next=groupedItems()
        visibleBrushRows.synchronize(next)
        Qt.callLater(restoreScroll, keepY)
    }
    function restoreScroll(keepY) {
        presetList.contentY=Math.min(keepY,Math.max(0,presetList.contentHeight-presetList.height))
    }
    function moveBrushItems(kind,id,parentId,index) {
        if(isBrushItemSelected(kind,id) && library.selectedBrushItems.length>1)return library.moveSelectedItemsToGroupAt(parentId,index)
        if(kind==="preset")return library.movePresetToGroupAt(id,parentId,index)
        if(kind==="group")return library.moveGroupToGroupAt(id,parentId,index)
        return false
    }
    function dropToRoot(drop) {
        const payload=drop.getDataAsString("application/x-drawverse-brush"),separator=payload.indexOf(":")
        if(separator<=0)return false
        const kind=payload.slice(0,separator),id=payload.slice(separator+1)
        if(kind!=="preset" && kind!=="group")return false
        if(!moveBrushItems(kind,id,"",-1))return false
        drop.acceptProposedAction()
        return true
    }
    spacing:4
    PanelRowModel {id:visibleBrushRows}
    RowLayout {
        Layout.fillWidth:true
        Label {id:valueCaption; text:Theme.t("大小");color:Theme.text;font.pixelSize:Theme.controlSize;Layout.fillWidth:true}
        CompactSpinBox {scrubLabel: valueCaption; objectName:"libraryBrushSize";from:1;to:root.library.maxDiameter;editable:true;implicitWidth:76;implicitHeight:20;value:Math.round(root.library.radius*2);onValueModified:root.library.radius=value/2}
        Label {text:"px";color:Theme.muted;font.pixelSize:Theme.captionSize}
    }
    MappedSlider {objectName:"brushLibrarySizeSlider";Layout.fillWidth:true;from:1;to:root.library.maxDiameter;exponential:true;value:root.library.radius*2;onMoved:root.library.radius=editedValue/2}
    component SectionRule: Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 1
        Layout.leftMargin: -root.panelInset
        Layout.rightMargin: -root.panelInset
        color: Theme.input
    }
    PanelSearchField {
        id: search
        objectName: "brushSearch"
        Layout.fillWidth: true
        placeholderText: Theme.t("搜索笔刷")
        rowCount: visibleBrushRows.count
        onTextChanged: root.refreshGroupedItems()
        onAccepted: root.finishSearch(false)
        Keys.onEscapePressed: event=>{root.finishSearch(true);event.accepted=true}
    }
    SectionRule { Layout.topMargin: 2 }
    ListView {
        Layout.topMargin: -root.spacing
        Layout.bottomMargin: -root.spacing
        objectName:"brushPresetList";Layout.fillWidth:true;Layout.fillHeight:true;clip:true;spacing:0
        Layout.rightMargin: -root.panelInset
        Layout.leftMargin: -root.panelInset
        readonly property color listBase: Theme.listBase
        Rectangle {parent:presetList;anchors.fill:parent;z:-1;color:presetList.listBase}
        id:presetList;interactive:!root.draggingBrush;model:visibleBrushRows
        onContentYChanged:visiblePreviewDelay.start()
        onHeightChanged:visiblePreviewDelay.start()
        onCountChanged:visiblePreviewDelay.start()
        property var panel:root
        delegate:Rectangle {
            id:brushRow
            required property var entry
            readonly property var modelData:entry
            property var panel:root
            objectName:modelData.kind==="group"?"brushGroup:"+modelData.id:"brushPreset:"+modelData.id
            readonly property real inset: root.panelInset + Math.min(modelData.depth*18, Math.max(0,ListView.view.width-88))
            x:inset
            width:Math.max(1,ListView.view.width-brushScroll.width-inset);height:modelData.kind==="group"?25:49
            readonly property bool selectedRow: root.isBrushItemSelected(modelData.kind,modelData.id)
            HoverHandler { id: brushHover }
            radius: 0
            color: selectedRow ? Theme.selected : brushHover.hovered ? Theme.hover : modelData.kind==="group" ? Theme.documentStrip : presetList.listBase
            Rectangle {anchors.bottom:parent.bottom;width:parent.width;height:1;color:Theme.documentStrip}
            property int dropPlacement:0
            property point dropPoint
            function updateDrop(d){
                dropPoint=Qt.point(d.x,d.y);panel.dragHovered=brushRow;panel.dragViewportY=brushRow.mapToItem(presetList,d.x,d.y).y
                if(modelData.kind==="group") {
                    const expanded=!panel.isGroupCollapsed(modelData.id)
                    dropPlacement=expanded?(d.y<height/3?1:0):(d.y>height/3 && d.y<height*2/3?0:d.y<height/2?1:2)
                } else dropPlacement=d.y<height/2?1:2
            }
            visible:modelData.kind==="group" || root.presetById(modelData.id).id!==undefined
            Image {id:rowPreview;visible:modelData.kind!=="group";anchors.left:parent.left;anchors.right:parent.right;anchors.top:parent.top;anchors.leftMargin:4;anchors.rightMargin:4;anchors.topMargin:0;height:34;smooth:true;mipmap:true;source:modelData.kind==="group"?"":root.presetById(modelData.id).preview;fillMode:Image.PreserveAspectFit;asynchronous:true}
            Text {id:groupLabel;objectName:"brushGroupName:"+modelData.id;visible:modelData.kind==="group" && !inlineName.visible;x:36;y:0;width:parent.width-x-8;height:25;textFormat:Text.PlainText;text:modelData.name||"";color:Theme.text;font.pixelSize:10;verticalAlignment:Text.AlignVCenter;elide:Text.ElideRight}
            CompactTextField {
                id: inlineName
                readonly property bool folder: brushRow.modelData.kind==="group"
                readonly property string key: root.itemKey(brushRow.modelData.kind,brushRow.modelData.id)
                objectName:(folder?"brushGroupNameEditor:":"brushPresetNameEditor:")+brushRow.modelData.id
                z:3; visible:root.renameKey===key
                x:folder ? groupLabel.x-3 : 3
                y:folder ? 2 : parent.height-height-1
                width:Math.max(1,parent.width-x-4); height:folder ? 21 : 17
                maximumLength:80; selectByMouse:true; font.pixelSize:folder ? 10 : 9
                horizontalAlignment:Text.AlignLeft; verticalAlignment:Text.AlignVCenter
                topPadding:0; bottomPadding:0
                selectedTextColor:Theme.primaryButton; selectionColor:Theme.input
                function finish(commit) {
                    if(root.renameKey!==key)return
                    const value=text.trim()
                    const idToRename=brushRow.modelData.id
                    const changed = value !== (folder ? brushRow.modelData.name : root.presetById(idToRename).name)
                    root.clearRename()
                    if(activeFocus)root.forceActiveFocus()
                    if(!commit || !value.length || !changed)return
                    if(folder)root.library.renameGroup(idToRename,value)
                    else root.library.rename(idToRename,value)
                }
                onVisibleChanged:if(visible) {
                    root.nameEditor=inlineName
                    text=folder ? brushRow.modelData.name : root.presetById(brushRow.modelData.id).name
                    Qt.callLater(()=>{if(visible){forceActiveFocus();selectAll()}})
                }
                Component.onDestruction: if(root.nameEditor===inlineName)root.clearRename()
                onAccepted:finish(true)
                onActiveFocusChanged:if(!activeFocus && visible)finish(true)
                Keys.onEscapePressed:event=>{finish(false);event.accepted=true}
            }
            Icon {visible:modelData.kind==="group";name:"folder";x:16;y:6;width:13;height:13;color:Theme.text}
            Icon {visible:modelData.kind==="group";x:2;y:7;width:11;height:11;name:"down";rotation:root.isGroupCollapsed(modelData.id)?-90:0;color:Theme.muted}
            MouseArea {objectName:"brushGroupToggle:"+modelData.id;z:2;visible:modelData.kind==="group";x:0;width:33;height:25;onClicked:root.toggleGroup(modelData.id)}
            Text {visible:modelData.kind!=="group" && !inlineName.visible;x:6;y:32;width:parent.width-x-6;textFormat:Text.PlainText;text:root.presetById(modelData.id).name||"";color:Theme.text;font.pixelSize:Theme.controlSize;elide:Text.ElideRight}
            MouseArea {
                anchors.fill:parent;acceptedButtons:Qt.LeftButton|Qt.RightButton
                preventStealing:true
                property point origin
                property bool dragging:false
                property bool suppressClick:false
                onPressed:function(mouse){origin=Qt.point(mouse.x,mouse.y);dragging=false;suppressClick=false;brushRow.panel.draggingBrush=false}
                onPositionChanged:function(mouse){if(pressed && (pressedButtons&Qt.LeftButton) && !dragging && Math.abs(mouse.x-origin.x)+Math.abs(mouse.y-origin.y)>8){dragging=true;suppressClick=true;if(!brushRow.panel.isBrushItemSelected(modelData.kind,modelData.id))brushRow.panel.handleBrushClick(modelData,Qt.NoModifier);brushRow.panel.draggingBrush=true;brushRow.panel.draggedBrushKey=modelData.kind+":"+modelData.id;PaintClient.beginBrushDrag(brushRow.panel.draggedBrushKey);brushRow.panel.draggedBrushKey="";brushRow.panel.draggingBrush=false;brushRow.panel.draggedBrushKey="";brushRow.panel.dragViewportY=-1}}
                onReleased:function(){dragging=false;brushRow.panel.draggingBrush=false;brushRow.panel.draggedBrushKey="";brushRow.panel.dragViewportY=-1}
                onCanceled:function(){dragging=false;brushRow.panel.draggingBrush=false;brushRow.panel.draggedBrushKey="";brushRow.panel.dragViewportY=-1}
                onDoubleClicked:function(mouse){if(mouse.button!==Qt.LeftButton || suppressClick)return;if(modelData.kind==="group" && mouse.x>=groupLabel.x)brushRow.panel.beginRenameGroup(modelData.id);else if(modelData.kind==="preset")root.renameKey=root.itemKey("preset",modelData.id)}
                onClicked:function(mouse) {
                    if(suppressClick){suppressClick=false;return}
                    if(mouse.button===Qt.RightButton) {
                        if(!brushRow.panel.isBrushItemSelected(modelData.kind,modelData.id))brushRow.panel.handleBrushClick(modelData,Qt.NoModifier)
                        if(modelData.kind==="group") {brushRow.panel.contextGroupId=modelData.id;brushRow.panel.contextGroupName=modelData.name;groupMenu.popup()}
                        else {brushRow.panel.contextPresetId=modelData.id;presetMenu.popup()}
                    } else {
                        brushRow.panel.handleBrushClick(modelData,mouse.modifiers)
                    }
                }
            }
            DropArea {
                id:brushDrop;objectName:"brushDrop:"+modelData.id
                anchors.fill:parent;keys:["application/x-drawverse-brush"];enabled:brushRow.panel.draggedBrushKey!==modelData.kind+":"+modelData.id
                onEntered:function(drop){brushRow.updateDrop(drop)}
                onPositionChanged:function(drop){brushRow.updateDrop(drop)}
                onExited:{if(brushRow.panel.dragHovered===brushRow)brushRow.panel.dragHovered=null}
                onDropped:function(drop){
                    brushRow.updateDrop(drop)
                    brushRow.panel.dragHovered=null
                    brushRow.panel.dragViewportY=-1
                    const payload=drop.getDataAsString("application/x-drawverse-brush"),separator=payload.indexOf(":")
                    if(separator<=0)return
                    const kind=payload.slice(0,separator),id=payload.slice(separator+1)
                    if(kind===modelData.kind && id===modelData.id)return
                    let parentId=modelData.parent,index=modelData.index
                    if(modelData.kind==="group" && brushRow.dropPlacement===0){parentId=modelData.id;index=0}
                    else if(brushRow.dropPlacement===2)index=modelData.index+1
                    if(brushRow.panel.moveBrushItems(kind,id,parentId,index))drop.acceptProposedAction()
                }
            }
            Rectangle {anchors.fill:parent;border.width:2;border.color:Theme.accent;visible:brushDrop.containsDrag && dropPlacement===0}
            Rectangle {anchors.left:parent.left;anchors.right:parent.right;height:2;y:dropPlacement===1?0:parent.height-2;color:Theme.accent;visible:brushDrop.containsDrag && dropPlacement!==0}
            Connections {
                target:brushRow.panel.library
                function onPreviewChanged(id,image){if(id===brushRow.modelData.id)rowPreview.source=image}
                function onPresetChanged(id){if(id===brushRow.modelData.id)rowPreview.source=brushRow.panel.library.presetInfo(id).preview||""}
                function onPresetsChanged(){Qt.callLater(()=>{rowPreview.source=brushRow.modelData.kind==="group"?"":brushRow.panel.presetById(brushRow.modelData.id).preview||""})}
            }
            Component.onCompleted:visiblePreviewDelay.start()
        }
        WheelHandler {
            objectName:"brushListWheel"
            enabled:root.draggingBrush
            onWheel:function(event){const step=event.pixelDelta.y!==0?event.pixelDelta.y:event.angleDelta.y*.5;presetList.contentY=Math.max(0,Math.min(Math.max(0,presetList.contentHeight-presetList.height),presetList.contentY-step));event.accepted=true}
        }
        ScrollBar.vertical:ScrollBar {
            id: brushScroll
            width:11; padding:2; z:5; policy:ScrollBar.AlwaysOn
            minimumSize:Math.min(1,18/Math.max(1,height))
            background:Rectangle {color:Theme.documentStrip}
            contentItem:Rectangle {
                radius:2
                color:brushScroll.pressed || brushScroll.hovered ? Theme.muted : Theme.disabled
                visible:brushScroll.size<1
            }
        }
        DropArea {
            objectName:"brushEmptyDrop";x:0;y:Math.max(0,presetList.contentHeight-presetList.contentY)
            width:Math.max(0,presetList.width-brushScroll.width);height:Math.max(0,presetList.height-y)
            keys:["application/x-drawverse-brush"]
            Rectangle {anchors.fill:parent;color:parent.containsDrag?Theme.selected:"transparent"}
            onDropped:function(drop){presetList.panel.dropToRoot(drop)}
        }
    }
    Timer {
        interval:60;repeat:true;running:root.draggingBrush && root.dragViewportY>=0
        onTriggered:{const delta=root.dragViewportY<20?-16:root.dragViewportY>presetList.height-20?16:0;if(delta)presetList.contentY=Math.max(0,Math.min(Math.max(0,presetList.contentHeight-presetList.height),presetList.contentY+delta))}
    }
    SectionRule {}
    RowLayout {
        Item {Layout.fillWidth:true}
        IconButton {objectName:"importBrushPackage";glyph:"importBrush";tooltip:Theme.t("导入 VBR / ABR 笔刷包");implicitHeight:20;implicitWidth:25;padding:2;enabled:!PaintClient.brushFileBusy;onClicked:importDialog.open()}
        IconButton {glyph:"plus";tooltip:Theme.t("保存当前设置为新画笔");implicitHeight:20;implicitWidth:25;padding:2;onClicked:saveDialog.open()}
        IconButton {objectName:"createBrushGroup";glyph:"folder";tooltip:Theme.t("创建组");implicitHeight:20;implicitWidth:25;padding:2;onClicked:root.createSelectedGroup()}
        IconButton {glyph:"trash";tooltip:Theme.t("删除自定义画笔");implicitHeight:20;implicitWidth:25;padding:2;enabled:!!root.presetById(root.library.selectedId).id && !root.presetById(root.library.selectedId).builtin;onClicked:root.library.remove(root.library.selectedId)}
    }
    GlassMenu {
        id:groupMenu
        objectName:"brushGroupContextMenu"
        topLevel:true
        Instantiator {
            model:root.library.selectedBrushItems.length>0?[0]:[]
            delegate:GlassMenuItem {text:Theme.t("创建组");onTriggered:root.createSelectedGroup()}
            onObjectAdded:(index,object)=>groupMenu.insertItem(index,object)
            onObjectRemoved:(index,object)=>groupMenu.removeItem(object)
        }
        GlassMenuItem {text:Theme.t("新建子组");onTriggered:{root.groupSelectedMode=false;root.groupParentId=root.contextGroupId;groupName.text="";groupDialog.title=Theme.t("新建子组");groupDialog.open()}}
        GlassMenuItem {text:Theme.t("重命名");onTriggered:root.beginRenameGroup(root.contextGroupId)}
        GlassMenuItem {text:root.library.selectedBrushItems.length>1?Theme.t("导出选中笔刷"):Theme.t("导出该组笔刷");onTriggered:root.beginSelectionExport()}
        MenuRule {}
        GlassMenuItem {text:Theme.t("移动到根目录");onTriggered:root.library.moveGroupToGroup(root.contextGroupId,"")}
        GlassMenu {
            title:Theme.t("移动到组")
            cascadeParent:groupMenu
            objectName:"brushGroupMoveToGroup"
            enabled:root.groupMenuGroups.length>0
            Repeater {
                model:root.groupMenuGroups
                GlassMenuItem {
                    required property var modelData
                    text:modelData.name
                    visible:!root.blockedGroupTargets.has(modelData.id)
                    onTriggered:root.library.moveGroupToGroup(root.contextGroupId,modelData.id)
                }
            }
        }
        MenuRule {}
        GlassMenuItem {text:Theme.t("解散组");onTriggered:root.library.ungroup(root.contextGroupId)}
        GlassMenuItem {text:Theme.t("删除组及内容");onTriggered:root.library.removeGroup(root.contextGroupId,true)}
    }
    GlassMenu {
        id:presetMenu;objectName:"brushPresetContextMenu"
        topLevel:true
        Instantiator {
            model:root.library.selectedBrushItems.length>0?[0]:[]
            delegate:GlassMenuItem {text:Theme.t("创建组");onTriggered:root.createSelectedGroup()}
            onObjectAdded:(index,object)=>presetMenu.insertItem(index,object)
            onObjectRemoved:(index,object)=>presetMenu.removeItem(object)
        }
        GlassMenuItem {text:root.library.selectedBrushItems.length>1?Theme.t("导出选中笔刷"):Theme.t("导出该笔刷");onTriggered:root.beginSelectionExport()}
        MenuRule {}
        GlassMenuItem {text:Theme.t("画笔库根目录");onTriggered:root.library.movePresetToGroup(root.contextPresetId,"")}
        GlassMenu {
            title:Theme.t("移动到组")
            cascadeParent:presetMenu
            objectName:"brushPresetMoveToGroup"
            enabled:root.groupMenuGroups.length>0
        Repeater {
            model:root.groupMenuGroups
            GlassMenuItem {
                required property var modelData
                text:modelData.name
                onTriggered:root.library.movePresetToGroup(root.contextPresetId,modelData.id)
            }
        }
        }
    }
    PanelDialog {
        anchorItem:root
        id:saveDialog;title:Theme.t("保存画笔");modal:true;standardButtons:Dialog.Ok|Dialog.Cancel
        TextField {id:brushName;placeholderText:Theme.t("画笔名称");maximumLength:80;text:root.library.selectedName+Theme.t(" 副本")}
        onAccepted:root.library.saveCopy(brushName.text)
    }
    PanelDialog {
        anchorItem:root
        id:groupDialog;objectName:"brushGroupDialog";title:Theme.t("新建画笔组");modal:true;standardButtons:Dialog.Ok|Dialog.Cancel
        contentItem:TextField {id:groupName;objectName:"brushGroupName";placeholderText:Theme.t("组名称");maximumLength:80;selectByMouse:true}
        onAccepted: {
            if(title===Theme.t("重命名组")) root.library.renameGroup(root.contextGroupId,groupName.text)
            else if(root.groupSelectedMode) root.library.groupSelectedItems(groupName.text)
            else root.library.createGroup(groupName.text,root.groupParentId)
            root.groupSelectedMode=false
        }
    }
    Dialog {
        header:Label {text:sourceOptions.title;font:Theme.dialogTitleFont;color:Theme.strongText;padding:12}
        id:sourceOptions;objectName:"brushSourceExportOptions";title:Theme.t("导出来源范围");modal:true;anchors.centerIn:Overlay.overlay;width:320
        contentItem:ColumnLayout {
            spacing:8
            Label {text:Theme.t("选中项包含 ABR 来源。原始包可能包含其他预设和资源；选择后将完整包含在 VBR 中。");textFormat:Text.PlainText;Layout.fillWidth:true;wrapMode:Text.WordWrap;font.pixelSize:10;color:Theme.text}
            CompactCheckBox {id:includeOriginal;objectName:"includeOriginalAbr";text:Theme.t("包含原始 ABR 包");font.pixelSize:10;tooltip:Theme.t("包含全部原始字节以及导入时参数和兼容报告；原始包可能包含其他预设和资源。")}
        }
        footer:RowLayout {
            Item {Layout.fillWidth:true}
            Button {text:Theme.t("取消");implicitHeight:24;onClicked:sourceOptions.reject()}
            Button {objectName:"confirmSourceExport";text:Theme.t("继续");implicitHeight:24;enabled:includeOriginal.checked;onClicked:{root.includeExportSource=true;sourceOptions.accept();exportDialog.open()}}
        }
    }
    FileDialog {id:importDialog;objectName:"brushImportDialog";title:Theme.t("导入笔刷包");nameFilters:[Theme.t("笔刷包 (*.vbr *.abr)"),Theme.t("DrawVerse 笔刷 (*.vbr)"),Theme.t("Photoshop 笔刷 (*.abr)")];onAccepted:PaintClient.importBrushes(selectedFile)}
    FileDialog {id:exportDialog;title:Theme.t("导出画笔 VBR");fileMode:FileDialog.SaveFile;defaultSuffix:"vbr";nameFilters:[Theme.t("DrawVerse 笔刷 (*.vbr)")];onAccepted:PaintClient.exportSelectedBrushes(selectedFile,root.includeExportSource)}
    Timer {id:previewDelay;interval:100;onTriggered:root.library.requestPreview(root.library.selectedId)}
    Timer {id:visiblePreviewDelay;interval:75;onTriggered:root.requestVisiblePreviews()}
    Connections {target:root.library;function onSettingsChanged(){previewDelay.restart()}function onPresetChanged(id){root.presetLookup[id]=Object.assign({},root.library.presetInfo(id));visiblePreviewDelay.start()}function onPreviewChanged(id,image){if(root.presetLookup[id])root.presetLookup[id].preview=image}function onPresetsChanged(){root.refreshPresets();root.refreshGroupedItems();visiblePreviewDelay.start()}}
    onVisibleChanged:{if(visible)visiblePreviewDelay.start();else root.cancelVisiblePreviews()}
    Component.onCompleted:{root.refreshPresets();root.refreshGroupedItems();visiblePreviewDelay.start()}
    Component.onDestruction:root.cancelVisiblePreviews()
}

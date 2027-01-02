import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window
import QtQuick.Dialogs as FileDialogs
import DrawVerse 1.0
import "../canvas"
import "../controls"
import "../documents"
import "../layers"
import "../menus"
import "../preferences"
import "../theme"
import "../tools"
import "../windows"
import "../workspace"

ApplicationWindow {
    ReplayWindow { id: replayWindow; transientParent: root }
    Popup {
        id: clearReplayDialog
        parent: Overlay.overlay
        focus: true
        anchors.centerIn: parent
        padding: 20
        modal:true
        background: Rectangle { radius: 8; color: Theme.raised; border.color: Theme.controlEdge }
        contentItem: ColumnLayout {
            spacing: 15
            Label {text:Theme.english ? "Stop recording and clear replay? Save the DVS again to update the file." : "停止录制并清除全部回放？重新保存 DVS 后生效。";color:Theme.strongText}
            RowLayout {
                Layout.alignment:Qt.AlignRight
                SettingsButton {text:Theme.t("取消");onClicked:clearReplayDialog.close()}
                SettingsButton {text:(Theme.english ? "Clear" : "清除");onClicked:{PaintClient.replay.clear();clearReplayDialog.close()}}
            }
        }
    }
    BlendingWindow {id:blendingWindow;transientParent:root}
    AdjustmentWindow {id:adjustmentWindow;transientParent:root}
    Connections {
        target:PaintClient
        function onFilterEditorRequested(kind,target,editId,controls){
            adjustmentWindow.filterRequest(kind,target,editId,controls)
        }
    }
    id: root
    objectName: "mainWindow"
    readonly property bool canReceiveImage: !editing && !documentsBlocked && !quitting &&
        !PaintClient.drawing && !PaintClient.fileBusy && (!workspaceVisible || (PaintClient.ready && !PaintClient.layerEditBusy))
    DropArea {
        anchors.fill:parent
        id:imageDrop
        z:100001
        enabled:root.canReceiveImage
        keys:["text/uri-list","image/png","image/jpeg","image/webp","image/bmp"]
        property bool place:false
        function files(event) {
            return Array.from(event.urls).filter(url=>/^file:.*[.](png|jpg|jpeg|webp)$/i.test(url.toString()))
        }
        function format(event) {
            return Array.from(event.formats).find(f=>/^image\/(png|jpeg|webp|bmp)$/i.test(f))
        }
        onEntered:drag=>{
            const list=files(drag)
            drag.accepted=(list.length>0 && list.length===drag.urls.length) || !!format(drag)
            place=root.workspaceVisible && list.length<=1
        }
        onDropped:drop=>{
            const list=files(drop)
            let ok=false
            if(list.length && list.length===drop.urls.length){
                if(place)ok=PaintClient.placeImage(list[0])
                else for(const url of list)ok=!!documents.openDocument(url) || ok
            } else {
                const type=format(drop)
                if(type)ok=documents.dropImage(drop.getDataAsArrayBuffer(type),!place)
            }
            if(ok){root.browsingHome=false;drop.accept(Qt.CopyAction)}
            else {drop.accepted=false;root.reportFileNotice(Theme.t("无法导入图片"))}
        }
        Rectangle {
            anchors.fill:parent;visible:parent.containsDrag;color:"#b018191b"
            Column {
                anchors.centerIn:parent;spacing:12
                Icon {anchors.horizontalCenter:parent.horizontalCenter;name:"imageImport";width:40;height:40;color:Theme.strongText}
                Label {text:imageDrop.place?Theme.t("置入图片"):Theme.t("打开图片");color:Theme.strongText;font.pixelSize:18;font.weight:Font.DemiBold}
            }
        }
    }
    DropArea {
        id: brushDrop
        anchors.fill: parent
        z: 100000
        keys: ["text/uri-list"]
        property var queue: []
        property int total:0
        property var owner: null
        function valid(event) {
            return !owner && PaintClient.ready && !PaintClient.brushFileBusy &&
                event.hasUrls && event.urls.length > 0 &&
                Array.from(event.urls).every(url => /^file:.*[.](abr|vbr)$/i.test(url.toString()))
        }
        function next() {
            const file=queue[0]
            queue=queue.slice(1)
            if (!owner || !file || !owner.importBrushes(file)) {
                queue = []
                owner = null
            }
        }
        onEntered: drag => { drag.accepted = valid(drag) }
        onDropped: drop => {
            if (!valid(drop)) { drop.accepted = false; return }
            queue = Array.from(drop.urls)
            total = queue.length
            owner = PaintClient
            drop.accept(Qt.CopyAction)
            next()
        }
        Connections {
            target: brushDrop.owner
            function onBrushFileFinished(success) { Qt.callLater(brushDrop.next) }
        }
        Rectangle {
            anchors.fill: parent
            visible: brushDrop.containsDrag
            color: "#b018191b"
            Column {
                anchors.centerIn: parent
                spacing: 12
                Icon { anchors.horizontalCenter: parent.horizontalCenter; name: "importBrush"; width: 40; height: 40; color: Theme.text }
                Label { text: Theme.t("导入笔刷"); color: Theme.text; font.pixelSize: 18; font.weight: Font.DemiBold }
            }
        }
    }
    TaskProgressOverlay {
        anchors.fill:parent;z:99999
        controller:brushDrop.owner || documents.openingClient || PaintClient
        brushOnly:!!brushDrop.owner || !documents.openingClient
        packages:brushDrop.owner ? brushDrop.total : 1
        current:brushDrop.owner ? packages-brushDrop.queue.length : 1
    }
    visible: true
    flags: Qt.Window | Qt.FramelessWindowHint | Qt.WindowSystemMenuHint | Qt.WindowMinimizeButtonHint | Qt.WindowMaximizeButtonHint
    width: 1480; height: 780; minimumWidth: 980; minimumHeight: 640
    title: "DrawVerse"+(documents.activeId.length?" · "+PaintClient.documentName+(PaintClient.modified ? " *" : ""):"")
    color: "transparent"
    readonly property int cornerRadius: visibility===Window.Maximized || visibility===Window.FullScreen ? 0 : Theme.windowRadius
    property bool windowCornersReady: false
    function updateWindowCorners() {
        if(windowCornersReady && visibility!==Window.Minimized && visibility!==Window.Hidden) Workspace.setWindowCornerRadius(root,cornerRadius)
    }
    property int restoredVisibility:Window.Windowed
    property bool restoringFromMinimize:false
    property bool restoringNormalGeometry:false
    property rect normalGeometry:Qt.rect(0,0,1480,780)
    function rememberNormalGeometry() {
        if(windowCornersReady && visibility===Window.Windowed && !restoringFromMinimize && !restoringNormalGeometry)
            normalGeometry=Qt.rect(x,y,width,height)
    }
    onVisibilityChanged: visibility=>{
        if(visibility===Window.Minimized)restoringFromMinimize=true
        else if(visibility!==Window.Hidden) {
            if(restoringFromMinimize && restoredVisibility===Window.Maximized && visibility!==Window.Maximized) {
                Qt.callLater(()=>{
                    if(root.visibility!==Window.Windowed || !restoringFromMinimize)return
                    root.showMaximized();restoringFromMinimize=false
                })
            } else if(Workspace.windowsWindowFrames && visibility===Window.Windowed && restoredVisibility===Window.Maximized) {
                restoringFromMinimize=false;restoringNormalGeometry=true
                root.x=normalGeometry.x;root.y=normalGeometry.y
                root.width=normalGeometry.width;root.height=normalGeometry.height
                restoringNormalGeometry=false;restoredVisibility=Window.Windowed;Qt.callLater(updateWindowCorners)
            } else {restoringFromMinimize=false;restoredVisibility=visibility;Qt.callLater(updateWindowCorners)}
        }
    }
    onCornerRadiusChanged: Qt.callLater(updateWindowCorners)
    onXChanged:Qt.callLater(rememberNormalGeometry)
    onYChanged:Qt.callLater(rememberNormalGeometry)
    onWidthChanged: {Qt.callLater(updateWindowCorners);Qt.callLater(rememberNormalGeometry)}
    onHeightChanged: {Qt.callLater(updateWindowCorners);Qt.callLater(rememberNormalGeometry)}
    onScreenChanged: Qt.callLater(updateWindowCorners)
    Screen.onDevicePixelRatioChanged: Qt.callLater(updateWindowCorners)
    WindowOutline {hostWindow:root}
    background: Item {
        // Keep the translucent menu bar clear of the opaque workspace backing.
        Rectangle {
            objectName: "opaqueWorkspaceBackground"
            y: root.menuBar.height
            width: parent.width; height: parent.height-y
            color: Theme.background; radius: root.cornerRadius
        }
        Rectangle {
            y: root.menuBar.height
            width: parent.width; height: root.cornerRadius
            color: Theme.background
        }
    }
    font.pixelSize:Theme.bodySize
    palette.window: Theme.surface
    palette.windowText: Theme.text
    palette.base: Theme.background
    palette.text: Theme.text
    palette.button: Theme.raised
    palette.buttonText: Theme.text
    palette.highlight: Theme.selected
    palette.highlightedText: Theme.accent
    // Explicit document bootstrap for embedded preview/benchmark hosts.
    property bool createInitialDocument: false
    property var startupClient: null
    readonly property bool canAdjustImage:workspaceVisible && PaintClient.ready && !editing && !PaintClient.drawing && !PaintClient.fileBusy && !PaintClient.layerEditBusy && PaintClient.layers.some(function(layer){return layer.id===PaintClient.activeLayer && !layer.group && !layer.mask && !layer.image && !(layer.filter && layer.filter.kind!==undefined) && !(layer.effectiveLocks & 4)})
    property bool browsingHome:false
    readonly property bool workspaceVisible:hasDocuments && !browsingHome
    readonly property int documentCount:documents.documents.length
    onDocumentCountChanged:browsingHome=false
    readonly property bool hasDocuments: documents.documents.length>0
    readonly property bool startupReady: startupClient!==null && startupClient.ready && startupClient.brushLibraryReady && startupClient.brushCatalogPrepared
    property bool quitting: false
    property string pendingAction: ""
    property url pendingOpen: ""
    property bool savingBeforeAction: false
    property string fileNotice: ""
    function showWarning(message) {
        if (!message) return
        const recoverable=/^(请|正在|当前|不能|不支持|已取消)/.test(message)
        if (message.includes("rasterize image before painting"))
            message=Theme.t("请先栅格化图片图层，或新建像素图层后再绘制。")
        notification.show(message,recoverable ? 1 : 2)
    }
    function reportFileNotice(message) {
        fileNotice=message
        if (message) notification.show(message,/^(无法|文件操作未完成)/.test(message) ? 2 : 1)
    }
    Rectangle {
        id:notification
        objectName:"messageToast"
        property int severity:0
        property real remaining:0
        readonly property color accent:["#76aaff","#f2c451","#ff6767"][severity]
        function show(message,level) {
            if (!message) return
            countdown.stop()
            severity=level
            caption.text=message
            remaining=1
            countdown.start()
            if (level>0) Workspace.playWarningSound()
        }
        NumberAnimation {
            id:countdown;target:notification;property:"remaining";from:1;to:0
            duration:3000+notification.severity*1000
        }
        visible:remaining>0
        anchors.horizontalCenter:parent.horizontalCenter
        anchors.bottom:parent.bottom
        anchors.bottomMargin:PaintClient.longTaskVisible || PaintClient.transferTask.length || PaintClient.importingBrushName.length ? 124 : 44
        width:Math.min(340,parent.width-24)
        height:Math.max(64,caption.implicitHeight+36)
        radius:8;color:Theme.surface;border.color:Theme.controlEdge;z:100000
        Rectangle {
            x:14;y:(parent.height-16-height)/2
            width:28;height:28;radius:6;color:Theme.hover
            Icon {
                anchors.centerIn:parent;width:17;height:17
                name:notification.severity===0?"message":"warning"
                color:notification.accent
            }
        }
        Label {
            id:caption;objectName:"statusWarning"
            x:51;width:parent.width-x-14;y:(parent.height-16-height)/2
            textFormat:Text.PlainText;wrapMode:Text.Wrap;color:Theme.strongText;font.pixelSize:12
        }
        Rectangle {
            x:15;y:parent.height-16;width:parent.width-30;height:3;radius:1.5
            color:Theme.controlEdge
            Rectangle {width:parent.width*notification.remaining;height:3;radius:1.5;color:notification.accent}
        }
    }
    property var canvasResizeTarget:null
    readonly property bool canvasAdjusting:canvasResizeTarget!==null
    function beginCanvasResize(){
        if(!hasDocuments || editing || !PaintClient.ready || PaintClient.drawing || PaintClient.fileBusy || PaintClient.layerEditBusy)return
        const pane=paneFor(documents.activeId)
        if(!pane)return
        pane.canvasResizeOverlay.begin()
        canvasResizeTarget=pane
        Workspace.canvasAdjusting=true
    }
    function endCanvasResize(){canvasResizeTarget=null;Workspace.canvasAdjusting=false}
    readonly property bool liquifying:PaintClient.liquifyActive || canvasAdjusting
    property bool filterEditing:false
    readonly property bool blurring:filterEditing || (!!canvas?.assist?.visible && canvas.assist.panel===1)
    readonly property bool editing:blurring || liquifying || PaintClient.transformActive
    onEditingChanged:if(!editing && (fileNotice===Theme.t("请先确定或取消调整画布") || fileNotice===Theme.t("请先确定或取消液化") || fileNotice===Theme.t("请先确定或取消自由变换")))fileNotice=""
    property var floatingWindows: ({})
    property var dockingHint:null
    Component {id:hintFactory;DockHintWindow {}}
    function updateDockHint(){
        let edge=Workspace.dragPlacement.replace("column-","")
        const rect=Workspace.dragPreviewRect
        if(!Workspace.dragging || !Workspace.dragTarget || ["left","right","before","after"].indexOf(edge)<0 || rect.width<=0 || rect.height<=0){if(dockingHint){dockingHint.visible=false;dockingHint.destroy();dockingHint=null}return}
        if(!dockingHint)dockingHint=hintFactory.createObject(root,{targetRect:rect,edge:edge})
        else {dockingHint.targetRect=rect;dockingHint.edge=edge}
    }
    Connections {target:Workspace;function onDragModifiersChanged(){root.updateDockHint()}}
    property var documentWindows: ({})
    Connections {
        target: documents
        function onFocusHostRequested(host) {
            root.browsingHome = false
            const win = host === "main" ? root : root.documentWindows[host]
            if (!win) return
            if (win.visibility === Window.Minimized) win.showNormal()
            win.raise()
            win.requestActivate()
        }
    }
    property var documentPanes: ({})
    property string initialDocumentId:""
    property var canvas: documentPane.canvasView
    signal newDocumentRequested()
    onNewDocumentRequested:newDialog.open()
    readonly property bool documentsBlocked:root.savingBeforeAction || closeDialog.opened || busyCloseDialog.opened || saveDialog.visible || exportDialog.visible || jpegSettings.visible
    DocumentManager {id:documents;objectName:"documentManager";interactionBlocked:root.blurring || root.canvasAdjusting || root.documentsBlocked || (PaintClient.liquifyActive || PaintClient.transformActive)}
    Item {id:canvasParking;visible:false}
    CanvasPane {id:documentPane;parent:canvasParking;initialDocument:true;parkingParent:canvasParking;mainWindow:root;savingBlocked:root.documentsBlocked || PaintClient.liquifyActive && !documentPane.ownClient.liquifyActive}
    function paneFor(id){return documentPanes[id] || null}
    function isInitial(id){return id===initialDocumentId}
    property bool syncingDocuments:false
    function syncDocuments(){
        if(syncingDocuments){Qt.callLater(syncDocuments);return}
        syncingDocuments=true
        try {
        const live={},all=documents.documents
        for(let i=0;i<all.length;i++) {
            const d=all[i];live[d.id]=true
            if(!documentPanes[d.id]) {
                if(!initialDocumentId){initialDocumentId=d.id;documentPane.ownClient=d.client;documentPane.documentId=d.id;documentPanes[d.id]=documentPane}
                else documentPanes[d.id]=documentFactory.createObject(canvasParking,{documentId:d.id,ownClient:d.client,parkingParent:canvasParking,mainWindow:root,savingBlocked:Qt.binding(()=>root.documentsBlocked || PaintClient.liquifyActive && !d.client.liquifyActive)})
            }
        }
        for(const id in documentPanes)if(!live[id]) {documentPanes[id].canvasView.setSyncActive(false);documentPanes[id].park();if(id!==initialDocumentId)documentPanes[id].destroy();delete documentPanes[id]}
        // One editing viewport per client. Detached siblings retain their own camera.
        const owners=new Map()
        for(const d of all) {
            const pane=documentPanes[d.id]
            if(!owners.has(d.client) || (pane.canvasView.interactive && pane.visible) || d.id===documents.activeId)
                if(owners.get(d.client)!==documents.activeId)owners.set(d.client,d.id)
        }
        for(const d of all)if(owners.get(d.client)!==d.id)documentPanes[d.id].canvasView.setSyncActive(false)
        for(const id of owners.values()) {
            const view=documentPanes[id].canvasView
            view.setSyncActive(true)
            documents.bindOutputView(id,view)
        }
        const windows=documents.windows,keep={}
        for(let i=0;i<windows.length;i++) {const g=windows[i];keep[g.id]=true;if(documentWindows[g.id])documentWindows[g.id].updateLayout(g);else documentWindows[g.id]=documentWindowFactory.createObject(root,{windowData:g,documents:documents,presentation:root})}
        for(const id in documentWindows)if(!keep[id]){documentWindows[id].releaseCanvas();documentWindows[id].visible=false;documentWindows[id].destroy();delete documentWindows[id]}
        const active=paneFor(documents.activeId);canvas=active?active.canvasView:documentPane.canvasView
        if(mainDocumentArea)mainDocumentArea.refresh()
        } finally {syncingDocuments=false}
    }
    Component {id:documentFactory;CanvasPane {}}
    Component {id:documentWindowFactory;DocumentWindow {}}
    DocumentArea {id:mainDocumentArea;parent:canvasParking;documents:documents;presentation:root;function park(){parent=canvasParking}function attach(host){parent=host;width=Qt.binding(()=>host.width);height=Qt.binding(()=>host.height)}}
    Connections {target:documents;function onDocumentsChanged(){root.syncDocuments()}function onGroupsChanged(){root.syncDocuments()}function onActiveChanged(){root.syncDocuments()}function onCloseRequested(id){documents.activate(id);root.pendingDocument=id;root.requestAction("closeDocument")}function onFileFailed(message){root.reportFileNotice(message)}function onStopped(){Qt.quit()}}
    function syncFloating() {
        const groups=Workspace.floatingWindows, live={}
        for(let i=0;i<groups.length;i++) {
            const g=groups[i]; live[g.id]=true
            if(floatingWindows[g.id]) floatingWindows[g.id].updateLayout(g)
            else floatingWindows[g.id]=floatingFactory.createObject(root,{windowData:g,canvasPane:mainDocumentArea,canvasView:Qt.binding(()=>root.canvas),appClosing:Qt.binding(()=>root.quitting),liquifyHidden:Qt.binding(()=>root.liquifying || root.blurring),workspaceHidden:Qt.binding(()=>!root.workspaceVisible)})
        }
        for(const id in floatingWindows) if(!live[id]) {
            floatingWindows[id].releaseCanvas();floatingWindows[id].visible=false; floatingWindows[id].destroy(); delete floatingWindows[id]
        }
    }
    property bool menuBarBlurActive: false
    Component.onCompleted: {
        documentPane.ownClient=PaintClient
        startupClient=PaintClient
        documents.configure(PaintClient,root,createInitialDocument)
        // Set initial placement once; live size bindings move maximized windows.
        x=Screen.virtualX+Math.max(16,(Screen.width-width)/2)
        y=Screen.virtualY+Math.max(16,(Screen.height-height)/3)
        normalGeometry=Qt.rect(x,y,width,height)
        menuBarBlurActive=Workspace.setMenuBarBlur(root,true,root.menuBar.height)
        windowCornersReady=true
        updateWindowCorners()
        syncFloating()
    }
    Connections { target: Workspace; function onGroupsChanged() { root.syncFloating() } }
    Component { id: floatingFactory; FloatingPanel {} }
    onActiveChanged:if(active && documents.activeId && documents.group("main").active && documents.activeId!==documents.group("main").active)documents.activate(documents.group("main").active)
    property string pendingDocument:""
    property bool exiting:false
    function nextExit(){
        if(documents.documents.length){pendingDocument=documents.documents[0].id;documents.activate(pendingDocument);requestAction("closeDocument")}
        else quitApp()
    }
    function executePending() {
        const action = pendingAction
        pendingAction = ""; savingBeforeAction = false
        if (action === "close") {exiting=true;nextExit()}
        else if(action==="closeDocument") {documents.closeDocument(pendingDocument,true);pendingDocument="";if(exiting)Qt.callLater(nextExit)}
        else if (action === "open") documents.openDocument(pendingOpen)
        else if (action === "new") newDialog.createDocument()
    }
    function requestAction(action) {
        if(editing){reportFileNotice(blurring?Theme.t("请先确定或取消滤镜"):canvasAdjusting?Theme.t("请先确定或取消调整画布"):PaintClient.transformActive?Theme.t("请先确定或取消自由变换"):Theme.t("请先确定或取消液化"));return}

        pendingAction = action
        if (action==="close") {executePending();return}
        if (action==="closeDocument" && documents.hasOtherView(pendingDocument)) {executePending();return}
        if (action==="closeDocument" && PaintClient.fileBusy) busyCloseDialog.open()
        else if (action==="closeDocument" && PaintClient.modified) closeDialog.open()
        else executePending()
    }
    function saveCurrent() {
        if(!hasDocuments)return
        if (PaintClient.documentUrl.toString().length > 0) {
            if (!PaintClient.saveDocument(PaintClient.documentUrl)) {savingBeforeAction=false;pendingAction="";exiting=false}
        } else saveDialog.open()
    }
    function quitApp() { Workspace.saveLayout(); quitting=true; documents.shutdown() }
    onClosing: event => {
        if (quitting) { event.accepted=true; return }
        event.accepted=false
        if (exiting) return
        if (PaintClient.drawing) PaintClient.endStroke()
        requestAction("close")
    }
    ResizeFrame {targetWindow:root}
    StoragePreferences { id: storagePreferences; objectName: "storagePreferences" }
    PreferencesPanel { id: preferencesDialog; transientParent: root; objectName: "preferencesDialog"; onShortcutsRequested: shortcutsDialog.open() }
    KeyboardShortcutsDialog { id: shortcutsDialog; transientParent: preferencesDialog.visible ? preferencesDialog : root; objectName: "keyboardShortcuts" }
    menuBar: MenuBar {
        objectName: "mainMenuBar"
        implicitHeight: 28; leftPadding: 30; rightPadding: 100
        background: MenuSurface {
            objectName: "menuBarGlassBackground"
            tint: Theme.menuBarGlass
            topCornersOnly: true
            radius: root.cornerRadius
            MouseArea {
                objectName:"mainWindowDragArea"
                anchors.fill: parent
                property bool restoreDrag:false
                property bool movingRestored:false
                property bool movingNormal:false
                property point pressGlobal
                property real pressFraction:0
                property real pressY:0
                property point moveOffset
                onPressed: mouse=>{
                    restoreDrag=root.visibility===Window.Maximized;movingRestored=false;movingNormal=false
                    pressGlobal=mapToGlobal(mouse.x,mouse.y)
                    pressFraction=mouse.x/width;pressY=mouse.y
                }
                onPositionChanged: mouse=>{
                    if(!pressed || root.visibility===Window.FullScreen)return
                    const global=mapToGlobal(mouse.x,mouse.y)
                    if(!restoreDrag) {
                        if(!movingNormal && Math.abs(global.x-pressGlobal.x)+Math.abs(global.y-pressGlobal.y)>=Qt.styleHints.startDragDistance){movingNormal=true;root.startSystemMove()}
                        return
                    }
                    if(!movingRestored) {
                        if(Math.abs(global.x-pressGlobal.x)+Math.abs(global.y-pressGlobal.y)<Qt.styleHints.startDragDistance)return
                        root.showNormal()
                        root.updateWindowCorners()
                        moveOffset=Qt.point(Math.round(root.width*pressFraction),pressY)
                        movingRestored=true
                        Workspace.continueRestoredWindowDrag(root,global,moveOffset)
                    }
                    root.x=Math.round(global.x-moveOffset.x);root.y=Math.round(global.y-moveOffset.y)
                }
                onReleased:{restoreDrag=false;movingRestored=false;movingNormal=false}
                onCanceled:{restoreDrag=false;movingRestored=false;movingNormal=false}
                onDoubleClicked: {restoreDrag=false;movingRestored=false;movingNormal=false;if(root.visibility===Window.Maximized)root.showNormal();else root.showMaximized()}
            }
            Row {
                anchors.right: parent.right; height: parent.height
                IconButton { objectName:"windowMinimize";width:32;height:28;padding:7;glyph:"minimize";tooltip:Theme.t("最小化");onClicked:root.showMinimized() }
                IconButton { objectName:"windowMaximize";width:32;height:28;padding:7;glyph:root.visibility===Window.Maximized?"restore":"maximize";tooltip:Theme.t("最大化 / 还原");onClicked:{if(root.visibility===Window.Maximized)root.showNormal();else root.showMaximized()} }
                IconButton {
                    id: closeButton
                    objectName:"windowClose";width:32;height:28;padding:7;glyph:"close";tooltip:Theme.t("关闭");onClicked:root.close()
                    background: MenuSurface {
                        objectName: "windowCloseBackground"
                        radius: root.cornerRadius
                        topRightCornerOnly: true
                        tint: closeButton.down ? "#b5222c" : closeButton.hovered ? "#f04450" : "transparent"
                    }
                    contentItem: Icon { name: "close"; color: "#ffffff" }
                }
            }
            MouseArea {
                id: homeToggle
                x: 3; width: 28; height: parent.height
                enabled: root.hasDocuments && !root.editing && !PaintClient.drawing && !PaintClient.fileBusy
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                ToolTip.visible: enabled && containsMouse && !pressed
                ToolTip.delay: 500
                ToolTip.text: root.browsingHome ? Theme.t("返回工作区") : Theme.t("返回主页")
                onClicked: root.browsingHome = !root.browsingHome
                Rectangle { anchors.fill:parent; color:homeToggle.containsMouse ? Theme.hover : "transparent" }
            }
            Image { objectName: "applicationLogo"; x: 8; y: 5; width: 18; height: 18; source: "../assets/logo.png"; fillMode: Image.PreserveAspectFit; mipmap: true }
        }
        delegate: MenuBarItem {
            id: menuEntry
            enabled:!root.blurring && !root.canvasAdjusting
            hoverEnabled:true
            objectName: "menuEntry:"+text
            implicitHeight: 28; implicitWidth:contentItem.implicitWidth+16
            leftPadding:8;rightPadding:8;font.pixelSize:Theme.menuFontSize
            contentItem: Text { text: menuEntry.text; font: menuEntry.font; color: menuEntry.highlighted ? "#eeeeee" : Theme.text; verticalAlignment: Text.AlignVCenter }
            background: Rectangle {
                color: menuEntry.highlighted || menuEntry.down ? Theme.menuHighlight : "transparent"
            }
        }
        GlassMenu {
            id:fileMenu;objectName:"fileMenuPopup";topLevel:true
            title: Theme.t("文件")
            Action { text: Theme.t("新建画布…"); icon.name: "newPage"; shortcut: ShortcutSettings.bindings.new; enabled: !root.canvasAdjusting && root.startupReady && (!root.hasDocuments || PaintClient.ready && !PaintClient.drawing && !PaintClient.fileBusy); onTriggered: newDialog.open() }
            Action { text: Theme.t("打开…"); icon.name: "folder"; shortcut: ShortcutSettings.bindings.open; enabled: !root.canvasAdjusting && root.startupReady && (!root.hasDocuments || PaintClient.ready && !PaintClient.drawing && !PaintClient.fileBusy); onTriggered: openDialog.open() }
            MenuRule {}
            Action { text: Theme.t("保存"); icon.name: "saveFile"; shortcut: ShortcutSettings.bindings.save; enabled: !root.canvasAdjusting && root.workspaceVisible && (!PaintClient.liquifyActive && !PaintClient.transformActive && PaintClient.ready && !PaintClient.drawing && !PaintClient.fileBusy); onTriggered: root.saveCurrent() }
            Action { text: Theme.t("另存为…"); shortcut: ShortcutSettings.bindings.saveAs; enabled: !root.canvasAdjusting && root.workspaceVisible && (!PaintClient.liquifyActive && !PaintClient.transformActive && PaintClient.ready && !PaintClient.drawing && !PaintClient.fileBusy); onTriggered: saveDialog.open() }
            MenuRule {}
            GlassMenu {
                title: Theme.t("导出"); cascadeParent: fileMenu
                enabled: root.workspaceVisible && !root.editing && PaintClient.ready && !PaintClient.drawing && !PaintClient.fileBusy
                Action { text: Theme.t("导出为 PNG"); onTriggered: exportDialog.choose(1, 95) }
                Action { text: Theme.t("导出为 JPG"); onTriggered: jpegSettings.open() }
                Action { text: Theme.t("导出为 DVS 工程文件"); onTriggered: exportDialog.choose(5, 95) }
                Action { text: Theme.t("导出为 PSD 工程文件"); onTriggered: exportDialog.choose(7,95) }
            }
            MenuRule {}
            Action { objectName:"placeImageAction";text:Theme.t("置入图片…");enabled: !root.canvasAdjusting && root.workspaceVisible && (PaintClient.ready && !PaintClient.fileBusy && !PaintClient.drawing && !root.editing);onTriggered:placeDialog.open() }
            MenuRule {}
            Action { text: Theme.t("退出"); onTriggered: root.close() }
        }
        GlassMenu {
            id:editMenu;objectName:"editMenu";topLevel:true
            title: Theme.t("编辑")
            GlassMenu {
                objectName:"layerMenu";cascadeParent:editMenu
                title: Theme.t("图层")
                Action {
                    objectName:"layerBlendingAction"
                    text:Theme.t("混合设置…")
                    shortcut:ShortcutSettings.bindings.blending
                    enabled:root.workspaceVisible && !root.canvasAdjusting && !root.editing &&
                            PaintClient.ready && !PaintClient.drawing && !PaintClient.layerEditBusy && !PaintClient.fileBusy && !!PaintClient.activeLayer
                    onTriggered:{
                        const layers=PaintClient.layers
                        let target=layers.find(l=>l.id===PaintClient.activeLayer)
                        if(target && target.mask)target=layers.find(l=>l.id===target.parent)
                        if(target && !(target.effectiveLocks & 4))blendingWindow.openFor(target)
                    }
                }
                Action {objectName:"rasterizeImageAction";text:Theme.t("栅格化图片");enabled: !root.canvasAdjusting && root.workspaceVisible && (PaintClient.activeImage && !root.editing && !PaintClient.fileBusy && !PaintClient.drawing);onTriggered:PaintClient.rasterizeImage()}
                Action { text: Theme.t("新建图层"); icon.name: "plus"; enabled: !root.canvasAdjusting && root.workspaceVisible && (!PaintClient.liquifyActive && !PaintClient.transformActive && PaintClient.ready && !PaintClient.drawing && !PaintClient.layerEditBusy); onTriggered: PaintClient.addDefaultLayer() }
                Action {objectName:"duplicateLayersAction";text:Theme.t("复制图层");enabled: !root.canvasAdjusting && root.workspaceVisible && (!PaintClient.liquifyActive && !PaintClient.transformActive && PaintClient.ready && !PaintClient.drawing && !PaintClient.layerEditBusy && !PaintClient.fileBusy);onTriggered:PaintClient.duplicateSelectedLayers()}
                Action {objectName:"mergeLayersAction";text:Theme.t(PaintClient.mergeLayersText);enabled: !root.canvasAdjusting && root.workspaceVisible && (PaintClient.canMergeLayers);onTriggered:PaintClient.mergeSelectedLayers()}
                Action { text: Theme.t("删除图层"); icon.name: "trash"; enabled: !root.canvasAdjusting && root.workspaceVisible && (!PaintClient.liquifyActive && !PaintClient.transformActive && PaintClient.ready && !PaintClient.drawing && PaintClient.layers.length>0); onTriggered: PaintClient.requestSelectedLayerRemoval() }
                MenuRule {}
                Action { objectName:"newLayerGroupAction";text: Theme.t("新建组"); icon.name: "folder"; enabled: !root.canvasAdjusting && root.workspaceVisible && (!PaintClient.liquifyActive && !PaintClient.transformActive && PaintClient.ready && !PaintClient.drawing && !PaintClient.layerEditBusy); onTriggered: PaintClient.groupSelectedLayers(Theme.t("组")) }
                Action { text: Theme.t("解组（移除组属性）"); enabled: !root.canvasAdjusting && root.workspaceVisible && (!PaintClient.liquifyActive && !PaintClient.transformActive && PaintClient.ready && !PaintClient.drawing && !PaintClient.layerEditBusy); onTriggered: PaintClient.ungroupLayer(PaintClient.activeLayer) }
                MenuRule {}
                Action { text: Theme.t("添加白色蒙版"); enabled: !root.canvasAdjusting && root.workspaceVisible && (!PaintClient.liquifyActive && !PaintClient.transformActive && PaintClient.ready && !PaintClient.drawing && !PaintClient.layerEditBusy); onTriggered: PaintClient.addMask(PaintClient.activeLayer) }
                Action { text: Theme.t("创建剪贴蒙版"); enabled: !root.canvasAdjusting && root.workspaceVisible && (!PaintClient.liquifyActive && !PaintClient.transformActive && PaintClient.ready && !PaintClient.drawing && !PaintClient.fileBusy && !PaintClient.layerEditBusy); onTriggered: PaintClient.toggleActiveClipping() }
            }
            GlassMenu {
                id:imageMenu;objectName:"imageMenu";cascadeParent:editMenu
                title: Theme.t("图像")
                Action { objectName:"canvasSizeAction";text:Theme.t("调整画布…");enabled:root.workspaceVisible && PaintClient.ready && !root.editing && !PaintClient.fileBusy && !PaintClient.layerEditBusy && !PaintClient.drawing;onTriggered:root.beginCanvasResize() }
                GlassMenu {
                    objectName:"imageRotateSubmenu";title:Theme.t("画布旋转");cascadeParent:imageMenu
                    Action { objectName:"canvasRotateCwAction";text:Theme.t("顺时针 90°");enabled:!root.canvasAdjusting && root.workspaceVisible && (PaintClient.ready && !PaintClient.fileBusy && !PaintClient.drawing && !PaintClient.layerEditBusy && !PaintClient.transformActive && !PaintClient.liquifyActive);onTriggered:PaintClient.rotateImage(true) }
                    Action { objectName:"canvasRotateCcwAction";text:Theme.t("逆时针 90°");enabled:!root.canvasAdjusting && root.workspaceVisible && (PaintClient.ready && !PaintClient.fileBusy && !PaintClient.drawing && !PaintClient.layerEditBusy && !PaintClient.transformActive && !PaintClient.liquifyActive);onTriggered:PaintClient.rotateImage(false) }
                    Action { objectName:"canvasFlipVerticalAction";shortcut:ShortcutSettings.bindings.flipVertical;text:Theme.t("垂直翻转");enabled: !root.canvasAdjusting && root.workspaceVisible && (PaintClient.ready && !PaintClient.fileBusy && !PaintClient.drawing && !PaintClient.layerEditBusy && !PaintClient.transformActive && !PaintClient.liquifyActive);onTriggered:PaintClient.flipImage(false) }
                    Action { objectName:"canvasFlipHorizontalAction";shortcut:ShortcutSettings.bindings.flipHorizontal;text:Theme.t("水平翻转");enabled: !root.canvasAdjusting && root.workspaceVisible && (PaintClient.ready && !PaintClient.fileBusy && !PaintClient.drawing && !PaintClient.layerEditBusy && !PaintClient.transformActive && !PaintClient.liquifyActive);onTriggered:PaintClient.flipImage(true) }
                }
            }
            GlassMenu {
                objectName:"selectionMenu";cascadeParent:editMenu
                title: Theme.t("选择")
                Action { text: Theme.t("矩形选框（M）"); enabled: !root.canvasAdjusting && root.workspaceVisible && (!PaintClient.liquifyActive && !PaintClient.transformActive && PaintClient.ready && !PaintClient.drawing); onTriggered: PaintClient.selectionTool=1 }
                Action { text: Theme.t("椭圆选框（Shift+M）"); enabled: !root.canvasAdjusting && root.workspaceVisible && (!PaintClient.liquifyActive && !PaintClient.transformActive && PaintClient.ready && !PaintClient.drawing); onTriggered: PaintClient.selectionTool=2 }
                MenuRule {}
                Action { objectName:"selectionAllAction"; text: Theme.t("全选"); enabled: !root.canvasAdjusting && root.workspaceVisible && (!PaintClient.liquifyActive && !PaintClient.transformActive && PaintClient.ready && !PaintClient.drawing && !PaintClient.layerEditBusy); onTriggered: PaintClient.selectAll() }
                Action { objectName:"selectionLayerPixelsAction"; text: Theme.t("选取不透明像素"); enabled: !root.canvasAdjusting && root.workspaceVisible && PaintClient.ready && !root.editing && !PaintClient.drawing && !PaintClient.layerEditBusy && !PaintClient.fileBusy; onTriggered: PaintClient.selectLayerPixels() }
                Action { objectName:"selectionClearAction"; text: Theme.t("取消选择"); enabled: !root.canvasAdjusting && root.workspaceVisible && (PaintClient.selectionEnabled && !PaintClient.drawing && !PaintClient.layerEditBusy); onTriggered: PaintClient.clearSelection() }
                Action { objectName:"selectionInvertAction"; text: Theme.t("反向选择"); enabled: !root.canvasAdjusting && root.workspaceVisible && (!PaintClient.liquifyActive && !PaintClient.transformActive && PaintClient.ready && !PaintClient.drawing && !PaintClient.layerEditBusy); onTriggered: PaintClient.invertSelection() }
            }
            MenuRule {}
            Action { objectName:"storagePreferencesAction"; text: Theme.t("首选项…"); icon.name: "settings"; shortcut: ShortcutSettings.bindings.preferences; enabled: !PaintClient.closing; onTriggered: preferencesDialog.open() }
            Action { objectName:"keyboardShortcutsAction"; text: Theme.t("键盘快捷键…"); icon.name: "keyboard"; enabled: !PaintClient.closing; onTriggered: shortcutsDialog.open() }
            MenuRule {}
            Action { text: Theme.t("撤销"); icon.name: "undo"; shortcut: ShortcutSettings.bindings.undo; enabled:root.canvasAdjusting?root.canvasResizeTarget.canvasResizeOverlay.canUndo:root.workspaceVisible && (PaintClient.undoDepth>0 && !PaintClient.drawing); onTriggered:if(root.canvasAdjusting)root.canvasResizeTarget.canvasResizeOverlay.undo();else PaintClient.undo() }
            Action {objectName:"freeTransformAction";text:Theme.t("自由变换"); icon.name: "transform";shortcut: ShortcutSettings.bindings.transform;enabled: !root.canvasAdjusting && root.workspaceVisible && (!PaintClient.textInputFocused && PaintClient.ready && !root.editing && !PaintClient.drawing && !PaintClient.fileBusy);onTriggered:PaintClient.beginTransform()}
            Action { text: Theme.t("重做"); icon.name: "redo"; shortcut: ShortcutSettings.bindings.redo; enabled:root.canvasAdjusting?root.canvasResizeTarget.canvasResizeOverlay.canRedo:root.workspaceVisible && (PaintClient.redoDepth>0 && !PaintClient.drawing); onTriggered:if(root.canvasAdjusting)root.canvasResizeTarget.canvasResizeOverlay.redo();else PaintClient.redo() }
        }
        GlassMenu {
            id:filterMenu;objectName:"filterMenu";topLevel:true
            title: Theme.t("滤镜")
                GlassMenu {
                    objectName:"imageAdjustSubmenu";title:Theme.t("调整");cascadeParent:filterMenu
                    Action { objectName:"adjustCurvesAction";shortcut: ShortcutSettings.bindings.curves;text:Theme.t("曲线…");enabled:root.canAdjustImage;onTriggered:adjustmentWindow.openFor(0) }
                    Action { objectName:"adjustLevelsAction";shortcut: ShortcutSettings.bindings.levels;text:Theme.t("色阶…");enabled:root.canAdjustImage;onTriggered:adjustmentWindow.openFor(1) }
                    Action { objectName:"adjustHsvAction";shortcut: ShortcutSettings.bindings.hsv;text:Theme.t("色相/饱和度/明度…");enabled:root.canAdjustImage;onTriggered:adjustmentWindow.openFor(2) }
                    Action {objectName:"adjustColorBalanceAction";shortcut:ShortcutSettings.bindings.colorBalance;text:Theme.t("色彩平衡…");enabled:root.canAdjustImage;onTriggered:adjustmentWindow.openFor(11)}
                    Action {objectName:"adjustBlackWhiteAction";shortcut:ShortcutSettings.bindings.blackWhite;text:Theme.t("黑白…");enabled:root.canAdjustImage;onTriggered:adjustmentWindow.openFor(12)}
                }
                MenuRule {}
            Action {objectName:"liquifyAction";shortcut:ShortcutSettings.bindings.liquify;text:Theme.t("液化…"); icon.name: "liquify";enabled: !root.canvasAdjusting && root.workspaceVisible && (!PaintClient.liquifyActive && !PaintClient.transformActive && PaintClient.ready && !PaintClient.drawing && !PaintClient.layerEditBusy && !PaintClient.fileBusy);onTriggered:{if(root.canvas && root.canvas.typeEditor)root.canvas.typeEditor.leave();PaintClient.beginLiquify()}}
            MenuRule {}
            GlassMenu {
                objectName: "filterBlurSubmenu"
                title: Theme.t("模糊");cascadeParent:filterMenu
                Action { objectName:"filterGaussianBlurAction"; text:Theme.t("高斯模糊"); enabled:root.canAdjustImage; onTriggered:root.paneFor(documents.activeId).startBlur(3) }
                Action { objectName:"filterBoxBlurAction"; text:Theme.t("方框模糊"); enabled:root.canAdjustImage; onTriggered:root.paneFor(documents.activeId).startBlur(6) }
                MenuRule {}
                Action { objectName:"filterPathBlurAction"; text:Theme.t("路径模糊"); icon.name:"pathBlur"; enabled:root.canAdjustImage; onTriggered:root.paneFor(documents.activeId).startBlur(5) }
            }
            Action { text:Theme.t("锐化"); enabled:root.canAdjustImage; onTriggered:root.paneFor(documents.activeId).startBlur(7) }
            Action { text:Theme.t("杂色"); enabled:root.canAdjustImage; onTriggered:root.paneFor(documents.activeId).startBlur(8) }
            GlassMenu {
                title:Theme.t("风格化"); cascadeParent:filterMenu
                Action { text:Theme.t("像素化"); enabled:root.canAdjustImage; onTriggered:root.paneFor(documents.activeId).startBlur(9) }
                Action { text:Theme.t("查找边缘"); enabled:root.canAdjustImage; onTriggered:root.paneFor(documents.activeId).startBlur(10) }
            }
        }
        GlassMenu {
            topLevel:true
            id:toolsMenu; objectName:"toolsMenu"
            readonly property var guides:root.workspaceVisible && root.canvas ? root.canvas.assist : null
            title:Theme.t("工具")
            GlassMenu {
                title:Theme.t("透视辅助"); cascadeParent:toolsMenu
                Action { text:Theme.t("添加"); icon.name:"plus"; enabled:!!toolsMenu.guides?.available
                    onTriggered:toolsMenu.guides.openSettings() }
                Action { text:Theme.t("管理"); icon.name:"settings"; enabled:!!toolsMenu.guides?.canManage
                    onTriggered:toolsMenu.guides.manage() }
            }
            GlassMenu {
                title:Theme.t("形状辅助");cascadeParent:toolsMenu
                Action { text:Theme.t("启用");checkable:true;checked:!!toolsMenu.guides?.shapes.config.enabled;enabled:!!toolsMenu.guides?.available
                    onTriggered:toolsMenu.guides.shapes.config.enabled=!toolsMenu.guides.shapes.config.enabled }
                Action {text:Theme.t("设置");icon.name:"settings";enabled:!!toolsMenu.guides?.available;onTriggered:toolsMenu.guides.shapes.settingsOpen=true}
            }
            GlassMenu {
                title:Theme.english?"Instant Replay":"即时回放"; cascadeParent:toolsMenu
                enabled:root.workspaceVisible && PaintClient.ready && !root.editing
                Action {text:Theme.english?"Enable":"开启";checkable:true;checked:PaintClient.replay.recording
                    onTriggered:PaintClient.replay.recording=!PaintClient.replay.recording}
                Action {text:Theme.english?"Export":"导出";icon.name:"export";onTriggered:replayWindow.open()}
                MenuSeparator {}
                Action {text:Theme.english?"Clear recording":"清除录制";enabled:PaintClient.replay.count>0 && !PaintClient.replay.busy
                    onTriggered:clearReplayDialog.open()}
            }
        }
        GlassMenu {
            topLevel:true
            id: windowMenu
            objectName: "windowMenu"
            title: Theme.t("窗口")
            MenuRule {
                objectName:"windowMenuSeparator:tools"
            }
            Action { enabled:root.workspaceVisible; text: Theme.t("适合窗口"); icon.name: "fit"; shortcut: ShortcutSettings.bindings.fit; onTriggered: canvas.fitToView() }
            Action { enabled:root.workspaceVisible; text: Theme.t("实际像素"); onTriggered: canvas.actualSize() }
            MenuRule {
                objectName:"windowMenuSeparator:view"
            }
            Action {
                text:Theme.t("为该画布创建新窗口")
                enabled:root.workspaceVisible && PaintClient.ready && !root.editing && !PaintClient.drawing
                onTriggered:documents.newView()
            }
            GlassMenu {
                title:Theme.t("直播窗口");cascadeParent:windowMenu
                Action {text:Theme.t("创建");icon.name:"plus";enabled:root.workspaceVisible && PaintClient.ready;onTriggered:liveCreate.open()}
                MenuRule {}
                Action {text:Theme.t("管理");icon.name:"settings";onTriggered:liveManage.open()}
            }
            MenuRule {}
            Instantiator {
                model: Workspace.allPanels
                delegate: GlassMenuItem {
                    required property string modelData
                    objectName: "windowPanel:"+modelData
                    text: Theme.t(Workspace.panelDefinition(modelData).title)
                    checkable: true; checked: Workspace.visiblePanels.indexOf(modelData)>=0
                    onTriggered: {
                        if(checked) Workspace.showPanel(modelData)
                        else {
                            const groups=Workspace.leftGroups.concat(Workspace.rightGroups,Workspace.floatingGroups)
                            for(let i=0;i<groups.length;i++) if(groups[i].panels.indexOf(modelData)>=0) { Workspace.hidePanel(groups[i].id,modelData); break }
                        }
                    }
                }
                onObjectAdded: (index,object) => windowMenu.insertItem(index,object)
                onObjectRemoved: (index,object) => windowMenu.removeItem(object)
            }
            GlassMenu {
                id:layoutMenu; title:Theme.t("自定义布局");cascadeParent:windowMenu
                enabled:!root.editing && !PaintClient.drawing
                Action {objectName:"defaultLayoutAction";text:Theme.t("默认布局");onTriggered:Workspace.resetLayout()}
                Instantiator {
                    model:Workspace.layoutNames
                    delegate:GlassMenuItem {
                        required property string modelData
                        text:modelData
                        onTriggered:if(!Workspace.applyLayout(modelData))root.reportFileNotice(Theme.t("无法加载布局"))
                    }
                    onObjectAdded:(index,object)=>layoutMenu.insertItem(index+1,object)
                    onObjectRemoved:(index,object)=>layoutMenu.removeItem(object)
                }
                MenuRule {}
                Action {text:Theme.t("自定义布局设置");icon.name:"settings";onTriggered:layoutDialog.begin(false)}
            }
            Action {text:Theme.t("保存当前布局");enabled:!root.editing && !PaintClient.drawing;onTriggered:layoutDialog.begin(true)}
        }
    }
    header: Rectangle {
        objectName: "brushOptionsBar"
        readonly property var typeTarget:root.canvas && root.canvas.typeEditor?root.canvas.typeEditor:null
        TextOptionsBar {
            id:typeBar;anchors.fill:parent;anchors.leftMargin:10;anchors.rightMargin:10
            editor:parent.typeTarget
            visible:!!editor && editor.active && editor.enabled
        }
        visible:root.workspaceVisible && !root.blurring && !PaintClient.liquifyActive
        height: visible?36:0; color: Theme.raised
        RowLayout {
            visible: !typeBar.visible && !root.canvasAdjusting && !PaintClient.liquifyActive && !PaintClient.transformUiVisible && !PaintClient.selectionTool && !PaintClient.eyedropperTool && !PaintClient.bucketTool && !PaintClient.smudgeTool
            anchors.fill: parent; anchors.leftMargin: 12; anchors.rightMargin: 12; spacing: 8
            Icon { name: PaintClient.selectionTool ? (PaintClient.selectionTool===2 ? "ellipseSelection":"rectangleSelection") : PaintClient.moveTool ? "move" : PaintClient.eraser ? "eraser" : "brush"; Layout.preferredWidth: 17; Layout.preferredHeight: 17 }
            Label { text: PaintClient.selectionTool ? (PaintClient.selectionTool===2?Theme.t("椭圆选框"):Theme.t("矩形选框")) : PaintClient.moveTool ? Theme.t("移动图层") : PaintClient.eraser ? Theme.t("橡皮擦") : Theme.t("画笔"); color: Theme.text; Layout.preferredWidth: 42 }
            Rectangle { width: 1; height: 22; color: Theme.line }
            Label {visible:!PaintClient.moveTool && !PaintClient.eraser;text:Theme.t("模式");color:Theme.muted}
            CompactComboBox {highPriorityMenu:true;objectName:"brushWriteBlend";visible:!PaintClient.moveTool && !PaintClient.eraser;implicitWidth:126;Layout.preferredWidth:126;model:[Theme.t("正常"),Theme.t("溶解"),Theme.t("变暗"),Theme.t("正片叠底"),Theme.t("颜色加深"),Theme.t("线性加深"),Theme.t("深色"),Theme.t("变亮"),Theme.t("滤色"),Theme.t("颜色减淡"),Theme.t("线性减淡（添加）"),Theme.t("浅色"),Theme.t("叠加"),Theme.t("柔光"),Theme.t("强光"),Theme.t("亮光"),Theme.t("线性光"),Theme.t("点光"),Theme.t("实色混合"),Theme.t("差值"),Theme.t("排除"),Theme.t("减去"),Theme.t("划分"),Theme.t("色相"),Theme.t("饱和度"),Theme.t("颜色"),Theme.t("明度")];currentIndex:PaintClient.brushWriteBlend;onActivated:PaintClient.brushWriteBlend=currentIndex;tooltip:Theme.t("笔触颜色直接按此模式与目标层像素混合；不改变图层模式。")}
            CompactCheckBox {
                objectName: "moveAutoSelect"
                visible: PaintClient.moveTool
                text: Theme.english ? "Auto-select" : "自动选择"
                checked: PaintClient.moveAutoSelect
                onToggled: PaintClient.moveAutoSelect = checked
            }
            Label {visible:!PaintClient.moveTool; id:valueCaption; text: Theme.t("大小"); color: Theme.muted }
            CompactSpinBox {visible:!PaintClient.moveTool; scrubLabel: valueCaption; objectName: "brushRadius"; from: 1; to: PaintClient.brushLibrary.maxDiameter; value: Math.round(PaintClient.brushRadius*2); editable: true; implicitWidth: 76; implicitHeight: 20; onValueModified: PaintClient.brushRadius=value/2 }
            Label {visible:!PaintClient.moveTool;  text: "px"; color: Theme.muted }
            Label {id: opacityCaption;  visible:!PaintClient.moveTool;text: Theme.t("不透明度"); color: Theme.muted }
            LayerPercent {
                objectName:"brushToolbarOpacity"; visible:!PaintClient.moveTool
                scrubLabel: opacityCaption; Layout.preferredWidth:66
                fraction: PaintClient.brushLibrary.opacity
                onCommitted: amount => PaintClient.brushLibrary.opacity=amount
                tooltip:Theme.t("当前笔刷的整笔不透明度上限；重复覆盖不会超过此上限。")
            }
            IconButton {objectName:"brushToolbarPressureOpacity";visible:!PaintClient.moveTool;glyph:"pressure";checkable:true;implicitWidth:24;implicitHeight:24;padding:3;checked:PaintClient.brushLibrary.pressureOpacity;onToggled:PaintClient.brushLibrary.pressureOpacity=checked;tooltip:Theme.t("使用数位笔压力控制局部整笔不透明度上限；关闭时保留压力曲线。")}
            Label {id: flowCaption; visible:!PaintClient.moveTool;text:Theme.t("流量");color:Theme.muted}
            LayerPercent {
                objectName:"brushToolbarFlow"; visible:!PaintClient.moveTool
                scrubLabel: flowCaption; Layout.preferredWidth:66
                fraction: PaintClient.brushLibrary.flow
                onCommitted: amount => PaintClient.brushLibrary.flow=amount
                tooltip:Theme.t("当前笔刷每个印章的流量，控制颜色或擦除累积到整笔上限的速度。")
            }
            IconButton {objectName:"brushToolbarPressureFlow";visible:!PaintClient.moveTool;glyph:"pressure";checkable:true;implicitWidth:24;implicitHeight:24;padding:3;checked:PaintClient.brushLibrary.pressureFlow;onToggled:PaintClient.brushLibrary.pressureFlow=checked;tooltip:Theme.t("使用数位笔压力控制绘画或擦除流量；关闭时保留压力曲线。")}
            Item { Layout.fillWidth: true }
        }
        CanvasResizeOptionsBar {visible:root.canvasAdjusting;anchors.fill:parent;anchors.leftMargin:8;anchors.rightMargin:8;editor:root.canvasResizeTarget?root.canvasResizeTarget.canvasResizeOverlay:null}
        TransformOptionsBar {visible:PaintClient.transformUiVisible;anchors.fill:parent;anchors.leftMargin:8;anchors.rightMargin:8;controller:PaintClient}
        SelectionOptionsBar {
            visible:!root.canvasAdjusting && !PaintClient.liquifyActive && !PaintClient.transformUiVisible && PaintClient.selectionTool>0 && PaintClient.selectionTool<5
            anchors.fill:parent;anchors.leftMargin:12;anchors.rightMargin:12
            client:PaintClient
        }
        BucketOptionsBar {
            visible:!root.canvasAdjusting && !PaintClient.liquifyActive && !PaintClient.transformUiVisible && PaintClient.bucketTool
            anchors.fill:parent;anchors.leftMargin:8;anchors.rightMargin:8
            client:PaintClient
        }
        WandOptionsBar {
            visible:!root.canvasAdjusting && !PaintClient.liquifyActive && !PaintClient.transformUiVisible && PaintClient.selectionTool===5
            anchors.fill:parent;anchors.leftMargin:8;anchors.rightMargin:8
            client:PaintClient
        }
        SmudgeOptionsBar {
            visible:!root.canvasAdjusting && !PaintClient.liquifyActive && !PaintClient.transformUiVisible && PaintClient.smudgeTool
            anchors.fill:parent;anchors.leftMargin:8;anchors.rightMargin:8
            client:PaintClient
        }
        RowLayout {
            visible:!root.canvasAdjusting && !PaintClient.liquifyActive && !PaintClient.transformUiVisible && PaintClient.eyedropperTool
            anchors.fill:parent;anchors.leftMargin:12;anchors.rightMargin:12;spacing:8
            Icon {name:"eyedropper";Layout.preferredWidth:17;Layout.preferredHeight:17}
            Label {text:Theme.t("吸色");color:Theme.text}
            Label {text:Theme.t("按下并拖动采样合成颜色");color:Theme.muted}
            CompactCheckBox {
                objectName:"showSamplingRing";text:Theme.t("显示取色环");checked:PaintClient.samplingRingEnabled
                onToggled:PaintClient.samplingRingEnabled=checked
                tooltip:Theme.t("按下取色时，上半环显示当前取样色，下半环显示取色前的前景色。")
            }
            Item {Layout.fillWidth:true}
        }
        Rectangle { anchors.bottom: parent.bottom; height: 1; width: parent.width; color: Theme.panelBar }
    }
    WelcomeScreen {
        objectName:"welcomeScreen"
        anchors.fill:parent;visible:!root.workspaceVisible
        manager:documents
        onRecentRequested: url => { root.pendingOpen=url; root.requestAction("open") }
        ready:root.startupReady
        stage:!root.startupClient || !root.startupClient.brushLibraryReady?Theme.t("正在加载笔刷与偏好设置…"):!root.startupClient.ready?Theme.t("正在初始化绘画引擎…"):Theme.t("正在准备笔刷资源…")
        error:root.startupReady ? "" : (root.fileNotice.length?root.fileNotice:PaintClient.lastError)
        onNewCanvasRequested:newDialog.open()
        onOpenRequested:openDialog.open()
    }
    ColumnLayout {
        objectName:"editorWorkspace"
        visible:root.workspaceVisible
        anchors.fill: parent; spacing: 0
        RowLayout {
            Layout.fillWidth: true; Layout.fillHeight: true; spacing: 0
            DockWorkspace {objectName:"mainDockWorkspace";canvasOnly:root.blurring;Layout.fillWidth:true;Layout.fillHeight:true;canvasPane:mainDocumentArea;canvasView:canvas}
        }
        WorkspaceStatusBar {
            Layout.fillWidth:true
            client:PaintClient;canvasView:root.canvas;hasDocument:documents.activeId.length>0
            cornerRadius:root.cornerRadius
        }
    }
    Shortcut {context:Qt.ApplicationShortcut;sequence: ShortcutSettings.bindings.copy;enabled: !root.canvasAdjusting && root.workspaceVisible && (PaintClient.layerShortcutsAllowed);onActivated:PaintClient.copySelectedLayers()}
    Shortcut {context:Qt.ApplicationShortcut;sequence: ShortcutSettings.bindings.cut;enabled: !root.canvasAdjusting && root.workspaceVisible && (PaintClient.layerShortcutsAllowed);onActivated:PaintClient.cutSelectedLayers()}
    Shortcut {
        context:Qt.ApplicationShortcut
        sequence:ShortcutSettings.bindings.paste
        enabled:root.canReceiveImage && !PaintClient.textInputFocused &&
            ((root.workspaceVisible && PaintClient.layerShortcutsAllowed && PaintClient.canPasteLayers) || PaintClient.clipboardHasImage)
        onActivated:{
            if(root.workspaceVisible && PaintClient.canPasteLayers)PaintClient.pasteLayers()
            else if(documents.pasteImage(!root.workspaceVisible))root.browsingHome=false
            else root.reportFileNotice(Theme.t("无法粘贴图片"))
        }
    }
    Shortcut {context:Qt.ApplicationShortcut;sequence: ShortcutSettings.bindings.delete;enabled: !root.blurring &&  !root.canvasAdjusting && root.workspaceVisible && (PaintClient.layerShortcutsAllowed);onActivated:PaintClient.deleteSelectionOrLayers()}
    Shortcut {context:Qt.ApplicationShortcut;sequence: ShortcutSettings.bindings.duplicate;enabled: !root.canvasAdjusting && root.workspaceVisible && (PaintClient.layerShortcutsAllowed);onActivated:PaintClient.duplicateSelectedLayers()}
    Shortcut {context:Qt.ApplicationShortcut;sequence: ShortcutSettings.bindings.merge;enabled: !root.canvasAdjusting && root.workspaceVisible && (PaintClient.layerShortcutsAllowed && PaintClient.canMergeLayers);onActivated:PaintClient.mergeSelectedLayers()}
    Shortcut {context:Qt.ApplicationShortcut;sequence: ShortcutSettings.bindings.group;enabled: !root.canvasAdjusting && root.workspaceVisible && (PaintClient.layerShortcutsAllowed);onActivated:PaintClient.groupSelectedLayers(Theme.t("组"))}
    Shortcut { context:Qt.ApplicationShortcut; sequence: "Esc"; enabled: !root.canvasAdjusting && root.workspaceVisible && (PaintClient.drawing); onActivated: PaintClient.cancelStroke() }
    Shortcut { context:Qt.ApplicationShortcut; sequence: ShortcutSettings.bindings.clip; enabled: !root.canvasAdjusting && root.workspaceVisible && (!PaintClient.liquifyActive && !PaintClient.transformActive && PaintClient.ready && !PaintClient.drawing && !PaintClient.layerEditBusy && !PaintClient.fileBusy); onActivated: PaintClient.toggleActiveClipping() }
    Connections {
        target:PaintClient
        function onGroupDeletionRequested() {groupDeleteDialog.owner=PaintClient;groupDeleteDialog.open()}
    }
    Dialog {
        id:groupDeleteDialog;objectName:"groupDeleteDialog"
        property var owner:null
        title: Theme.t("删除图层组？")
        modal: true; focus: true; anchors.centerIn: parent; width: 354
        padding: 18; spacing: 0
        header: null
        Overlay.modal: Rectangle { color: "#38000000" }
        background: Rectangle { color: Theme.surface; radius: 9; border.color: Theme.controlEdge }
        onOpened: cancelGroupDelete.forceActiveFocus()
        onClosed:{if(owner)owner.confirmSelectedLayerRemoval(0);owner=null}
        contentItem: ColumnLayout {
            spacing: 10
            RowLayout {
                spacing: 10
                Rectangle {
                    implicitWidth: 32; implicitHeight: 32; radius: 6; color: Theme.hover
                    Icon { anchors.centerIn: parent; name: "folder"; width: 19; height: 19; color: Theme.strongText }
                }
                Label {
                    text: groupDeleteDialog.title; color: Theme.strongText
                    font: Theme.dialogTitleFont
                }
            }
            Label {
                Layout.fillWidth: true
                text: Theme.t("保留图层：仅移除组及其属性和蒙版。\n整组删除：同时删除组内的所有图层。")
                font.pixelSize: 11; color: Theme.muted; wrapMode: Text.Wrap; lineHeight: 1.25
            }
            Rectangle { Layout.fillWidth: true; Layout.topMargin: 3; Layout.bottomMargin: 2; implicitHeight: 1; color: Theme.menuRule }
            RowLayout {
                Layout.fillWidth: true; spacing: 8
                SettingsButton {
                    id: deleteEntireGroup
                    objectName: "deleteGroupSubtree"; text: Theme.t("整组删除"); flatAction: true
                    contentItem: Text {
                        text: deleteEntireGroup.text; font: deleteEntireGroup.font
                        color: deleteEntireGroup.hovered ? "#ffb1aa" : "#e99791"
                        horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter
                    }
                    onClicked: { groupDeleteDialog.owner.confirmSelectedLayerRemoval(2); groupDeleteDialog.close() }
                }
                Item { Layout.fillWidth: true }
                SettingsButton {
                    id: cancelGroupDelete
                    objectName: "deleteGroupCancel"; text: Theme.t("取消"); Layout.preferredWidth: 66
                    onClicked: groupDeleteDialog.close()
                }
                SettingsButton {
                    objectName: "deleteGroupKeepChildren"; text: Theme.t("保留图层"); primary: true; Layout.preferredWidth: 84
                    onClicked: { groupDeleteDialog.owner.confirmSelectedLayerRemoval(1); groupDeleteDialog.close() }
                }
            }
        }
    }
    NewCanvasDialog {
        id: newDialog
        transientParent: root
        objectName: "newDocumentDialog"
        manager: documents
        onCreateRequested: root.requestAction("new")
    }
    component LiveHeading: RowLayout {
        id:heading
        readonly property vector2d offset: titleDrag.persistentTranslation
        DragHandler {
            id: titleDrag
            target: null
            cursorShape: active ? Qt.ClosedHandCursor : Qt.OpenHandCursor
        }
        required property string title
        required property string glyph
        property string subtitle:""
        Layout.fillWidth:true;spacing:10
        Rectangle {
            implicitWidth:34;implicitHeight:34;radius:7;color:"#16ffffff"
            Icon {anchors.centerIn:parent;width:19;height:19;name:heading.glyph;color:Theme.strongText}
        }
        ColumnLayout {
            Layout.fillWidth:true;spacing:2
            Label {text:heading.title;font:Theme.dialogTitleFont;color:Theme.strongText}
            Label {Layout.fillWidth:true;visible:text.length>0;text:heading.subtitle;textFormat:Text.PlainText;elide:Text.ElideMiddle;color:Theme.muted}
        }
    }
    Popup {
        id:liveCreate
        x: Math.max(0, Math.min(parent.width-width, Math.round((parent.width-width)/2+createHeading.offset.x)))
        y: Math.max(0, Math.min(parent.height-height, Math.round((parent.height-height)/2+createHeading.offset.y)))
        modal:false;dim:false;focus:true;width:392;padding:18
        closePolicy:Popup.CloseOnEscape
        onAboutToShow:liveManage.close()
        background:Rectangle {radius:9;color:Theme.surface;border.color:Theme.controlEdge}
        contentItem:ColumnLayout {
            spacing:14
            LiveHeading { id:createHeading; title:Theme.t("创建直播窗口"); glyph:"plus"; subtitle:PaintClient.documentName }
            RowLayout {
                Label {text:Theme.t("输出比例");color:Theme.text}
                TextField {
                    id:ratioField;text:"25";Layout.preferredWidth:64;Layout.preferredHeight:30
                    validator:IntValidator {bottom:1;top:100}
                    horizontalAlignment:Text.AlignHCenter;selectByMouse:true;color:Theme.strongText
                    background:Rectangle {radius:4;color:Theme.field;border.color:ratioField.activeFocus?Theme.primaryButton:Theme.controlEdge}
                }
                Label {text:"%";color:Theme.text}
                Item {Layout.fillWidth:true}
                Label {
                    readonly property real factor:Number(ratioField.text)/100
                    text:ratioField.acceptableInput?Math.max(1,Math.round(PaintClient.documentWidth*factor))+" × "+Math.max(1,Math.round(PaintClient.documentHeight*factor))+" px":"1 – 100%"
                    color:Theme.muted
                }
            }
            RowLayout {
                Label {text:Theme.t("帧率上限");color:Theme.text}
                TextField {
                    id:fpsField;text:"60";Layout.preferredWidth:64;Layout.preferredHeight:30
                    validator:IntValidator {bottom:1;top:1000}
                    horizontalAlignment:Text.AlignHCenter;selectByMouse:true;color:Theme.strongText
                    background:Rectangle {radius:4;color:Theme.field;border.color:fpsField.activeFocus?Theme.primaryButton:Theme.controlEdge}
                }
                Label {text:"FPS";color:Theme.muted}
                Item {Layout.fillWidth:true}
            }
            RowLayout {
                SettingsButton {text:Theme.t("全图");primary:liveCreate.nav;Layout.fillWidth:true;onClicked:liveCreate.nav=true}
                SettingsButton {text:Theme.t("跟随主画面");primary:!liveCreate.nav;Layout.fillWidth:true;onClicked:liveCreate.nav=false}
            }
            RowLayout {
                Layout.fillWidth:true;Layout.preferredHeight:24
                CompactCheckBox {id:liveNavigator;objectName:"liveNavigator";visible:liveCreate.nav;text:Theme.t("导航器");checked:true}
                Label {text:liveCreate.nav?Theme.t("用红框标出主画布当前视野"):Theme.t("随画布缩放和平移，自动补足画面边缘");color:Theme.muted}
            }
            Label {Layout.fillWidth:true;text:Theme.t("请以游戏模式捕获 drawVerseLive");font.pixelSize:11;color:Theme.muted}
            Rectangle {Layout.fillWidth:true;height:1;color:Theme.controlEdge}
            RowLayout {
                Item {Layout.fillWidth:true}
                SettingsButton {text:Theme.t("取消");onClicked:liveCreate.close()}
                SettingsButton {text:Theme.t("创建");primary:true;enabled:ratioField.acceptableInput && fpsField.acceptableInput && root.workspaceVisible
                    onClicked:if(documents.startLive(root.paneFor(documents.activeId).canvasView,Number(ratioField.text),liveCreate.nav,Number(fpsField.text),liveNavigator.checked))liveCreate.close()}
            }
        }
        property bool nav:true
    }
    Popup {
        id:liveManage
        x: Math.max(0, Math.min(parent.width-width, Math.round((parent.width-width)/2+manageHeading.offset.x)))
        y: Math.max(0, Math.min(parent.height-height, Math.round((parent.height-height)/2+manageHeading.offset.y)))
        modal:false;dim:false;focus:true;width:492;padding:18
        closePolicy:Popup.CloseOnEscape
        onAboutToShow:liveCreate.close()
        background:Rectangle {radius:9;color:Theme.surface;border.color:Theme.controlEdge}
        contentItem:ColumnLayout {
            spacing:14
            LiveHeading { id:manageHeading; title:Theme.t("管理直播窗口"); glyph:"settings" }
            Label {visible:!outputList.count;text:Theme.t("暂无直播窗口");color:Theme.muted}
            ListView {
                id:outputList;model:documents.liveOutputs;clip:true
                Layout.fillWidth:true;Layout.preferredHeight:Math.min(320,count*44)
                ScrollBar.vertical:ScrollBar {}
                delegate:RowLayout {
                    required property var modelData
                    width:outputList.width-10;height:44
                    ColumnLayout {
                        Layout.fillWidth:true
                        Label {Layout.fillWidth:true;elide:Text.ElideMiddle;textFormat:Text.PlainText;text:modelData.name;color:Theme.strongText}
                        Label {text:modelData.percent+"%   ·   PID "+modelData.pid;color:Theme.muted}
                    }
                    TextField {
                        id:rate;Layout.preferredWidth:54;Layout.preferredHeight:28
                        text:String(modelData.fps);color:Theme.strongText;selectByMouse:true
                        horizontalAlignment:Text.AlignHCenter
                        validator:IntValidator {bottom:1;top:1000}
                        background:Rectangle {radius:4;color:Theme.field;border.color:rate.activeFocus?Theme.primaryButton:Theme.controlEdge}
                        onEditingFinished:if(modelData && acceptableInput && Number(text)!==modelData.fps)documents.setLiveFps(modelData.id,Number(text))
                    }
                    Label {text:"FPS";color:Theme.muted}
                    SettingsButton {enabled:!modelData.stopping;text:modelData.overview?Theme.t("全图"):Theme.t("跟随主画面");onClicked:documents.setLiveOverview(modelData.id,!modelData.overview)}
                    SettingsButton {text:Theme.t("停止");enabled:!modelData.stopping;onClicked:documents.stopLive(modelData.id)}
                }
            }
            Rectangle {Layout.fillWidth:true;height:1;color:Theme.controlEdge}
            SettingsButton {Layout.alignment:Qt.AlignRight;text:Theme.t("关闭");primary:true;onClicked:liveManage.close()}
        }
    }
    Dialog {
        id:layoutDialog
        objectName:"layoutSettings"
        anchors.centerIn:parent; modal:true; width:390;padding:20
        property bool saving:false
        property string original:""
        property bool confirming:false
        function begin(save){
            saving=save
            original=save?"":(Workspace.layoutNames[0] || "")
            open()
            selectName(original)
        }
        function selectName(name){
            original=name;confirming=false;layoutName.text=name;layoutError.text=""
            if(saving || name){layoutName.forceActiveFocus();layoutName.selectAll()}
        }
        function submit(){
            if(!Workspace.editLayout(original,layoutName.text,confirming)){
                layoutError.text=Theme.t("操作失败，请检查名称是否重复或为保留名称。")
                return
            }
            if(saving){Workspace.saveLayout();close();return}
            selectName(confirming?(Workspace.layoutNames[0] || ""):layoutName.text.trim())
        }
        background:Rectangle {radius:9;color:Theme.surface;border.color:Theme.controlEdge}
        contentItem:ColumnLayout {
            spacing:14
            RowLayout {
                spacing:10
                Rectangle {
                    implicitWidth:32;implicitHeight:32;radius:6;color:Theme.hover
                    Icon {anchors.centerIn:parent;name:layoutDialog.saving?"saveFile":"layoutGrid";width:19;height:19;color:Theme.strongText}
                }
                Label {text:layoutDialog.saving?Theme.t("保存当前布局"):Theme.t("自定义布局设置");font:Theme.dialogTitleFont;color:Theme.strongText}
            }
            ListView {
                visible:!layoutDialog.saving && count>0
                Layout.fillWidth:true;Layout.preferredHeight:Math.min(168,count*32)
                clip:true;model:Workspace.layoutNames
                ScrollBar.vertical:ScrollBar {}
                delegate:ItemDelegate {
                    required property string modelData
                    width:ListView.view.width;height:32
                    background:Rectangle {radius:4;color:layoutDialog.original===modelData?Theme.selected:parent.hovered?Theme.hover:Theme.field}
                    contentItem:Label {text:modelData;textFormat:Text.PlainText;color:Theme.strongText;elide:Text.ElideMiddle}
                    onClicked:layoutDialog.selectName(modelData)
                }
            }
            Label {visible:!layoutDialog.saving && !layoutDialog.original;text:Theme.t("还没有保存的布局");color:Theme.muted}
            TextField {
                id:layoutName;Layout.fillWidth:true;Layout.preferredHeight:32
                visible:!layoutDialog.confirming && (layoutDialog.saving || !!layoutDialog.original)
                placeholderText:Theme.t("布局名称");maximumLength:48;selectByMouse:true;color:Theme.strongText
                background:Rectangle {radius:4;color:Theme.field;border.color:layoutName.activeFocus?Theme.primaryButton:Theme.controlEdge}
                onAccepted:if(layoutSubmit.enabled)layoutDialog.submit()
            }
            Label {visible:layoutDialog.confirming;Layout.fillWidth:true;elide:Text.ElideMiddle;textFormat:Text.PlainText;text:Theme.t("删除布局「")+layoutDialog.original+"」？";color:Theme.strongText}
            Label {id:layoutError;visible:!!text;color:"#ff9898";font.pixelSize:11}
            RowLayout {
                Layout.fillWidth:true
                SettingsButton {visible:!layoutDialog.saving && !!layoutDialog.original && !layoutDialog.confirming;flatAction:true;text:Theme.t("删除");onClicked:{layoutError.text="";layoutDialog.confirming=true}}
                Item {Layout.fillWidth:true}
                SettingsButton {text:layoutDialog.confirming || layoutDialog.saving?Theme.t("取消"):Theme.t("关闭");onClicked:if(layoutDialog.confirming)layoutDialog.confirming=false;else layoutDialog.close()}
                SettingsButton {
                    id:layoutSubmit;primary:true;visible:layoutDialog.saving || !!layoutDialog.original
                    text:layoutDialog.confirming?Theme.t("确认删除"):layoutDialog.saving?Theme.t("保存"):Theme.t("重命名")
                    enabled:layoutDialog.confirming || (!!layoutName.text.trim() && layoutName.text.trim()!==layoutDialog.original)
                    onClicked:layoutDialog.submit()
                }
            }
        }
    }
    Timer {
        interval: 350
        running: root.startupReady && !root.createInitialDocument && !recoveryDialog.checked
        onTriggered: {
            recoveryDialog.checked = true
            recoveryDialog.copies = documents.recoveryCopies()
            if (recoveryDialog.copies.length) recoveryDialog.open()
        }
    }
    Dialog {
        id: recoveryDialog
        objectName: "recoveryDialog"
        property bool checked: false
        property bool deleting: false
        property var copies: []
        property int current: 0
        readonly property var entry: copies[current] || ({})
        function advance() {
            deleting = false
            if (current + 1 < copies.length) ++current
            else close()
        }
        modal: true; focus: true; anchors.centerIn: parent
        width: Math.min(450, root.width - 24); padding: 20
        closePolicy: Popup.CloseOnEscape
        header: null
        Overlay.modal: Rectangle { color: "#38000000" }
        background: Rectangle { color: Theme.surface; radius: 9; border.color: Theme.controlEdge }
        contentItem: ColumnLayout {
            spacing: 12
            RowLayout {
                Rectangle {
                    implicitWidth: 34; implicitHeight: 34; radius: 6; color: Theme.hover
                    Icon { anchors.centerIn: parent; name: "saveFile"; width: 20; height: 20; color: Theme.strongText }
                }
                Label { text: Theme.t("恢复未保存的画布"); font: Theme.dialogTitleFont; color: Theme.strongText; Layout.fillWidth: true }
                Label { text: (recoveryDialog.current + 1) + " / " + recoveryDialog.copies.length; color: Theme.text }
            }
            Label { text: recoveryDialog.entry.name || ""; textFormat: Text.PlainText; color: Theme.strongText; elide: Text.ElideMiddle; Layout.fillWidth: true }
            Label { text: recoveryDialog.entry.time || ""; color: Theme.text }
            Label { text: recoveryDialog.deleting ? Theme.t("永久删除这个恢复副本？此操作无法撤销。") : Theme.t("恢复后将打开独立副本，保存时可选择新位置。"); color: Theme.text; wrapMode: Text.Wrap; Layout.fillWidth: true }
            Rectangle { Layout.fillWidth: true; height: 1; color: Theme.controlEdge }
            RowLayout {
                Layout.fillWidth: true
                SettingsButton { text: recoveryDialog.deleting ? Theme.t("取消") : Theme.t("删除副本"); onClicked: recoveryDialog.deleting = !recoveryDialog.deleting }
                SettingsButton { visible: recoveryDialog.deleting; text: Theme.t("确认删除"); onClicked: {
                    if (!documents.resolveRecovery(recoveryDialog.entry.key, false))
                        root.reportFileNotice(Theme.t("无法删除恢复副本"))
                    recoveryDialog.advance()
                } }
                SettingsButton { visible: !recoveryDialog.deleting; text: Theme.t("稍后处理"); onClicked: recoveryDialog.advance() }
                Item { Layout.fillWidth: true }
                SettingsButton { objectName: "recoverCopy"; visible: !recoveryDialog.deleting; text: Theme.t("恢复副本"); primary: true; onClicked: {
                    if (!documents.resolveRecovery(recoveryDialog.entry.key, true))
                        root.reportFileNotice(Theme.t("无法打开恢复副本"))
                    recoveryDialog.advance()
                } }
            }
        }
    }
    Dialog {
        id: closeDialog;objectName:"unsavedDocumentDialog"
        title: Theme.t("保存更改？")
        modal: true; focus: true; anchors.centerIn: parent; width: 354
        padding: 18; spacing: 0
        closePolicy: Popup.CloseOnEscape
        Overlay.modal: Rectangle { color: "#38000000" }
        background: Rectangle { color: Theme.surface; radius: 9; border.color: Theme.controlEdge }
        header: null
        onAccepted: { root.savingBeforeAction=true; root.saveCurrent() }
        onDiscarded: root.executePending()
        onRejected: { root.pendingAction=""; root.savingBeforeAction=false;root.exiting=false }
        onOpened: saveChangesButton.forceActiveFocus()
        contentItem: ColumnLayout {
            spacing: 8
            RowLayout {
                Layout.fillWidth: true; spacing: 10
                Rectangle {
                    implicitWidth: 32; implicitHeight: 32; radius: 6; color: Theme.hover
                    Icon { anchors.centerIn: parent; name: "saveFile"; width: 19; height: 19; color: Theme.strongText }
                }
                ColumnLayout {
                    Layout.fillWidth: true; spacing: 2
                    Label { text: closeDialog.title; font: Theme.dialogTitleFont; color: Theme.strongText }
                    Label {
                        Layout.fillWidth: true; Layout.minimumWidth: 0
                        text: PaintClient.documentName || Theme.t("未命名绘画")
                        textFormat: Text.PlainText; elide: Text.ElideMiddle
                        font.pixelSize: 10; color: Theme.text
                    }
                }
            }
            Label {
                Layout.fillWidth: true; Layout.topMargin: 3
                text: Theme.t("关闭后，未保存的更改将丢失。")
                font.pixelSize: 10; color: Theme.muted; wrapMode: Text.Wrap
            }
            Rectangle { Layout.fillWidth: true; Layout.topMargin: 6; Layout.bottomMargin: 4; implicitHeight: 1; color: Theme.menuRule }
            RowLayout {
                Layout.fillWidth: true; spacing: 8
                SettingsButton {
                    text: Theme.t("不保存"); flatAction: true
                    onClicked: { closeDialog.close(); closeDialog.discarded() }
                }
                Item { Layout.fillWidth: true }
                SettingsButton { text: Theme.t("取消"); Layout.preferredWidth: 66; onClicked: closeDialog.reject() }
                SettingsButton {
                    id: saveChangesButton
                    text: Theme.t("保存"); primary: true; Layout.preferredWidth: 66
                    onClicked: closeDialog.accept()
                    Keys.onReturnPressed: closeDialog.accept()
                    Keys.onEnterPressed: closeDialog.accept()
                }
            }
        }
    }
    Dialog {
        id: busyCloseDialog;objectName:"busyDocumentDialog"
        title: Theme.t("文件操作尚未完成")
        modal: true; focus: true; anchors.centerIn: parent; width: 354
        padding: 18; spacing: 0; header: null
        closePolicy: Popup.CloseOnEscape
        Overlay.modal: Rectangle { color: "#38000000" }
        background: Rectangle { color: Theme.surface; radius: 9; border.color: Theme.controlEdge }
        onOpened: keepWaiting.forceActiveFocus()
        onDiscarded: root.executePending()
        onRejected: {root.pendingAction="";root.exiting=false}
        contentItem: ColumnLayout {
            spacing: 8
            RowLayout {
                spacing: 10
                Rectangle {
                    implicitWidth: 32; implicitHeight: 32; radius: 6; color: Theme.hover
                    Icon { anchors.centerIn: parent; name: "warning"; width: 19; height: 19; color: Theme.strongText }
                }
                ColumnLayout {
                    spacing: 2
                    Label { text: busyCloseDialog.title; font: Theme.dialogTitleFont; color: Theme.strongText }
                    Label {
                        Layout.fillWidth: true; Layout.minimumWidth: 0
                        text: PaintClient.documentName || Theme.t("未命名绘画")
                        textFormat: Text.PlainText; elide: Text.ElideMiddle
                        font.pixelSize: 10; color: Theme.text
                    }
                }
            }
            Label {
                Layout.fillWidth: true; Layout.topMargin: 3
                text: Theme.t("现在关闭会中止文件操作，未保存的更改将丢失。")
                font.pixelSize: 11; color: Theme.muted; wrapMode: Text.Wrap
            }
            Rectangle { Layout.fillWidth: true; Layout.topMargin: 6; Layout.bottomMargin: 4; implicitHeight: 1; color: Theme.menuRule }
            RowLayout {
                SettingsButton {
                    text: Theme.t("仍然关闭"); flatAction: true
                    onClicked: { busyCloseDialog.close(); busyCloseDialog.discarded() }
                }
                Item { Layout.fillWidth: true }
                SettingsButton {
                    id: keepWaiting
                    text: Theme.t("继续等待"); primary: true
                    onClicked: busyCloseDialog.reject()
                    Keys.onReturnPressed: busyCloseDialog.reject()
                    Keys.onEnterPressed: busyCloseDialog.reject()
                }
            }
        }
    }
    FileDialogs.FileDialog {id:placeDialog;title:Theme.t("置入图片");nameFilters:[Theme.t("图片 (*.png *.jpg *.jpeg *.webp)")];onAccepted:PaintClient.placeImage(selectedFile)}
    FileDialogs.FileDialog {
        id: openDialog; objectName:"openDocumentDialog"; title: Theme.t("打开绘画或图片")
        nameFilters: [Theme.t("绘画与图片 (*.dvs *.ora *.psd *.png *.jpg *.jpeg *.webp)")]
        onAccepted: { root.pendingOpen=selectedFile; Qt.callLater(()=>root.requestAction("open")) }
    }
    FileDialogs.FileDialog {
        id: saveDialog; title: Theme.t("保存工程文件")
        fileMode: FileDialogs.FileDialog.SaveFile; defaultSuffix: selectedNameFilter.index === 1 ? "psd" : "dvs"
        nameFilters: [Theme.t("DVS 工程文件 (*.dvs)"), Theme.t("PSD 工程文件 (*.psd)")]
        onAccepted: { if (!PaintClient.saveDocument(selectedFile)) {root.savingBeforeAction=false;root.pendingAction="";root.exiting=false} }
        onRejected: { root.savingBeforeAction=false; root.pendingAction="";root.exiting=false }
    }
    FileDialogs.FileDialog {
        id: exportDialog
        property int outputFormat: 1
        property int quality: 95
        function choose(format, value) {
            selectedFile = ""
            outputFormat = format
            quality = value
            open()
        }
        title: outputFormat === 7 ? Theme.t("导出为 PSD 工程文件") : outputFormat === 5 ? Theme.t("导出为 DVS 工程文件") : outputFormat === 2 ? Theme.t("导出为 JPG") : Theme.t("导出为 PNG")
        fileMode: FileDialogs.FileDialog.SaveFile
        defaultSuffix: outputFormat === 7 ? "psd" : outputFormat === 5 ? "dvs" : outputFormat === 2 ? "jpg" : "png"
        nameFilters: outputFormat === 7 ? ["PSD (*.psd)"] : outputFormat === 5 ? [Theme.t("DVS 工程文件 (*.dvs)")] : outputFormat === 2 ? ["JPG (*.jpg *.jpeg)"] : ["PNG (*.png)"]
        onAccepted: PaintClient.exportDocument(selectedFile, outputFormat, quality)
    }
    SettingsDialog {
        id: jpegSettings
        transientParent: root
        title: Theme.t("导出为 JPG")
        preferredWidth: 364
        preferredHeight: 212
        onPresented: estimateTimer.restart()
        onDismissed: estimateTimer.stop()
        Timer {
            id: estimateTimer
            interval: 90
            onTriggered: jpegSize.text = Theme.t("预估大小  ") + PaintClient.jpegEstimate(Math.round(jpegQuality.value))
        }
        ColumnLayout {
            anchors.fill: parent
            anchors.margins: 20
            anchors.topMargin: 50
            spacing: 6
            RowLayout {
                Label { text: Theme.t("图像质量"); color: Theme.text }
                Item { Layout.fillWidth: true }
                Label { text: Math.round(jpegQuality.value) + "%"; color: Theme.strongText }
            }
            CompactSlider {
                id: jpegQuality
                Layout.fillWidth: true
                from: 1; to: 100; stepSize: 1; value: 95
                snapMode: Slider.SnapAlways
                onMoved: estimateTimer.restart()
            }
            Label { id: jpegSize; color: Theme.text }
            Label { text: PaintClient.documentWidth + " × " + PaintClient.documentHeight + Theme.t(" px    透明区域将填充为白色"); color: Theme.muted }
            Item { Layout.fillHeight: true }
            Rectangle { Layout.fillWidth: true; height: 1; color: Theme.controlEdge }
            RowLayout {
                Layout.topMargin: 6
                spacing: 8
                Item { Layout.fillWidth: true }
                SettingsButton { text: Theme.t("取消"); Layout.preferredWidth: 72; onClicked: jpegSettings.close() }
                SettingsButton {
                    text: Theme.t("导出"); primary: true; Layout.preferredWidth: 72
                    onClicked: {
                        jpegSettings.close()
                        Qt.callLater(() => exportDialog.choose(2, Math.round(jpegQuality.value)))
                    }
                }
            }
        }
    }
    Connections {
        target: PaintClient
        function onFileSaved(message) {notification.show(message,0)}
        function onErrorChanged() { root.showWarning(PaintClient.lastError) }
        function onFileFinished(success) {
            root.reportFileNotice(success || PaintClient.lastError.length ? "" : Theme.t("文件操作未完成"))
            if (root.savingBeforeAction) {
                root.savingBeforeAction=false
                if (success && !PaintClient.modified) root.executePending()
                else {
                    root.pendingAction="";root.exiting=false
                    if (success) root.reportFileNotice(Theme.t("保存期间又有修改，请再次保存后继续"))
                }
            }
        }
    }
}

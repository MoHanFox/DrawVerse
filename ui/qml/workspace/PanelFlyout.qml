import QtQuick
import QtQuick.Controls
import QtQuick.Window
import "../theme"
import "../windows"
PanelWindow {
    id:root
    required property var ownerTile
    required property string panelKey
    property var canvasView
    property string selectedPanel:panelKey
    property var groupData:({id:"",panels:[],groups:[],dockHeight:320})
    readonly property var sourceWindow:ownerTile ? ownerTile.Window.window : null
    property real lastSourceY:0
    property bool positioning:false
    property bool restoring:false
    objectName:"panelFlyout:"+groupData.id+":"+panelKey
    // Capturable top-level window: Qt.Tool would set WS_EX_TOOLWINDOW and hide the flyout from OBS.
    // Editable panels must regain native keyboard focus after returning from the canvas.
    flags:Qt.Window|Qt.FramelessWindowHint;visible:false;color:"transparent"
    Rectangle {anchors.fill:parent;color:"transparent";border.color:Theme.line}
    readonly property string panelKind:Workspace.panelDefinition(panelKey).kind
    minimumWidth:Math.max(190,groupData.minimumWidth||190)
    minimumHeight:Math.max(148,groupData.minimumHeight||148)
    width:320
    // Each panel kind opens at the height it needs; the frame itself never pads the body to fill the screen.
    readonly property real idealHeight:panelKind==="brush-settings"?260:panelKind==="brush"?420:panelKind==="navigator"?300:panelKind==="history"?380:360
    height:idealHeight
    function refreshGroup(){
        groupData=Workspace.categoryDefinition(ownerTile.layoutData.id)
        const selectedGroup=Workspace.groupForPanel(selectedPanel)
        if(groupData.groups.indexOf(selectedGroup)>=0)selectedPanel=Workspace.groupDefinition(selectedGroup).active
        ownerTile.updateFlyout(root)
    }
    function remember(){if(visible && !positioning && !restoring && ownerTile)for(const panel of groupData.panels)Workspace.updatePanelView(panel,width,height,Math.round(y-ownerTile.mapToGlobal(0,0).y))}
    // Do not move another HWND synchronously during a move/DPI change. The
    // owner can still have the old screen and a partially updated geometry.
    function queuePosition(){
        if(visible && !positioning)Qt.callLater(followOwner)
    }
    function followOwner(){
        if(!visible || !sourceWindow || !ownerTile || sourceWindow.visibility===Window.Minimized)return
        const delta=sourceWindow.y-lastSourceY
        lastSourceY=sourceWindow.y
        positionSide(y+delta)
    }
    function positionSide(wantedY){
        if(!ownerTile || !sourceWindow || !ownerTile.workspace || positioning)return
        const at=ownerTile.mapToGlobal(0,0),bounds=Workspace.availableScreenGeometry(sourceWindow)
        if(bounds.width<=0 || bounds.height<=0)return
        positioning=true
        const floating=ownerTile.layoutData.location==="floating"
        const area=ownerTile.workspace,areaTop=area.mapToGlobal(0,0).y
        const low=floating?bounds.y:Math.max(areaTop,bounds.y)
        const bottom=floating?bounds.y+bounds.height:Math.min(areaTop+area.height,bounds.y+bounds.height)
        const h=Math.min(height,Math.max(minimumHeight,bottom-low)),w=Math.min(width,bounds.width)
        const left=at.x-w,right=at.x+ownerTile.width
        let targetX=ownerTile.layoutData.location==="left"?right:left
        if(targetX<bounds.x)targetX=right
        if(targetX+w>bounds.x+bounds.width)targetX=left
        targetX=Math.round(Math.max(bounds.x,Math.min(targetX,bounds.x+bounds.width-w)))
        const screenHigh=Math.max(low,bottom-h)
        const navLow=floating?Math.max(low,Math.min(at.y,screenHigh)):low
        const navHigh=floating?Math.max(navLow,Math.min(screenHigh,at.y+ownerTile.height-8)):screenHigh
        const targetY=Math.round(Math.max(navLow,Math.min(wantedY,navHigh)))
        if(sourceWindow.screen && screen!==sourceWindow.screen)screen=sourceWindow.screen
        if(x!==targetX || y!==targetY || width!==w || height!==h)
            root.setGeometry(targetX,targetY,w,h)
        positioning=false;remember()
    }
    readonly property bool workspaceHidden:sourceWindow && ("hasDocuments" in sourceWindow ? !sourceWindow.hasDocuments : ("workspaceHidden" in sourceWindow && sourceWindow.workspaceHidden))
    onWorkspaceHiddenChanged:if(workspaceHidden)close()
    property bool retainedLiquifyVisibility:false
    readonly property bool liquifying:PaintClient.liquifyActive || Workspace.canvasAdjusting ||
        (sourceWindow && ("blurring" in sourceWindow ? sourceWindow.blurring :
                          ("liquifyHidden" in sourceWindow && sourceWindow.liquifyHidden)))
    onLiquifyingChanged:{
        if(liquifying){retainedLiquifyVisibility=visible;if(visible){Workspace.watchPanelFlyout(root,ownerTile,false);hide()}}
        else if(retainedLiquifyVisibility){retainedLiquifyVisibility=false;visible=true;Workspace.watchPanelFlyout(root,ownerTile,true)}
    }
    function showPanel(panel){
        if(liquifying || workspaceHidden || !sourceWindow)return

        selectedPanel=panel;refreshGroup();Workspace.setActive(Workspace.groupForPanel(panel),panel)
        if(!visible){
            restoring=true
            lastSourceY=sourceWindow.y
            const view=Workspace.panelView(panel),bounds=Workspace.availableScreenGeometry(sourceWindow)
            const anchor=view.width?ownerTile.mapToGlobal(0,0).y+view.offset:ownerTile.iconAnchor(panel).y
            if(view.width){width=Math.max(minimumWidth,view.width);height=Math.max(minimumHeight,view.height)}
            else if(ownerTile.layoutData.location==="floating")height=Math.min(height,Math.max(minimumHeight,bounds.y+bounds.height-anchor))
            positionSide(anchor);visible=true
            restoring=false;remember()
        }
        Workspace.watchPanelFlyout(root,ownerTile,true);raise();requestActivate()
    }
    onWidthChanged:queuePosition()
    onHeightChanged:queuePosition()
    onYChanged:remember()
    Connections {
        target:root.sourceWindow
        function onXChanged(){root.queuePosition()}
        function onYChanged(){root.queuePosition()}
        function onScreenChanged(){root.queuePosition()}
        function onVisibilityChanged(){root.queuePosition()}
    }
    Connections {
        target:root.ownerTile
        function onXChanged(){root.queuePosition()}
        function onYChanged(){root.queuePosition()}
    }
    Connections {
        target:Workspace
        function onGroupStateChanged(id){if(root.groupData.groups.indexOf(id)>=0){root.selectedPanel=Workspace.groupDefinition(id).active;root.refreshGroup()}}
        function onGroupsChanged(){
            const data=Workspace.categoryDefinition(root.groupData.id)
            if(!Workspace.groupDefinition(root.groupData.id).icons || data.panels.indexOf(root.panelKey)<0 || data.groups.join("|")!==root.groupData.groups.join("|"))root.close()
            else {root.refreshGroup();if(root.visible)root.positionSide(root.y)}
        }
        function onDragModifiersChanged(){if(Workspace.dragging && Workspace.dragGroups.indexOf(root.groupData.id)>=0)root.close()}
    }
    DockWorkspace {anchors.fill:parent;anchors.margins:1;hostId:"__category:"+root.ownerTile.layoutData.id;canvasPane:root.ownerTile.workspace.canvasPane;canvasView:root.canvasView;flyoutHost:root}
    ResizeFrame {objectName:"panelFlyoutResizeFrame";targetWindow:root}
    onClosing:{remember();Workspace.watchPanelFlyout(root,ownerTile,false);ownerTile.removeFlyout(root);visible=false;Qt.callLater(()=>root.destroy())}
    Component.onDestruction:Workspace.watchPanelFlyout(root,ownerTile,false)
}

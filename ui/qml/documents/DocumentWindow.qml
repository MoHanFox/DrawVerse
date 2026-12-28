import QtQuick
import QtQuick.Controls
import "../controls"
import "../theme"
import "../tools"
import "../windows"
ApplicationWindow {
    id:root
    required property var windowData
    required property var documents
    required property var presentation
    objectName:"documentWindow:"+windowData.id
    visible:true;flags:Qt.Window|Qt.FramelessWindowHint
    // Geometry belongs to the normal window only. Changing the active tab
    // while maximized must not reapply the saved window rectangle.
    minimumWidth:320;minimumHeight:200;color:Theme.strip
    font.pixelSize:10
    property var activeDocument:documents.client(windowData.active)
    readonly property bool multipleDocuments:windowData.documents.length>1
    title:activeDocument?activeDocument.documentName+(activeDocument.modified?" *":""):"DrawVerse"
    property bool initializing:true
    readonly property bool maximized:visibility===Window.Maximized
    function remember(){if(!initializing && visibility===Window.Windowed)documents.updateGeometry(windowData.id,x,y,width,height)}
    function updateLayout(data){
        initializing=true
        windowData=data
        if(visibility===Window.Windowed)setGeometry(data.x,data.y,data.width,data.height)
        initializing=false
        area.refresh()
    }
    function releaseCanvas(){area.releaseCanvas()}
    Component.onCompleted:{
        root.setGeometry(windowData.x,windowData.y,windowData.width,windowData.height)
        initializing=false
    }
    onXChanged:Qt.callLater(remember);onYChanged:Qt.callLater(remember)
    onWidthChanged:Qt.callLater(remember);onHeightChanged:Qt.callLater(remember)
    property bool liquifyHidden:false
    property bool restoringFromLiquify:false
    property int retainedVisibility:Window.Windowed
    Connections {
        target:root.presentation
        function onLiquifyingChanged(){
            if(root.presentation.liquifying && root.windowData.active!==root.documents.activeId){root.retainedVisibility=root.visibility;root.liquifyHidden=true;root.hide()}
            else if(!root.presentation.liquifying && root.liquifyHidden){
                root.restoringFromLiquify=true;root.liquifyHidden=false
                if(root.retainedVisibility===Window.Minimized)root.showMinimized();else if(root.retainedVisibility===Window.Maximized)root.showMaximized();else root.show()
                Qt.callLater(()=>{const pane=root.presentation.paneFor(root.documents.activeId);if(pane && pane.canvasView.Window.window)pane.canvasView.Window.window.requestActivate();root.restoringFromLiquify=false})
            }
        }
    }
    onActiveChanged:if(active && !restoringFromLiquify && windowData.active && documents.activeId!==windowData.active)Qt.callLater(()=>{if(root.active && !root.restoringFromLiquify)documents.activate(windowData.active)})
    onClosing:event=>{event.accepted=presentation.quitting;if(!event.accepted)documents.returnWindow(windowData.id)}
    Rectangle {
        id:bar;objectName:"documentWindowTitle:"+root.windowData.id;height:root.multipleDocuments?30:0;visible:root.multipleDocuments;width:parent.width;color:Theme.strip
        MouseArea {objectName:root.multipleDocuments?"documentWindowGrip":"hiddenDocumentWindowGrip";anchors.fill:parent;anchors.rightMargin:windowButtons.width+2;property point start;onPressed:m=>start=Qt.point(m.x,m.y);onPositionChanged:m=>{if(pressed && Math.abs(m.x-start.x)+Math.abs(m.y-start.y)>4)Qt.callLater(()=>root.documents.beginDrag(root.windowData.active,true))};onDoubleClicked:root.documents.returnWindow(root.windowData.id)}
        Icon {name:"layoutGrid";x:12;width:14;height:14;anchors.verticalCenter:parent.verticalCenter;color:Theme.muted}
        Text {objectName:"documentWindowName:"+root.windowData.id;x:34;width:parent.width-windowButtons.width-46;anchors.verticalCenter:parent.verticalCenter;textFormat:Text.PlainText;text:root.title;color:Theme.strongText;font.pixelSize:11;elide:Text.ElideMiddle}
    }
    Row {
        id:windowButtons
        anchors.right:parent.right;anchors.rightMargin:2;y:root.multipleDocuments?0:2;height:30;z:2
        IconButton {width:36;height:parent.height;padding:8;glyph:"minimize";tooltip:Theme.t("最小化");onClicked:root.showMinimized()}
        IconButton {
            objectName:"documentWindowMaximize:"+root.windowData.id
            width:36;height:parent.height;padding:8
            glyph:root.maximized?"restore":"maximize"
            tooltip:root.maximized?Theme.t("还原"):Theme.t("最大化")
            onClicked:root.maximized?root.showNormal():root.showMaximized()
        }
        IconButton {
            id:closeButton;width:36;height:parent.height;padding:8;glyph:"close";tooltip:Theme.t("画布返回工作区")
            background:Rectangle {color:closeButton.down?"#b5222c":closeButton.hovered?"#f04450":"transparent"}
            onClicked:root.documents.returnWindow(root.windowData.id)
        }
    }
    header:Loader {height:active?36:0;active:root.activeDocument && root.activeDocument.transformUiVisible;sourceComponent:transformOptions}
    Component {id:transformOptions;TransformOptionsBar {controller:root.activeDocument}}
    DocumentArea {id:area;anchors.top:bar.bottom;anchors.bottom:parent.bottom;anchors.left:parent.left;anchors.right:parent.right;anchors.margins:2;hostId:root.windowData.id;titleControlsWidth:root.multipleDocuments?0:windowButtons.width;documents:root.documents;presentation:root.presentation}
    ResizeFrame {targetWindow:root}
}

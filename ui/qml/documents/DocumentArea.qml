import QtQuick
import QtQuick.Controls
import QtQuick.Window
import "../controls"
import "../theme"
Rectangle {
    id:root
    required property var documents
    required property var presentation
    property string hostId:"main"
    property real titleControlsWidth:0
    readonly property bool singleFloating:hostId!=="main" && groupData.documents.length===1
    property var groupData:({documents:[],active:""})
    property var currentPane:null
    property var tabsModel:[]
    objectName:"documentArea:"+hostId
    color:"#17191C"
    function refresh(){
        groupData=documents.group(hostId)
        if(tabsModel.join("|")!==groupData.documents.join("|"))tabsModel=groupData.documents
        const pane=presentation.paneFor(groupData.active)
        if(currentPane && currentPane!==pane && currentPane.parent===canvasHost)currentPane.park()
        currentPane=pane
        if(pane && pane.parent!==canvasHost)pane.attach(canvasHost)
    }
    function releaseCanvas(){if(currentPane && currentPane.parent===canvasHost)currentPane.park();currentPane=null}
    Component.onCompleted:{documents.registerTarget(hostId,root);refresh()}
    Component.onDestruction:releaseCanvas()
    Connections {target:root.documents;function onGroupsChanged(){root.refresh()}function onDocumentsChanged(){root.refresh()}}
    Rectangle {
        id:tabs;objectName:"documentTitleRow:"+root.hostId;height:groupData.documents.length?(root.singleFloating?30:28):0;width:parent.width;color:root.singleFloating?Theme.strip:Theme.documentStrip
        Flickable {
            anchors.left:parent.left;anchors.leftMargin:root.singleFloating?0:8;anchors.right:parent.right;anchors.rightMargin:root.titleControlsWidth;height:parent.height;contentWidth:tabRow.width;clip:true
            Row {
                id:tabRow;spacing:3;height:parent.height
                Repeater {
                    model:root.tabsModel
                    Rectangle {
                        required property string modelData
                        property var docClient:root.documents.client(modelData)
                        objectName:"documentTab:"+modelData
                        width:root.singleFloating?tabs.width-root.titleControlsWidth:Math.max(100,Math.min(320,titleMetrics.advanceWidth+36));height:root.singleFloating?tabs.height:25;y:root.singleFloating?0:3;radius:root.singleFloating?0:Theme.documentTabRadius
                        color:root.singleFloating?Theme.strip:root.hostId==="main" || root.groupData.active===modelData?Theme.raised:Theme.documentStrip
                        Rectangle {anchors.left:parent.left;anchors.right:parent.right;anchors.bottom:parent.bottom;height:parent.radius;color:parent.color}
                        TextMetrics {id:titleMetrics;font:title.font;text:title.text}
                        Icon {visible:root.singleFloating;name:"layoutGrid";x:10;width:14;height:14;anchors.verticalCenter:parent.verticalCenter;color:Theme.muted}
                        Text {id:title;x:root.singleFloating?32:10;anchors.verticalCenter:parent.verticalCenter;width:parent.width-x-20;elide:Text.ElideMiddle;font.pixelSize:root.singleFloating?11:root.hostId==="main"?9:10;color:root.singleFloating || (root.hostId!=="main" && root.groupData.active===modelData)?Theme.strongText:Theme.text;text:docClient?docClient.documentName+(docClient.modified?" *":"")+"  @ "+Math.round((root.presentation.paneFor(modelData)?root.presentation.paneFor(modelData).canvasView.zoom:1)*100)+"% · "+docClient.documentWidth+" × "+docClient.documentHeight:""}
                        MouseArea {
                            objectName:root.singleFloating?"documentWindowGrip":root.presentation.isInitial(modelData)?"canvasGrip":"documentGrip:"+modelData
                            anchors.fill:parent;anchors.rightMargin:root.singleFloating?0:20;property point start
                            onPressed:m=>{start=Qt.point(m.x,m.y);root.documents.activate(modelData)}
                            onPositionChanged:m=>{if(pressed && Math.abs(m.x-start.x)+Math.abs(m.y-start.y)>8)Qt.callLater(()=>root.documents.beginDrag(modelData,root.singleFloating))}
                            onDoubleClicked:{if(root.hostId==="main")root.documents.floatDocument(modelData);else root.documents.moveDocument(modelData,"main")}
                        }
                        IconButton {visible:!root.singleFloating;anchors.right:parent.right;width:20;height:25;padding:6;glyph:"close";tooltip:Theme.t("关闭画布");onClicked:root.documents.requestClose(modelData)}
                    }
                }
            }
        }
    }
    Item {id:canvasHost;y:tabs.height;width:parent.width;height:parent.height-y}
    Rectangle {objectName:"documentDockPreview:"+root.hostId;visible:root.documents.dragTarget===root.hostId;width:parent.width;height:28;color:"#2423b5ee";border.color:Theme.accent;border.width:2}
}

import QtQuick
import QtQuick.Controls
import QtQuick.Window
import "../theme"
ComboBox {
    property string tooltip: ""
    property bool highPriorityMenu:false
    property bool windowPopupsAvailable:false
    property var sideWindow:null
    property bool initialized:false
    property var inputWindow:null
    function trackInputWindow(){
        const window=control.popup.contentItem.Window.window
        if(inputWindow && inputWindow!==window)Workspace.watchMenuWindow(inputWindow,false)
        inputWindow=window
        if(window && window!==control.Window.window)Workspace.watchMenuWindow(window,true)
    }
    function preparePriorityWindow(){
        if(!initialized || !control.Window.window)return
        if(!highPriorityMenu || windowPopupsAvailable){
            if(sideWindow){if(popup.visible)popup.close();popup.parent=sideWindow.originalParent;popup.x=0;popup.y=control.height}
            return
        }
        if(!sideWindow)sideWindow=priorityFactory.createObject(control,{menu:control.popup,anchorItem:control,originalParent:control.popup.parent})
        sideWindow.preparePopup()
    }
    Component.onCompleted:{initialized=true;windowPopupsAvailable=("popupType" in popup);preparePriorityWindow()}
    function updatePopupType(){if(popup && "popupType" in popup)popup.popupType=highPriorityMenu && windowPopupsAvailable?Popup.Window:Popup.Item}
    onHighPriorityMenuChanged:{updatePopupType();preparePriorityWindow()}
    onWindowPopupsAvailableChanged:{updatePopupType();preparePriorityWindow()}
    Component {id:priorityFactory;ComboPopupWindow {}}
    hoverEnabled:true
    ToolTip.delay:1000;ToolTip.visible:hovered && tooltip.length>0;ToolTip.text:tooltip
    id: control
    readonly property int optionHeight: Math.max(Theme.menuRowHeight, font.pixelSize + 13)
    readonly property int popupPadding: 5
    implicitHeight: 20
    leftPadding: 5; rightPadding: 16
    font.pixelSize:Theme.controlSize
    signal optionHovered(int index)
    signal menuClosed()
    onEnabledChanged:if(enabled && popup.visible)Qt.callLater(options.previewAtPointer)
    contentItem: Text {
        text: control.displayText; font: control.font
        color: control.enabled ? Theme.text : Theme.disabled
        elide: Text.ElideRight; verticalAlignment: Text.AlignVCenter
    }
    indicator: Icon { x: control.width-(control.height>=28 ? 19 : 14); y: (control.height-height)/2; width: 11; height: 11; name: "down"; rotation: control.popup.visible ? 180 : 0; color: control.popup.visible ? Theme.strongText : Theme.muted }
    background: Rectangle { color: Theme.field; border.color: control.popup.visible || control.hovered ? Theme.controlEdge : Theme.fieldEdge; radius: 3 }
    MouseArea {
        anchors.fill:parent;z:5
        enabled:!control.editable
        onClicked:{
            control.forceActiveFocus(Qt.MouseFocusReason)
            if(control.popup.visible)control.popup.close()
            else Qt.callLater(()=>{if(control.visible && control.enabled)control.popup.open()})
        }
    }
    delegate: ItemDelegate {
        id: option
        required property int index
        required property var modelData
        readonly property bool current: index === control.currentIndex
        readonly property bool activeRow: hovered || highlighted
        objectName: control.objectName+"Option:"+index
        width: control.popup.availableWidth-(rail.visible?12:0)
        height: control.optionHeight
        horizontalPadding: 7; verticalPadding: 0
        hoverEnabled: true
        highlighted: control.highlightedIndex === index
        contentItem: Item {
            Text {
                id: caption
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.rightMargin: 19
                anchors.verticalCenter: parent.verticalCenter
                text: control.textRole ? option.modelData[control.textRole] : option.modelData
                font: control.font
                textFormat: Text.PlainText
                color: option.current || option.activeRow ? Theme.strongText : "#d1d3d6"
                elide: Text.ElideRight
            }
            Icon {
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                width: 13; height: 13
                visible: option.current
                name: "check"; color: Theme.strongText
            }
        }
        ToolTip.visible: hovered && caption.truncated
        ToolTip.delay: 500
        ToolTip.text: caption.text
        background: Rectangle {
            radius: 4
            color: option.down ? Theme.selected : option.activeRow ? Theme.menuHighlight : "transparent"
        }
    }
    popup: Popup {
        modal:true
        closePolicy:Popup.CloseOnEscape | Popup.CloseOnPressOutside
        Overlay.modal:Item {}
        focus:control.highPriorityMenu
        z:control.highPriorityMenu?10000:0
        onAboutToShow:{
            const outside=control.highPriorityMenu && control.windowPopupsAvailable
            const top=outside?control.mapToGlobal(0,0).y-control.Screen.virtualY:control.mapToItem(null,0,0).y
            const space=outside?control.Screen.desktopAvailableHeight:control.Window.height
            const below=space-top-control.height-12
            room=Math.max(control.optionHeight+2*padding,Math.max(below,top-12))
            y=implicitHeight>below && top>below?-implicitHeight-3:control.height+3
            if(control.highPriorityMenu && !control.windowPopupsAvailable){control.preparePriorityWindow();control.sideWindow.showPopup()}
        }
        y: control.height + 3
        width: Math.max(146,control.width)
        padding: control.popupPadding
        property real room: control.count*control.optionHeight+2*padding
        implicitHeight: Math.min(room, control.count*control.optionHeight + 2*padding)
        onOpened:{control.trackInputWindow();if(control.highPriorityMenu)Qt.callLater(()=>Workspace.promoteMenuWindow(control.popup.contentItem));Qt.callLater(options.previewAtPointer)}
        onClosed:{if(control.inputWindow)Workspace.watchMenuWindow(control.inputWindow,false);control.inputWindow=null;control.menuClosed()}
        background: Rectangle { color: Theme.menuGlass; border.color: Theme.controlEdge; radius: 6 }
        contentItem:ListView {
            id: options
            clip:true;implicitHeight:contentHeight
            model:control.popup.visible?control.delegateModel:null
            currentIndex:control.highlightedIndex
            function previewAtPointer() {
                control.optionHovered(control.popup.visible && pointer.hovered ? indexAt(pointer.point.position.x+contentX,
                    pointer.point.position.y+contentY) : -1)
            }
            onCountChanged:Qt.callLater(previewAtPointer)
            onContentYChanged:Qt.callLater(previewAtPointer)
            HoverHandler {
                id:pointer
                parent:options
                onPointChanged:options.previewAtPointer()
                onHoveredChanged:Qt.callLater(options.previewAtPointer)
            }
            DropScroll {id:rail;view:options}
        }
    }
}

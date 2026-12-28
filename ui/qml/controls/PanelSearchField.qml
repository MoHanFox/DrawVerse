import QtQuick
import QtQuick.Controls
import QtQuick.Window
import "../theme"

TextField {
    id: field
    property int rowCount: 0
    implicitHeight: 21
    leftPadding: 23
    topPadding: 0; bottomPadding: 0
    verticalAlignment: Text.AlignVCenter
    hoverEnabled: true
    selectByMouse: true
    font.pixelSize: 9
    color: activeFocus ? Theme.strongText : Theme.text
    placeholderTextColor: Theme.muted
    rightPadding: clearButton.visible ? clearButton.width + (countLabel.visible ? countLabel.width + 6 : 0) + 3 : 4
    onPressed: focusSearch()
    function focusSearch() {
        forceActiveFocus(Qt.MouseFocusReason)
        if (Window.window) Window.window.requestActivate()
    }
    background: Rectangle {
        color: field.activeFocus ? Theme.field : Theme.listBase
        border.color: field.activeFocus ? Theme.windowOutline : field.hovered ? Theme.controlEdge : Theme.fieldEdge
        radius: 4
        Icon {
            x: 6; anchors.verticalCenter: parent.verticalCenter
            width: 12; height: 12; name: "search"
            color: field.activeFocus ? Theme.text : Theme.muted
        }
    }
    Label {
        id: countLabel
        anchors.right: clearButton.left
        anchors.rightMargin: 3
        anchors.verticalCenter: parent.verticalCenter
        visible: field.text.trim().length > 0 && field.width >= 110 + implicitWidth
        text: field.rowCount + Theme.t(" 行")
        color: Theme.muted
        font.pixelSize: 9
    }
    IconButton {
        id: clearButton
        objectName: field.objectName + "Clear"
        anchors.right: parent.right
        anchors.rightMargin: 1
        anchors.verticalCenter: parent.verticalCenter
        visible: field.length > 0
        width: 20
        height: field.height - 2
        padding: 4
        focusPolicy: Qt.NoFocus
        glyph: "close"
        tooltip: Theme.t("清空搜索")
        onClicked: {
            field.clear()
            field.focusSearch()
        }
    }
}

import QtQuick
import QtQuick.Controls
import QtQuick.Window
import "../theme"

TextField {
    id: field
    property int rowCount: 0
    implicitHeight: 20
    selectByMouse: true
    font.pixelSize: 9
    color: Theme.text
    placeholderTextColor: Theme.muted
    rightPadding: clearButton.visible ? clearButton.width + (countLabel.visible ? countLabel.width + 6 : 0) + 3 : 4
    onPressed: focusSearch()
    function focusSearch() {
        forceActiveFocus(Qt.MouseFocusReason)
        if (Window.window) Window.window.requestActivate()
    }
    background: Rectangle {
        color: Theme.input
        border.color: field.activeFocus ? Theme.accent : Theme.line
        radius: 2
    }
    Label {
        id: countLabel
        anchors.right: clearButton.left
        anchors.rightMargin: 3
        anchors.verticalCenter: parent.verticalCenter
        visible: field.text.trim().length > 0 && field.width >= 110 + implicitWidth
        text: field.rowCount + " 行"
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
        padding: 2
        focusPolicy: Qt.NoFocus
        glyph: "close"
        tooltip: "清空搜索"
        onClicked: {
            field.clear()
            field.focusSearch()
        }
    }
}

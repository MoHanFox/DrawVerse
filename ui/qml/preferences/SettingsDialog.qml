import QtQuick
import QtQuick.Controls
import "../controls"
import "../windows"
import "../theme"

ModalWindow {
    id: dialog
    font.pixelSize: 11
    Item {
        width: parent.width
        height: 46
        MouseArea {
            anchors.fill: parent
            onPressed: dialog.startSystemMove()
        }
        Label {
            anchors.left: parent.left
            anchors.leftMargin: 20
            anchors.verticalCenter: parent.verticalCenter
            text: dialog.title
            color: Theme.strongText
            font.pixelSize: 15
            font.weight: Font.Medium
        }
        IconButton {
            anchors.right: parent.right
            anchors.rightMargin: 12
            anchors.verticalCenter: parent.verticalCenter
            glyph: "close"
            tooltip: "关闭"
            padding: 6
            onClicked: dialog.close()
        }
    }
}

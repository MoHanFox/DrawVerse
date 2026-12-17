import QtQuick
import QtQuick.Controls
import "../controls"
import "../theme"

Dialog {
    id: dialog
    modal: true
    parent: Overlay.overlay
    anchors.centerIn: parent
    width: Math.min(700, parent ? parent.width - 24 : 700)
    height: Math.min(536, parent ? parent.height - 24 : 536)
    padding: 18
    topPadding: 10
    spacing: 0
    font.pixelSize: 11
    background: Rectangle {
        color: Theme.surface
        border.color: Theme.controlEdge
        radius: 10
    }
    header: Item {
        implicitHeight: 46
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

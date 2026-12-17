import QtQuick
import QtQuick.Controls
import "../theme"

Button {
    id: button
    property bool primary: false
    property bool flatAction: false
    hoverEnabled: true
    horizontalPadding: 12
    verticalPadding: 5
    implicitHeight: 28
    font.pixelSize: 11
    background: Rectangle {
        radius: 6
        color: button.down ? Theme.controlEdge
             : button.primary && button.enabled ? (button.hovered ? Theme.strongText : "#d4d6da")
             : button.checked ? Theme.selected : button.hovered ? Theme.hover
             : button.flatAction ? "transparent" : Theme.raised
        border.color: button.visualFocus ? Theme.muted : "transparent"
    }
    contentItem: Text {
        text: button.text
        font: button.font
        color: !button.enabled ? Theme.disabled : button.primary && !button.down ? Theme.background
             : button.hovered || button.checked ? Theme.strongText : Theme.text
        verticalAlignment: Text.AlignVCenter
        horizontalAlignment: Text.AlignHCenter
        elide: Text.ElideRight
    }
}

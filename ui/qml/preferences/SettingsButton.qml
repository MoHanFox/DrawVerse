import QtQuick
import QtQuick.Controls
import "../theme"

Button {
    id: button
    property bool actionStyle: !flatAction && !checkable
    property bool primary: false
    property bool flatAction: false
    hoverEnabled: true
    horizontalPadding: 12
    verticalPadding: 5
    implicitHeight: 28
    font.pixelSize: 11
    background: Rectangle {
        radius: button.actionStyle ? height/2 : 4
        color: button.down ? Theme.controlEdge
             : button.primary && button.enabled ? (button.hovered ? "#4486dc" : Theme.primaryButton)
             : button.checked ? Theme.selected : button.hovered ? Theme.hover
             : button.flatAction ? "transparent" : Theme.raised
        border.color: button.actionStyle && !button.primary ? Theme.text : button.visualFocus ? Theme.muted : "transparent"
    }
    contentItem: Text {
        text: button.text
        font: button.font
        color: !button.enabled ? Theme.disabled : button.primary ? "white"
             : button.hovered || button.checked ? Theme.strongText : Theme.text
        verticalAlignment: Text.AlignVCenter
        horizontalAlignment: Text.AlignHCenter
        elide: Text.ElideRight
    }
}

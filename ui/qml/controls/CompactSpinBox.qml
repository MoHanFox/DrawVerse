import QtQuick
import QtQuick.Controls
import "../theme"
SpinBox {
    property string tooltip: ""
    hoverEnabled:true
    ToolTip.delay:1000;ToolTip.visible:hovered && tooltip.length>0;ToolTip.text:tooltip
    id: control
    implicitWidth: 90; implicitHeight: 26
    readonly property real buttonSize: width < 80 ? 16 : 21
    leftPadding: buttonSize+1; rightPadding: buttonSize+1; topPadding: 1; bottomPadding: 1
    font.pixelSize: 10
    background: Rectangle { color: Theme.input; border.color: control.activeFocus ? Theme.accent : control.hovered ? Theme.controlEdge : Theme.line; radius: 3 }
    contentItem: TextInput {
        objectName: control.objectName+"Text"
        text: control.displayText; font: control.font; color: !control.enabled ? Theme.disabled : control.activeFocus ? Theme.strongText : Theme.text
        clip: true
        selectionColor: Theme.accentSurface; selectedTextColor: Theme.strongText
        Keys.onEscapePressed: event => {
            const committed = control.textFromValue(control.value, control.locale)
            if (control.editable && text !== committed) {
                text = committed
                text = Qt.binding(() => control.displayText)
                selectAll()
                event.accepted = true
            } else event.accepted = false
        }
        horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter
        readOnly: !control.editable; selectByMouse: true
        validator: control.validator; inputMethodHints: Qt.ImhFormattedNumbersOnly
    }
    up.indicator: Rectangle {
        x: control.width-width; width: control.buttonSize; height: control.height; radius: 3
        color: control.up.pressed ? Theme.selected : control.up.hovered ? Theme.hover : Theme.raised
        Icon { anchors.centerIn: parent; width: 12; height: 12; name: "plus"; color: !control.enabled ? Theme.disabled : control.up.hovered ? Theme.accent : Theme.text }
    }
    down.indicator: Rectangle {
        width: control.buttonSize; height: control.height; radius: 3
        color: control.down.pressed ? Theme.selected : control.down.hovered ? Theme.hover : Theme.raised
        Rectangle { anchors.centerIn: parent; width: 8; height: 1; color: !control.enabled ? Theme.disabled : control.down.hovered ? Theme.accent : Theme.text }
    }
}

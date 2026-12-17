import QtQuick
import QtQuick.Controls
import "../theme"
SpinBox {
    property string tooltip: ""
    hoverEnabled:true
    ToolTip.delay:1000;ToolTip.visible:hovered && tooltip.length>0;ToolTip.text:tooltip
    id: control
    implicitWidth: 90; implicitHeight: 26
    property Item scrubLabel
    leftPadding: 4; rightPadding: 4; topPadding: 1; bottomPadding: 1
    font.family: Theme.numberFamily
    font.pixelSize: 10
    background: Rectangle { color: Theme.field; border.color: control.hovered ? Theme.controlEdge : Theme.fieldEdge; radius: 3 }
    contentItem: TextInput {
        objectName: control.objectName+"Text"
        text: control.displayText; font: control.font; color: !control.enabled ? Theme.disabled : Theme.text
        clip: true
        selectionColor: Theme.selected; selectedTextColor: Theme.strongText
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
    up.indicator: Item { visible: false }
    down.indicator: Item { visible: false }
    Binding {
        target: control; property: "value"
        when: scrub.adjusting
        value: scrub.pending
        restoreMode: Binding.RestoreBinding
    }
    MouseArea {
        id: scrub
        parent: control.scrubLabel || control
        anchors.fill: parent
        enabled: !!control.scrubLabel && control.enabled && control.visible
        cursorShape: Qt.SizeHorCursor
        preventStealing: true
        property real origin
        property int initial
        property int pending
        property bool adjusting: false
        onPressed: mouse => {
            control.forceActiveFocus()
            initial = control.value
            pending = initial
            origin = mapToItem(null,mouse.x,mouse.y).x
        }
        onPositionChanged: mouse => {
            if (!pressed) return
            const distance = mapToItem(null,mouse.x,mouse.y).x - origin
            const scale = mouse.modifiers & Qt.ShiftModifier ? 10 : 1
            pending = Math.max(control.from, Math.min(control.to, initial + Math.trunc(distance / 3) * control.stepSize * scale))
            adjusting = true
        }
        onReleased: {
            if (adjusting && initial !== pending) control.valueModified()
            adjusting = false
        }
        onCanceled: { pending = initial; adjusting = false }
    }
}

import QtQuick
import QtQuick.Controls
import "../theme"
Slider {
    // Brush settings keep edits local until pointer release.
    property var previewEditor: null
    property bool pendingEdit: false
    signal editCommitted()
    onMoved: {
        if (pressed && previewEditor) pendingEdit = true
        else editCommitted()
    }
    onPressedChanged: {
        if (pressed) {
            pendingEdit = false
            let owner = parent
            while (owner && owner.objectName !== "brushSettingsPanel") owner = owner.parent
            previewEditor = owner ? owner.library : null
        } else if (previewEditor) {
            if (pendingEdit) editCommitted()
            pendingEdit = false
            previewEditor = null
        }
    }
    property string tooltip: ""
    hoverEnabled:true
    ToolTip.delay:1000;ToolTip.visible:hovered && tooltip.length>0;ToolTip.text:tooltip
    id: control
    property real sizeFactor: 1
    implicitHeight: 22*sizeFactor; leftPadding: 4*sizeFactor; rightPadding: 4*sizeFactor
    readonly property bool engaged: enabled && (hovered || pressed || visualFocus)
    background: Rectangle {
        x: control.leftPadding; y: control.topPadding+control.availableHeight/2-height/2
        width: control.availableWidth; height: 3*control.sizeFactor; radius: height/2; color: Theme.input
        Rectangle { width: control.visualPosition*parent.width; height: parent.height; color: !control.enabled ? Theme.disabled : control.engaged ? Theme.accent : Theme.muted; radius: height/2 }
    }
    handle: Rectangle {
        x: control.leftPadding+control.visualPosition*(control.availableWidth-width)
        y: control.topPadding+control.availableHeight/2-height/2
        width: 10*control.sizeFactor; height: width; radius: width/2
        color: !control.enabled ? Theme.disabled : control.engaged ? Theme.strongText : Theme.text
        border.color: control.engaged ? Theme.accent : Theme.line
    }
}

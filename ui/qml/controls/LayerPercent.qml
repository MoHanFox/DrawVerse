import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../theme"

Control {
    property string tooltip: ""
    hoverEnabled:true
    ToolTip.delay:1000;ToolTip.visible:hovered && tooltip.length>0;ToolTip.text:tooltip
    id: root
    property real fraction: 1
    property int minimumPercent: 0
    property Item scrubLabel
    readonly property int displayPercent: slider.pressed ? Math.round(slider.value)
                                          : scrub.pressed ? scrub.pending : Math.round(fraction*100)
    MouseArea {
        id: scrub
        parent: root.scrubLabel || root
        anchors.fill: parent
        enabled: !!root.scrubLabel && root.enabled && root.visible
        cursorShape: Qt.SizeHorCursor
        preventStealing: true
        property real origin
        property int initial
        property int pending
        onPressed: mouse => {
            root.forceActiveFocus()
            initial = pending = Math.round(root.fraction * 100)
            origin = mouse.x
        }
        onPositionChanged: mouse => {
            if (!pressed) return
            const step = mouse.modifiers & Qt.ShiftModifier ? 10 : 1
            pending = Math.max(root.minimumPercent, Math.min(100, initial + Math.trunc((mouse.x-origin)/3)*step))
        }
        onReleased: if (initial !== pending) root.committed(pending/100)
    }
    signal committed(real fraction)
    function openSlider() { popup.open() }
    implicitWidth: 52
    implicitHeight: 20
    background: Rectangle {
        radius: 3
        color: Theme.field
        border.color: root.hovered || edit.activeFocus || popup.visible ? Theme.controlEdge : Theme.fieldEdge
    }
    // Draft changes stay in this control; commit exactly once on release/edit.
    contentItem: RowLayout {
        spacing: 0
        CompactTextField {
            id: edit
            objectName: root.objectName+"Input"
            Layout.fillWidth: true; implicitWidth: 34
            text: root.displayPercent+"%"
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            selectByMouse: true
            validator: RegularExpressionValidator { regularExpression: /(?:100|[0-9]{1,2})%?/ }
            background: null
            font.family: Theme.numberFamily
            color: root.enabled ? Theme.strongText : Theme.disabled; font.pixelSize:Theme.controlSize
            function commit() {
                if(acceptableInput) root.committed(Math.max(root.minimumPercent,parseInt(text,10))/100)
                text=Qt.binding(function() { return root.displayPercent+"%" })
            }
            onEditingFinished: commit()
        }
        Rectangle { implicitWidth: 1; implicitHeight: 12; color: Theme.fieldEdge }
        IconButton {
            id: toggleButton
            glyph: "down"; implicitWidth: 15; implicitHeight: 18; padding: 2
            contentItem: Icon { name: "down"; rotation: popup.visible ? 180 : 0; color: root.enabled ? Theme.text : Theme.disabled }
            onClicked: popup.visible ? popup.close() : popup.open()
        }
    }
    Popup {
        id: popup
        objectName:root.objectName+"Popup"
        // The trigger is excluded from outside presses so its release toggles only once.
        parent: toggleButton
        y: toggleButton.height+4; x: toggleButton.width-width; width: 136; padding: 8
        background:Rectangle {color:Theme.menuGlass;border.color:Theme.controlEdge;radius:5}
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent
        onOpened: slider.value=root.fraction*100
        contentItem: CompactSlider {
            id: slider
            objectName: root.objectName+"Slider"
            live: true; from: root.minimumPercent; to: 100; stepSize: 1; sizeFactor:.75
            onPressedChanged: if(!pressed) root.committed(value/100)
            Keys.onReleased: event => { if([Qt.Key_Left,Qt.Key_Right,Qt.Key_Home,Qt.Key_End].indexOf(event.key)>=0) root.committed(value/100) }
        }
    }
}

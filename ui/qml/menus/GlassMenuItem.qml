import QtQuick
import QtQuick.Controls
import "../theme"
import "../controls"

MenuItem {
    id: control
    property string shortcutLabel: action && action.shortcut ? String(action.shortcut) : ""
    hoverEnabled: true
    objectName: "glassMenuItem:"+text
    font.pixelSize: Theme.menuFontSize
    implicitHeight: Theme.menuRowHeight
    implicitWidth: Math.max(194, caption.implicitWidth + hint.implicitWidth + 58)
    padding: 0
    rightPadding: 9
    readonly property bool activeRow: enabled && (highlighted || hovered || down || !!(subMenu && subMenu.visible))
    readonly property string glyph: checked ? "check" : icon.name
    indicator: null
    contentItem: Item {
        Icon {
            anchors.verticalCenter: parent.verticalCenter
            x: 7; width: 13; height: 13
            visible: !!control.glyph
            name: control.glyph
            color: !control.enabled ? Theme.disabled : control.activeRow ? Theme.strongText : Theme.text
        }
        Text {
            id: caption
            anchors.verticalCenter: parent.verticalCenter
            x: 27
            width: Math.max(0, hint.x - x - 10)
            text: control.text
            textFormat: Text.PlainText
            font: control.font
            color: !control.enabled ? Theme.disabled : control.activeRow ? Theme.strongText : "#d1d3d6"
            elide: Text.ElideRight
        }
        Text {
            id: hint
            anchors.right: parent.right
            anchors.rightMargin: control.subMenu ? 10 : 0
            anchors.verticalCenter: parent.verticalCenter
            text: control.shortcutLabel
            font.pixelSize: Theme.menuFontSize
            color: !control.enabled ? Theme.disabled : control.activeRow ? Theme.text : Theme.muted
        }
    }
    Timer {
        // Continue honoring hover over sibling categories when a separate child window
        // owns focus, including Qt's window popups at scaled display coordinates.
        interval:180
        running:control.enabled && control.hovered && control.subMenu!==null && !!control.subMenu.cascadeParent
                && !control.subMenu.visible
        onTriggered:control.subMenu.cascadeParent.openChild(control.subMenu)
    }
    // The Basic style's image arrow scales with the source DPI and can dwarf a compact row.
    arrow: Canvas {
        objectName: "submenuArrow:"+control.text
        width: 6; height: 8
        visible: control.subMenu !== null
        x: control.width-control.rightPadding-width
        y: (control.height-height)/2
        onPaint: {
            const c=getContext("2d");c.reset();c.strokeStyle=control.enabled?Theme.text:Theme.disabled
            c.lineWidth=1.3;c.beginPath();c.moveTo(1,1);c.lineTo(5,4);c.lineTo(1,7);c.stroke()
        }
    }
    background: Rectangle {
        color: control.down ? Theme.selected : control.activeRow ? Theme.menuHighlight : "transparent"
    }
}

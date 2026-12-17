import QtQuick
import QtQuick.Controls
import QtQuick.Shapes
import "../theme"

ToolButton {
    id: root
    property string glyph: "brush"
    property string tooltip: ""
    // Marks the tool as having several shapes; the small corner triangle is the affordance.
    property bool hasVariants: false
    implicitWidth: 28; implicitHeight: 28
    padding: 4
    hoverEnabled: true
    ToolTip.visible: hovered && tooltip.length>0
    ToolTip.delay: 1000
    ToolTip.text: tooltip
    Accessible.name: tooltip
    background: Rectangle {
        radius: 4
        color: root.down ? Theme.selected : root.checked ? Theme.accentSurface : root.hovered ? Theme.hover : "transparent"
        border.color: root.visualFocus ? Theme.accent : "transparent"
        Rectangle {
            visible: root.checked && root.enabled
            anchors.left: parent.left; anchors.verticalCenter: parent.verticalCenter
            width: 2; height: parent.height * .58; radius: 1; color: Theme.accent
        }
    }
    contentItem: Icon { name: root.glyph; color: !root.enabled ? Theme.disabled : root.checked ? Theme.accent : root.hovered ? Theme.strongText : Theme.text }
    // Bottom-right triangle, drawn outward so it never covers the glyph.
    Shape {
        objectName: root.objectName.length>0 ? "variantMark:"+root.objectName : ""
        visible: root.hasVariants
        width: 6; height: 6
        x: root.width-6; y: root.height-6
        ShapePath {
            strokeColor: "transparent"; strokeWidth: 0
            fillColor: !root.enabled ? Theme.disabled : root.checked ? Theme.accent : root.hovered ? Theme.strongText : Theme.text
            PathSvg { path: "M0 6L6 6L6 0Z" }
        }
    }
}

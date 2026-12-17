import QtQuick
import QtQuick.Controls
import QtQuick.Shapes
import "../theme"

CheckBox {
    id:root
    property string tooltip:""
    hoverEnabled:true
    font.pixelSize:12;padding:0;spacing:6
    ToolTip.delay:1000;ToolTip.visible:hovered && tooltip.length>0;ToolTip.text:tooltip
    indicator:Rectangle {
        implicitWidth:13;implicitHeight:13;x:0;y:(root.height-height)/2
        radius: 2.5
        antialiasing: true
        opacity: root.enabled ? 1 : 0.48
        color: root.down ? Theme.controlEdge
             : root.checked ? (root.hovered ? Theme.windowOutline : Theme.selected)
             : root.hovered ? Theme.hover : Theme.field
        border.color: root.visualFocus ? Theme.strongText
                    : root.hovered ? Theme.text
                    : root.checked ? Theme.muted : Theme.windowOutline
        Behavior on color { ColorAnimation { duration: 85 } }
        Shape {
            id: tick
            anchors.fill: parent
            visible: root.checked
            antialiasing: true
            Component.onCompleted: if ("preferredRendererType" in tick) tick.preferredRendererType = Shape.CurveRenderer
            ShapePath {
                fillColor: "transparent"
                strokeColor: Theme.strongText
                strokeWidth: 1.45
                capStyle: ShapePath.RoundCap
                joinStyle: ShapePath.RoundJoin
                startX: 3; startY: 6.6
                PathLine { x: 5.5; y: 9 }
                PathLine { x: 10; y: 4 }
            }
        }
    }
    contentItem:Text {text:root.text;font:root.font;color:root.enabled?Theme.text:Theme.disabled;leftPadding:19;verticalAlignment:Text.AlignVCenter}
}

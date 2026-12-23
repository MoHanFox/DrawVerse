import QtQuick
import QtQuick.Templates as T
import "qrc:/qml/theme"

T.ToolTip {
    id: hint
    x: parent ? (parent.width - width) / 2 : 0
    y: parent && parent.mapToItem(null, 0, 0).y < height + 11
       ? parent.height + 5 : -height - 5
    margins: 6
    horizontalPadding: 10
    verticalPadding: 6
    implicitWidth: Math.min(label.implicitWidth + leftPadding + rightPadding,
                            360, Math.max(60, (parent && parent.Window.window ? parent.Window.window.width : 372) - 12))
    implicitHeight: label.implicitHeight + topPadding + bottomPadding
    closePolicy: T.Popup.CloseOnEscape | T.Popup.CloseOnPressOutsideParent | T.Popup.CloseOnReleaseOutsideParent
    contentItem: Text {
        id: label
        text: hint.text
        textFormat: Text.PlainText
        color: Theme.strongText
        font.pixelSize: 12
        wrapMode: Text.Wrap
    }
    background: Rectangle {
        radius: 5
        color: Theme.raised
        border.color: Theme.controlEdge
    }
}

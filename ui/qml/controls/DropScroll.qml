import QtQuick
import "../theme"

MouseArea {
    id: rail
    required property var view
    parent: view
    anchors.right: parent.right
    height: view.height
    width: 12
    z: 10
    visible: view.contentHeight > view.height + 0.5
    hoverEnabled: true
    preventStealing: true
    property real grabOffset: 0
    readonly property real range: Math.max(0, view.contentHeight - height)
    function seek(y) {
        const t = (y - grabOffset) / Math.max(1, height - thumb.height)
        view.contentY = view.originY + range * Math.max(0, Math.min(1, t))
    }
    onPressed: m => {
        view.cancelFlick()
        const offset = m.y - thumb.y
        grabOffset = offset >= 0 && offset <= thumb.height ? offset : thumb.height / 2
        seek(m.y)
    }
    onPositionChanged: m => { if (pressed) seek(m.y) }
    Rectangle {
        id: thumb
        anchors.horizontalCenter: parent.horizontalCenter
        width: 6
        height: Math.min(rail.height, Math.max(20, rail.height * rail.height / Math.max(1, rail.view.contentHeight)))
        y: (rail.height - height) * Math.max(0, Math.min(1, (rail.view.contentY - rail.view.originY) / Math.max(1, rail.range)))
        radius: 3
        color: rail.pressed || rail.containsMouse ? Theme.text : Theme.muted
    }
}

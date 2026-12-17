import QtQuick
import QtQuick.Controls
import "../theme"

PanelWindow {
    id: modalWindow
    flags: Qt.Dialog | Qt.FramelessWindowHint
    modality: Qt.ApplicationModal
    color: "transparent"
    visible: false
    readonly property bool opened: visible
    property bool escapeEnabled: true
    property int preferredWidth: 700
    property int preferredHeight: 536
    signal aboutToShow()
    signal presented()
    signal dismissed()
    background: Rectangle {
        radius: 10
        color: Theme.surface
        border.color: Theme.controlEdge
    }
    function open() {
        if (!visible) {
            const host = transientParent
            const area = Workspace.availableScreenGeometry(host || modalWindow)
            width = Math.min(preferredWidth, area.width - 24)
            height = Math.min(preferredHeight, area.height - 24)
            if (host) {
                const left = Math.round(host.x + (host.width - width) / 2)
                const top = Math.round(host.y + (host.height - height) / 2)
                x = Math.max(area.x, Math.min(left, area.x + area.width - width))
                y = Math.max(area.y, Math.min(top, area.y + area.height - height))
            }
            aboutToShow()
            show()
            presented()
        }
        raise()
        requestActivate()
    }
    onVisibleChanged: if (!visible) dismissed()
    Shortcut {
        sequence: "Escape"
        enabled: modalWindow.visible && modalWindow.active && modalWindow.escapeEnabled
        onActivated: modalWindow.close()
    }
}

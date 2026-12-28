import QtQuick
import QtQuick.Controls
import "../theme"
import "../controls"

ToolButton {
    id: root
    property int kind: 1
    property bool selected: false
    property bool passiveIcon: false
    padding: passiveIcon ? 1 : 3
    implicitWidth: 19; implicitHeight: 20
    ToolTip.delay:1000;ToolTip.visible: hovered
    ToolTip.text: kind===1 ? Theme.t("锁定透明像素") : kind===2 ? Theme.t("锁定位置") : Theme.t("全部锁定")
    background: Rectangle { radius: 3; color: root.passiveIcon ? "transparent" : root.selected ? Theme.selected : root.hovered ? Theme.raised : "transparent"; border.color: !root.passiveIcon && root.selected ? Theme.line : "transparent" }
    contentItem: Icon {
        name: root.kind===1 ? "layerAlpha" : root.kind===2 ? "layerMove" : "layerLock"
        color: root.passiveIcon ? Theme.text : !root.enabled ? Theme.disabled : root.selected ? Theme.strongText : Theme.text
    }
}

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import DrawVerse 1.0
import "../controls"
import "../theme"

SettingsDialog {
    id: root
    objectName: "keyboardShortcutsDialog"
    title: Theme.t("键盘快捷键")
    property string editingId: ""
    property string message: ""
    property bool confirmingReset: false
    readonly property var rows: ShortcutSettings.commands.map(row => ({
        id: row.id, category: Theme.t(row.category), label: Theme.t(row.label),
        key: row.key, defaultKey: row.defaultKey
    }))
    function translatedError(error) {
        const prefix = "已用于："
        return error.startsWith(prefix) ? Theme.t(prefix) + Theme.t(error.slice(prefix.length)) : Theme.t(error)
    }
    readonly property string query: search.text.trim().toLowerCase()
    readonly property var filtered: rows.filter(row =>
        (!modified.checked || row.key !== row.defaultKey) &&
        (category.currentIndex === 0 || row.category === category.currentText) &&
        (row.label.toLowerCase().includes(query) || row.key.toLowerCase().includes(query)))

    function stopRecording() {
        editingId = ""
        ShortcutSettings.recording = false
        message = ""
    }
    function changeFilter() {
        stopRecording()
        confirmingReset = false
        list.positionViewAtBeginning()
    }
    function assignKey(id, key) {
        const error = ShortcutSettings.validate(id, key)
        if (error) { message = error; return }
        stopRecording()
        confirmingReset = false
        const offset = list.contentY
        message = ShortcutSettings.assign(id, key)
        list.contentY = Math.max(0, Math.min(offset, list.contentHeight - list.height))
    }
    escapeEnabled: !editingId
    onDismissed: { stopRecording(); confirmingReset = false }
    onPresented: search.forceActiveFocus()
    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 18
        anchors.topMargin: 56
        spacing: 10
        RowLayout {
            spacing: 8
            PanelSearchField {
                id: search
                objectName: "shortcutSearch"
                Layout.fillWidth: true
                implicitHeight: 30
                leftPadding: 30
                font.pixelSize: Theme.bodySize
                placeholderText: Theme.t("搜索命令或快捷键")
                rowCount: list.count
                onTextChanged: root.changeFilter()
                background: Rectangle {
                    radius: 6; color: Theme.input
                    border.color: search.activeFocus ? Theme.controlEdge : Theme.line
                    Icon { x: 9; anchors.verticalCenter: parent.verticalCenter; width: 14; height: 14; name: "search"; color: Theme.muted }
                }
            }
            CompactComboBox {
                id: category
                objectName: "shortcutCategory"
                implicitWidth: Theme.english ? 145 : 112; implicitHeight: 30
                font.pixelSize: Theme.bodySize
                leftPadding: 10
                model: [Theme.t("全部分类"), Theme.t("文档"), Theme.t("编辑"), Theme.t("调整"), Theme.t("滤镜"), Theme.t("图层"), Theme.t("选择"), Theme.t("工具"), Theme.t("视图"), Theme.t("画布")]
                background: Rectangle { radius: 5; color: Theme.raised; border.color: category.popup.visible || category.hovered ? Theme.controlEdge : Theme.menuRule }
                onActivated: root.changeFilter()
            }
            SettingsButton {
                id: modified
                objectName: "shortcutModifiedOnly"
                text: checked ? Theme.t("✓ 仅看已修改") : Theme.t("仅看已修改")
                implicitHeight: 30
                Layout.preferredWidth: 104
                checkable: true
                onToggled: root.changeFilter()
            }
        }
        Rectangle {
            Layout.fillWidth: true; Layout.fillHeight: true
            color: Theme.background; radius: 5
            ColumnLayout {
                anchors.fill: parent; anchors.margins: 6
                spacing: 2
                RowLayout {
                    Layout.fillWidth: true; Layout.preferredHeight: 25
                    Layout.leftMargin: 12; Layout.rightMargin: 12
                    spacing: 8
                    Label { text: Theme.t("分类"); Layout.preferredWidth: Theme.english ? 96 : 60; color: Theme.muted; font.pixelSize: Theme.controlSize }
                    Label { text: Theme.t("命令"); Layout.fillWidth: true; color: Theme.muted; font.pixelSize: Theme.controlSize }
                    Label { text: Theme.t("快捷键"); Layout.preferredWidth: 168; horizontalAlignment: Text.AlignHCenter; color: Theme.muted; font.pixelSize: Theme.controlSize }
                    Item { Layout.preferredWidth: 60 }
                }
                Rectangle { Layout.fillWidth: true; height: 1; color: Theme.hover }
                ListView {
                    id: list
                    objectName: "shortcutList"
                    Layout.fillWidth: true; Layout.fillHeight: true
                    clip: true
                    boundsBehavior: Flickable.StopAtBounds
                    model: root.filtered
                    onMovementStarted: if (root.editingId) root.stopRecording()
                    ScrollBar.vertical: ScrollBar { width: 6 }
                    Label {
                        anchors.centerIn: parent
                        visible: list.count === 0
                        text: modified.checked && !root.query && category.currentIndex === 0 ? Theme.t("快捷键均为默认设置") : Theme.t("没有匹配的命令")
                        color: Theme.muted
                    }
                    delegate: Rectangle {
                        id: entry
                        required property var modelData
                        readonly property bool recording: root.editingId === modelData.id
                        readonly property bool changedKey: modelData.key !== modelData.defaultKey
                        width: list.width; height: 35; radius: 5
                        HoverHandler { id: rowHover }
                        color: recording ? Theme.selected : rowHover.hovered ? Theme.raised : "transparent"
                        RowLayout {
                            anchors.fill: parent; anchors.leftMargin: 12; anchors.rightMargin: 12
                            spacing: 8
                            Label { text: entry.modelData.category; color: Theme.muted; font.pixelSize: Theme.controlSize; Layout.preferredWidth: Theme.english ? 96 : 60 }
                            Label { text: entry.modelData.label; color: Theme.strongText; Layout.fillWidth: true; Layout.minimumWidth: 0; elide: Text.ElideRight }
                            SettingsButton {
                                id: capture
                                actionStyle: false
                                objectName: "shortcutKey:" + entry.modelData.id
                                Layout.preferredWidth: 168; implicitHeight: 25
                                text: entry.recording ? Theme.t("按下新组合…") : entry.modelData.key || Theme.t("未设置")
                                primary: entry.recording
                                Accessible.name: entry.modelData.label + " " + text
                                onClicked: {
                                    root.confirmingReset = false
                                    root.message = ""
                                    root.editingId = entry.modelData.id
                                    ShortcutSettings.recording = true
                                    forceActiveFocus()
                                }
                                onActiveFocusChanged: if (!activeFocus && entry.recording) root.stopRecording()
                                Keys.priority: Keys.BeforeItem
                                Keys.onShortcutOverride: event => { if (entry.recording) event.accepted = true }
                                Keys.onPressed: event => {
                                    if (!entry.recording) return
                                    event.accepted = true
                                    if (event.isAutoRepeat) return
                                    if (event.key === Qt.Key_Escape) { root.stopRecording(); return }
                                    const key = ShortcutSettings.fromKey(event.key, event.modifiers)
                                    if (key) root.assignKey(entry.modelData.id, key)
                                }
                            }
                            Row {
                                Layout.preferredWidth: 60
                                IconButton {
                                    objectName: "shortcutRestore:" + entry.modelData.id
                                    width: 30; height: 28; padding: 7
                                    glyph: "undo"; enabled: entry.changedKey
                                    tooltip: Theme.t("恢复默认键 ") + entry.modelData.defaultKey
                                    onClicked: root.assignKey(entry.modelData.id, entry.modelData.defaultKey)
                                }
                                IconButton {
                                    objectName: "shortcutClear:" + entry.modelData.id
                                    width: 30; height: 28; padding: 7
                                    glyph: "close"; enabled: !!entry.modelData.key
                                    tooltip: Theme.t("清除快捷键")
                                    onClicked: root.assignKey(entry.modelData.id, "")
                                }
                            }
                        }
                    }
                }
            }
        }
        Label {
            Layout.fillWidth: true
            wrapMode: Text.WordWrap; font.pixelSize: Theme.controlSize
            color: root.message ? "#e5aa89" : Theme.muted
            text: root.message ? root.translatedError(root.message) : (root.confirmingReset ? Theme.t("恢复默认会替换所有自定义快捷键。")
                  : root.editingId ? Theme.t("按下新的快捷键，或按 Esc 取消录入。")
                  : Theme.t("点击按键即可修改，自动保存。空格平移、Alt 吸色、Ctrl 拖动、缩放、确认、取消和方向键固定。"))
        }
        RowLayout {
            SettingsButton {
                objectName: "resetKeyboardShortcuts"
                text: root.confirmingReset ? Theme.t("确认恢复全部默认") : Theme.t("恢复全部默认")
                onClicked: {
                    root.stopRecording()
                    if (root.confirmingReset) root.message = ShortcutSettings.reset()
                    root.confirmingReset = !root.confirmingReset
                }
            }
            SettingsButton { visible: root.confirmingReset; text: Theme.t("取消"); flatAction: true; onClicked: root.confirmingReset = false }
            Item { Layout.fillWidth: true }
            SettingsButton { objectName: "closeKeyboardShortcuts"; text: Theme.t("完成"); primary: true; Layout.preferredWidth: 80; onClicked: root.close() }
        }
    }
}

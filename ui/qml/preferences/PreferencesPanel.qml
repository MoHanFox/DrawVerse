import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs as FileDialogs
import "../theme"
import "../controls"

SettingsDialog {
    id: root
    objectName: "preferencesDialog"
    title: "首选项"
    signal shortcutsRequested()
    property int section: 0
    property string selectedComputeDevice: "auto"
    readonly property var sections: [
        { name:"性能", icon:"settings", page:0 },
        { name:"暂存盘", icon:"folder", page:4 },
        { name:"历史", icon:"history", page:1 },
        { name:"界面", icon:"dock", page:2 },
        { name:"偏好", label:"手绘板与笔刷", icon:"brush", page:3 }
    ]
    onSectionChanged: viewport.contentY = 0
    function syncComputeSelection() {
        if (computeDevice)computeDevice.currentIndex = computeDevice.indexOfValue(root.selectedComputeDevice)
    }
    onSelectedComputeDeviceChanged: syncComputeSelection()
    onPresented: {
        renderMemory.value = PaintClient.renderSettings.memoryMiB
        renderGpu.value = PaintClient.renderSettings.gpuMiB
        const values = PaintClient.storageSettings
        storageDirectory.text = values.directory || ""
        storageMemory.value = Number(values.memoryMiB)
        selectedComputeDevice = PaintClient.computeDevice
        syncComputeSelection()
        storageScratch.value = Number(values.scratchGiB || 8)
        storageReserve.value = values.reserveMiB === undefined ? 512 : Number(values.reserveMiB)
        historyLimit.value = PaintClient.historyLimit
        taskProgressDelay.value = PaintClient.longTaskDelay
        PaintClient.inspectStorage()
        PaintClient.inspectCompute()
    }
    component Heading: Label {
        font.pixelSize: 12
        font.weight: Font.Medium
        color: Theme.strongText
    }
    component Note: Label {
        Layout.fillWidth: true
        Layout.minimumWidth: 0
        wrapMode: Text.Wrap
        font.pixelSize: 10
        color: Theme.muted
        lineHeight: 1.25
    }
    component Rule: Rectangle {
        Layout.fillWidth: true
        Layout.topMargin: 5; Layout.bottomMargin: 5
        implicitHeight: 1; color: Theme.hover
    }
    component Option: CompactComboBox {
        Layout.fillWidth: true
        Layout.minimumWidth: 0
        implicitHeight: 30; leftPadding: 10
        font.pixelSize: 11
        background: Rectangle { color: Theme.raised; radius: 5; border.color: parent.popup.visible || parent.hovered ? Theme.controlEdge : Theme.menuRule }
    }
    component Amount: RowLayout {
        property alias value: box.value
        property alias from: box.from
        property alias to: box.to
        property alias stepSize: box.stepSize
        required property string label
        required property string unit
        Layout.fillWidth: true
        spacing: 10
        Label {id:valueCaption; text: parent.label; color: Theme.text; Layout.fillWidth: true }
        CompactSpinBox {scrubLabel: valueCaption;
            id: box
            Accessible.name: parent.label
            editable: true
            font.pixelSize: 11
            Layout.preferredWidth: 126; implicitHeight: 28
            background: Rectangle { color: Theme.field; border.color: Theme.fieldEdge; radius: 5 }
        }
        Label { text: parent.unit; color: Theme.muted; Layout.preferredWidth: 30; font.pixelSize: 10 }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 18
        anchors.topMargin: 56
        spacing: 14
        RowLayout {
            Layout.fillWidth: true; Layout.fillHeight: true
            spacing: 14
            ColumnLayout {
                Layout.preferredWidth: 136; Layout.maximumWidth: 136
                Layout.fillHeight: true
                spacing: 4
                Repeater {
                    model: root.sections
                    delegate: SettingsButton {
                        id: nav
                        required property var modelData
                        objectName: "preferencesSection:" + modelData.name
                        Layout.fillWidth: true
                        implicitHeight: 34
                        flatAction: true
                        text: modelData.label || modelData.name
                        checked: root.section === modelData.page
                        onClicked: root.section = modelData.page
                        contentItem: Row {
                            spacing: 10
                            Icon {
                                anchors.verticalCenter: parent.verticalCenter
                                width: 15; height: 15; name: nav.modelData.icon
                                color: nav.checked ? Theme.strongText : Theme.muted
                            }
                            Label {
                                anchors.verticalCenter: parent.verticalCenter
                                text: nav.text
                                color: nav.checked || nav.hovered ? Theme.strongText : Theme.text
                            }
                        }
                    }
                }
                Item { Layout.fillHeight: true }
                SettingsButton {
                    objectName: "preferencesShortcuts"
                    Layout.fillWidth: true
                    text: "键盘快捷键…"
                    onClicked: root.shortcutsRequested()
                }
            }
            Rectangle {
                Layout.fillWidth: true; Layout.fillHeight: true; Layout.preferredWidth: 500
                color: Theme.background; radius: 5
                Flickable {
                    id: viewport
                    objectName: "preferencesViewport"
                    anchors.fill: parent; anchors.margins: 8
                    clip: true
                    contentWidth: width; contentHeight: pane.implicitHeight + 20
                    boundsBehavior: Flickable.StopAtBounds
                    ScrollBar.vertical: ScrollBar { width: 6 }
                    ColumnLayout {
                        id: pane
                        x: 12; y: 10; width: viewport.width - 24
                        spacing: 0
                        ColumnLayout {
                            visible: root.section === 0
                            Layout.fillWidth: true; spacing: 10
                            Heading { text: "计算设备" }
                            Option {
                                id: computeDevice
                                objectName: "computeDevice"
                                model: PaintClient.computeHardware
                                textRole: "name"; valueRole: "id"
                                enabled: !PaintClient.computeBusy && !PaintClient.drawing && !PaintClient.liquifyActive && !PaintClient.transformActive && !PaintClient.layerEditBusy
                                currentIndex: -1
                                onModelChanged: Qt.callLater(root.syncComputeSelection)
                                onCountChanged: Qt.callLater(root.syncComputeSelection)
                                displayText: currentIndex >= 0 ? currentText : (count === 0 ? "正在读取计算硬件…" : "已保存的设备暂不可用")
                                onActivated: root.selectedComputeDevice = currentValue
                            }
                            Note {
                                objectName: "computeStatus"
                                text: "当前使用 " + PaintClient.computeStatus + "\n用于液化计算、画布及图层渲染与合成。保存后在各文档空闲时生效，无需重启。"
                            }
                            Rule {}
                            Heading { text: "渲染内存" }
                            Amount { id: renderMemory; label: "内存预算"; unit: "MiB"; from: 512; to: 1048576; stepSize: 256 }
                            Amount { id: renderGpu; label: "显存预算"; unit: "MiB"; from: 0; to: 1048576; stepSize: 128 }
                            Note { text: "显存设为 0 时自动分配。内存预算在下次启动时生效。" }
                            Rule {}
                            Heading { text: "任务反馈" }
                            Amount { id: taskProgressDelay; objectName: "taskProgressDelay"; label: "显示进度的延迟"; unit: "毫秒"; from: 0; to: 10000; stepSize: 100 }
                            Note { text: "任务耗时超过此值才显示进度。设为 0 可立即显示。" }
                        }
                        ColumnLayout {
                            visible: root.section === 4
                            Layout.fillWidth: true; spacing: 10
                            Heading { text: "暂存目录" }
                            CompactTextField {
                                id: storageDirectory; objectName: "storageDirectory"
                                placeholderText: "默认：" + (PaintClient.storageInfo.systemDirectory || "系统临时目录")
                                placeholderTextColor: Theme.muted
                                horizontalAlignment: Text.AlignLeft
                                Layout.fillWidth: true; Layout.minimumWidth: 0
                                implicitHeight: 30; leftPadding: 10; rightPadding: 10; font.pixelSize: 11
                                enabled: !PaintClient.storageBusy
                                background: Rectangle { radius: 6; color: Theme.input }
                            }
                            RowLayout {
                                Layout.alignment: Qt.AlignRight
                                SettingsButton { objectName: "useSystemStorageDirectory"; text: "使用系统目录"; enabled: !PaintClient.storageBusy; onClicked: storageDirectory.text = "" }
                                SettingsButton { text: "选择目录…"; enabled: !PaintClient.storageBusy; onClicked: folder.open() }
                            }
                            Note {
                                text: PaintClient.storageBusy ? "正在检查暂存盘…" : PaintClient.storageMessage ||
                                      (PaintClient.storageInfo.availableGiB === undefined ? "暂存设置在下次启动时生效。"
                                       : "当前磁盘可用 " + Number(PaintClient.storageInfo.availableGiB).toFixed(2) + " GiB，已清理 " + Number(PaintClient.storageInfo.removedRuns || 0) + " 个残留目录。")
                            }
                            Rule {}
                            Heading { text: "缓存与空间" }
                            Amount { id: storageMemory; objectName: "storageMemory"; label: "图块缓存"; unit: "MiB"; from: 64; to: 1048576; stepSize: 256; enabled: !PaintClient.storageBusy }
                            Amount { id: storageScratch; objectName: "storageScratch"; label: "单文档瓦片暂存上限"; unit: "GiB"; from: 1; to: 64; enabled: !PaintClient.storageBusy }
                            Amount { id: storageReserve; objectName: "storageReserve"; label: "预留磁盘空间"; unit: "MiB"; from: 0; to: 16384; stepSize: 256; enabled: !PaintClient.storageBusy }
                            Note { text: "暂存目录和缓存设置保存后，下次启动生效。" }
                        }
                        ColumnLayout {
                            visible: root.section === 1
                            Layout.fillWidth: true; spacing: 12
                            Heading { text: "撤销与重做" }
                            Amount { id: historyLimit; objectName: "historyLimit"; label: "历史记录上限"; unit: "步"; from: 60; to: 1000; stepSize: 10; enabled: !PaintClient.drawing }
                            Note { text: "应用后会裁剪已打开文档中超出上限的最早记录。裁剪后的边界不再显示为“初始状态”。" }
                            SettingsButton {
                                text: "立即应用上限"; enabled: !PaintClient.drawing
                                onClicked: { PaintClient.historyLimit = historyLimit.value; PaintClient.applyHistoryLimit() }
                            }
                        }
                        ColumnLayout {
                            visible: root.section === 2
                            Layout.fillWidth: true; spacing: 12
                            Heading { text: "界面缩放（DPI）" }
                            RowLayout {
                                Layout.fillWidth:true
                                Option {
                                    id:uiScale
                                    objectName:"interfaceScale"
                                    readonly property var steps:[100,110,115,120,125,130,140,150,175]
                                    model:steps.map(n=>n+"%"+(n===125?"（默认）":""))
                                    currentIndex:steps.indexOf(Workspace.interfaceScale)
                                    onActivated:index=>Workspace.interfaceScale=steps[index]
                                }
                                SettingsButton {
                                    text:"恢复默认"
                                    enabled:Workspace.interfaceScale!==125
                                    onClicked:Workspace.interfaceScale=125
                                }
                            }
                            Note {text:"在系统缩放基础上调整菜单、面板和窗口大小。自动保存，重启 DrawVerse 后生效，不改变文档分辨率。"}
                            Heading { text: "工作区" }
                            CompactCheckBox {
                                objectName: "developerConsoleToggle"
                                text: "开发者控制台"
                                font.pixelSize: 11
                                checked: Workspace.developerConsole
                                onToggled: Workspace.developerConsole = checked
                            }
                            Note { text: "显示或隐藏开发者控制台。更改立即生效。" }
                        }
                        ColumnLayout {
                            visible: root.section === 3
                            Layout.fillWidth: true; spacing: 12
                            Heading { text: "手绘板输入" }
                            Option {
                                objectName: "tabletInputApi"
                                readonly property var modes: ["auto", "windows-ink", "wintab"]
                                model: ["自动（优先 WinTab）", "Windows Ink", "WinTab"]
                                currentIndex: Math.max(0, modes.indexOf(PaintClient.tabletInputMode))
                                onActivated: PaintClient.tabletInputMode = modes[currentIndex]
                            }
                            Note {
                                objectName: "tabletInputStatus"
                                text: "当前输入 " + PaintClient.tabletInputBackend + "。更改后重启生效。自动模式在 WinTab 驱动不可用时使用 Windows Ink。"
                            }
                            Rule {}
                            Heading { text: "画笔、橡皮与涂抹" }
                            Option {
                                objectName: "brushToolIsolation"
                                model: ["共用笔刷参数", "仅独立设置大小、不透明度和流量", "各自独立设置全部参数"]
                                currentIndex: PaintClient.brushLibrary.toolIsolation
                                enabled: !PaintClient.drawing && PaintClient.brushLibraryReady
                                onActivated: PaintClient.brushLibrary.toolIsolation = currentIndex
                            }
                            Note { text: "切换时用当前参数初始化三个工具。每个工具始终记住自己的笔刷，名称、分组和资源库共用。" }
                        }
                    }
                }
            }
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: 12
            Layout.topMargin: 4
            Note {
                text: PaintClient.storageBusy || PaintClient.computeBusy ? "正在处理设置…"
                    : PaintClient.storageMessage || (root.section === 2 || root.section === 3 ? "本页更改自动保存" : "保存设置会应用所有页面的更改")
            }
            SettingsButton { horizontalPadding: 17; text: "关闭"; onClicked: root.close() }
            SettingsButton {
                primary: true
                horizontalPadding: 17
                objectName: "saveStorageSettings"; text: "保存设置"; enabled: !PaintClient.storageBusy && !PaintClient.computeBusy && !PaintClient.drawing
                onClicked: {
                    PaintClient.saveRenderSettings(renderMemory.value, renderGpu.value)
                    PaintClient.historyLimit = historyLimit.value
                    PaintClient.longTaskDelay = taskProgressDelay.value
                    PaintClient.saveStorageSettings(storageDirectory.text, storageMemory.value, storageScratch.value, storageReserve.value)
                    PaintClient.applyHistoryLimit()
                    if (root.selectedComputeDevice !== PaintClient.computeDevice)
                        PaintClient.saveComputeDevice(root.selectedComputeDevice)
                }
            }
        }
    }
    FileDialogs.FolderDialog {
        id: folder
        title: "选择暂存目录"
        onAccepted: storageDirectory.text = PaintClient.localFolderPath(selectedFolder)
    }
}

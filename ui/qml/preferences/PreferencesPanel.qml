import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs as FileDialogs
import "../theme"
import "../controls"

SettingsDialog {
    id: root
    objectName: "preferencesDialog"
    title: Theme.t("首选项")
    signal shortcutsRequested()
    property int section: 0
    property string selectedComputeDevice: "auto"
    readonly property var sections: [
        { name:Theme.t("性能"), icon:"settings", page:0 },
        { name:Theme.t("暂存盘"), icon:"folder", page:4 },
        { name:Theme.t("历史"), icon:"history", page:1 },
        { name:Theme.t("界面"), icon:"dock", page:2 },
        { name:Theme.t("偏好"), label:Theme.t("手绘板与笔刷"), icon:"brush", page:3 },
        { name:Theme.english?"Instant Replay":"即时回放", icon:"history", page:6 },
        { name:Theme.english?"About":"关于", icon:"about", page:5 }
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
                    text: Theme.t("键盘快捷键…")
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
                            visible: root.section === 6
                            Layout.fillWidth: true
                            spacing: 12
                            Heading { text: Theme.english?"Instant Replay":"即时回放" }
                            CompactCheckBox {
                                text: Theme.english?"Record this canvas and new documents":"录制当前画布，并默认录制新文档"
                                checked: PaintClient.replay.recording
                                onClicked: PaintClient.replay.setDefaultRecording(checked)
                            }
                            Note { text: Theme.english?"Replay is embedded when you save a DVS project. Clear it before sharing if needed.":"保存 DVS 工程时会嵌入回放。分享工程前可在工具菜单中清除录制并重新保存。" }
                            Rule {}
                            CompactCheckBox {
                                text: Theme.english?"Compatibility mode":"兼容模式"
                                checked: PaintClient.replay.compatibility
                                enabled: !PaintClient.replay.busy
                                onClicked: PaintClient.replay.compatibility=checked
                            }
                            Note { text: Theme.english?"If recording isn’t working correctly, try enabling compatibility mode.":"如果录制出现问题，请尝试开启兼容模式。" }
                            Heading { text: Theme.english?"Recording resolution":"录制分辨率" }
                            Option {
                                model: ["720p","1080p","1440p","2160p"]
                                currentIndex: [720,1080,1440,2160].indexOf(PaintClient.replay.resolution)
                                onActivated: i => PaintClient.replay.resolution=[720,1080,1440,2160][i]
                            }
                            Note { text: Theme.english?"Fit within the selected frame without upscaling. Higher resolutions use more storage.":"按画布比例适配所选尺寸，小图不会放大。分辨率越高，占用的磁盘空间越大。" }

                        }
                        ColumnLayout {
                            visible: root.section === 0
                            Layout.fillWidth: true; spacing: 10
                            Heading { text: Theme.t("计算设备") }
                            Option {
                                id: computeDevice
                                objectName: "computeDevice"
                                model: PaintClient.computeHardware
                                textRole: "name"; valueRole: "id"
                                enabled: !PaintClient.computeBusy && !PaintClient.drawing && !PaintClient.liquifyActive && !PaintClient.transformActive && !PaintClient.layerEditBusy
                                currentIndex: -1
                                onModelChanged: Qt.callLater(root.syncComputeSelection)
                                onCountChanged: Qt.callLater(root.syncComputeSelection)
                                displayText: currentIndex >= 0 ? currentText : (count === 0 ? Theme.t("正在读取计算硬件…") : Theme.t("已保存的设备暂不可用"))
                                onActivated: root.selectedComputeDevice = currentValue
                            }
                            Note {
                                objectName: "computeStatus"
                                text: Theme.t("当前使用 ") + PaintClient.computeStatus + Theme.t("\n用于液化计算、画布及图层渲染与合成。保存后在各文档空闲时生效，无需重启。")
                            }
                            Rule {}
                            Heading { text: Theme.t("渲染内存") }
                            Amount { id: renderMemory; label: Theme.t("内存预算"); unit: "MiB"; from: 512; to: 1048576; stepSize: 256 }
                            Amount { id: renderGpu; label: Theme.t("显存预算"); unit: "MiB"; from: 0; to: 1048576; stepSize: 128 }
                            Note { text: Theme.t("显存设为 0 时自动分配。内存预算在下次启动时生效。") }
                            Rule {}
                            Heading { text: Theme.t("任务反馈") }
                            Amount { id: taskProgressDelay; objectName: "taskProgressDelay"; label: Theme.t("显示进度的延迟"); unit: Theme.t("毫秒"); from: 0; to: 10000; stepSize: 100 }
                            Note { text: Theme.t("任务耗时超过此值才显示进度。设为 0 可立即显示。") }
                        }
                        ColumnLayout {
                            visible: root.section === 4
                            Layout.fillWidth: true; spacing: 10
                            Heading { text: Theme.t("暂存目录") }
                            CompactTextField {
                                id: storageDirectory; objectName: "storageDirectory"
                                placeholderText: Theme.t("默认：") + (PaintClient.storageInfo.systemDirectory || Theme.t("系统临时目录"))
                                placeholderTextColor: Theme.muted
                                horizontalAlignment: Text.AlignLeft
                                Layout.fillWidth: true; Layout.minimumWidth: 0
                                implicitHeight: 30; leftPadding: 10; rightPadding: 10; font.pixelSize: 11
                                enabled: !PaintClient.storageBusy
                                background: Rectangle { radius: 6; color: Theme.input }
                            }
                            RowLayout {
                                Layout.alignment: Qt.AlignRight
                                SettingsButton { objectName: "useSystemStorageDirectory"; text: Theme.t("使用系统目录"); enabled: !PaintClient.storageBusy; onClicked: storageDirectory.text = "" }
                                SettingsButton { text: Theme.t("选择目录…"); enabled: !PaintClient.storageBusy; onClicked: folder.open() }
                            }
                            Note {
                                text: PaintClient.storageBusy ? Theme.t("正在检查暂存盘…") : PaintClient.storageMessage ||
                                      (PaintClient.storageInfo.availableGiB === undefined ? Theme.t("暂存设置在下次启动时生效。")
                                       : Theme.t("当前磁盘可用 ") + Number(PaintClient.storageInfo.availableGiB).toFixed(2) + Theme.t(" GiB，已清理 ") + Number(PaintClient.storageInfo.removedRuns || 0) + Theme.t(" 个残留目录。"))
                            }
                            Rule {}
                            Heading { text: Theme.t("缓存与空间") }
                            Amount { id: storageMemory; objectName: "storageMemory"; label: Theme.t("图块缓存"); unit: "MiB"; from: 64; to: 1048576; stepSize: 256; enabled: !PaintClient.storageBusy }
                            Amount { id: storageScratch; objectName: "storageScratch"; label: Theme.t("单文档瓦片暂存上限"); unit: "GiB"; from: 1; to: 64; enabled: !PaintClient.storageBusy }
                            Amount { id: storageReserve; objectName: "storageReserve"; label: Theme.t("预留磁盘空间"); unit: "MiB"; from: 0; to: 16384; stepSize: 256; enabled: !PaintClient.storageBusy }
                            Note { text: Theme.t("暂存目录和缓存设置保存后，下次启动生效。") }
                        }
                        ColumnLayout {
                            visible: root.section === 1
                            Layout.fillWidth: true; spacing: 12
                            Heading { text: Theme.t("撤销与重做") }
                            Amount { id: historyLimit; objectName: "historyLimit"; label: Theme.t("历史记录上限"); unit: Theme.t("步"); from: 60; to: 1000; stepSize: 10; enabled: !PaintClient.drawing }
                            Note { text: Theme.t("应用后会裁剪已打开文档中超出上限的最早记录。裁剪后的边界不再显示为“初始状态”。") }
                            SettingsButton {
                                text: Theme.t("立即应用上限"); enabled: !PaintClient.drawing
                                onClicked: { PaintClient.historyLimit = historyLimit.value; PaintClient.applyHistoryLimit() }
                            }
                        }
                        ColumnLayout {
                            visible: root.section === 2
                            Layout.fillWidth: true; spacing: 12
                            Heading { text: Theme.t("语言 / Language") }
                            Option {
                                objectName:"interfaceLanguage"
                                model:["简体中文","English"]
                                currentIndex:Theme.english ? 1 : 0
                                onActivated:index=>Theme.setEnglish(index===1)
                            }
                            Heading { text: Theme.t("界面缩放（DPI）") }
                            RowLayout {
                                Layout.fillWidth:true
                                Option {
                                    id:uiScale
                                    objectName:"interfaceScale"
                                    readonly property var steps:[100,110,115,120,125,130,140,150,175]
                                    model:steps.map(n=>n+"%"+(n===125?Theme.t("（默认）"):""))
                                    currentIndex:steps.indexOf(Workspace.interfaceScale)
                                    onActivated:index=>Workspace.interfaceScale=steps[index]
                                }
                                SettingsButton {
                                    text:Theme.t("恢复默认")
                                    enabled:Workspace.interfaceScale!==125
                                    onClicked:Workspace.interfaceScale=125
                                }
                            }
                            Note {text:Theme.t("在系统缩放基础上调整菜单、面板和窗口大小。自动保存，重启 DrawVerse 后生效，不改变文档分辨率。")}
                            Heading { text: Theme.t("工作区") }
                            CompactCheckBox {
                                objectName: "developerConsoleToggle"
                                text: Theme.t("开发者控制台")
                                font.pixelSize: 11
                                checked: Workspace.developerConsole
                                onToggled: Workspace.developerConsole = checked
                            }
                            Note { text: Theme.t("显示或隐藏开发者控制台。更改立即生效。") }
                        }
                        RowLayout {
                            visible: root.section === 5
                            Layout.fillWidth: true
                            Layout.topMargin: 8
                            spacing: 18
                            Image {
                                source: "../assets/logo.png"
                                Layout.preferredWidth: 58
                                Layout.preferredHeight: 58
                                Layout.alignment: Qt.AlignTop
                                fillMode: Image.PreserveAspectFit
                                mipmap: true
                            }
                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 10
                                Label {
                                    text: "DrawVerse  " + Qt.application.version
                                    font: Theme.dialogTitleFont
                                    color: Theme.strongText
                                }
                                Label {
                                    readonly property string repo: "https://github.com/MoHanFox/DrawVerse"
                                    text: repo
                                    color: "#80b8ff"
                                    font.pixelSize: 12
                                    font.underline: linkArea.containsMouse
                                    MouseArea {
                                        id: linkArea
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: Qt.openUrlExternally(parent.repo)
                                    }
                                }
                                Rule {}
                                Heading { text: Theme.english ? "Author" : "作者" }
                                Note { text: Theme.english ? "MoHanFox and contributors" : "MoHanFox 以及贡献者" }
                                Heading { text: Theme.english ? "License" : "许可协议" }
                                Note { text: "Creative Commons BY-NC-SA 4.0 International" }
                                Rule {}
                                Note {
                                    text: Theme.english ? "Built with Rust and Qt Quick for digital painting."
                                                        : "基于 Rust 和 Qt Quick 构建的数字绘画软件。"
                                }
                                Note {
                                    text: Theme.english ? "Thank you to everyone who contributes code, artwork and feedback."
                                                        : "感谢每一位贡献代码、作品和使用反馈的创作者。"
                                }
                            }
                        }
                        ColumnLayout {
                            visible: root.section === 3
                            Layout.fillWidth: true; spacing: 12
                            Heading { text: Theme.t("手绘板输入") }
                            Option {
                                objectName: "tabletInputApi"
                                readonly property var modes: ["auto", "windows-ink", "wintab"]
                                model: [Theme.t("自动（优先 WinTab）"), "Windows Ink", "WinTab"]
                                currentIndex: Math.max(0, modes.indexOf(PaintClient.tabletInputMode))
                                onActivated: PaintClient.tabletInputMode = modes[currentIndex]
                            }
                            Note {
                                objectName: "tabletInputStatus"
                                text: Theme.t("当前输入 ") + PaintClient.tabletInputBackend + Theme.t("。更改后重启生效。自动模式在 WinTab 驱动不可用时使用 Windows Ink。")
                            }
                            Rule {}
                            Heading { text: Theme.t("画笔、橡皮与涂抹") }
                            Option {
                                objectName: "brushToolIsolation"
                                model: [Theme.t("共用笔刷参数"), Theme.t("仅独立设置大小、不透明度和流量"), Theme.t("各自独立设置全部参数")]
                                currentIndex: PaintClient.brushLibrary.toolIsolation
                                enabled: !PaintClient.drawing && PaintClient.brushLibraryReady
                                onActivated: PaintClient.brushLibrary.toolIsolation = currentIndex
                            }
                            Note { text: Theme.t("切换时用当前参数初始化三个工具。每个工具始终记住自己的笔刷，名称、分组和资源库共用。") }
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
                visible: root.section !== 5
                text: PaintClient.storageBusy || PaintClient.computeBusy ? Theme.t("正在处理设置…")
                    : PaintClient.storageMessage || (root.section === 2 || root.section === 3 || root.section === 6 ? Theme.t("本页更改自动保存") : Theme.t("保存设置会应用所有页面的更改"))
            }
            Item { visible: root.section === 5; Layout.fillWidth: true }
            SettingsButton { horizontalPadding: 17; text: Theme.t("关闭"); onClicked: root.close() }
            SettingsButton {
                primary: true
                horizontalPadding: 17
                visible: root.section !== 5
                objectName: "saveStorageSettings"; text: Theme.t("保存设置"); enabled: !PaintClient.storageBusy && !PaintClient.computeBusy && !PaintClient.drawing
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
        title: Theme.t("选择暂存目录")
        onAccepted: storageDirectory.text = PaintClient.localFolderPath(selectedFolder)
    }
}

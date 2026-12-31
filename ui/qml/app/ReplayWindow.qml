import QtQuick
import DrawVerse 1.0
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs as FileDialogs
import "../theme"
import "../controls"
import "../preferences"

Popup {
    id: player
    objectName: "instantReplay"
    parent: Overlay.overlay
    anchors.centerIn: parent
    width: Math.min(1120, parent.width - 32)
    height: Math.min(800, parent.height - 32)
    padding: 16
    modal: true
    focus: true
    closePolicy: Popup.CloseOnEscape
    background: Rectangle { radius: 10; color: Theme.surface; border.color: Theme.controlEdge }
    property var recorder: PaintClient.replay
    readonly property bool direct: recorder && recorder.gpuMode
    property string renderError: ""
    onDirectChanged: { playing=false; index=0;renderError="" }
    property int index: 0
    property bool playing: false
    readonly property int total: recorder ? recorder.count : 0
    function label(zh,en) {return Theme.english ? en : zh}
    function time(i) {
        const s = Math.floor(i / 30)
        return String(Math.floor(s/60)).padStart(2,"0")+"∶"+String(s%60).padStart(2,"0")
    }
    function seek(i) {
        index = Math.max(0,Math.min(total-1,i))
    }
    function toggle() {
        if (total<2) return
        if (!playing && index>=total-1) index=0
        playing=!playing
    }
    onOpened: { index=0; playing=total>1 }
    onClosed: playing=false
    onTotalChanged: if(index>=total)seek(total-1)
    Timer {
        running: player.playing && player.visible
        interval: 33
        repeat: true
        onTriggered: {
            if (preview.status===Image.Loading) return
            if (player.index>=player.total-1) player.playing=false
            else player.seek(player.index+[1,2,4,8][speed.currentIndex])
        }
    }
    FileDialogs.FileDialog {
        id: output
        title: player.label("导出回放","Export replay")
        fileMode: FileDialogs.FileDialog.SaveFile
        nameFilters: ["MP4 (*.mp4)"]
        defaultSuffix: "mp4"
        onAccepted: player.recorder.exportVideo(selectedFile,[24,30,60][rate.currentIndex],
                       (duration.currentIndex===4?Number(customTime.text):[0,15,30,60][duration.currentIndex]),ending.checked?2:0)
    }
    Popup {
        id: confirm
        anchors.centerIn: parent
        padding: 20
        modal:true
        background: Rectangle { radius: 8; color: Theme.raised; border.color: Theme.controlEdge }
        contentItem: ColumnLayout {
            spacing: 15
            Label {text:player.label("清除该画布的全部回放帧？此操作无法撤销。","Delete all replay frames? This cannot be undone.");color:Theme.strongText}
            RowLayout {
                Layout.alignment:Qt.AlignRight
                SettingsButton {text:Theme.t("取消");onClicked:confirm.close()}
                SettingsButton {text:player.label("清除","Clear");onClicked:{player.playing=false;player.recorder.clear();confirm.close()}}
            }
        }
    }
    contentItem: ColumnLayout {
        spacing:12
        RowLayout {
            Label {text:player.label("即时回放","Instant Replay");font.bold:true;font.pixelSize:16;color:Theme.strongText}
            Label {text:PaintClient.documentName;Layout.fillWidth:true;elide:Text.ElideMiddle;color:Theme.muted}
            CompactCheckBox {
                text:player.label("零回读（实验）","Zero readback (Beta)")
                checked:player.direct
                enabled:!player.recorder.busy
                onClicked:player.recorder.gpuMode=checked
            }
            CompactCheckBox {text:player.label("录制当前画布","Record canvas");checked:player.recorder.recording;onClicked:player.recorder.recording=checked}
            SettingsButton {text:player.label("清除记录","Clear frames");enabled:player.total>0 && !player.recorder.busy;onClicked:confirm.open()}
            SettingsButton {text:Theme.t("完成");onClicked:player.close()}
        }
        Rectangle {
            Layout.fillWidth:true; Layout.fillHeight:true; Layout.minimumHeight:40
            color:"#151618";radius:5
            Loader {
                anchors.fill:parent
                active:player.direct && player.visible && player.total>0
                sourceComponent: Component {
                    ReplaySurface {
                        recorder:player.recorder
                        index:player.index
                        onUnavailable: reason=>{ player.playing=false;player.renderError=reason }
                    }
                }
            }
            Image {
                visible:!player.direct
                id:preview
                anchors.fill:parent
                fillMode:Image.PreserveAspectFit
                asynchronous:true
                cache:false
                retainWhileLoading:true
                source:!player.direct && player.visible && player.total ? player.recorder.frameAt(player.index) : ""
            }
            Label {
                anchors.centerIn:parent
                visible:!player.total
                color:Theme.muted
                text:player.direct && player.recorder.recording ? player.label("等待 GPU 合成画面，请返回画布绘制","Waiting for GPU composition. Return to the canvas to draw.") : player.recorder.recording ? player.label("录制已开启，开始绘画即可生成回放","Recording is on. Start drawing to create a replay.")
                    : player.label("开启录制后，新的绘画过程会保存在本机","Enable recording to save new drawing steps locally.")
            }
        }
        RowLayout {
            SettingsButton {text:player.playing?player.label("暂停","Pause"):player.label("播放","Play");enabled:player.total>1;onClicked:player.toggle()}
            SettingsButton {text:"‹";enabled:player.index>0;onClicked:{player.playing=false;player.seek(player.index-1)}}
            SettingsButton {text:"›";enabled:player.index+1<player.total;onClicked:{player.playing=false;player.seek(player.index+1)}}
            Slider {
                id:track
                Layout.fillWidth:true;from:0;to:Math.max(1,player.total-1);stepSize:1
                value:player.index;enabled:player.total>1
                onMoved:{player.playing=false;player.seek(Math.round(value))}
            }
            Label {text:player.time(player.index)+" / "+player.time(player.total)+"   ·   "+player.total+player.label(" 帧"," frames");color:Theme.muted}
            CompactComboBox {id:speed;model:["1×","2×","4×","8×"];Layout.preferredWidth:70}
        }
        Label {
            visible:player.direct
            Layout.fillWidth:true
            wrapMode:Text.Wrap
            color:Theme.muted
            text:player.renderError || player.recorder.error || player.label("仅缓存近期画面，最多 600 帧。关闭工程即释放，不写入磁盘，不支持导出。取消勾选可查看原有记录。","Recent frames only (up to 600). Cleared when closed. No disk storage or export. Uncheck to view saved frames.")
        }
        RowLayout {
            visible:!player.direct
            CompactComboBox {id:duration;model:[player.label("完整回放","Full replay"),"15 s","30 s","60 s",player.label("自定义时长","Custom length")];Layout.preferredWidth:120}
            TextField {
                id:customTime;visible:duration.currentIndex===4;text:"45";Layout.preferredWidth:60
                validator:IntValidator {bottom:1;top:3600}
                horizontalAlignment:Text.AlignHCenter;selectByMouse:true;color:Theme.strongText
                background:Rectangle {radius:4;color:Theme.field;border.color:customTime.activeFocus?Theme.primaryButton:Theme.controlEdge}
            }
            Label {visible:customTime.visible;text:"s";color:Theme.muted}
            CompactComboBox {id:rate;model:["24 FPS","30 FPS","60 FPS"];currentIndex:1;Layout.preferredWidth:100}
            CompactCheckBox {id:ending;checked:true;text:player.label("片尾停留 2 秒","Hold last frame 2 s")}
            Label {
                Layout.fillWidth:true;elide:Text.ElideRight;color:player.recorder.error?"#ff776f":Theme.muted
                text:player.recorder.error || (player.recorder.progress===100?player.label("视频已导出","Video exported"):
                    player.recorder.progress>=0?player.recorder.progress+"%":"")
            }
            SettingsButton {
                text:player.label("导出视频","Export video");primary:true
                enabled:player.total>0 && !player.recorder.busy && (!customTime.visible || customTime.acceptableInput)
                onClicked:{player.playing=false;output.open()}
            }
        }
    }
}

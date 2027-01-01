import QtQuick
import DrawVerse 1.0
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs as FileDialogs
import "../theme"
import "../controls"
import "../preferences"

Window {
    id: player
    objectName: "instantReplay"
    title: label("即时回放", "Instant Replay")
    flags: Qt.Tool | Qt.FramelessWindowHint
    modality: Qt.NonModal
    color: "#101113"
    width: 1120
    height: 800
    function open() {
        if (!visible) {
            const owner = transientParent
            if (owner) {
                screen = owner.screen
                width = Math.min(1120, owner.screen.width - 32)
                height = Math.min(800, owner.screen.height - 32)
                x = owner.x + Math.round((owner.width-width)/2)
                y = owner.y + Math.round((owner.height-height)/2)
            }
            index = 0
            playing = total > 1
            show()
        }
        raise()
        requestActivate()
    }
    Shortcut { sequence: "Escape"; enabled: player.active; onActivated: player.close() }
    onVisibleChanged: if (!visible) playing = false
    property var recorder: PaintClient.replay
    readonly property bool direct: recorder && recorder.gpuMode && index>=recorder.cached
    property string renderError: ""
    onDirectChanged: renderError=""
    property int index: 0
    property bool playing: false
    readonly property int total: recorder ? recorder.count : 0
    function label(zh,en) {return Theme.english ? en : zh}
    readonly property int framesPerSecond: 30
    function time(i) {
        const s = Math.floor(i / framesPerSecond)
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
    onTotalChanged: if(index>=total)seek(total-1)
    Timer {
        running: player.playing && player.visible
        interval: Math.round(1000 / player.framesPerSecond)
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

    Item {
        anchors.fill: parent
        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: top.bottom
            anchors.bottom: bar.top
            clip: true
            TapHandler { onTapped: player.toggle() }
            color:"#101113"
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
        Pane {
            id:top
            anchors.top:parent.top; width:parent.width; padding:12;hoverEnabled:true
            background:Rectangle{color:"#191b1f"}
            DragHandler {
                target: null
                onActiveChanged: if (active) player.startSystemMove()
            }
            contentItem:RowLayout {
                Label { text:player.label("即时回放","Instant Replay");font.bold:true;font.pixelSize:15;color:"white" }
                Label { text:PaintClient.documentName;Layout.fillWidth:true;elide:Text.ElideMiddle;color:Theme.muted }
                SettingsButton {text:"×";font.pixelSize:19;flatAction:true;onClicked:player.close()}
            }
        }
        Pane {
            id:bar
            anchors.bottom:parent.bottom; width:parent.width; padding:14;hoverEnabled:true
            background:Rectangle{color:"#191b1f"}
            contentItem:ColumnLayout {
                spacing:10
        RowLayout {
            IconButton {
                glyph: "replayBack"
                tooltip: player.label("后退 1 秒", "Back 1 second")
                enabled: player.index > 0
                onClicked: { player.playing=false; player.seek(player.index-player.framesPerSecond) }
            }
            IconButton {
                glyph: player.playing ? "replayPause" : "replayPlay"
                tooltip: player.playing ? player.label("暂停","Pause") : player.label("播放","Play")
                enabled: player.total > 1
                onClicked: player.toggle()
            }
            IconButton {
                glyph: "replayForward"
                tooltip: player.label("前进 1 秒", "Forward 1 second")
                enabled: player.index+1 < player.total
                onClicked: { player.playing=false; player.seek(player.index+player.framesPerSecond) }
            }
            CompactSlider {
                id:track
                Layout.fillWidth:true;from:0;to:Math.max(1,player.total-1);stepSize:1
                value:player.index;enabled:player.total>1
                onMoved:{player.playing=false;player.seek(Math.round(value))}
            }
            Label {text:player.time(player.index)+" / "+player.time(player.total)+"   ·   "+player.total+player.label(" 帧"," frames");color:Theme.muted}
            CompactComboBox {id:speed;model:["1×","2×","4×","8×"];Layout.preferredWidth:70}
        }
        RowLayout {
            Layout.fillWidth:true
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
                text:player.renderError || player.recorder.error || (player.recorder.progress===100?player.label("视频已导出","Video exported"):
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
    }
}

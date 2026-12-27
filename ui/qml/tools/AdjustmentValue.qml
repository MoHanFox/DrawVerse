import QtQuick
import QtQuick.Controls
import "../theme"
TextField {
    id: root
    property real value: 0
    property real from: 0
    property real to: 255
    property int decimals: 0
    property string unit: ""
    signal edited(real number)
    implicitWidth: 78; implicitHeight: 24
    color: Theme.text; font.pixelSize: 10
    horizontalAlignment: TextInput.AlignHCenter
    selectByMouse: true
    inputMethodHints: Qt.ImhFormattedNumbersOnly
    text: Number(value).toFixed(decimals)
    rightPadding: unit.length ? 24 : 6; leftPadding: 6
    validator: DoubleValidator {bottom: root.from; top: root.to; decimals: root.decimals; locale: "C"}
    background: Rectangle {color: Theme.field; radius: 4; border.color: root.activeFocus ? Theme.primaryButton : Theme.controlEdge}
    Label {anchors.right: parent.right; anchors.rightMargin: 7; anchors.verticalCenter: parent.verticalCenter; text: root.unit; color: Theme.muted}
    onTextEdited: if(acceptableInput) edited(Math.max(from,Math.min(to,Number(text))))
    onActiveFocusChanged: if(!activeFocus) text=Number(value).toFixed(decimals)
    onEditingFinished: {if(acceptableInput) edited(Number(text)); text=Number(value).toFixed(decimals)}
    onValueChanged: if(!activeFocus) text=Number(value).toFixed(decimals)
}

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs as Dialogs
import "../theme"
import "../controls"
import "../preferences"

RowLayout {
    id:bar
    required property var editor
    spacing:8
    Icon {name:"typeTool";Layout.preferredWidth:17;Layout.preferredHeight:17}
    Label {text:"文字";color:Theme.text}
    Rectangle {width:1;height:22;color:Theme.line}
    CompactComboBox {
        Layout.preferredWidth:174;model:bar.visible?Qt.fontFamilies():[]
        currentIndex:bar.editor?model.indexOf(bar.editor.family):-1
        onActivated:bar.editor.apply("family",currentText)
    }
    TextField {
        id:sizeField;Layout.preferredWidth:68;Layout.preferredHeight:24
        text:bar.editor?String(bar.editor.pixels):"";color:Theme.strongText;selectByMouse:true
        horizontalAlignment:Text.AlignHCenter
        validator:IntValidator {bottom:1;top:8192}
        background:Rectangle {radius:4;color:Theme.field;border.color:sizeField.activeFocus?Theme.primaryButton:Theme.controlEdge}
        onEditingFinished:if(bar.visible && acceptableInput && Number(text)!==bar.editor.pixels)bar.editor.apply("size",Number(text))
    }
    Label {text:"px";color:Theme.muted}
    CompactComboBox {
        Layout.preferredWidth:94;model:["左对齐","居中","右对齐"]
        currentIndex:bar.editor?bar.editor.alignment:0
        onActivated:bar.editor.alignment=currentIndex
    }
    Rectangle {
        width:34;height:21;radius:3;color:bar.editor?bar.editor.ink:"white";border.color:Theme.controlEdge
        MouseArea {anchors.fill:parent;onClicked:{picker.selectedColor=bar.editor.ink;picker.open()}}
        Dialogs.ColorDialog {id:picker;title:"文字颜色";onAccepted:bar.editor.apply("color",selectedColor)}
    }
    SettingsButton {text:"编辑当前文字";visible:!!bar.editor && bar.editor.editable && !bar.editor.drafting;onClicked:bar.editor.begin(0,0,true)}
    SettingsButton {text:"取消";onClicked:bar.editor.finish(false)}
    SettingsButton {text:"确定";primary:true;enabled:!!bar.editor && bar.editor.drafting;onClicked:bar.editor.finish(true)}
    Item {Layout.fillWidth:true}
}

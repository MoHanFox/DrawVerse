import QtQuick
import QtQuick.Controls
import QtQuick.Window
import QtQuick.Layouts
import DrawVerse 1.0
import "../theme"
import "../color/Lab.js" as Lab
import "../controls"
import "../preferences"
import "../windows"

RowLayout {
    id:bar
    required property var editor
    spacing:8
    Icon {name:"typeTool";Layout.preferredWidth:17;Layout.preferredHeight:17}
    Label {text:Theme.t("文字");color:Theme.text}
    Rectangle {width:1;height:22;color:Theme.line}
    Button {
        id:fontButton;Layout.preferredWidth:176;Layout.preferredHeight:25
        contentItem:Label {text:bar.editor?bar.editor.family:"";color:Theme.text;elide:Text.ElideRight;rightPadding:18;verticalAlignment:Text.AlignVCenter}
        background:Rectangle {radius:4;color:Theme.field;border.color:fonts.visible?Theme.primaryButton:Theme.controlEdge
            Icon {name:"down";width:12;height:12;anchors.right:parent.right;anchors.rightMargin:6;anchors.verticalCenter:parent.verticalCenter}
        }
        onClicked:if(fonts.visible)fonts.close();else Qt.callLater(()=>fonts.open())
        Popup {
            id:fonts;popupType:Popup.Window;focus:true;closePolicy:Popup.CloseOnEscape | Popup.CloseOnPressOutside;y:fontButton.height+4;width:430;height:Math.min(600,bar.Window.height-110);padding:8
            background:Rectangle {radius:7;color:Theme.surface;border.color:Theme.controlEdge}
            property var families:[]
            property var favorites:[]
            property var menuWindow:null
            readonly property var matches:families.filter(f=>f.toLowerCase().includes(search.text.toLowerCase()))
            readonly property var pinned:matches.filter(f=>favorites.includes(f))
            function toggleFavorite(name){
                const selected=fontList.model[fontList.currentIndex]
                favorites=favorites.includes(name)?favorites.filter(f=>f!==name):favorites.concat([name])
                Workspace.setFavoriteFonts(favorites)
                fontList.currentIndex=fontList.model.indexOf(selected)
                fontList.positionViewAtBeginning()
            }
            onOpened:{
                if(!families.length)families=Qt.fontFamilies()
                favorites=Array.from(Workspace.favoriteFonts())
                menuWindow=contentItem.Window.window
                Workspace.watchMenuWindow(menuWindow,true)
                Qt.callLater(()=>{if(fonts.visible)Workspace.promoteMenuWindow(fonts.contentItem)})
                search.clear()
                fontList.currentIndex=Math.max(0,fontList.model.indexOf(bar.editor.family))
                fontList.positionViewAtIndex(fontList.currentIndex,ListView.Center)
                search.forceActiveFocus()
            }
            onClosed:{if(menuWindow)Workspace.watchMenuWindow(menuWindow,false);menuWindow=null;if(bar.editor)bar.editor.resumeInput()}
            function choose(){
                if(fontList.currentIndex<0 || !fontList.count)return
                const family=fontList.model[fontList.currentIndex]
                close()
                bar.editor.apply("family",family)
            }
            ColumnLayout {
                anchors.fill:parent
                TextField {
                    id:search;Layout.fillWidth:true
                    Keys.onDownPressed:fontList.incrementCurrentIndex()
                    Keys.onUpPressed:fontList.decrementCurrentIndex()
                    onTextEdited:fontList.currentIndex=0
                    onAccepted:fonts.choose()
                    placeholderText:Theme.t("搜索字体    ·    右键收藏或取消收藏");color:Theme.text;placeholderTextColor:Theme.muted
                    background:Rectangle {radius:4;color:Theme.field;border.color:Theme.controlEdge}
                }
                ListView {
                    id:fontList;Layout.fillWidth:true;Layout.fillHeight:true;clip:true
                    model:fonts.pinned.concat(fonts.matches.filter(f=>!fonts.favorites.includes(f)))
                    DropScroll {id:rail;view:fontList}
                    delegate:ItemDelegate {
                        required property string modelData
                        required property int index
                        width:fontList.width-(rail.visible?12:0);height:34;hoverEnabled:true
                        Rectangle {width:parent.width;height:1;color:Theme.controlEdge;visible:index>0 && index===fonts.pinned.length}
                        MouseArea {
                            anchors.fill:parent;acceptedButtons:Qt.RightButton
                            onClicked:fonts.toggleFavorite(modelData)
                        }
                        background:Rectangle {radius:3;color:parent.hovered || parent.index===fontList.currentIndex?Theme.hover:bar.editor && parent.modelData===bar.editor.family?Theme.selected:"transparent"}
                        contentItem:RowLayout {
                            Label {Layout.preferredWidth:200;elide:Text.ElideRight;color:Theme.text;text:(index<fonts.pinned.length?"★  ":"")+modelData}
                            Label {Layout.fillWidth:true;elide:Text.ElideRight;font.family:modelData;font.pixelSize:18;color:Theme.strongText;text:"DrawVerse"}
                        }
                        onClicked:{fontList.currentIndex=index;fonts.choose()}
                    }
                }
            }
        }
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
    Repeater {
        model:6
        delegate:IconButton {
            required property int index
            Layout.preferredWidth:26;Layout.preferredHeight:26;padding:5
            glyph:["typeLeft","typeCenter","typeRight","typeTop","typeMiddle","typeBottom"][index]
            tooltip:[Theme.t("左对齐"),Theme.t("水平居中"),Theme.t("右对齐"),Theme.t("顶部对齐"),Theme.t("垂直居中"),Theme.t("底部对齐")][index]
            focusPolicy:Qt.NoFocus;checkable:true
            checked:!!bar.editor && (index<3?bar.editor.alignment===index:bar.editor.vertical===index-3)
            onClicked:if(index<3)bar.editor.alignment=index;else bar.editor.vertical=index-3
        }
    }
    Repeater {
        model:2
        delegate:RowLayout {
            required property int index
            Label {text:index?Theme.t("行距"):Theme.t("字距");color:Theme.muted}
            TextField {
                Layout.preferredWidth:52;Layout.preferredHeight:24
                text:bar.editor?String(index?bar.editor.leading:bar.editor.tracking):"0"
                color:Theme.strongText;selectByMouse:true;horizontalAlignment:Text.AlignHCenter
                validator:IntValidator {bottom:-200;top:2000}
                background:Rectangle {radius:4;color:Theme.field;border.color:parent.activeFocus?Theme.primaryButton:Theme.controlEdge}
                onEditingFinished:if(bar.visible && acceptableInput)bar.editor.spacing(index?bar.editor.tracking:Number(text),index?Number(text):bar.editor.leading)
            }
        }
    }
    Rectangle {
        width:34;height:21;radius:3;color:picker.visible && picker.previewEnabled?picker.tint:bar.editor?bar.editor.ink:"white";border.color:Theme.controlEdge
        MouseArea {anchors.fill:parent;onClicked:{picker.openColor(bar.editor.ink)}}
        SharedColorPicker {
            id:picker
            transientParent:bar.Window.window
            onPreviewChanged:(enabled,value)=>{if(bar.editor)bar.editor.previewColor(enabled,value)}
            onVisibleChanged:if(!visible && bar.editor)bar.editor.resumeInput()
            onAcceptedColor:value=>bar.editor.apply("color",value)
        }
    }
    SettingsButton {text:Theme.t("编辑当前文字");visible:!!bar.editor && bar.editor.editable && !bar.editor.drafting;onClicked:bar.editor.begin(0,0,true)}
    SettingsButton {text:Theme.t("取消");enabled:!!bar.editor && bar.editor.hasText;onClicked:bar.editor.finish(false)}
    SettingsButton {text:Theme.t("确定");primary:true;enabled:!!bar.editor && bar.editor.hasText;onClicked:bar.editor.finish(true)}
    Item {Layout.fillWidth:true}
}

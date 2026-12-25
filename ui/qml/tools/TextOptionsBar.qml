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
    Label {text:"文字";color:Theme.text}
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
                    placeholderText:"搜索字体    ·    右键收藏或取消收藏";color:Theme.text;placeholderTextColor:Theme.muted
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
            tooltip:["左对齐","水平居中","右对齐","顶部对齐","垂直居中","底部对齐"][index]
            focusPolicy:Qt.NoFocus;checkable:true
            checked:!!bar.editor && (index<3?bar.editor.alignment===index:bar.editor.vertical===index-3)
            onClicked:if(index<3)bar.editor.alignment=index;else bar.editor.vertical=index-3
        }
    }
    Repeater {
        model:2
        delegate:RowLayout {
            required property int index
            Label {text:index?"行距":"字距";color:Theme.muted}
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
        width:34;height:21;radius:3;color:picker.visible && preview.checked?picker.tint:bar.editor?bar.editor.ink:"white";border.color:Theme.controlEdge
        MouseArea {anchors.fill:parent;onClicked:{picker.contentItem.forceActiveFocus();picker.original=bar.editor.ink;picker.readColor(picker.original);picker.show();picker.requestActivate()}}
        PanelWindow {
            id:picker
            property color original:"white"
            ColorWheel {id:hueSolver;visible:false}
            property real hue:0
            property real sat:0
            property real value:1
            readonly property color tint:Qt.hsva(hue,sat,value,1)
            readonly property var channels:[hue*360,sat*100,value*100,tint.r*255,tint.g*255,tint.b*255].concat(Lab.fromColor(tint))
            function readColor(c){
                if(c.hsvHue>=0)hue=c.hsvHue
                sat=c.hsvSaturation
                value=c.hsvValue
            }
            function change(i,n){
                if(i===0)hue=n/360
                else if(i===1)sat=n/100
                else if(i===2)value=n/100
                else if(i>=6)readColor(Lab.withChannel(channels.slice(6),i-6,n))
                else readColor(Qt.rgba(i===3?n/255:tint.r,i===4?n/255:tint.g,i===5?n/255:tint.b,1))
            }
            flags:Qt.Dialog|Qt.FramelessWindowHint;modality:Qt.ApplicationModal
            transientParent:bar.Window.window;width:542;height:470;color:"transparent";title:"拾色器"
            function updatePreview(){
                if(bar.editor)bar.editor.previewColor(visible && preview.checked,tint)
            }
            onVisibleChanged:{
                updatePreview()
                if(!visible && bar.editor)bar.editor.resumeInput()
            }
            onTintChanged:if(visible)updatePreview()
            Rectangle {y:28;width:parent.width;height:parent.height-28;color:Theme.surface}
            Rectangle {
                width:parent.width;height:28;color:Theme.floatingPanelBar
                Label {anchors.left:parent.left;anchors.leftMargin:12;anchors.verticalCenter:parent.verticalCenter;text:picker.title;color:Theme.text;font.pixelSize:Theme.controlSize}
                MouseArea {anchors.fill:parent;anchors.rightMargin:28;onPressed:picker.startSystemMove()}
                ToolButton {
                    id:closeButton;anchors.right:parent.right;width:28;height:28;hoverEnabled:true
                    background:Rectangle {color:closeButton.hovered?"#e81123":"transparent"}
                    contentItem:Text {text:"×";color:closeButton.hovered?"white":Theme.text;font.pixelSize:16;horizontalAlignment:Text.AlignHCenter;verticalAlignment:Text.AlignVCenter}
                    onClicked:picker.hide()
                }
            }
            ColumnLayout {
                anchors.fill:parent;anchors.margins:14;anchors.topMargin:40;spacing:12
                RowLayout {
                    spacing:15
                    Rectangle {
                        Layout.preferredWidth:348;Layout.preferredHeight:348
                        gradient:Gradient {
                            orientation:Gradient.Horizontal
                            GradientStop {position:0;color:"white"}
                            GradientStop {position:1;color:Qt.hsva(picker.hue,1,1,1)}
                        }
                        Rectangle {
                            anchors.fill:parent
                            gradient:Gradient {
                                GradientStop {position:0;color:"#00000000"}
                                GradientStop {position:1;color:"black"}
                            }
                        }
                        Rectangle {
                            x:picker.sat*parent.width-6;y:(1-picker.value)*parent.height-6
                            width:12;height:12;radius:6;color:"transparent";border.color:"black"
                            Rectangle {anchors.fill:parent;anchors.margins:1;radius:5;color:"transparent";border.color:"white"}
                        }
                        MouseArea {
                            anchors.fill:parent;cursorShape:Qt.CrossCursor
                            function pick(m){
                                picker.contentItem.forceActiveFocus()
                                const saturation=Math.max(0,Math.min(1,m.x/width))
                                if(m.modifiers & Qt.ControlModifier){
                                    const next=hueSolver.shiftSaturation(picker.tint,picker.hue,saturation)
                                    picker.sat=next.hsvSaturation
                                    picker.value=next.hsvValue
                                }else{
                                    hueSolver.endHueDrag()
                                    picker.sat=saturation
                                    picker.value=Math.max(0,Math.min(1,1-m.y/height))
                                }
                            }
                            onPressed:m=>{hueSolver.endHueDrag();pick(m)}
                            onReleased:hueSolver.endHueDrag()
                            onCanceled:hueSolver.endHueDrag()
                            onPositionChanged:m=>{if(pressed)pick(m)}
                        }
                    }
                    Rectangle {
                        Layout.preferredWidth:18;Layout.preferredHeight:348
                        gradient:Gradient {
                            GradientStop {position:0;color:"#ff0000"}
                            GradientStop {position:1/6;color:"#ff00ff"}
                            GradientStop {position:2/6;color:"#0000ff"}
                            GradientStop {position:0.5;color:"#00ffff"}
                            GradientStop {position:4/6;color:"#00ff00"}
                            GradientStop {position:5/6;color:"#ffff00"}
                            GradientStop {position:1;color:"#ff0000"}
                        }
                        Label {x:-10;y:(1-picker.hue)*parent.height-height/2;text:"▶";color:Theme.strongText;font.pixelSize:Theme.controlSize}
                        Label {x:parent.width+2;y:(1-picker.hue)*parent.height-height/2;text:"◀";color:Theme.strongText;font.pixelSize:Theme.controlSize}
                        MouseArea {
                            anchors.fill:parent
                            function pick(m){
                                picker.contentItem.forceActiveFocus()
                                const h=Math.max(0,Math.min(1,1-m.y/height))
                                const lock=!!(m.modifiers & Qt.ControlModifier)
                                const next=hueSolver.shiftHue(picker.tint,h,lock)
                                picker.hue=h
                                if(lock){
                                    picker.sat=next.hsvSaturation
                                    picker.value=next.hsvValue
                                }
                            }
                            onPressed:m=>{hueSolver.endHueDrag();pick(m)}
                            onReleased:hueSolver.endHueDrag()
                            onCanceled:hueSolver.endHueDrag()
                            onPositionChanged:m=>{if(pressed)pick(m)}
                        }
                    }
                    ColumnLayout {
                        Layout.fillWidth:true;spacing:3
                        Label {text:"新的";color:Theme.muted;Layout.alignment:Qt.AlignHCenter}
                        Column {
                            Layout.alignment:Qt.AlignHCenter
                            Rectangle {width:76;height:24;color:picker.tint}
                            Rectangle {width:76;height:24;color:picker.original
                                MouseArea {anchors.fill:parent;onClicked:{picker.contentItem.forceActiveFocus();picker.readColor(picker.original)}}
                            }
                        }
                        Label {text:"当前";color:Theme.muted;Layout.alignment:Qt.AlignHCenter}
                        Repeater {
                            model:9
                            delegate:RowLayout {
                                required property int index
                                Label {text:"HSBRGBLab"[index];color:Theme.text;Layout.preferredWidth:16}
                                TextField {
                                    id:channel
                                    Layout.preferredHeight:23;Layout.preferredWidth:58
                                    padding:2;horizontalAlignment:Text.AlignHCenter;selectByMouse:true;color:Theme.strongText
                                    validator:IntValidator {bottom:index>=7?-128:0;top:index===0?360:index<3 || index===6?100:index>=7?127:255}
                                    function refresh(){text=String(Math.round(picker.channels[index]))}
                                    Component.onCompleted:refresh()
                                    Connections {target:picker;function onChannelsChanged(){if(!channel.activeFocus)channel.refresh()}}
                                    onTextEdited:if(acceptableInput)picker.change(index,Number(text))
                                    onEditingFinished:refresh()
                                    background:Rectangle {radius:3;color:Theme.field;border.color:channel.activeFocus?Theme.primaryButton:Theme.controlEdge}
                                }
                                Label {text:index===0?"°":index<3?"%":"";color:Theme.muted}
                            }
                        }
                        RowLayout {
                            Label {text:"#";color:Theme.text;Layout.preferredWidth:16}
                            TextField {
                                id:hexField
                                Layout.preferredWidth:78;Layout.preferredHeight:23
                                padding:2;horizontalAlignment:Text.AlignHCenter;color:Theme.strongText;selectByMouse:true
                                validator:RegularExpressionValidator {regularExpression:/[a-fA-F0-9]{6}/}
                                function refresh(){text=String(picker.tint).slice(1).toUpperCase()}
                                Component.onCompleted:refresh()
                                Connections {target:picker;function onTintChanged(){if(!hexField.activeFocus)hexField.refresh()}}
                                onTextEdited:if(acceptableInput){
                                    const rgb=parseInt(text,16)
                                    picker.readColor(Qt.rgba((rgb>>16)/255,((rgb>>8)&255)/255,(rgb&255)/255,1))
                                }
                                onEditingFinished:refresh()
                                background:Rectangle {radius:3;color:Theme.field;border.color:hexField.activeFocus?Theme.primaryButton:Theme.controlEdge}
                            }
                        }
                    }
                }
                RowLayout {
                    Layout.fillWidth:true;spacing:6
                    CompactCheckBox {id:preview;text:"预览";checked:true;onToggled:picker.updatePreview()}
                    Item {Layout.fillWidth:true}
                    SettingsButton {text:"重置";flatAction:true;Layout.preferredWidth:66;Layout.preferredHeight:28;onClicked:picker.readColor(picker.original)}
                    SettingsButton {text:"取消";Layout.preferredWidth:66;Layout.preferredHeight:28;onClicked:picker.hide()}
                    SettingsButton {text:"确定";primary:true;Layout.preferredWidth:66;Layout.preferredHeight:28;onClicked:{picker.hide();bar.editor.apply("color",picker.tint)}}
                }
            }
            Shortcut {sequence:"Escape";enabled:picker.active;onActivated:picker.hide()}
        }
    }
    SettingsButton {text:"编辑当前文字";visible:!!bar.editor && bar.editor.editable && !bar.editor.drafting;onClicked:bar.editor.begin(0,0,true)}
    SettingsButton {text:"取消";enabled:!!bar.editor && bar.editor.hasText;onClicked:bar.editor.finish(false)}
    SettingsButton {text:"确定";primary:true;enabled:!!bar.editor && bar.editor.hasText;onClicked:bar.editor.finish(true)}
    Item {Layout.fillWidth:true}
}

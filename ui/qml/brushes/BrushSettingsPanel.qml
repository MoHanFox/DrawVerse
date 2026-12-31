import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs
import "../controls"
import "../theme"

ColumnLayout {
    id:root
    objectName:"brushSettingsPanel"
    property int tipInterpretationMode:2
    property int textureInterpretationMode:0
    property int dualInterpretationMode:2
    property string wetError:""
    function setWetField(key,value){let data=Object.assign({},root.library.wetMix);data[key]=value;const ok=root.library.setWetMix(data);root.wetError=ok?"":Theme.t("湿混参数无效，未应用更改。");return ok}
    function scatterControl(field){return root.library.scatterDynamics[field]||{source:"off",minimum:0}}
    function setScatterControl(field,source){let data=Object.assign({},root.library.scatterDynamics);if(source==="off")delete data[field];else{let old=data[field]||{};data[field]={source:source,minimum:old.minimum||0};if(source==="fade")data[field].fadeSteps=old.fadeSteps||25}return root.library.setScatterDynamics(data)}
    function setScatterControlField(field,key,value){let data=Object.assign({},root.library.scatterDynamics);let control=Object.assign({},data[field]||{source:"off",minimum:0});control[key]=value;data[field]=control;return root.library.setScatterDynamics(data)}
    readonly property var library:PaintClient.brushLibrary
    property int category:0
    property int shapePage:0
    property int dualPage:0
    property string taperEnd:"start"
    readonly property bool taperRelative:library.strokeTaper[taperEnd].lengthMode==="relative"
    function setTaperLengthMode(relative){let data=Object.assign({},library.strokeTaper);let end=Object.assign({},data[taperEnd]);if(end.lengthPercent===undefined)end.lengthPercent=Math.min(10000,end.lengthPx/(library.radius*2)*100);end.lengthMode=relative?"relative":"independent";data[taperEnd]=end;return library.setStrokeTaper(data)}
    function setTaperTransparent(transparent){let opacity=Object.assign({},library.strokeTaper[taperEnd].opacity);opacity.minimum=transparent?0:1;return setTaperEndField("opacity",opacity)}
    function setTaperEndField(key,value){let data=Object.assign({},library.strokeTaper);let end=Object.assign({},data[taperEnd]);end[key]=value;data[taperEnd]=end;return library.setStrokeTaper(data)}
    readonly property string outlinePresetId:library.selectedId
    onOutlinePresetIdChanged:choosingOutlineTexture=false
    property bool choosingOutlineTexture:false
    readonly property var outline:library.strokeOutline
    function setOutlineField(key,value){let data=Object.assign({},outline);data[key]=value;return library.setStrokeOutline(data)}
    function setOutlineWidth(key,value){let width=Object.assign({},outline.width);width[key]=value;return setOutlineField("width",width)}
    function setOutlineBrush(key,value){let source=Object.assign({},outline.source);let brush=Object.assign({},source.brush);brush[key]=value;source.brush=brush;return setOutlineField("source",source)}
    function setOutlineScatter(key,value){let data=Object.assign({},outline.source.brush.scatterDynamics||{enabled:false,amount:0,bothAxes:false,count:1,countJitter:0,seed:"0000000000000000"});data[key]=value;return setOutlineBrush("scatterDynamics",data)}
    function setOutlineTexture(key,value){let source=Object.assign({},outline.source);let texture=Object.assign({},source.texture);texture[key]=value;source.texture=texture;return setOutlineField("source",source)}
    QtObject {
        id:taperControls
        readonly property var pressureDynamics: {
            let end=root.library.strokeTaper[root.taperEnd]
            let result={}
            for(let key of ["size","opacity"]){result[key]=Object.assign({},end[key]);result[key].interpolation=end[key].interpolation==="pchip"?"smooth-pchip-v1":"linear"}
            return result
        }
        signal settingsChanged()
        onPressureDynamicsChanged:settingsChanged()
        function setPressureControl(target,points,minimum,modes){let c={curve:points,minimum:minimum,interpolation:"pchip"};if(modes && modes.length)c.nodeModes=modes;return root.setTaperEndField(target,c)}
        function resetPressureControl(target){return root.setTaperEndField(target,{curve:[[0,0],[1,1]],minimum:0,interpolation:"linear"})}
    }
    readonly property var dual:library.dualBrush
    function dualModule(name) {
        if(dual[name])return dual[name]
        if(name==="sizing")return {model:"relative-size-v1",mode:"independent",diameterOffset:0,widthRule:"follow-pressure"}
        if(name==="tipDynamics")return {angleControl:"fixed",tiltRoundness:false,minimumRoundness:0.01}
        if(name==="scatterDynamics")return {enabled:false,amount:0,bothAxes:false,count:1,countJitter:0,seed:"0000000000000000"}
        return {enabled:false,size:0,minimumSize:0,angle:0,roundness:0,minimumRoundness:0.01,seed:"0000000000000000"}
    }
    function dualNominalDiameter() {
        const size=dualModule("sizing")
        return size.mode!=="relative"?dual.diameter:Math.max(1,Math.min(library.maxDiameter,size.model==="relative-ratio-v1"?library.radius*2*size.diameterRatio:library.radius*2+size.diameterOffset))
    }
    function setDualSizeMode(index) {
        let data=Object.assign({},dual),old=dualModule("sizing"),size=Object.assign({},old)
        if(index===1)size={model:"relative-ratio-v1",mode:"relative",diameterRatio:old.model==="relative-ratio-v1"?old.diameterRatio:dualNominalDiameter()/(library.radius*2),widthRule:old.widthRule}
        else if(index===2)size={model:"relative-size-v1",mode:"relative",diameterOffset:old.model==="relative-size-v1"?old.diameterOffset:Math.max(1-library.maxDiameter,Math.min(library.maxDiameter-1,dualNominalDiameter()-library.radius*2)),widthRule:old.widthRule}
        else size.mode="independent"
        data.sizing=size;return library.setDualBrush(data)
    }
    function setDualField(key,value,module) {
        let data=Object.assign({},dual)
        if(key==="enabled" && value && !data.sizing)data.sizing={model:"relative-ratio-v1",mode:"relative",diameterRatio:data.diameter/(library.radius*2),widthRule:"follow-pressure"}
        if(module){let nested=Object.assign({},dualModule(module));nested[key]=value;data[module]=nested}
        else data[key]=value
        const ok=library.setDualBrush(data);root.wetError=ok?"":Theme.t("第二笔刷参数无效，未应用更改。");return ok
    }
    function setTransferJitterField(key,value){let data=Object.assign({},library.transferJitter);data[key]=value/100;return library.setTransferJitter(data)}
    function dualScatterControl(field){return root.dualModule("scatterDynamics")[field]||{source:"off",minimum:0}}
    function setDualScatterControl(field,source){let data=Object.assign({},root.dual);let scatter=Object.assign({},root.dualModule("scatterDynamics"));if(source==="off")delete scatter[field];else{let old=scatter[field]||{};scatter[field]={source:source,minimum:old.minimum||0};if(source==="fade")scatter[field].fadeSteps=old.fadeSteps||25}data["scatterDynamics"]=scatter;return root.library.setDualBrush(data)}
    function setDualScatterControlField(field,key,value){let data=Object.assign({},root.dual);let scatter=Object.assign({},root.dualModule("scatterDynamics"));let control=Object.assign({},scatter[field]||{source:"off",minimum:0});control[key]=value;scatter[field]=control;data["scatterDynamics"]=scatter;return root.library.setDualBrush(data)}
    QtObject {
        id:dualPressure
        readonly property var pressureDynamics:root.dual.pressureDynamics || {size:{curve:[[0,0],[1,1]],minimum:0},flow:{curve:[[0,0],[1,1]],minimum:0}}
        signal settingsChanged()
        function setPressureControl(target,points,minimum,modes){return root.library.setDualPressureControl(target,points,minimum,modes || [])}
        function resetPressureControl(target){root.library.resetDualPressureControl(target)}
    }
    Connections {target:root.library;function onSettingsChanged(){dualPressure.settingsChanged()}}
    property string inspectedSource:""
    readonly property var sourceInfo:PaintClient.brushSourceInfo
    function inspectSource() {
        inspectedSource=root.library.sourceResource
        if(inspectedSource.length>0)PaintClient.inspectBrushSource()
    }
    function setTextureField(key,value) {let data=Object.assign({},root.library.texture);data[key]=value;root.library.setTexture(data)}
    function setAirbrushField(key,value) {let data=Object.assign({},root.library.airbrush);data[key]=value;root.library.setAirbrush(data)}
    function setSpeedDynamicsEnabled(enabled) {return root.library.setSpeedDynamicsEnabled(enabled)}
    function setSpeedDynamicsMax(value) {return root.library.setSpeedDynamicsMaxSpeed(value)}
    function setSpeedControl(target,points,minimum,modes){return root.library.setSpeedControl(target,points,minimum,modes || [])}
    function resetSpeedControl(target){return root.library.resetSpeedControl(target)}
    function setTangentDynamicsEnabled(enabled){return root.library.setTangentDynamicsEnabled(enabled)}
    function setTangentControl(target,points,minimum,modes){return root.library.setTangentControl(target,points,minimum,modes || [])}
    function resetTangentControl(target){return root.library.resetTangentControl(target)}
    function setDistanceDynamicsEnabled(enabled){return root.library.setDistanceDynamicsEnabled(enabled)}
    function setDistanceDynamicsMax(value){return root.library.setDistanceDynamicsMaxDistance(value)}
    function setDistanceControl(target,points,minimum,modes){return root.library.setDistanceControl(target,points,minimum,modes || [])}
    function resetDistanceControl(target){return root.library.resetDistanceControl(target)}
    function setTiltDynamicsEnabled(enabled){return root.library.setTiltDynamicsEnabled(enabled)}
    function setTiltControl(target,points,minimum,modes){return root.library.setTiltControl(target,points,minimum,modes || [])}
    function resetTiltControl(target){return root.library.resetTiltControl(target)}
    function setRotationDynamicsEnabled(enabled){return root.library.setRotationDynamicsEnabled(enabled)}
    function setRotationControl(target,points,minimum,modes){return root.library.setRotationControl(target,points,minimum,modes || [])}
    function resetRotationControl(target){return root.library.resetRotationControl(target)}
    function setDirectionDynamicsEnabled(enabled){return root.library.setDirectionDynamicsEnabled(enabled)}
    function setDirectionControl(target,points,minimum,modes){return root.library.setDirectionControl(target,points,minimum,modes || [])}
    function resetDirectionControl(target){return root.library.resetDirectionControl(target)}
    function setFadeDynamicsEnabled(enabled){return root.library.setFadeDynamicsEnabled(enabled)}
    function setFadeSteps(value){return root.library.setFadeSteps(value)}
    function setFadeControl(target,points,minimum,modes){return root.library.setFadeControl(target,points,minimum,modes || [])}
    function resetFadeControl(target){return root.library.resetFadeControl(target)}
    readonly property var dynamicsSources:["all","speed","tangent","distance","tilt","rotation","direction"]
    function dynamicsSourceIndex(value){const index=root.dynamicsSources.indexOf(value);return index<0?0:index}
    function setDynamicsSource(target,index){return root.library.setDynamicsSource(target,root.dynamicsSources[index])}
    readonly property var categories: [Theme.t("笔尖形状"),Theme.t("形状动态"),Theme.t("散布"),Theme.t("纹理"),Theme.t("双重笔刷"),Theme.t("颜色动态"),Theme.t("传递"),Theme.t("光标与预览"),Theme.t("来源与兼容"),Theme.t("平滑"),Theme.t("湿混与载色"),Theme.t("起收笔"),Theme.t("整笔描边"),Theme.t("喷枪")]
    readonly property var categoryIcons: ["brush","pressure","scatter","texture","layers","color","settings","eye","page","liquify","smudge","taper","strokeOutline","airbrush"]
    readonly property bool compact: width < 258
    readonly property bool railVisible: width >= 162
    property var scrollOffsets: ({})
    function chooseCategory(next) {
        if (category === next) return
        scrollOffsets[category] = parameterScroll.contentItem.contentY
        category = next
    }
    function restorePage() {
        const view = parameterScroll.contentItem
        view.contentY = Math.max(0, Math.min(scrollOffsets[category] || 0, view.contentHeight - view.height))
        view.contentX = 0
        const button = categoryButtons.itemAt(category)
        if (button && railVisible) {
            if (button.y < rail.contentY) rail.contentY = button.y
            else if (button.y + button.height > rail.contentY + rail.height)
                rail.contentY = button.y + button.height - rail.height
        }
    }
    onCategoryChanged: {
        if (category===8) inspectSource()
        Qt.callLater(restorePage)
    }
    readonly property real contentHeight:360
    implicitHeight:contentHeight
    spacing:6
    RowLayout {
        Layout.fillWidth: true
        spacing: 5
        Label {
            objectName:"selectedBrushName"
            textFormat:Text.PlainText
            text:root.library.selectedName
            color:Theme.strongText
            font.pixelSize:10
            elide:Text.ElideRight
            Layout.fillWidth:true
            Layout.minimumWidth:0
            visible:root.width>=136
        }
        CompactComboBox {
            objectName: "brushCategoryMenu"
            visible: root.compact
            Layout.fillWidth: root.width<136
            Layout.preferredWidth: 88
            model: root.categories
            currentIndex: root.category
            onActivated: index => root.chooseCategory(index)
            tooltip: Theme.t("切换画笔设置分类")
        }
    }
    Label {visible:root.wetError.length>0;text:root.wetError;Layout.fillWidth:true;wrapMode:Text.WordWrap;color:Theme.muted;font.pixelSize:9}
    RowLayout {
        Layout.fillWidth:true;Layout.fillHeight:true;Layout.minimumHeight:0;spacing:5
        Flickable {
            id: rail
            objectName: "brushCategoryRail"
            visible: root.railVisible
            Layout.preferredWidth: root.compact ? 26 : 88
            Layout.fillHeight: true
            Layout.minimumHeight: 0
            contentHeight: categoryColumn.height
            contentWidth: width
            boundsBehavior: Flickable.StopAtBounds
            clip: true
            ScrollIndicator.vertical: ScrollIndicator {}
            Column {
                id: categoryColumn
                width: rail.width
                spacing: 2
                Repeater {
                    id: categoryButtons
                    model: root.categories
                    ToolButton {
                        id: categoryButton
                        required property string modelData
                        required property int index
                        objectName: "brushCategory:"+index
                        readonly property bool current: root.category===index
                        width: categoryColumn.width
                        height: 26
                        hoverEnabled: true
                        Accessible.name: modelData
                        Accessible.selected: current
                        onClicked: root.chooseCategory(index)
                        ToolTip.visible: hovered && root.compact && !down
                        ToolTip.text: modelData
                        ToolTip.delay: 250
                        padding: 0
                        background: Rectangle {
                            radius: 4
                            color: categoryButton.current ? Theme.selected : categoryButton.hovered ? Theme.hover : "transparent"
                        }
                        contentItem: Row {
                            leftPadding: 6
                            spacing: 6
                            Icon {
                                anchors.verticalCenter: parent.verticalCenter
                                width:14; height:14
                                name: root.categoryIcons[categoryButton.index]
                                color: categoryButton.current || categoryButton.hovered ? Theme.strongText : Theme.muted
                            }
                            Label {
                                visible: !root.compact
                                anchors.verticalCenter: parent.verticalCenter
                                text: categoryButton.modelData
                                color: categoryButton.current ? Theme.strongText : Theme.text
                                font.pixelSize: 10
                            }
                        }
                    }
                }
            }
        }
        Rectangle {visible:root.railVisible;Layout.fillHeight:true;width:1;color:Theme.hover}
        ScrollView {
            id:parameterScroll;objectName:"brushParameterScroll"
            implicitWidth:0
            Layout.fillWidth:true;Layout.fillHeight:true;Layout.minimumWidth:0;clip:true
            contentWidth:Math.max(root.category===11 ? 200 : 122, availableWidth)
            ColumnLayout {
                width:parameterScroll.contentWidth;spacing:5
                Loader {objectName:"brushSettingsCategory:0";Layout.fillWidth:true;Layout.minimumWidth:0;active:root.category===0;visible:active
                    sourceComponent:ColumnLayout {
                    visible:root.category===0;Layout.fillWidth:true;spacing:5
                    BrushResourcePicker {objectName:"settingsTipResourcePicker";Layout.fillWidth:true;resource:root.library.maskResource;resourceRole:0;importName:"importImageBrushTip";resetName:"proceduralBrushTip";onImportRequested:tipDialog.open();onResetRequested:root.library.useProceduralTip()}
                    Label {objectName:"imageTipInterpretationLabel";text:Theme.t("图片覆盖方式");color:Theme.text;font.pixelSize:10;Layout.fillWidth:true}
                    CompactComboBox {id:tipInterpretation;objectName:"imageTipInterpretation";Layout.fillWidth:true;model:[Theme.t("灰度覆盖（白色绘制）"),Theme.t("透明度覆盖"),Theme.t("反向亮度（黑色绘制）")];currentIndex:root.tipInterpretationMode;onActivated:root.tipInterpretationMode=currentIndex;tooltip:Theme.t("灰度覆盖以白色绘制；透明度使用图片 alpha；反向亮度以黑色绘制。")}
                    Label {visible:root.library.maskResource.length>0;text:Theme.t("图片覆盖 · 硬度来自图片");color:Theme.muted;font.pixelSize:9;Layout.fillWidth:true;wrapMode:Text.WordWrap}
                    Label {visible:PaintClient.brushImportMessage.length>0;text:PaintClient.brushImportMessage;color:Theme.muted;font.pixelSize:9;Layout.fillWidth:true;wrapMode:Text.WordWrap}
                    RowLayout {
                        Layout.fillWidth:true
                        Label {id:sizeCaption; text:Theme.t("大小");font.pixelSize:10;color:Theme.text;Layout.fillWidth:true}
                        CompactSpinBox {scrubLabel: sizeCaption; objectName:"settingsBrushSize";implicitWidth:68;implicitHeight:20;editable:true;from:1;to:root.library.maxDiameter;value:Math.round(brushSizeSlider.pressed?brushSizeSlider.editedValue:root.library.radius*2);onValueModified:root.library.radius=value/2}
                        Label {text:"px";font.pixelSize:9;color:Theme.muted}
                    }
                    MappedSlider {id: brushSizeSlider;objectName:"settingsBrushSizeSlider";Layout.fillWidth:true;from:1;to:root.library.maxDiameter;exponential:true;value:root.library.radius*2;onMoved:root.library.radius=editedValue/2}
                    TipField {enabled:!root.library.maskResource.length;title:Theme.t("硬度");field:"hardness";from:0;to:100;factor:100;unit:"%";help:Theme.t("实心中心占笔尖半径的比例；降低后形成柔软边缘。")}
                    BrushTipShapeControl {
                        objectName:"settingsBrushTipShape"
                        angle:root.library.angle; roundness:root.library.roundness
                        onAngleEdited:value=>root.library.angle=value
                        onRoundnessEdited:value=>root.library.roundness=value
                    }
                    TipField {title:Theme.t("间距");field:"spacing";from:1;to:50;factor:50;unit:"%";help:Theme.t("相邻印章的距离，以直径百分比表示，最低 1%。");sliderName:"settingsBrushSpacing"}
                }
                }
                Loader {objectName:"brushSettingsCategory:1";Layout.fillWidth:true;Layout.minimumWidth:0;active:root.category===1;visible:active
                    sourceComponent:ColumnLayout {
                    visible:root.category===1;Layout.fillWidth:true;spacing:5
                    Label {objectName:"settingsShapePageLabel";text:Theme.t("形状动态页面");color:Theme.text;font.pixelSize:10;Layout.fillWidth:true}
                    CompactComboBox {objectName:"settingsShapePage";Layout.fillWidth:true;model:[Theme.t("设备与压感"),Theme.t("随机抖动")];currentIndex:root.shapePage;onActivated:root.shapePage=currentIndex;tooltip:Theme.t("选择形状动态设置；两个页面的参数可同时作用。")}
                    ColumnLayout {visible:root.shapePage===0;Layout.fillWidth:true;spacing:5
                    ColumnLayout {
                        Layout.fillWidth:true
                        Label {text:Theme.t("角度控制");color:Theme.text;font.pixelSize:10;Layout.fillWidth:true}
                        CompactComboBox {
                            objectName:"settingsAngleControl";implicitWidth:90
                            readonly property var controls:["fixed","initial-direction","direction","pen-rotation","tilt"]
                            model:[Theme.t("关闭"),Theme.t("初移方向"),Theme.t("绘制方向"),Theme.t("笔旋转"),Theme.t("笔倾斜")]
                            currentIndex:controls.indexOf(root.library.angleControl)
                            onActivated:root.library.angleControl=controls[currentIndex]
                            tooltip:Theme.t("相对基础角度叠加路径方向、笔旋转或倾斜方位；缺失设备能力时使用基础角度。")
                        }
                    }
                    CompactCheckBox {objectName:"settingsTiltRoundness";text:Theme.t("倾斜控制圆度");checked:root.library.tiltRoundness;font.pixelSize:10;onToggled:root.library.tiltRoundness=checked;tooltip:Theme.t("按笔倾斜缩短短轴；没有倾斜能力时保留基础圆度。关闭后保留最低比例。")}
                    RowLayout {
                        Layout.fillWidth:true
                        Label {id:minimumRoundnessCaption; text:Theme.t("最低圆度比例");color:Theme.text;font.pixelSize:10;Layout.fillWidth:true}
                        CompactSpinBox {scrubLabel: minimumRoundnessCaption; objectName:"settingsMinimumRoundness";from:1;to:100;editable:true;implicitWidth:66;implicitHeight:20;value:Math.round(root.library.minimumRoundness*100);onValueModified:root.library.minimumRoundness=value/100;tooltip:Theme.t("倾斜圆度相对于基础圆度的最低比例；最终圆度不会低于1%。")}
                        Label {text:"%";color:Theme.muted;font.pixelSize:9}
                    }
                    CompactCheckBox {objectName:"settingsPressureSize";text:Theme.t("大小压感");checked:root.library.pressureSize;font.pixelSize:10;onToggled:root.library.pressureSize=checked;tooltip:Theme.t("按压力曲线和最低比例控制笔尖大小；关闭后保留曲线。")}
                    PressureCurveEditor {library:root.library;target:"size"}
                    }
                    ColumnLayout {visible:root.shapePage===1;Layout.fillWidth:true;spacing:5
                        CompactCheckBox {objectName:"settingsShapeJitterEnabled";text:Theme.t("启用形状抖动");checked:root.library.shapeJitterEnabled;font.pixelSize:10;onToggled:root.library.shapeJitterEnabled=checked;tooltip:Theme.t("每个实际印章分别随机改变形状；关闭时保留参数。")}
                        ColumnLayout {Layout.fillWidth:true;spacing:5
                            TipField {title:Theme.t("大小抖动");field:"shapeSizeJitter";from:0;to:100;factor:100;unit:"%";help:Theme.t("大小在最低比例与原始大小之间变化；不改变笔尖间距。");sliderName:"settingsShapeSizeJitter"}
                            TipField {title:Theme.t("最小直径比例");field:"shapeMinimumSize";from:0;to:100;factor:100;unit:"%";help:Theme.t("随机大小相对于压感大小的最低比例。");sliderName:"settingsShapeMinimumSize"}
                            TipField {title:Theme.t("角度抖动");field:"shapeAngleJitter";from:0;to:100;factor:100;unit:"%";help:Theme.t("最大随机偏移为此比例乘以180度，叠加到设备或路径角度。");sliderName:"settingsShapeAngleJitter"}
                            TipField {title:Theme.t("圆度抖动");field:"shapeRoundnessJitter";from:0;to:100;factor:100;unit:"%";help:Theme.t("随机缩短笔尖短轴，叠加到基础和设备圆度。");sliderName:"settingsShapeRoundnessJitter"}
                            TipField {title:Theme.t("最低圆度比例");field:"shapeMinimumRoundness";from:1;to:100;factor:100;unit:"%";help:Theme.t("随机圆度相对于当前圆度的最低比例，最终圆度至少1%。");sliderName:"settingsShapeMinimumRoundness"}
                        }
                    }
                }
                }
                Loader {objectName:"brushSettingsCategory:2";Layout.fillWidth:true;Layout.minimumWidth:0;active:root.category===2;visible:active
                    sourceComponent:ColumnLayout {
                    visible:root.category===2;Layout.fillWidth:true;spacing:5
                    CompactCheckBox {objectName:"settingsScatterEnabled";text:Theme.t("启用散布");checked:root.library.scatterEnabled;font.pixelSize:10;onToggled:root.library.scatterEnabled=checked;tooltip:Theme.t("在路径周围分散笔尖印章；关闭时保留参数。")}
                    ColumnLayout {
                        Layout.fillWidth:true;spacing:5
                        TipField {title:Theme.t("散布");field:"scatterAmount";from:0;to:1000;factor:100;unit:"%";help:Theme.t("相对名义直径的最大偏移；单轴沿路径垂直方向，双轴沿画布两个方向。");sliderName:"settingsScatterAmount"}
                        CompactCheckBox {objectName:"settingsScatterBothAxes";text:Theme.t("双轴");checked:root.library.scatterBothAxes;font.pixelSize:10;onToggled:root.library.scatterBothAxes=checked;tooltip:Theme.t("在画布水平和垂直方向分别随机偏移。")}
                        TipField {title:Theme.t("数量");field:"scatterCount";from:1;to:16;factor:1;help:Theme.t("每个路径印章产生的最大印章数量；增加数量会增加绘画工作量。");sliderName:"settingsScatterCount"}
                        TipField {title:Theme.t("数量抖动");field:"scatterCountJitter";from:0;to:100;factor:100;unit:"%";help:Theme.t("在最大数量和降低后的数量之间随机变化，每次至少一个印章。");sliderName:"settingsScatterCountJitter"}
                        Label {text:Theme.t("幅度控制");color:Theme.muted;font.pixelSize:9}
                        CompactComboBox {objectName:"settingsScatterAmountControl";Layout.fillWidth:true;readonly property var modes:["off","fade","pressure","tilt","direction","rotation"];model:[Theme.t("无"),Theme.t("渐隐"),Theme.t("笔压"),Theme.t("倾斜"),Theme.t("方向"),Theme.t("笔旋转")];currentIndex:Math.max(0,modes.indexOf(root.scatterControl("amountControl").source));onActivated:root.setScatterControl("amountControl",modes[currentIndex]);tooltip:Theme.t("控制散布幅度；渐隐按印章步数下降，其他来源使用设备输入。")}
                        Label { id: scatterMinCaption; text: Theme.t("最小值"); color: Theme.muted; font.pixelSize: 9; visible: root.scatterControl("amountControl").source!=="off" }
                        CompactSpinBox {scrubLabel: scatterMinCaption; objectName:"settingsScatterAmountMinimum";visible:root.scatterControl("amountControl").source!=="off";Layout.fillWidth:true;from:0;to:100;value:Math.round(root.scatterControl("amountControl").minimum*100);onValueModified:root.setScatterControlField("amountControl","minimum",value/100);tooltip:Theme.t("控制输入为零时的幅度最低比例")}
                        Label { id: scatterFadeCaption; text: Theme.t("渐隐步数"); color: Theme.muted; font.pixelSize: 9; visible: root.scatterControl("amountControl").source==="fade" }
                        CompactSpinBox {scrubLabel: scatterFadeCaption; objectName:"settingsScatterAmountFade";visible:root.scatterControl("amountControl").source==="fade";Layout.fillWidth:true;from:1;to:1000;value:root.scatterControl("amountControl").fadeSteps||25;onValueModified:root.setScatterControlField("amountControl","fadeSteps",value);tooltip:Theme.t("渐隐达到最低比例所用的印章步数")}
                        Label {text:Theme.t("数量控制");color:Theme.muted;font.pixelSize:9}
                        CompactComboBox {objectName:"settingsScatterCountControl";Layout.fillWidth:true;readonly property var modes:["off","fade","pressure","tilt","direction","rotation"];model:[Theme.t("无"),Theme.t("渐隐"),Theme.t("笔压"),Theme.t("倾斜"),Theme.t("方向"),Theme.t("笔旋转")];currentIndex:Math.max(0,modes.indexOf(root.scatterControl("countControl").source));onActivated:root.setScatterControl("countControl",modes[currentIndex]);tooltip:Theme.t("控制每个路径印章的子印章数量；最低比例不会低于一个印章。")}
                        Label { id: countMinCaption; text: Theme.t("最小值"); color: Theme.muted; font.pixelSize: 9; visible: root.scatterControl("countControl").source!=="off" }
                        CompactSpinBox {scrubLabel: countMinCaption; objectName:"settingsScatterCountMinimum";visible:root.scatterControl("countControl").source!=="off";Layout.fillWidth:true;from:0;to:100;value:Math.round(root.scatterControl("countControl").minimum*100);onValueModified:root.setScatterControlField("countControl","minimum",value/100);tooltip:Theme.t("控制输入为零时的数量最低比例")}
                        Label { id: countFadeCaption; text: Theme.t("渐隐步数"); color: Theme.muted; font.pixelSize: 9; visible: root.scatterControl("countControl").source==="fade" }
                        CompactSpinBox {scrubLabel: countFadeCaption; objectName:"settingsScatterCountFade";visible:root.scatterControl("countControl").source==="fade";Layout.fillWidth:true;from:1;to:1000;value:root.scatterControl("countControl").fadeSteps||25;onValueModified:root.setScatterControlField("countControl","fadeSteps",value);tooltip:Theme.t("渐隐达到最低数量比例所用的印章步数")}
                    }
                }
                }
                Loader {objectName:"brushSettingsCategory:3";Layout.fillWidth:true;Layout.minimumWidth:0;active:root.category===3;visible:active
                    sourceComponent:ColumnLayout {Layout.minimumWidth:0;visible:root.category===3;Layout.fillWidth:true;spacing:5
                    BrushResourcePicker {objectName:"settingsTextureResourcePicker";Layout.fillWidth:true;resource:root.library.texture.resource||"";resourceRole:1;importName:"importBrushTexture";resetName:"removeBrushTexture";onImportRequested:textureDialog.open();onResetRequested:root.library.removeTexture()}
                    CompactCheckBox {objectName:"settingsTextureEnabled";text:Theme.t("启用纹理");enabled:!!root.library.texture.resource;checked:root.library.texture.enabled;font.pixelSize:10;onToggled:root.setTextureField("enabled",checked);tooltip:Theme.t("使用图片覆盖调制笔触；关闭保留纹理和参数。")}
                    Label {objectName:"textureInterpretationLabel";text:Theme.t("图片覆盖方式");color:Theme.text;font.pixelSize:10;Layout.fillWidth:true}
                    CompactComboBox {id:textureInterpretation;objectName:"textureInterpretation";Layout.fillWidth:true;model:[Theme.t("灰度覆盖（白色绘制）"),Theme.t("透明度覆盖"),Theme.t("反向亮度（黑色绘制）")];currentIndex:root.textureInterpretationMode;onActivated:root.textureInterpretationMode=currentIndex;tooltip:Theme.t("将图片转换为可重复的灰度覆盖，纹理与笔尖独立。")}
                    Label {objectName:"settingsTextureModeLabel";text:Theme.t("纹理混合模式");color:Theme.text;font.pixelSize:10;Layout.fillWidth:true}
                    CompactComboBox {objectName:"settingsTextureMode";Layout.fillWidth:true;model:[Theme.t("正片叠底"),Theme.t("减去"),Theme.t("变暗"),Theme.t("叠加"),Theme.t("颜色减淡"),Theme.t("颜色加深"),Theme.t("线性加深"),Theme.t("实色混合"),Theme.t("线性高度"),Theme.t("高度")];property var modes:["multiply","subtract","darken","overlay","colorDodge","colorBurn","linearBurn","hardMix","linearHeight","height"];currentIndex:Math.max(0,modes.indexOf(root.library.texture.mode));onActivated:root.setTextureField("mode",modes[currentIndex]);tooltip:Theme.t("纹理灰度与笔尖覆盖的组合方式。")}
                    Label {text:root.library.texture.resource?Theme.t("已加载纹理；关闭时仍可编辑。"):Theme.t("先导入 PNG 纹理，再启用。");Layout.fillWidth:true;wrapMode:Text.WordWrap;color:Theme.muted;font.pixelSize:9}
                    Label {visible:PaintClient.brushImportMessage.length>0;text:PaintClient.brushImportMessage;color:Theme.muted;font.pixelSize:9;Layout.fillWidth:true;wrapMode:Text.WordWrap}
                    Label {objectName:"settingsTextureSpaceLabel";text:Theme.t("纹理坐标");color:Theme.text;font.pixelSize:10;Layout.fillWidth:true}
                    CompactComboBox {objectName:"settingsTextureSpace";Layout.fillWidth:true;model:[Theme.t("文档纸纹"),Theme.t("笔尖局部")];currentIndex:root.library.texture.space==="tip"?1:0;onActivated:root.setTextureField("space",currentIndex===1?"tip":"document");tooltip:Theme.t("纸纹固定在文档坐标；局部纹理随每个印章的位置和角度变化。")}
                    TextureField {title:Theme.t("比例");field:"scale";from:1;to:10000;factor:100;unit:"%";help:Theme.t("源图片一个像素对应的文档像素比例，100%为原始大小。")}
                    TextureField {title:Theme.t("角度");field:"angle";from:-180;to:180;factor:1;unit:"°";help:Theme.t("旋转纹理采样方向。")}
                    TextureField {title:Theme.t("深度");field:"depth";from:0;to:100;factor:100;unit:"%";help:Theme.t("纹理覆盖影响强度；纸纹在同一笔触反复擦拭时保持覆盖。")}
                    TextureField {title:Theme.t("亮度");field:"brightness";from:-100;to:100;factor:100;unit:"%";help:Theme.t("调整纹理采样的亮度；需要 state21/VBR1.26。")}
                    TextureField {title:Theme.t("对比度");field:"contrast";from:-100;to:100;factor:100;unit:"%";help:Theme.t("围绕中间灰调整纹理对比度；需要 state21/VBR1.26。")}
                    TextureField {title:Theme.t("最低深度");field:"minimumDepth";from:0;to:100;factor:100;unit:"%";help:Theme.t("纹理深度动态允许下降到的最低值；需要 state21/VBR1.27。")}
                    TextureField {title:Theme.t("深度抖动");field:"depthJitter";from:0;to:100;factor:100;unit:"%";help:Theme.t("按印章随机降低纹理深度；需要 state21/VBR1.27。")}
                    CompactCheckBox {objectName:"settingsTextureDepthPressure";text:Theme.t("深度压感");checked:root.library.texture.depthPressure===true;font.pixelSize:10;onToggled:root.setTextureField("depthPressure",checked);tooltip:Theme.t("用笔压驱动纹理深度，并以最低深度为下限。")}
                    CompactCheckBox {objectName:"settingsTextureInvert";text:Theme.t("反相");checked:root.library.texture.invert;font.pixelSize:10;onToggled:root.setTextureField("invert",checked);tooltip:Theme.t("交换纹理黑白覆盖。")}
                    TextureField {title:Theme.t("水平偏移");field:"offsetX";from:-1000000;to:1000000;factor:1;unit:"px";help:Theme.t("纹理相位在文档水平方向的偏移。")}
                    TextureField {title:Theme.t("垂直偏移");field:"offsetY";from:-1000000;to:1000000;factor:1;unit:"px";help:Theme.t("纹理相位在文档垂直方向的偏移。")}
                }
                }
                Loader {objectName:"brushSettingsCategory:4";Layout.fillWidth:true;Layout.minimumWidth:0;active:root.category===4;visible:active
                    sourceComponent:ColumnLayout {Layout.minimumWidth:0;visible:root.category===4;Layout.fillWidth:true;spacing:5
                    Label {text:Theme.t("第二笔刷来源");color:Theme.text;font.pixelSize:10}
                    CompactComboBox {objectName:"settingsDualSourceMode";Layout.fillWidth:true;model:[Theme.t("自定义"),Theme.t("现有")];currentIndex:root.library.dualExisting?1:0;onActivated:root.library.dualExisting=currentIndex===1}
Label {objectName:"settingsDualModeLabel";text:Theme.t("覆盖组合模式");color:Theme.text;font.pixelSize:10;Layout.fillWidth:true}
CompactComboBox {objectName:"settingsDualMode";Layout.fillWidth:true;readonly property var modes:["multiply","darken","overlay","colorDodge","colorBurn","linearBurn","hardMix","linearHeight"];model:[Theme.t("正片叠底"),Theme.t("变暗"),Theme.t("叠加"),Theme.t("颜色减淡"),Theme.t("颜色加深"),Theme.t("线性加深"),Theme.t("实色混合"),Theme.t("线性高度")];currentIndex:Math.max(0,modes.indexOf(root.dual.mode));onActivated:root.setDualField("mode",modes[currentIndex]);tooltip:Theme.t("组合两个笔尖的灰度覆盖。")}
                    CompactCheckBox {objectName:"settingsDualEnabled";text:Theme.t("启用双重笔刷");checked:root.dual.enabled;font.pixelSize:10;onToggled:if(!root.setDualField("enabled",checked))checked=Qt.binding(function(){return root.dual.enabled});tooltip:Theme.t("第二笔尖调制主笔尖覆盖；关闭时保留全部设置。")}
                    BrushResourcePicker {objectName:"settingsDualResourcePicker";visible:!root.library.dualExisting;Layout.fillWidth:true;resource:root.dual.resource||"";resourceRole:2;importName:"importDualBrushTip";resetName:"proceduralDualBrushTip";onImportRequested:dualDialog.open();onResetRequested:root.library.useProceduralDual()}
                    ColumnLayout {visible:root.library.dualExisting;Layout.fillWidth:true;spacing:5
                        CompactComboBox {
                            id:existingDualPreset;objectName:"settingsExistingDualPreset";Layout.fillWidth:true
                            model:root.library.presetRows();textRole:"name";currentIndex:-1;displayText:root.library.dualSourceName||Theme.t("选择现有笔刷")
                            onActivated:{if(currentIndex>=0)root.library.usePresetAsSecondary(model[currentIndex].id);currentIndex=-1}
                            tooltip:Theme.t("复制主笔尖形状、压力、散布和纹理；来源后续修改不影响当前快照。")
                            Connections {target:root.library;function onPresetsChanged(){existingDualPreset.model=root.library.presetRows()}}
                        }
                        Label {text:root.library.dualSourceName?Theme.t("已复制笔尖和纹理，可调整下列设置。"):Theme.t("选择一个笔刷作为第二笔尖。");color:Theme.muted;font.pixelSize:9;wrapMode:Text.WordWrap;Layout.fillWidth:true}
                        ColumnLayout {visible:root.library.dualSourceName.length>0;Layout.fillWidth:true;spacing:5
                            DualField {prefix:"settingsExistingDual";decimals:0;title:Theme.t("大小");field:"diameter";from:1;to:root.library.maxDiameter;factor:1;unit:"px"}
                            DualField {prefix:"settingsExistingDual";decimals:0;title:Theme.t("间距");field:"spacing";from:1;to:1000}
                            CompactCheckBox {objectName:"settingsExistingDualScatterEnabled";text:Theme.t("启用散布");checked:root.dualModule("scatterDynamics").enabled;onToggled:root.setDualField("enabled",checked,"scatterDynamics")}
                            DualField {prefix:"settingsExistingDual";decimals:0;title:Theme.t("散布");field:"amount";module:"scatterDynamics";to:1000}
                            CompactCheckBox {objectName:"settingsExistingDualBothAxes";text:Theme.t("双轴");checked:root.dualModule("scatterDynamics").bothAxes;onToggled:root.setDualField("bothAxes",checked,"scatterDynamics")}
                            DualField {prefix:"settingsExistingDual";title:Theme.t("数量");field:"count";module:"scatterDynamics";from:1;to:16;factor:1;unit:""}
                        }
                    }
                    Label {objectName:"settingsDualPageLabel";visible:!root.library.dualExisting;text:Theme.t("第二笔刷设置页面");color:Theme.text;font.pixelSize:10;Layout.fillWidth:true}
                    CompactComboBox {objectName:"settingsDualPage";visible:!root.library.dualExisting;Layout.fillWidth:true;model:[Theme.t("笔尖与组合"),Theme.t("设备与压力"),Theme.t("散布"),Theme.t("形状抖动")];currentIndex:Math.min(root.dualPage,3);onActivated:root.dualPage=currentIndex;tooltip:Theme.t("编辑第二笔尖的形状、压力与随机动态。")}
                    ColumnLayout {Layout.minimumWidth:0;visible:!root.library.dualExisting && root.dualPage===0;Layout.fillWidth:true;spacing:5
                        CompactCheckBox {objectName:"settingsDualFlip";text:Theme.t("随机翻转第二笔刷");checked:root.dual.flip===true;onToggled:root.setDualField("flip",checked);tooltip:Theme.t("每个第二笔刷印章随机翻转形状；用于图片或非对称笔尖。")}
                        CompactCheckBox {objectName:"settingsDualFlipX";text:Theme.t("固定水平镜像");checked:root.dual.flipX===true;onToggled:root.setDualField("flipX",checked);tooltip:Theme.t("固定镜像第二笔刷形状的 X 轴；可与随机翻转同时使用。")}
                        CompactCheckBox {objectName:"settingsDualFlipY";text:Theme.t("固定垂直镜像");checked:root.dual.flipY===true;onToggled:root.setDualField("flipY",checked);tooltip:Theme.t("固定镜像第二笔刷形状的 Y 轴；可与随机翻转同时使用。")}
                        Label {objectName:"settingsDualModelLabel";text:Theme.t("第二笔尖间距方式");color:Theme.text;font.pixelSize:10;Layout.fillWidth:true}
                        CompactComboBox {objectName:"settingsDualModel";Layout.fillWidth:true;model:[Theme.t("独立路径间距"),Theme.t("每个主印章配对")];currentIndex:root.dual.model==="paired-dab-v1"?1:0;onActivated:{let data=Object.assign({},root.dual);data.model=currentIndex===1?"paired-dab-v1":"path-coverage-v1";data.spacing=currentIndex===1?null:0.25;root.library.setDualBrush(data)} tooltip:Theme.t("独立路径使用第二笔尖自己的间距；配对在每个主印章的位置生成第二笔尖。")}
                        Label {objectName:"dualTipInterpretationLabel";text:Theme.t("图片覆盖方式");color:Theme.text;font.pixelSize:10;Layout.fillWidth:true}
                        CompactComboBox {id:dualInterpretation;objectName:"dualTipInterpretation";Layout.fillWidth:true;model:[Theme.t("灰度覆盖（白色绘制）"),Theme.t("透明度覆盖"),Theme.t("反向亮度（黑色绘制）")];currentIndex:root.dualInterpretationMode;onActivated:root.dualInterpretationMode=currentIndex;tooltip:Theme.t("选择导入图片的覆盖解释。")}
                        Label {visible:PaintClient.brushImportMessage.length>0;text:PaintClient.brushImportMessage;Layout.fillWidth:true;wrapMode:Text.WordWrap;color:Theme.muted;font.pixelSize:9}
                        Label {objectName:"settingsDualSizeModeLabel";text:Theme.t("尺寸方式");color:Theme.text;font.pixelSize:10;Layout.fillWidth:true}
                        CompactComboBox {objectName:"settingsDualSizeMode";Layout.fillWidth:true;model:[Theme.t("独立尺寸"),Theme.t("相对主笔百分比"),Theme.t("旧版像素偏移")];currentIndex:root.dualModule("sizing").mode!=="relative"?0:root.dualModule("sizing").model==="relative-ratio-v1"?1:2;onActivated:root.setDualSizeMode(currentIndex);tooltip:Theme.t("百分比随主笔大小缩放；旧版像素偏移保持原文件语义。")}
                        DualField {title:Theme.t("大小");field:"diameter";from:1;to:root.library.maxDiameter;factor:1;unit:"px";visible:root.dualModule("sizing").mode!=="relative"}
                        DualField {title:Theme.t("直径偏移");field:"diameterOffset";module:"sizing";from:1-root.library.maxDiameter;to:root.library.maxDiameter-1;factor:1;unit:"px";visible:root.dualModule("sizing").mode==="relative" && root.dualModule("sizing").model==="relative-size-v1"}
                        ParameterSlider {title:Theme.t("相对大小");sliderName:"settingsDualRatio";visible:root.dualModule("sizing").model==="relative-ratio-v1" && root.dualModule("sizing").mode==="relative";from:100/root.library.maxDiameter;to:root.library.maxDiameter*100;sliderTo:400;decimals:2;unit:"%";value:root.dualModule("sizing").diameterRatio*100;onCommitted:value=>root.setDualField("diameterRatio",value/100,"sizing");tooltip:Theme.t("主笔大小的百分比；输入框可输入超出滑条范围的比例。")}
                        Label {objectName:"settingsDualWidthRuleLabel";text:Theme.t("相对尺寸响应");color:Theme.text;font.pixelSize:10;Layout.fillWidth:true;visible:root.dualModule("sizing").mode==="relative"}
                        CompactComboBox {objectName:"settingsDualWidthRule";Layout.fillWidth:true;visible:root.dualModule("sizing").mode==="relative";model:[Theme.t("跟随尺寸压感"),Theme.t("固定描边宽度")];currentIndex:root.dualModule("sizing").widthRule==="fixed-width"?1:0;onActivated:root.setDualField("widthRule",currentIndex===1?"fixed-width":"follow-pressure","sizing");tooltip:Theme.t("固定宽度先计算主笔实际尺寸再加偏移，不重复执行第二大小压感和大小抖动；旧配置仍保留。")}
                        Label {objectName:"settingsDualEffectiveSize";text:Theme.t("标称直径：")+root.dualNominalDiameter().toFixed(1)+" px";Layout.fillWidth:true;wrapMode:Text.WordWrap;color:Theme.muted;font.pixelSize:9}

                        DualField {title:Theme.t("间距");field:"spacing";from:1;to:100;factor:100;unit:"%";visible:root.dual.model==="path-coverage-v1"}
                        DualField {title:Theme.t("硬度");field:"hardness";enabled:!root.dual.resource}
                        BrushTipShapeControl {
                            objectName:"settingsDualTipShape"; namePrefix:"settingsDual"
                            angle:root.dual.angle; roundness:root.dual.roundness
                            onAngleEdited:value=>root.setDualField("angle",value)
                            onRoundnessEdited:value=>root.setDualField("roundness",value)
                        }
                        DualField {title:Theme.t("流量");field:"flow"}
                        Label {text:Theme.t("第二笔尖改变实际覆盖；可在光标与预览中开启复合光标。");Layout.fillWidth:true;wrapMode:Text.WordWrap;color:Theme.muted;font.pixelSize:9}
                    }
                    ColumnLayout {Layout.minimumWidth:0;visible:!root.library.dualExisting && root.dualPage===1;Layout.fillWidth:true;spacing:5
                        Label {objectName:"settingsDualAngleControlLabel";text:Theme.t("角度控制");color:Theme.text;font.pixelSize:10;Layout.fillWidth:true}
                        CompactComboBox {objectName:"settingsDualAngleControl";Layout.fillWidth:true;readonly property var controls:["fixed","direction","pen-rotation","tilt"];model:[Theme.t("固定角度"),Theme.t("路径方向"),Theme.t("笔旋转"),Theme.t("笔倾斜")];currentIndex:controls.indexOf(root.dualModule("tipDynamics").angleControl);onActivated:root.setDualField("angleControl",controls[currentIndex],"tipDynamics");tooltip:Theme.t("第二笔尖独立叠加方向、旋转或倾斜角度；缺失设备能力使用基础角度。")}
                        CompactCheckBox {objectName:"settingsDualTiltRoundness";text:Theme.t("倾斜控制圆度");checked:root.dualModule("tipDynamics").tiltRoundness;onToggled:root.setDualField("tiltRoundness",checked,"tipDynamics");tooltip:Theme.t("按倾斜缩短第二笔尖短轴；关闭后保留最低比例。")}
                        DualField {title:Theme.t("最低圆度比例");field:"minimumRoundness";module:"tipDynamics";from:1}
                        CompactCheckBox {objectName:"settingsDualPressureSize";text:Theme.t("大小压感");checked:root.dual.pressureSize;onToggled:root.setDualField("pressureSize",checked);tooltip:Theme.t("压力曲线控制第二笔尖；关闭时保留曲线和最低比例。")}
                        PressureCurveEditor {library:dualPressure;target:"size";prefix:"dualPressureSize"}
                        CompactCheckBox {objectName:"settingsDualPressureFlow";text:Theme.t("流量压感");checked:root.dual.pressureFlow;onToggled:root.setDualField("pressureFlow",checked);tooltip:Theme.t("压力曲线控制第二笔尖；关闭时保留曲线和最低比例。")}
                        PressureCurveEditor {library:dualPressure;target:"flow";prefix:"dualPressureFlow"}
                    }
                    ColumnLayout {Layout.minimumWidth:0;visible:!root.library.dualExisting && root.dualPage===2;Layout.fillWidth:true;spacing:5
                        CompactCheckBox {objectName:"settingsDualScatterEnabled";text:Theme.t("启用散布");checked:root.dualModule("scatterDynamics").enabled;onToggled:root.setDualField("enabled",checked,"scatterDynamics");tooltip:Theme.t("散布第二笔尖；关闭后保留参数。")}
                        DualField {title:Theme.t("散布");field:"amount";module:"scatterDynamics";to:1000}
                        CompactCheckBox {objectName:"settingsDualScatterBothAxes";text:Theme.t("双轴");checked:root.dualModule("scatterDynamics").bothAxes;onToggled:root.setDualField("bothAxes",checked,"scatterDynamics");tooltip:Theme.t("沿画布两个方向分别随机偏移。")}
                        DualField {title:Theme.t("数量");field:"count";module:"scatterDynamics";from:1;to:16;factor:1;unit:""}
                        DualField {title:Theme.t("数量抖动");field:"countJitter";module:"scatterDynamics"}
                        Label {text:Theme.t("幅度控制");color:Theme.muted;font.pixelSize:9}
                        CompactComboBox {objectName:"settingsDualScatterAmountControl";Layout.fillWidth:true;readonly property var modes:["off","fade","pressure","tilt","direction","rotation"];model:[Theme.t("无"),Theme.t("渐隐"),Theme.t("笔压"),Theme.t("倾斜"),Theme.t("方向"),Theme.t("笔旋转")];currentIndex:Math.max(0,modes.indexOf(root.dualScatterControl("amountControl").source));onActivated:root.setDualScatterControl("amountControl",modes[currentIndex]);tooltip:Theme.t("控制第二笔尖的散布幅度；渐隐按主逻辑印章步数下降。")}
                        Label { id: dualScatterMinCaption; text: Theme.t("最小值"); color: Theme.muted; font.pixelSize: 9; visible: root.dualScatterControl("amountControl").source!=="off" }
                        CompactSpinBox {scrubLabel: dualScatterMinCaption; objectName:"settingsDualScatterAmountMinimum";visible:root.dualScatterControl("amountControl").source!=="off";Layout.fillWidth:true;from:0;to:100;value:Math.round(root.dualScatterControl("amountControl").minimum*100);onValueModified:root.setDualScatterControlField("amountControl","minimum",value/100);tooltip:Theme.t("第二笔尖幅度控制的最低比例")}
                        Label { id: dualScatterFadeCaption; text: Theme.t("渐隐步数"); color: Theme.muted; font.pixelSize: 9; visible: root.dualScatterControl("amountControl").source==="fade" }
                        CompactSpinBox {scrubLabel: dualScatterFadeCaption; objectName:"settingsDualScatterAmountFade";visible:root.dualScatterControl("amountControl").source==="fade";Layout.fillWidth:true;from:1;to:1000;value:root.dualScatterControl("amountControl").fadeSteps||25;onValueModified:root.setDualScatterControlField("amountControl","fadeSteps",value);tooltip:Theme.t("第二笔尖幅度渐隐步数")}
                        Label {text:Theme.t("数量控制");color:Theme.muted;font.pixelSize:9}
                        CompactComboBox {objectName:"settingsDualScatterCountControl";Layout.fillWidth:true;readonly property var modes:["off","fade","pressure","tilt","direction","rotation"];model:[Theme.t("无"),Theme.t("渐隐"),Theme.t("笔压"),Theme.t("倾斜"),Theme.t("方向"),Theme.t("笔旋转")];currentIndex:Math.max(0,modes.indexOf(root.dualScatterControl("countControl").source));onActivated:root.setDualScatterControl("countControl",modes[currentIndex]);tooltip:Theme.t("控制第二笔尖每个路径印章的子印章数量。")}
                        Label { id: dualCountMinCaption; text: Theme.t("最小值"); color: Theme.muted; font.pixelSize: 9; visible: root.dualScatterControl("countControl").source!=="off" }
                        CompactSpinBox {scrubLabel: dualCountMinCaption; objectName:"settingsDualScatterCountMinimum";visible:root.dualScatterControl("countControl").source!=="off";Layout.fillWidth:true;from:0;to:100;value:Math.round(root.dualScatterControl("countControl").minimum*100);onValueModified:root.setDualScatterControlField("countControl","minimum",value/100);tooltip:Theme.t("第二笔尖数量控制的最低比例")}
                        Label { id: dualCountFadeCaption; text: Theme.t("渐隐步数"); color: Theme.muted; font.pixelSize: 9; visible: root.dualScatterControl("countControl").source==="fade" }
                        CompactSpinBox {scrubLabel: dualCountFadeCaption; objectName:"settingsDualScatterCountFade";visible:root.dualScatterControl("countControl").source==="fade";Layout.fillWidth:true;from:1;to:1000;value:root.dualScatterControl("countControl").fadeSteps||25;onValueModified:root.setDualScatterControlField("countControl","fadeSteps",value);tooltip:Theme.t("第二笔尖数量渐隐步数")}
                    }
                    ColumnLayout {Layout.minimumWidth:0;visible:!root.library.dualExisting && root.dualPage===3;Layout.fillWidth:true;spacing:5
                        CompactCheckBox {objectName:"settingsDualShapeEnabled";text:Theme.t("启用形状抖动");checked:root.dualModule("shapeJitter").enabled;onToggled:root.setDualField("enabled",checked,"shapeJitter");tooltip:Theme.t("独立随机改变第二笔尖形状；关闭后保留参数。")}
                        DualField {title:Theme.t("大小抖动");field:"size";module:"shapeJitter"}
                        DualField {title:Theme.t("最小直径比例");field:"minimumSize";module:"shapeJitter"}
                        DualField {title:Theme.t("角度抖动");field:"angle";module:"shapeJitter"}
                        DualField {title:Theme.t("圆度抖动");field:"roundness";module:"shapeJitter"}
                        DualField {title:Theme.t("最低圆度比例");field:"minimumRoundness";module:"shapeJitter";from:1}
                    }
                }
                }
                Loader {objectName:"brushSettingsCategory:5";Layout.fillWidth:true;Layout.minimumWidth:0;active:root.category===5;visible:active
                    sourceComponent:ColumnLayout {Layout.minimumWidth:0;visible:root.category===5;Layout.fillWidth:true;spacing:5
                    CompactCheckBox {objectName:"settingsColorDynamicsEnabled";text:Theme.t("启用颜色动态");checked:root.library.colorDynamicsEnabled;font.pixelSize:10;onToggled:root.library.colorDynamicsEnabled=checked;tooltip:Theme.t("在当前前景色与背景色之间混合并随机调整颜色；关闭保留参数。")}
                    ColumnLayout {Layout.fillWidth:true;spacing:5
                        CompactCheckBox {objectName:"settingsColorPerTip";text:Theme.t("应用于每个笔尖");checked:root.library.colorPerTip;font.pixelSize:10;onToggled:root.library.colorPerTip=checked;tooltip:Theme.t("开启时每个实际印章取样新颜色，关闭时整条笔触使用同一随机颜色。")}
                        TipField {title:Theme.t("前景/背景抖动");field:"foregroundBackgroundJitter";from:0;to:100;factor:100;unit:"%";help:Theme.t("在前景与背景之间随机混合，100%允许全部范围。");sliderName:"settingsForegroundBackgroundJitter"}
                        TipField {title:Theme.t("色相抖动");field:"hueJitter";from:0;to:100;factor:100;unit:"%";help:Theme.t("围绕原色相随机偏移，100%最大偏移半圈。");sliderName:"settingsHueJitter"}
                        TipField {title:Theme.t("饱和度抖动");field:"saturationJitter";from:0;to:100;factor:100;unit:"%";help:Theme.t("随机增加或减少饱和度，结果限制在有效范围。");sliderName:"settingsSaturationJitter"}
                        TipField {title:Theme.t("明度抖动");field:"valueJitter";from:0;to:100;factor:100;unit:"%";help:Theme.t("随机增加或减少明度，不改变前景透明度。");sliderName:"settingsValueJitter"}
                    }
                    Label {text:Theme.t("下方预览使用红色前景与蓝色背景示例。");Layout.fillWidth:true;wrapMode:Text.WordWrap;color:Theme.muted;font.pixelSize:9}
                }
                }
                Loader {objectName:"brushSettingsCategory:6";Layout.fillWidth:true;Layout.minimumWidth:0;active:root.category===6;visible:active
                    sourceComponent:ColumnLayout {
                    visible:root.category===6;Layout.fillWidth:true;spacing:5
                    TipField {title:Theme.t("不透明度");field:"opacity";from:0;to:100;factor:100;unit:"%";help:Theme.t("绘画与擦除的整笔不透明度上限；涂抹仍使用强度语义。");sliderName:"settingsBrushOpacity"}
                    TipField {title:Theme.t("流量");field:"flow";from:0;to:100;factor:100;unit:"%";help:Theme.t("每次印章的沉积强度；重叠会逐步累积。")}
                    Label {text:Theme.t("随机传递（DrawVerse 每笔稳定序列）");color:Theme.text;font.pixelSize:10}
                    TransferField {title:Theme.t("大小抖动");field:"size";help:Theme.t("每个实际印章随机缩小的最大比例；0% 关闭。")}
                    TransferField {title:Theme.t("流量抖动");field:"flow";help:Theme.t("每个实际印章随机降低流量的最大比例；0% 关闭。")}
                    TransferField {title:Theme.t("不透明度抖动");field:"opacity";help:Theme.t("每个实际印章随机降低整笔不透明度上限的最大比例；0% 关闭。")}
                    Label {text:Theme.t("动态来源");color:Theme.text;font.pixelSize:10}
                    ColumnLayout {Layout.fillWidth:true
                        Label {objectName:"settingsDynamicsSizeSourceLabel";text:Theme.t("尺寸动态来源");color:Theme.text;font.pixelSize:10;Layout.fillWidth:true}
                        CompactComboBox {objectName:"settingsDynamicsSizeSource";Layout.fillWidth:true;model:[Theme.t("全部来源相乘"),Theme.t("速度"),Theme.t("切向压力"),Theme.t("笔触距离"),Theme.t("倾斜幅度"),Theme.t("笔旋转"),Theme.t("笔触方向")];currentIndex:root.dynamicsSourceIndex(root.library.dynamicsSizeSource);onActivated:{if(!root.setDynamicsSource("size",currentIndex))currentIndex=root.dynamicsSourceIndex(root.library.dynamicsSizeSource)}tooltip:Theme.t("选择尺寸响应的动态来源；全部来源表示六个来源的曲线相乘，保持旧笔刷行为。")}
                    }
                    ColumnLayout {Layout.fillWidth:true
                        Label {objectName:"settingsDynamicsFlowSourceLabel";text:Theme.t("流量动态来源");color:Theme.text;font.pixelSize:10;Layout.fillWidth:true}
                        CompactComboBox {objectName:"settingsDynamicsFlowSource";Layout.fillWidth:true;model:[Theme.t("全部来源相乘"),Theme.t("速度"),Theme.t("切向压力"),Theme.t("笔触距离"),Theme.t("倾斜幅度"),Theme.t("笔旋转"),Theme.t("笔触方向")];currentIndex:root.dynamicsSourceIndex(root.library.dynamicsFlowSource);onActivated:{if(!root.setDynamicsSource("flow",currentIndex))currentIndex=root.dynamicsSourceIndex(root.library.dynamicsFlowSource)}tooltip:Theme.t("选择流量响应的动态来源；只使用所选来源的流量曲线。")}
                    }
                    ColumnLayout {Layout.fillWidth:true
                        Label {objectName:"settingsDynamicsOpacitySourceLabel";text:Theme.t("不透明度动态来源");color:Theme.text;font.pixelSize:10;Layout.fillWidth:true}
                        CompactComboBox {objectName:"settingsDynamicsOpacitySource";Layout.fillWidth:true;model:[Theme.t("全部来源相乘"),Theme.t("速度"),Theme.t("切向压力"),Theme.t("笔触距离"),Theme.t("倾斜幅度"),Theme.t("笔旋转"),Theme.t("笔触方向")];currentIndex:root.dynamicsSourceIndex(root.library.dynamicsOpacitySource);onActivated:{if(!root.setDynamicsSource("opacity",currentIndex))currentIndex=root.dynamicsSourceIndex(root.library.dynamicsOpacitySource)}tooltip:Theme.t("选择整笔不透明度上限响应的动态来源；只使用所选来源的不透明度曲线。")}
                    }
                    CompactCheckBox {objectName:"settingsPressureOpacity";text:Theme.t("不透明度压感");checked:root.library.pressureOpacity;font.pixelSize:10;onToggled:root.library.pressureOpacity=checked;tooltip:Theme.t("压力决定局部整笔不透明度上限；较低压力不会使已画出的颜色变浅。流量控制接近上限的速度。")}
                    PressureCurveEditor {library:root.library;target:"opacity"}
                    CompactCheckBox {objectName:"settingsPressureFlow";text:Theme.t("流量压感");checked:root.library.pressureFlow;font.pixelSize:10;onToggled:root.library.pressureFlow=checked;tooltip:Theme.t("使用笔压力控制绘画与擦除流量；涂抹强度压感由涂抹工具单独控制。")}
                    PressureCurveEditor {library:root.library;target:"flow"}
                    Label {text:Theme.t("涂抹使用此流量曲线，由涂抹工具的强度压感开关控制。");Layout.fillWidth:true;wrapMode:Text.WordWrap;color:Theme.muted;font.pixelSize:9}
                    CompactCheckBox {objectName:"settingsSpeedEnabled";text:Theme.t("启用速度动态");checked:root.library.speedDynamicsEnabled;font.pixelSize:10;onToggled:root.setSpeedDynamicsEnabled(checked);tooltip:Theme.t("根据文档像素/秒控制尺寸、流量和整笔不透明度；下方曲线的横轴为速度比例。")}
                    RowLayout {Layout.fillWidth:true;visible:root.library.speedDynamicsEnabled
                        Label {id:speedCaption; text:Theme.t("速度上限");color:Theme.text;Layout.fillWidth:true}
                        CompactSpinBox {scrubLabel: speedCaption; objectName:"settingsSpeedMax";from:1;to:100000;editable:true;implicitWidth:86;implicitHeight:20;value:Math.round(root.library.speedDynamicsMaxSpeed);onValueModified:root.setSpeedDynamicsMax(value);tooltip:Theme.t("速度达到此值后使用曲线右端；单位像素/秒。")}
                        Label {text:"px/s";color:Theme.muted;font.pixelSize:9}
                    }
                    SpeedCurveEditor {library:root.library;target:"size";prefix:"speedSize";caption:Theme.t("尺寸随速度变化");curveHelp:Theme.t("横轴为归一化速度，纵轴为尺寸比例；Ctrl点击节点切换直线/曲线。");minimumHelp:Theme.t("最低尺寸比例；不启用时保持原尺寸。");nodeModes:root.library.speedDynamics.size.nodeModes || [];smooth:root.library.speedDynamics.size.interpolation==="smooth-pchip-v1";curve:root.library.speedSizeCurve;minimum:root.library.speedSizeMinimum}
                    SpeedCurveEditor {library:root.library;target:"flow";prefix:"speedFlow";caption:Theme.t("流量随速度变化");curveHelp:Theme.t("横轴为归一化速度，纵轴为流量比例；Ctrl点击节点切换直线/曲线。");minimumHelp:Theme.t("最低流量比例。");nodeModes:root.library.speedDynamics.flow.nodeModes || [];smooth:root.library.speedDynamics.flow.interpolation==="smooth-pchip-v1";curve:root.library.speedFlowCurve;minimum:root.library.speedFlowMinimum}
                    SpeedCurveEditor {library:root.library;target:"opacity";prefix:"speedOpacity";caption:Theme.t("不透明度随速度变化");curveHelp:Theme.t("横轴为归一化速度，纵轴为整笔不透明度比例；独立于流量曲线。");minimumHelp:Theme.t("最低不透明度比例。");nodeModes:root.library.speedDynamics.opacity.nodeModes || [];smooth:root.library.speedDynamics.opacity.interpolation==="smooth-pchip-v1";curve:root.library.speedOpacityCurve;minimum:root.library.speedOpacityMinimum}
                    CompactCheckBox {objectName:"settingsTangentEnabled";text:Theme.t("启用切向压力动态");checked:root.library.tangentDynamicsEnabled;font.pixelSize:10;onToggled:root.setTangentDynamicsEnabled(checked);tooltip:Theme.t("使用数位笔的切向压力（-1到1归一化）控制尺寸、流量和整笔不透明度。")}
                    SpeedCurveEditor {library:root.library;target:"size";prefix:"tangentSize";caption:Theme.t("尺寸随切向压力变化");curveHelp:Theme.t("横轴为切向压力归一化值，纵轴为尺寸比例；Ctrl点击节点切换直线/曲线。");minimumHelp:Theme.t("最低尺寸比例。");nodeModes:root.library.tangentDynamics.size.nodeModes || [];smooth:root.library.tangentDynamics.size.interpolation==="smooth-pchip-v1";curve:root.library.tangentSizeCurve;minimum:root.library.tangentSizeMinimum;setControl:function(points,minimum,modes){return root.setTangentControl("size",points,minimum,modes)};resetControl:function(){return root.resetTangentControl("size")}}
                    SpeedCurveEditor {library:root.library;target:"flow";prefix:"tangentFlow";caption:Theme.t("流量随切向压力变化");curveHelp:Theme.t("横轴为切向压力归一化值，纵轴为流量比例；Ctrl点击节点切换直线/曲线。");minimumHelp:Theme.t("最低流量比例。");nodeModes:root.library.tangentDynamics.flow.nodeModes || [];smooth:root.library.tangentDynamics.flow.interpolation==="smooth-pchip-v1";curve:root.library.tangentFlowCurve;minimum:root.library.tangentFlowMinimum;setControl:function(points,minimum,modes){return root.setTangentControl("flow",points,minimum,modes)};resetControl:function(){return root.resetTangentControl("flow")}}
                    SpeedCurveEditor {library:root.library;target:"opacity";prefix:"tangentOpacity";caption:Theme.t("不透明度随切向压力变化");curveHelp:Theme.t("横轴为切向压力归一化值，纵轴为整笔不透明度比例；独立于流量曲线。");minimumHelp:Theme.t("最低不透明度比例。");nodeModes:root.library.tangentDynamics.opacity.nodeModes || [];smooth:root.library.tangentDynamics.opacity.interpolation==="smooth-pchip-v1";curve:root.library.tangentOpacityCurve;minimum:root.library.tangentOpacityMinimum;setControl:function(points,minimum,modes){return root.setTangentControl("opacity",points,minimum,modes)};resetControl:function(){return root.resetTangentControl("opacity")}}
                    CompactCheckBox {objectName:"settingsDistanceEnabled";text:Theme.t("启用距离动态");checked:root.library.distanceDynamicsEnabled;font.pixelSize:10;onToggled:root.setDistanceDynamicsEnabled(checked);tooltip:Theme.t("按当前笔触累计文档距离控制尺寸、流量和整笔不透明度。")}
                    RowLayout {Layout.fillWidth:true;visible:root.library.distanceDynamicsEnabled
                        Label {id:distanceCaption; text:Theme.t("距离上限");color:Theme.text;Layout.fillWidth:true}
                        CompactSpinBox {scrubLabel: distanceCaption; objectName:"settingsDistanceMax";from:1;to:100000;editable:true;implicitWidth:86;implicitHeight:20;value:Math.round(root.library.distanceDynamicsMaxDistance);onValueModified:root.setDistanceDynamicsMax(value);tooltip:Theme.t("笔触距离达到此值后使用曲线右端；单位文档像素。")}
                        Label {text:"px";color:Theme.muted;font.pixelSize:9}
                    }
                    SpeedCurveEditor {library:root.library;target:"size";prefix:"distanceSize";caption:Theme.t("尺寸随笔触距离变化");curveHelp:Theme.t("横轴为归一化笔触距离，纵轴为尺寸比例；Ctrl点击节点切换直线/曲线。");minimumHelp:Theme.t("最低尺寸比例。");nodeModes:root.library.distanceDynamics.size.nodeModes || [];smooth:root.library.distanceDynamics.size.interpolation==="smooth-pchip-v1";curve:root.library.distanceSizeCurve;minimum:root.library.distanceSizeMinimum;setControl:function(points,minimum,modes){return root.setDistanceControl("size",points,minimum,modes)};resetControl:function(){return root.resetDistanceControl("size")}}
                    SpeedCurveEditor {library:root.library;target:"flow";prefix:"distanceFlow";caption:Theme.t("流量随笔触距离变化");curveHelp:Theme.t("横轴为归一化笔触距离，纵轴为流量比例；Ctrl点击节点切换直线/曲线。");minimumHelp:Theme.t("最低流量比例。");nodeModes:root.library.distanceDynamics.flow.nodeModes || [];smooth:root.library.distanceDynamics.flow.interpolation==="smooth-pchip-v1";curve:root.library.distanceFlowCurve;minimum:root.library.distanceFlowMinimum;setControl:function(points,minimum,modes){return root.setDistanceControl("flow",points,minimum,modes)};resetControl:function(){return root.resetDistanceControl("flow")}}
                    SpeedCurveEditor {library:root.library;target:"opacity";prefix:"distanceOpacity";caption:Theme.t("不透明度随笔触距离变化");curveHelp:Theme.t("横轴为归一化笔触距离，纵轴为整笔不透明度比例；独立于流量曲线。");minimumHelp:Theme.t("最低不透明度比例。");nodeModes:root.library.distanceDynamics.opacity.nodeModes || [];smooth:root.library.distanceDynamics.opacity.interpolation==="smooth-pchip-v1";curve:root.library.distanceOpacityCurve;minimum:root.library.distanceOpacityMinimum;setControl:function(points,minimum,modes){return root.setDistanceControl("opacity",points,minimum,modes)};resetControl:function(){return root.resetDistanceControl("opacity")}}
                    CompactCheckBox {objectName:"settingsTiltEnabled";text:Theme.t("启用倾斜幅度动态");checked:root.library.tiltDynamicsEnabled;font.pixelSize:10;onToggled:root.setTiltDynamicsEnabled(checked);tooltip:Theme.t("使用数位笔倾斜幅度（0到90度归一化）控制尺寸、流量和整笔不透明度。")}
                    SpeedCurveEditor {library:root.library;target:"size";prefix:"tiltSize";caption:Theme.t("尺寸随倾斜幅度变化");curveHelp:Theme.t("横轴为倾斜幅度归一化值，纵轴为尺寸比例；Ctrl点击节点切换直线/曲线。");minimumHelp:Theme.t("最低尺寸比例。");nodeModes:root.library.tiltDynamics.size.nodeModes || [];smooth:root.library.tiltDynamics.size.interpolation==="smooth-pchip-v1";curve:root.library.tiltSizeCurve;minimum:root.library.tiltSizeMinimum;setControl:function(points,minimum,modes){return root.setTiltControl("size",points,minimum,modes)};resetControl:function(){return root.resetTiltControl("size")}}
                    SpeedCurveEditor {library:root.library;target:"flow";prefix:"tiltFlow";caption:Theme.t("流量随倾斜幅度变化");curveHelp:Theme.t("横轴为倾斜幅度归一化值，纵轴为流量比例；Ctrl点击节点切换直线/曲线。");minimumHelp:Theme.t("最低流量比例。");nodeModes:root.library.tiltDynamics.flow.nodeModes || [];smooth:root.library.tiltDynamics.flow.interpolation==="smooth-pchip-v1";curve:root.library.tiltFlowCurve;minimum:root.library.tiltFlowMinimum;setControl:function(points,minimum,modes){return root.setTiltControl("flow",points,minimum,modes)};resetControl:function(){return root.resetTiltControl("flow")}}
                    SpeedCurveEditor {library:root.library;target:"opacity";prefix:"tiltOpacity";caption:Theme.t("不透明度随倾斜幅度变化");curveHelp:Theme.t("横轴为倾斜幅度归一化值，纵轴为整笔不透明度比例；独立于流量曲线。");minimumHelp:Theme.t("最低不透明度比例。");nodeModes:root.library.tiltDynamics.opacity.nodeModes || [];smooth:root.library.tiltDynamics.opacity.interpolation==="smooth-pchip-v1";curve:root.library.tiltOpacityCurve;minimum:root.library.tiltOpacityMinimum;setControl:function(points,minimum,modes){return root.setTiltControl("opacity",points,minimum,modes)};resetControl:function(){return root.resetTiltControl("opacity")}}
                    CompactCheckBox {objectName:"settingsRotationEnabled";text:Theme.t("启用笔旋转动态");checked:root.library.rotationDynamicsEnabled;font.pixelSize:10;onToggled:root.setRotationDynamicsEnabled(checked);tooltip:Theme.t("使用数位笔旋转角（整圈归一化）控制尺寸、流量和整笔不透明度。")}
                    SpeedCurveEditor {library:root.library;target:"size";prefix:"rotationSize";caption:Theme.t("尺寸随笔旋转变化");curveHelp:Theme.t("横轴为笔旋转整圈归一化值，纵轴为尺寸比例；Ctrl点击节点切换直线/曲线。");minimumHelp:Theme.t("最低尺寸比例。");nodeModes:root.library.rotationDynamics.size.nodeModes || [];smooth:root.library.rotationDynamics.size.interpolation==="smooth-pchip-v1";curve:root.library.rotationSizeCurve;minimum:root.library.rotationSizeMinimum;setControl:function(points,minimum,modes){return root.setRotationControl("size",points,minimum,modes)};resetControl:function(){return root.resetRotationControl("size")}}
                    SpeedCurveEditor {library:root.library;target:"flow";prefix:"rotationFlow";caption:Theme.t("流量随笔旋转变化");curveHelp:Theme.t("横轴为笔旋转整圈归一化值，纵轴为流量比例；Ctrl点击节点切换直线/曲线。");minimumHelp:Theme.t("最低流量比例。");nodeModes:root.library.rotationDynamics.flow.nodeModes || [];smooth:root.library.rotationDynamics.flow.interpolation==="smooth-pchip-v1";curve:root.library.rotationFlowCurve;minimum:root.library.rotationFlowMinimum;setControl:function(points,minimum,modes){return root.setRotationControl("flow",points,minimum,modes)};resetControl:function(){return root.resetRotationControl("flow")}}
                    SpeedCurveEditor {library:root.library;target:"opacity";prefix:"rotationOpacity";caption:Theme.t("不透明度随笔旋转变化");curveHelp:Theme.t("横轴为笔旋转整圈归一化值，纵轴为整笔不透明度比例；独立于流量曲线。");minimumHelp:Theme.t("最低不透明度比例。");nodeModes:root.library.rotationDynamics.opacity.nodeModes || [];smooth:root.library.rotationDynamics.opacity.interpolation==="smooth-pchip-v1";curve:root.library.rotationOpacityCurve;minimum:root.library.rotationOpacityMinimum;setControl:function(points,minimum,modes){return root.setRotationControl("opacity",points,minimum,modes)};resetControl:function(){return root.resetRotationControl("opacity")}}
                    CompactCheckBox {objectName:"settingsDirectionEnabled";text:Theme.t("启用笔触方向动态");checked:root.library.directionDynamicsEnabled;font.pixelSize:10;onToggled:root.setDirectionDynamicsEnabled(checked);tooltip:Theme.t("使用画布运动方向角控制尺寸、流量和整笔不透明度。")}
                    SpeedCurveEditor {library:root.library;target:"size";prefix:"directionSize";caption:Theme.t("尺寸随笔触方向变化");curveHelp:Theme.t("横轴为笔触方向整圈归一化值，纵轴为尺寸比例；Ctrl点击节点切换直线/曲线。");minimumHelp:Theme.t("最低尺寸比例。");nodeModes:root.library.directionDynamics.size.nodeModes || [];smooth:root.library.directionDynamics.size.interpolation==="smooth-pchip-v1";curve:root.library.directionSizeCurve;minimum:root.library.directionSizeMinimum;setControl:function(points,minimum,modes){return root.setDirectionControl("size",points,minimum,modes)};resetControl:function(){return root.resetDirectionControl("size")}}
                    SpeedCurveEditor {library:root.library;target:"flow";prefix:"directionFlow";caption:Theme.t("流量随笔触方向变化");curveHelp:Theme.t("横轴为笔触方向整圈归一化值，纵轴为流量比例；Ctrl点击节点切换直线/曲线。");minimumHelp:Theme.t("最低流量比例。");nodeModes:root.library.directionDynamics.flow.nodeModes || [];smooth:root.library.directionDynamics.flow.interpolation==="smooth-pchip-v1";curve:root.library.directionFlowCurve;minimum:root.library.directionFlowMinimum;setControl:function(points,minimum,modes){return root.setDirectionControl("flow",points,minimum,modes)};resetControl:function(){return root.resetDirectionControl("flow")}}
                    SpeedCurveEditor {library:root.library;target:"opacity";prefix:"directionOpacity";caption:Theme.t("不透明度随笔触方向变化");curveHelp:Theme.t("横轴为笔触方向整圈归一化值，纵轴为整笔不透明度比例；独立于流量曲线。");minimumHelp:Theme.t("最低不透明度比例。");nodeModes:root.library.directionDynamics.opacity.nodeModes || [];smooth:root.library.directionDynamics.opacity.interpolation==="smooth-pchip-v1";curve:root.library.directionOpacityCurve;minimum:root.library.directionOpacityMinimum;setControl:function(points,minimum,modes){return root.setDirectionControl("opacity",points,minimum,modes)};resetControl:function(){return root.resetDirectionControl("opacity")}}
                    CompactCheckBox {objectName:"settingsFadeEnabled";text:Theme.t("启用渐隐动态");checked:root.library.fadeDynamicsEnabled;font.pixelSize:10;onToggled:root.setFadeDynamicsEnabled(checked);tooltip:Theme.t("按印章步数从完整响应渐隐到最低比例；适用于 ABR 渐隐控制。")}
                    RowLayout {Layout.fillWidth:true;visible:root.library.fadeDynamicsEnabled
                        Label {id:stepsCaption; text:Theme.t("步数");color:Theme.text;Layout.fillWidth:true}
                        CompactSpinBox {scrubLabel: stepsCaption; objectName:"settingsFadeSteps";from:1;to:10000;editable:true;implicitWidth:86;implicitHeight:20;value:root.library.fadeSteps;onValueModified:root.setFadeSteps(value);tooltip:Theme.t("渐隐达到最低比例所需的印章数量。")}
                    }
                    SpeedCurveEditor {library:root.library;target:"size";prefix:"fadeSize";caption:Theme.t("尺寸渐隐曲线");curveHelp:Theme.t("横轴为渐隐进度，纵轴为尺寸比例；Ctrl点击节点切换直线/曲线。");minimumHelp:Theme.t("最低尺寸比例。");nodeModes:root.library.fadeDynamics.size.nodeModes || [];smooth:root.library.fadeDynamics.size.interpolation==="smooth-pchip-v1";curve:root.library.fadeSizeCurve;minimum:root.library.fadeSizeMinimum;setControl:function(points,minimum,modes){return root.setFadeControl("size",points,minimum,modes)};resetControl:function(){return root.resetFadeControl("size")}}
                    SpeedCurveEditor {library:root.library;target:"flow";prefix:"fadeFlow";caption:Theme.t("流量渐隐曲线");curveHelp:Theme.t("横轴为渐隐进度，纵轴为流量比例；Ctrl点击节点切换直线/曲线。");minimumHelp:Theme.t("最低流量比例。");nodeModes:root.library.fadeDynamics.flow.nodeModes || [];smooth:root.library.fadeDynamics.flow.interpolation==="smooth-pchip-v1";curve:root.library.fadeFlowCurve;minimum:root.library.fadeFlowMinimum;setControl:function(points,minimum,modes){return root.setFadeControl("flow",points,minimum,modes)};resetControl:function(){return root.resetFadeControl("flow")}}
                    SpeedCurveEditor {library:root.library;target:"opacity";prefix:"fadeOpacity";caption:Theme.t("不透明度渐隐曲线");curveHelp:Theme.t("横轴为渐隐进度，纵轴为整笔不透明度比例；Ctrl点击节点切换直线/曲线。");minimumHelp:Theme.t("最低不透明度比例。");nodeModes:root.library.fadeDynamics.opacity.nodeModes || [];smooth:root.library.fadeDynamics.opacity.interpolation==="smooth-pchip-v1";curve:root.library.fadeOpacityCurve;minimum:root.library.fadeOpacityMinimum;setControl:function(points,minimum,modes){return root.setFadeControl("opacity",points,minimum,modes)};resetControl:function(){return root.resetFadeControl("opacity")}}
                }
                }
                Loader {objectName:"brushSettingsCategory:13";Layout.fillWidth:true;Layout.minimumWidth:0;active:root.category===13;visible:active
                    sourceComponent:ColumnLayout {
                    spacing:10
                    CompactCheckBox {objectName:"settingsAirbrushEnabled";text:Theme.t("启用喷枪");checked:root.library.airbrush.enabled;font.pixelSize:10;onToggled:root.setAirbrushField("enabled",checked);tooltip:Theme.t("按住不动时按固定时间间隔持续沉积颜色；用于画笔和橡皮，涂抹与湿混不启用。")}
                    RowLayout {Layout.fillWidth:true;visible:root.library.airbrush.enabled
                        Label {id:intervalCaption; text:Theme.t("喷涂间隔");color:Theme.text;font.pixelSize:10;Layout.fillWidth:true}
                        CompactSpinBox {scrubLabel: intervalCaption; objectName:"settingsAirbrushInterval";from:1;to:1000;editable:true;implicitWidth:70;implicitHeight:20;value:Math.round(root.library.airbrush.intervalMs);onValueModified:root.setAirbrushField("intervalMs",value);tooltip:Theme.t("同一位置两次自动沉积之间的时间，单位毫秒。")}
                        Label {text:"ms";color:Theme.muted;font.pixelSize:9}
                    }
                    Label {
                        Layout.fillWidth:true
                        wrapMode:Text.Wrap
                        color:Theme.muted
                        text:root.library.wetMix.enabled ? Theme.t("湿混合开启时，喷枪暂停生效。") : Theme.t("按住不动时持续喷涂。间隔越短，颜色累积越快。适用于画笔和橡皮。")
                    }
                }
                }
                Loader {objectName:"brushSettingsCategory:7";Layout.fillWidth:true;Layout.minimumWidth:0;active:root.category===7;visible:active
                    sourceComponent:ColumnLayout {
                    visible:root.category===7;Layout.fillWidth:true;spacing:10
                    CompactCheckBox {objectName:"brushCursorEnabled";text:Theme.t("笔尖轮廓");checked:root.library.cursorOutline;font.pixelSize:10;onToggled:root.library.cursorOutline=checked;tooltip:Theme.t("按画布明暗自动调整笔尖边界的黑白颜色。")}
                    CompactCheckBox {objectName:"brushCursorComposite";text:Theme.t("复合光标");checked:root.library.cursorComposite;font.pixelSize:10;onToggled:root.library.cursorComposite=checked;tooltip:Theme.t("同时显示允许溢出的第二基础笔尖范围；只影响显示，不改变实际笔触，不预演随机散布。")}
                    CompactCheckBox {objectName:"brushCursorImageEnabled";text:Theme.t("半透明图片");checked:root.library.cursorImage;font.pixelSize:10;onToggled:root.library.cursorImage=checked;tooltip:Theme.t("用白色显示实际图片笔尖覆盖，不影响绘画；简化圆形模式下隐藏。")}
                    ColumnLayout {
                        Layout.fillWidth:true;spacing:2
                        Label {id:cursorOpacityCaption; text:Theme.t("图片不透明度");color:Theme.text;font.pixelSize:10}
                        CompactSlider {objectName:"brushCursorImageOpacitySlider";Layout.fillWidth:true;Layout.minimumWidth:0;from:1;to:100;stepSize:1;value:root.library.cursorImageOpacity;enabled:root.library.cursorImage;onEditCommitted:root.library.cursorImageOpacity=Math.round(value);ToolTip.delay:1000;ToolTip.visible:hovered;ToolTip.text:Theme.t("仅调整光标图片的显示透明度，不影响实际笔触。")}
                        RowLayout {
                            CompactSpinBox {scrubLabel: cursorOpacityCaption; objectName:"brushCursorImageOpacity";from:1;to:100;editable:true;implicitWidth:66;implicitHeight:20;value:root.library.cursorImageOpacity;enabled:root.library.cursorImage;onValueModified:root.library.cursorImageOpacity=value;tooltip:Theme.t("光标图片显示不透明度（%）。")}
                            Label {text:"%";color:Theme.text;font.pixelSize:10}
                        }
                    }
                    Label {visible:root.library.cursorImage && PaintClient.cursorImageMessage.length>0;text:PaintClient.cursorImageMessage;Layout.fillWidth:true;wrapMode:Text.WordWrap;color:Theme.muted;font.pixelSize:9}
                    CompactCheckBox {objectName:"brushCursorSimple";text:Theme.t("简化圆形");checked:root.library.cursorSimple;font.pixelSize:10;onToggled:root.library.cursorSimple=checked;tooltip:Theme.t("使用标称大小的圆形轮廓，不改变实际笔尖。")}
                    Label {objectName:"brushCursorAdaptiveHint";text:Theme.t("轮廓自动适应画布明暗：暗处亮、亮处暗；软件显示使用黑白轮廓。");Layout.fillWidth:true;wrapMode:Text.WordWrap;color:Theme.muted;font.pixelSize:9}
                    CompactCheckBox {objectName:"brushCursorCenter";text:Theme.t("中心十字");checked:root.library.cursorCenter;font.pixelSize:10;onToggled:root.library.cursorCenter=checked;tooltip:Theme.t("在笔尖中心显示精确定位十字。")}
                    CompactCheckBox {objectName:"brushCursorHoverOnly";text:Theme.t("仅悬停时显示");checked:root.library.cursorHoverOnly;font.pixelSize:10;onToggled:root.library.cursorHoverOnly=checked;tooltip:Theme.t("开始绘画时隐藏笔尖预览，结束后恢复。")}
                    RowLayout {
                        Label {id:cursorWidthCaption; text:Theme.t("线宽");color:Theme.text;font.pixelSize:10;Layout.fillWidth:true}
                        CompactSpinBox {scrubLabel: cursorWidthCaption; objectName:"brushCursorWidth";from:0;to:3;editable:true;implicitWidth:66;implicitHeight:20;value:root.library.cursorWidth;onValueModified:root.library.cursorWidth=value;tooltip:Theme.t("0为单条细线；1–3为双线轮廓宽度，单位为界面像素。")}
                    }
                    Label {text:Theme.t("全局绘画偏好；不随笔刷包导出。CapsLock 切换精确光标。");Layout.fillWidth:true;wrapMode:Text.WordWrap;color:Theme.muted;font.pixelSize:9}
                    Label {text:PaintClient.brushOutlineMessage;visible:text.length>0;Layout.fillWidth:true;wrapMode:Text.WordWrap;color:Theme.muted;font.pixelSize:9}
                }
                }
                Loader {objectName:"brushSettingsCategory:8";Layout.fillWidth:true;Layout.minimumWidth:0;active:root.category===8;visible:active
                    sourceComponent:ColumnLayout {
                    visible:root.category===8;Layout.fillWidth:true;spacing:6
                    Label {objectName:"brushSourceDescription";textFormat:Text.PlainText;text:root.library.sourceResource.length?Theme.t("导入时快照 · 当前编辑不会改变来源报告"):Theme.t("此预设没有 ABR 来源记录");Layout.fillWidth:true;wrapMode:Text.WordWrap;color:Theme.muted;font.pixelSize:10}
                    RowLayout {Layout.fillWidth:true
                        Button {objectName:"refreshBrushSource";text:PaintClient.brushSourceBusy?Theme.t("读取中…"):Theme.t("刷新来源");Layout.fillWidth:true;Layout.minimumWidth:0;implicitHeight:24;enabled:root.library.sourceResource.length>0 && !PaintClient.brushSourceBusy;onClicked:root.inspectSource()}
                        Button {objectName:"restoreBrushSource";text:Theme.t("恢复来源基线");Layout.fillWidth:true;Layout.minimumWidth:0;implicitHeight:24;enabled:root.sourceInfo.baseline!==undefined && root.library.sourceResource.length>0;onClicked:root.library.restoreSourceBaseline(root.sourceInfo);ToolTip.delay:1000;ToolTip.visible:hovered;ToolTip.text:Theme.t("恢复导入时的纹理、笔尖和动态参数；不改变预设身份或分组。")}
                    }
                    Label {objectName:"brushSourceError";textFormat:Text.PlainText;text:PaintClient.brushSourceMessage;visible:text.length>0;Layout.fillWidth:true;wrapMode:Text.WordWrap;color:Theme.muted;font.pixelSize:10}
                    Label {objectName:"brushSourceName";textFormat:Text.PlainText;visible:root.sourceInfo.originalName!==undefined;text:root.sourceInfo.originalName || "";Layout.fillWidth:true;wrapMode:Text.WrapAnywhere;color:Theme.text;font.pixelSize:10}
                    Label {textFormat:Text.PlainText;visible:root.sourceInfo.format!==undefined;text:"ABR "+root.sourceInfo.fileVersion+(root.sourceInfo.fileSubversion?"."+root.sourceInfo.fileSubversion:"")+" · "+root.sourceInfo.converter+" v"+root.sourceInfo.converterVersion;Layout.fillWidth:true;wrapMode:Text.WrapAnywhere;color:Theme.muted;font.pixelSize:9}
                    Label {objectName:"brushSourceBaseline";textFormat:Text.PlainText;visible:root.sourceInfo.baseline!==undefined;text:root.sourceInfo.baseline?Theme.t("导入大小 ")+root.sourceInfo.baseline.diameter+Theme.t(" px · 间距 ")+Math.round(root.sourceInfo.baseline.spacing*100)+Theme.t("%\n圆度 ")+Math.round(root.sourceInfo.baseline.roundness*100)+Theme.t("% · 角度 ")+root.sourceInfo.baseline.angle+Theme.t("° · 流量 ")+Math.round(root.sourceInfo.baseline.flow*100)+"%":"";Layout.fillWidth:true;wrapMode:Text.WordWrap;color:Theme.muted;font.pixelSize:9}
                    Label {text:Theme.t("兼容报告（")+(root.sourceInfo.report?root.sourceInfo.report.length:0)+Theme.t(" 项）");visible:root.sourceInfo.report!==undefined;color:Theme.text;font.pixelSize:10}
                    ListView {
                        objectName:"brushSourceReport";Layout.fillWidth:true;Layout.preferredHeight:160;visible:root.sourceInfo.report!==undefined;clip:true
                        model:root.sourceInfo.report || [];spacing:6
                        ScrollBar.vertical:ScrollBar {}
                        delegate:Text {
                            required property var modelData
                            width:ListView.view.width-12;textFormat:Text.PlainText;wrapMode:Text.WrapAnywhere;font.pixelSize:9;color:Theme.muted
                            text:(modelData.status==="mapped"?Theme.t("已映射"):modelData.status==="approximate"?Theme.t("近似"):Theme.t("未执行"))+" · "+modelData.path+"\n"+modelData.reason
                        }
                    }
                }
                }
                Loader {objectName:"brushSettingsCategory:12";Layout.fillWidth:true;Layout.minimumWidth:0;active:root.category===12;visible:active
                    sourceComponent:ColumnLayout {Layout.fillWidth:true;spacing:5
                        CompactCheckBox {objectName:"settingsOutlineEnabled";text:Theme.t("启用整笔描边");checked:root.outline.enabled;onToggled:if(!root.setOutlineField("enabled",checked))checked=Qt.binding(function(){return root.outline.enabled})}
                        CompactCheckBox {objectName:"settingsOutlineAllowOverflow";text:Theme.t("允许溢出");checked:root.outline.allowOverflow;onToggled:root.setOutlineField("allowOverflow",checked);tooltip:Theme.t("允许独立来源的描边超出主体描边形状；仍遵守画布、选区和图层锁定。")}
                        Label {text:Theme.t("位置");color:Theme.text;font.pixelSize:10}
                        CompactComboBox {objectName:"settingsOutlinePlacement";Layout.fillWidth:true;model:[Theme.t("外描边"),Theme.t("居中描边"),Theme.t("内描边")];property var values:["outside","center","inside"];currentIndex:values.indexOf(root.outline.placement);onActivated:root.setOutlineField("placement",values[currentIndex])}
                        CompactCheckBox {objectName:"settingsOutlineSecondaryColor";text:Theme.t("使用色轮第二颜色");checked:root.outline.secondaryColor;onToggled:root.setOutlineField("secondaryColor",checked)}
                        Label {text:Theme.t("宽度方式");color:Theme.text;font.pixelSize:10}
                        CompactComboBox {objectName:"settingsOutlineWidthMode";Layout.fillWidth:true;model:[Theme.t("独立像素"),Theme.t("相对主笔百分比")];currentIndex:root.outline.width.relative?1:0;onActivated:root.setOutlineWidth("relative",currentIndex===1)}
                        ParameterSlider {title:Theme.t("宽度");sliderName:"settingsOutlinePixels";visible:!root.outline.width.relative;to:2000;decimals:0;unit:"px";value:root.outline.width.pixels;onCommitted:value=>root.setOutlineWidth("pixels",value)}
                        ParameterSlider {title:Theme.t("相对宽度");sliderName:"settingsOutlinePercent";visible:root.outline.width.relative;to:10000;decimals:0;unit:"%";value:root.outline.width.percent;onCommitted:value=>root.setOutlineWidth("percent",value)}
                        Label {text:Theme.t("描边来源");color:Theme.text;font.pixelSize:10}
                        CompactComboBox {objectName:"settingsOutlineSource";Layout.fillWidth:true;model:[Theme.t("自身笔刷"),Theme.t("已有笔刷"),Theme.t("纹理")];property var values:["self-brush","existing-brush","texture"];currentIndex:root.choosingOutlineTexture?2:values.indexOf(root.outline.source.model)
                            onActivated:{root.choosingOutlineTexture=currentIndex===2;if(currentIndex===0)root.setOutlineField("source",{model:"self-brush"});else if(currentIndex===1)root.library.usePresetAsOutline(root.library.selectedId)}}
                        CompactComboBox {objectName:"settingsOutlinePreset";visible:root.outline.source.model==="existing-brush";Layout.fillWidth:true;model:root.library.presetRows();textRole:"name";currentIndex:-1;displayText:Theme.t("选择笔刷并捕获快照");onActivated:{if(currentIndex>=0)root.library.usePresetAsOutline(model[currentIndex].id);currentIndex=-1}}
                        ColumnLayout {visible:root.outline.source.model==="existing-brush";Layout.fillWidth:true
                            ParameterSlider {title:Theme.t("大小");sliderName:"settingsOutlineBrushSize";from:1;to:root.library.maxDiameter;decimals:0;unit:"px";value:root.outline.source.brush?.diameter||24;onCommitted:value=>root.setOutlineBrush("diameter",value)}
                        }
                        ColumnLayout {visible:root.choosingOutlineTexture || root.outline.source.model==="texture" || root.outline.source.model==="self-brush";Layout.fillWidth:true
                            BrushResourcePicker {objectName:"settingsOutlineTexturePicker";Layout.fillWidth:true;resource:root.outline.source.texture?.resource||"";resourceRole:root.outline.source.model==="self-brush" && !root.choosingOutlineTexture?4:3;showActions:true;importName:"importOutlineTexture";resetName:"resetOutlineTexture";onImportRequested:{outlineTextureDialog.selfBrush=root.outline.source.model==="self-brush" && !root.choosingOutlineTexture;outlineTextureDialog.open()} onResetRequested:{root.choosingOutlineTexture=root.outline.source.model==="texture" || root.choosingOutlineTexture;root.setOutlineField("source",{model:"self-brush"})}}
                            Label {objectName:"settingsOutlineTextureHint";text:root.outline.source.model==="self-brush" && !root.choosingOutlineTexture?Theme.t("自身描边独立纹理；不改变主笔刷纹理。"):Theme.t("选择资源或直接导入描边纹理；独立于主笔刷纹理。");color:Theme.muted;font.pixelSize:9;wrapMode:Text.WordWrap;Layout.fillWidth:true}
                            CompactCheckBox {objectName:"settingsSelfOutlineTextureEnabled";visible:root.outline.source.model==="self-brush" && !root.choosingOutlineTexture;enabled:root.outline.source.texture!==undefined;text:Theme.t("启用描边纹理");checked:root.outline.source.texture?.enabled||false;onToggled:root.setOutlineTexture("enabled",checked)}
                            CompactComboBox {objectName:"settingsOutlineTextureSpace";Layout.fillWidth:true;enabled:root.outline.source.texture!==undefined;model:[Theme.t("文档纸纹"),Theme.t("笔尖局部")];currentIndex:root.outline.source.texture?.space==="tip"?1:0;onActivated:root.setOutlineTexture("space",currentIndex===1?"tip":"document")}
                            ParameterSlider {title:Theme.t("深度");sliderName:"settingsOutlineTextureDepth";enabled:root.outline.source.texture!==undefined;unit:"%";value:(root.outline.source.texture?.depth||0)*100;onCommitted:value=>root.setOutlineTexture("depth",value/100)}
                        }
                        Label {text:Theme.t("复刻主体每次落笔的大小与动作；当前支持干画笔普通像素层。");color:Theme.muted;font.pixelSize:9;wrapMode:Text.WordWrap;Layout.fillWidth:true}
                    }
                }
                Loader {objectName:"brushSettingsCategory:11";Layout.fillWidth:true;Layout.minimumWidth:0;active:root.category===11;visible:active
                    sourceComponent:ColumnLayout {visible:root.category===11;Layout.fillWidth:true;Layout.minimumWidth:0;spacing:5
                    CompactCheckBox {objectName:"settingsTaperEnabled";text:Theme.t("启用起收笔");checked:root.library.strokeTaper.enabled;onToggled:{let data=Object.assign({},root.library.strokeTaper);data.enabled=checked;root.library.setStrokeTaper(data)} tooltip:Theme.t("按实际绘画距离调整笔触两端；关闭时保留所有参数。")}
                    Label {objectName:"settingsTaperEndLabel";text:Theme.t("编辑笔端");color:Theme.text;font.pixelSize:10;Layout.fillWidth:true}
                    CompactComboBox {objectName:"settingsTaperEnd";Layout.fillWidth:true;model:[Theme.t("起笔"),Theme.t("收笔")];currentIndex:root.taperEnd==="start"?0:1;onActivated:root.taperEnd=currentIndex===0?"start":"end"}
                    Label {text:Theme.t("长度模式");color:Theme.text;font.pixelSize:10}
                    CompactComboBox {objectName:"settingsTaperLengthMode";Layout.fillWidth:true;model:[Theme.t("独立像素"),Theme.t("相对笔刷尺寸")];currentIndex:root.taperRelative?1:0;onActivated:root.setTaperLengthMode(currentIndex===1)}
                    CompactCheckBox {objectName:"settingsTaperTransparent";text:Theme.t("端部透明");checked:root.library.strokeTaper[root.taperEnd].opacity.minimum<1;onToggled:root.setTaperTransparent(checked);tooltip:Theme.t("关闭后不额外减淡该端，尺寸曲线仍然生效。")}
                    RowLayout {Layout.fillWidth:true;visible:!root.taperRelative
                        Label {text:Theme.t("长度");color:Theme.text;Layout.fillWidth:true}
                        CompactTextField {objectName:"settingsTaperLength";Layout.preferredWidth:90;implicitHeight:20;text:(taperLengthSlider.pressed?taperLengthSlider.editedValue:root.library.strokeTaper[root.taperEnd].lengthPx).toFixed(0);validator:IntValidator {bottom:0;top:4096;locale:"C"} onEditingFinished:{if(acceptableInput)root.setTaperEndField("lengthPx",Math.round(Number(text)));text=Qt.binding(function(){return (taperLengthSlider.pressed?taperLengthSlider.editedValue:root.library.strokeTaper[root.taperEnd].lengthPx).toFixed(0)})} hoverEnabled:true;ToolTip.delay:1000;ToolTip.visible:hovered;ToolTip.text:Theme.t("文档像素距离，0 表示该端不处理；不随笔刷尺寸缩放。")}
                        Label {text:"px";color:Theme.muted}
                    }
                    MappedSlider {id: taperLengthSlider;objectName:"settingsTaperLengthSlider";visible:!root.taperRelative;Layout.fillWidth:true;from:0;to:4096;value:root.library.strokeTaper[root.taperEnd].lengthPx;stepSize:1;exponential:true;onMoved:root.setTaperEndField("lengthPx",editedValue)}
                    RowLayout {Layout.fillWidth:true;visible:root.taperRelative
                        Label {text:Theme.t("相对长度");color:Theme.text;Layout.fillWidth:true}
                        CompactTextField {objectName:"settingsTaperPercent";Layout.preferredWidth:90;implicitHeight:20;text:Number(taperPercentSlider.pressed?taperPercentSlider.value:(root.library.strokeTaper[root.taperEnd].lengthPercent||0)).toFixed(0);validator:IntValidator {bottom:0;top:10000;locale:"C"} onEditingFinished:{if(acceptableInput)root.setTaperEndField("lengthPercent",Math.round(Number(text)));text=Qt.binding(function(){return Number(taperPercentSlider.pressed?taperPercentSlider.value:(root.library.strokeTaper[root.taperEnd].lengthPercent||0)).toFixed(0)})}}
                        Label {text:"%";color:Theme.muted}
                    }
                    CompactSlider {id: taperPercentSlider;objectName:"settingsTaperPercentSlider";visible:root.taperRelative;Layout.fillWidth:true;from:0;to:10000;value:root.library.strokeTaper[root.taperEnd].lengthPercent||0;stepSize:1;snapMode:Slider.SnapAlways;onEditCommitted:root.setTaperEndField("lengthPercent",Math.round(value))}
                    Label {visible:root.taperRelative;text:Theme.t("实际长度 ")+Math.min(4096,root.library.radius*2*(root.library.strokeTaper[root.taperEnd].lengthPercent||0)/100).toFixed(2)+Theme.t(" px（上限4096）");color:Theme.muted;font.pixelSize:9}
                    PressureCurveEditor {library:taperControls;target:"size";prefix:"taperSize";fixedEndpoints:true;caption:Theme.t("尺寸随距离变化");curveHelp:Theme.t("横轴为从笔端向内的归一化距离，纵轴为尺寸比例；Ctrl点击节点切换直线/曲线。端点固定。");minimumHelp:Theme.t("最低尺寸比例；100% 表示不缩小笔尖。")}
                    PressureCurveEditor {library:taperControls;target:"opacity";prefix:"taperOpacity";fixedEndpoints:true;caption:Theme.t("不透明度随距离变化");curveHelp:Theme.t("横轴为从笔端向内的归一化距离，纵轴为不透明度比例；独立于尺寸曲线。端点固定。");minimumHelp:Theme.t("最低不透明度比例；100% 表示不额外减淡。")}
                    Label {text:Theme.t("收笔随实际笔画末端更新；抬笔不补线。两端重叠时取较低比例。");Layout.fillWidth:true;wrapMode:Text.WordWrap;color:Theme.muted;font.pixelSize:9}
                }
                }
                Loader {objectName:"brushSettingsCategory:10";Layout.fillWidth:true;Layout.minimumWidth:0;active:root.category===10;visible:active
                    sourceComponent:ColumnLayout {visible:root.category===10;Layout.fillWidth:true;Layout.minimumWidth:0;spacing:5
                    WetCheck {objectName:"settingsWetEnabled";text:Theme.t("启用湿混");checked:root.library.wetMix.enabled;onToggled:if(!root.setWetField("enabled",checked))checked=Qt.binding(function(){return root.library.wetMix.enabled});tooltip:Theme.t("画笔和涂抹复用二维载色。涂抹仍使用工具栏强度、压感和取样设置；橡皮请先关闭湿混。关闭时保留参数。")}
                    WetField {title:Theme.t("湿度");field:"wetness";help:Theme.t("控制画布颜色参与拾色和混合的程度。")}
                    WetField {title:Theme.t("拾色");field:"pickup";help:Theme.t("每次印章将画布颜色带入载体的比例。")}
                    WetField {title:Theme.t("混合");field:"mix";help:Theme.t("沉积时将载色与当前位置的画布颜色混合。")}
                    WetField {title:Theme.t("载色量");field:"load";help:Theme.t("重新载色时装入前景色的量；不会缩放已经保留的颜色。")}
                    WetField {title:Theme.t("沉积");field:"deposit";help:Theme.t("将笔尖持有的颜色沉积到画布上的比例。")}
                    WetField {title:Theme.t("消耗");field:"consumption";help:Theme.t("沿绘画距离消耗载色；抬笔移动不消耗。")}
                    WetCheck {objectName:"settingsWetAllLayers";text:Theme.t("对所有图层取样");checked:root.library.wetMix.allLayers;onToggled:root.setWetField("allLayers",checked);tooltip:Theme.t("画笔从可见合成结果拾色，只修改当前图层。涂抹使用工具栏的同名开关；编辑蒙版时不能开启合成取样。")}
                    WetCheck {objectName:"settingsWetAutoClean";text:Theme.t("每笔自动清洗");checked:root.library.wetMix.autoClean;onToggled:root.setWetField("autoClean",checked);tooltip:Theme.t("每条笔触开始时先清除保留的颜色，再执行自动装载。")}
                    WetCheck {objectName:"settingsWetAutoLoad";text:Theme.t("每笔自动载色");checked:root.library.wetMix.autoLoad;onToggled:root.setWetField("autoLoad",checked);tooltip:Theme.t("每条笔触开始时装入前景色；涂抹还须开启手指绘画。关闭自动清洗和自动载色可保留上一笔或手动载色。")}
                    ColumnLayout {Layout.fillWidth:true;Layout.minimumWidth:0
                        Button {Layout.fillWidth:true;Layout.minimumWidth:0;objectName:"wetCleanBrush";text:Theme.t("清洗");implicitHeight:24;enabled:root.library.wetMix.enabled && PaintClient.ready && !PaintClient.drawing && !PaintClient.wetActionBusy;onClicked:PaintClient.cleanWetBrush();ToolTip.delay:1000;ToolTip.visible:hovered;ToolTip.text:Theme.t("清除当前主、第二笔尖保留的载色，不修改画布。")}
                        Button {Layout.fillWidth:true;Layout.minimumWidth:0;objectName:"wetLoadBrush";text:Theme.t("载入前景色");implicitHeight:24;enabled:root.library.wetMix.enabled && PaintClient.ready && !PaintClient.drawing && !PaintClient.wetActionBusy;onClicked:PaintClient.loadWetBrush();ToolTip.delay:1000;ToolTip.visible:hovered;ToolTip.text:Theme.t("按当前载色量装入前景色。关闭每笔自动清洗和自动载色可保留此次载色。")}
                    }
                }
                }
                Loader {objectName:"brushSettingsCategory:9";Layout.fillWidth:true;Layout.minimumWidth:0;active:root.category===9;visible:active
                    sourceComponent:ColumnLayout {visible:root.category===9;Layout.fillWidth:true;Layout.minimumWidth:0;spacing:5
                    CompactCheckBox {objectName:"settingsSmoothingEnabled";text:Theme.t("启用平滑");checked:root.library.smoothing.enabled;onToggled:{let data=Object.assign({},root.library.smoothing);data.enabled=checked;root.library.setSmoothing(data)} tooltip:Theme.t("平滑位置和压力输入；主笔刷与第二笔刷共用同一路径。关闭时仍保留参数。")}
                    SmoothingField {title:Theme.t("位置平滑");field:"positionMs";to:250;unit:"ms";help:Theme.t("减轻指针抖动；数值越大，跟随延迟越明显。")}
                    SmoothingField {title:Theme.t("压力平滑");field:"pressureMs";to:250;unit:"ms";help:Theme.t("独立平滑压力变化；不改变位置滤波的时间设置。")}
                    SmoothingField {title:Theme.t("速度响应");field:"speedResponse";factor:100;to:100;unit:"%";help:Theme.t("快速移动时减少位置平滑延迟；压力平滑保持独立。")}
                    SmoothingField {title:Theme.t("稳定距离");field:"stabilizerPx";to:128;unit:"px";help:Theme.t("指针移动超过此距离后画笔开始跟随；抬笔停在当前笔画末端，不补线。")}
                }
                }
                Button {objectName:"resetBrushPreset";visible:root.category===8;text:Theme.t("重置预设");implicitHeight:22;Layout.minimumWidth:0;Layout.maximumWidth:parameterScroll.availableWidth;Layout.alignment:Qt.AlignLeft;Layout.topMargin:6;onClicked:root.library.resetPreset();ToolTip.delay:1000;ToolTip.visible:hovered;ToolTip.text:Theme.t("恢复此预设的初始参数；不改变当前颜色、工具或画布历史。")}
            }
        }
    }
    Rectangle {
        objectName:"brushStrokePreview";Layout.fillWidth:true;Layout.preferredHeight:60;radius:4;color:Theme.input;border.color:hover.containsMouse ? Theme.controlEdge : Theme.hover
        Image {objectName:"brushStrokePreviewImage";anchors.fill:parent;anchors.margins:4;source:root.library.selectedPreview;fillMode:Image.PreserveAspectFit;asynchronous:true}
        Text {anchors.centerIn:parent;text:root.library.previewMessage;font.pixelSize:9;color:Theme.muted;visible:!root.library.selectedPreview.length}
        ToolTip.delay:1000;ToolTip.visible:hover.containsMouse;ToolTip.text:Theme.t("实际引擎压感笔触 · 预览固定白色及正常模式 · 双击重新生成")
        MouseArea {id:hover;anchors.fill:parent;hoverEnabled:true;onDoubleClicked:root.library.retryPreview()}
    }
    component WetCheck: CompactCheckBox {
        id:wetCheck
        Layout.fillWidth:true;Layout.minimumWidth:0;font.pixelSize:10
        contentItem:Text {text:wetCheck.text;font:wetCheck.font;color:wetCheck.enabled?Theme.text:Theme.disabled;leftPadding:19;verticalAlignment:Text.AlignVCenter;wrapMode:Text.WordWrap}
    }
    component WetField: ParameterSlider {
        property string field
        property string help:""
        unit:"%"
        sliderName:"settingsWet"+field
        value:root.library.wetMix[field]*100
        tooltip:help
        onCommitted:value=>root.setWetField(field,value/100)
    }
    component SmoothingField: ParameterSlider {
        property string field
        property real factor:1
        property string help:""
        sliderName:"settingsSmoothing"+field
        value:root.library.smoothing[field]*factor
        tooltip:help
        onCommitted:value=>{let data=Object.assign({},root.library.smoothing);data[field]=value/factor;root.library.setSmoothing(data)}
    }
    component DualField: ParameterSlider {
        property string field
        property string module:""
        property string prefix:"settingsDual"
        property real factor:100
        unit:"%"
        sliderName:prefix+module+field
        inputName:sliderName+(decimals>0?"Decimal":"Input")
        value:Number((module?root.dualModule(module):root.dual)[field]||0)*factor
        onCommitted:value=>root.setDualField(field,value/factor,module)
        tooltip:Theme.t("第二笔尖的")+title+Theme.t("；关闭功能后仍保留设置。")
    }
    component TextureField: ParameterSlider {
        property string field
        property real factor:100
        property string help:""
        sliderName:"settingsTexture"+field
        value:(root.library.texture[field]||0)*factor
        tooltip:help
        onCommitted:value=>root.setTextureField(field,value/factor)
    }
    component TipField: ParameterSlider {
        property string field
        property real factor:100
        property string help:""
        sliderName:"settingsBrush"+field
        value:root.library[field]*factor
        tooltip:help
        onCommitted:value=>root.library[field]=value/factor
    }
    component TransferField: ParameterSlider {
        property string field
        property string help:""
        unit:"%"
        sliderName:"settingsTransfer"+field
        value:root.library.transferJitter[field]*100
        tooltip:help
        onCommitted:value=>root.setTransferJitterField(field,value)
    }
    Timer {id:previewDelay;interval:100;onTriggered:root.library.requestPreview(root.library.selectedId)}
    FileDialog {id:tipDialog;title:Theme.t("导入图片笔尖");nameFilters:[Theme.t("PNG 图片 (*.png)")];onAccepted:PaintClient.importBrushTip(selectedFile,root.tipInterpretationMode)}
    FileDialog {id:outlineTextureDialog;property bool selfBrush:false;title:Theme.t("导入描边纹理");nameFilters:[Theme.t("PNG 图片 (*.png)")];onAccepted:PaintClient.importBrushTexture(selectedFile,root.textureInterpretationMode,true,selfBrush)}
    FileDialog {id:textureDialog;title:Theme.t("导入纹理");nameFilters:[Theme.t("PNG 图片 (*.png)")];onAccepted:PaintClient.importBrushTexture(selectedFile,root.textureInterpretationMode)}
    FileDialog {id:dualDialog;title:Theme.t("导入第二笔尖");nameFilters:[Theme.t("PNG 图片 (*.png)")];onAccepted:PaintClient.importDualBrushTip(selectedFile,root.dualInterpretationMode)}
    Component.onCompleted:previewDelay.restart()
    Connections {target:root.library;function onSettingsChanged(){if(root.outline.source.model==="texture")root.choosingOutlineTexture=false;root.wetError="";previewDelay.restart();if(root.category===8 && root.inspectedSource!==root.library.sourceResource)root.inspectSource()}}
}

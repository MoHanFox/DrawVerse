import QtQuick
import QtQuick.Controls
import QtQuick.Window
import QtQuick.Shapes
import DrawVerse 1.0
import "../theme"
import "../controls" as Controls
import "../preferences"
import "../menus"
import "../tools"
Rectangle {
    id:root
    property var ownClient: PaintClient
    property string documentId: ""
    property bool initialDocument: false
    property var parkingParent
    property var mainWindow
    property bool savingBlocked: false
    property alias canvasResizeOverlay:resizeOverlay
    property alias canvasView:canvas
    function startBlur(kind) {
        if (!ownClient.beginAdjustment(kind)) return
        blur.kind=kind
        frost.checked=false
        noiseMode.currentIndex=0
        coloredNoise.checked=false
        blur.defaultRadius=blur.initialAmount
        blur.points=[];blur.selected=-1
        blur.cx=blur.cy=0.5
        blur.ending=0
        blur.dirty=false
        mainWindow.filterEditing=true
        blur.forceActiveFocus()
        if(kind>=7)blur.schedule()
    }
    readonly property bool editing:blur.visible || ownClient.liquifyActive || ownClient.transformActive || resizeOverlay.visible
    property bool restoreEditingFocus: false
    onEditingChanged: {
        restoreEditingFocus=!editing
        if (!editing) Qt.callLater(restoreCanvasFocus)
    }
    function restoreCanvasFocus() {
        if (!restoreEditingFocus || editing || ownClient.transformBusy || ownClient.liquifyBusy || !visible || !canvas.enabled) return
        const host=canvas.Window.window
        if (!host || !host.visible) return
        // Restored floating panels may activate after the editing flag changes.
        // Keep the request until the document window actually becomes active.
        canvas.forceActiveFocus(Qt.OtherFocusReason)
        if (!host.active) host.requestActivate()
        else restoreEditingFocus=false
    }
    Connections {
        target:root.ownClient
        function onStateChanged(){if(root.restoreEditingFocus)Qt.callLater(root.restoreCanvasFocus)}
    }
    Connections {
        target:canvas.Window.window
        function onActiveChanged(){if(root.restoreEditingFocus)Qt.callLater(root.restoreCanvasFocus)}
    }
    onVisibleChanged:if(visible && restoreEditingFocus)Qt.callLater(restoreCanvasFocus)
    readonly property bool singleCursorLine:ownClient.brushLibrary.cursorSimple || ownClient.brushLibrary.cursorWidth===0
    readonly property real cursorLineWidth:singleCursorLine?1:ownClient.brushLibrary.cursorWidth
    readonly property color cursorLineColor:"black"
    readonly property real fallbackWidth:singleCursorLine && !canvas.gpuDisplay?2:cursorLineWidth
    color:Theme.background;clip:true
    // Release window-owned cursor/selection texture sources before reparenting.
    function park(){visible=false;parent=parkingParent}
    function attach(host){visible=false;parent=host;width=Qt.binding(()=>host.width);height=Qt.binding(()=>host.height);visible=true;canvas.forceActiveFocus()}
    Rectangle {
        id:canvasBackground;anchors.fill:parent;color:Theme.background
        TransparencyGrid {objectName:"canvasTransparency";x:canvas.documentRect.x;y:canvas.documentRect.y;width:canvas.documentRect.width;height:canvas.documentRect.height}
        // Layers are viewport-sized. Their opacity applies after capture, so the two static
        // providers are sampled by the compositor without drawing a duplicate backdrop.
        Loader {id:transformBelow;anchors.fill:parent;active:canvas.forwardPreview;sourceComponent:PaintCanvas {previewPart:1;interactive:false;client:root.ownClient;anchors.fill:parent;presentationRect:canvas.documentRect;opacity:0;layer.enabled:true;layer.textureSize:canvas.layer.textureSize}}
        Loader {id:transformAbove;anchors.fill:parent;active:canvas.forwardPreview;sourceComponent:PaintCanvas {previewPart:2;interactive:false;client:root.ownClient;anchors.fill:parent;presentationRect:canvas.documentRect;opacity:0;layer.enabled:true;layer.textureSize:canvas.layer.textureSize}}
        PaintCanvas {
            id:canvas;initialFitRatio:.76;objectName:root.initialDocument?"mainCanvas":"documentCanvas:"+root.documentId;anchors.fill:parent;client:root.ownClient;focus:true;enabled:!lettering.visible && !root.savingBlocked && !resizeOverlay.visible
            readonly property var typeEditor:lettering
            readonly property var assist:guide
            readonly property rect guideControlRect:guide.controlRect
            guideEditing:guide.visible && (guide.panel===1 || guide.shapes.released || guide.shapes.settingsOpen || guide.shapes.kind>=0)
            shapeAssist:guide.canDraw && guide.shapes.config.enabled && !root.ownClient.smudgeTool
            onShapeStart:point=>guide.shapes.start(point)
            onShapeMove:(point,constrain,proportional)=>guide.shapes.move(point,constrain,proportional)
            onShapeEnd:guide.shapes.end()
            onShapeAbort:guide.shapes.reset()
            snapEnabled:guide.canDraw && guide.references.length>0
            onGuideBegin:point=>guide.begin(point)
            onGuideMove:point=>guide.move(point)
            readonly property rect liquifyBarRect:liquifyPanel.active ? Qt.rect(liquifyPanel.x,liquifyPanel.y,liquifyPanel.width,liquifyPanel.height) : Qt.rect(0,0,0,0)
            readonly property var canvasResizeEditor:resizeOverlay.visible?resizeOverlay:null
            resizeNavigation:resizeOverlay.visible || lettering.visible
            layer.enabled:forwardPreview
            layer.textureSize:Qt.size(Math.max(1,Math.min(2048,Math.ceil(width*Screen.devicePixelRatio))),Math.max(1,Math.min(2048,Math.ceil(height*Screen.devicePixelRatio))))
            layer.smooth:true
            layer.effect:ShaderEffect {
                property var source
                property var belowImage:transformBelow.item
                property var aboveImage:transformAbove.item
                fragmentShader:"qrc:/shaders/transform-composite.frag.qsb"
            }
        }
    }
    DrawingAssist {
        id:guide; anchors.fill:parent; z:26; view:canvas; client:root.ownClient
        visible:canvas.enabled && canvas.interactive && !root.editing && !client.adjustmentActive
    }
    Image {
        objectName:"secondaryBrushCursorImage";z:8
        x:canvas.secondaryCursorRect.x;y:canvas.secondaryCursorRect.y+(canvas.secondaryCursorRect.height-height)/2
        width:canvas.secondaryCursorRect.width;height:canvas.secondaryCursorRect.height*canvas.secondaryCursorRoundness
        rotation:canvas.secondaryCursorAngle
        opacity:root.ownClient.brushLibrary.cursorImageOpacity/100
        visible:!lettering.visible && !blur.visible && canvas.secondaryCursorVisible && root.ownClient.brushLibrary.cursorImage && !root.ownClient.brushLibrary.cursorSimple && !root.ownClient.liquifyActive && root.ownClient.cursorSecondaryTipImage.length>0
        source:visible?root.ownClient.cursorSecondaryTipImage:""
        cache:false;smooth:true
    }
    Image {
        objectName:"brushCursorImage";z:8.5
        x:canvas.brushCursorRect.x;y:canvas.brushCursorRect.y+(canvas.brushCursorRect.height-height)/2
        width:canvas.brushCursorRect.width;height:canvas.brushCursorRect.height*canvas.brushCursorRoundness
        rotation:canvas.brushCursorAngle
        opacity:root.ownClient.brushLibrary.cursorImageOpacity/100
        visible:!lettering.visible && !blur.visible && canvas.brushCursorVisible && root.ownClient.brushLibrary.cursorImage && !root.ownClient.brushLibrary.cursorSimple && !root.ownClient.liquifyActive && root.ownClient.cursorTipImage.length>0
        source:visible?root.ownClient.cursorTipImage:""
        cache:false;smooth:true
    }
    Item {
        id:outlineSource;anchors.fill:parent;z:9
    Shape {
        objectName:"secondaryBrushCursorOutline";z:9
        id:secondCursor
        readonly property bool imageOutline:!root.ownClient.liquifyActive && !root.ownClient.brushLibrary.cursorSimple && root.ownClient.cursorSecondaryHasImage && root.ownClient.cursorSecondaryOutlineReady
        readonly property bool simplified:root.ownClient.liquifyActive || root.ownClient.brushLibrary.cursorSimple || root.ownClient.cursorSecondaryHasImage && !root.ownClient.cursorSecondaryOutlineReady
        readonly property real aspect:simplified?1:canvas.secondaryCursorRoundness
        x:canvas.secondaryCursorRect.x;y:canvas.secondaryCursorRect.y+(canvas.secondaryCursorRect.height-height)/2
        width:canvas.secondaryCursorRect.width;height:canvas.secondaryCursorRect.height*aspect
        rotation:simplified?0:canvas.secondaryCursorAngle
        visible:!lettering.visible && !blur.visible && canvas.secondaryCursorVisible && canvas.secondaryCursorRect.width>0 && (root.ownClient.liquifyActive || root.ownClient.brushLibrary.cursorOutline)
        ShapePath {
            objectName:"secondaryBrushCursorArcOuter";strokeWidth:secondCursor.imageOutline?-1:root.ownClient.liquifyActive?1:root.fallbackWidth;strokeColor:root.ownClient.liquifyActive?"black":root.cursorLineColor;fillColor:"transparent"
            PathAngleArc {centerX:secondCursor.width/2;centerY:secondCursor.height/2;radiusX:secondCursor.width/2;radiusY:secondCursor.height/2;startAngle:0;sweepAngle:360}
        }
        ShapePath {
            objectName:"secondaryBrushCursorArcInner";strokeWidth:secondCursor.imageOutline || root.singleCursorLine && canvas.gpuDisplay && !root.ownClient.liquifyActive?-1:root.ownClient.liquifyActive?1:root.fallbackWidth;strokeColor:"white";fillColor:"transparent"
            PathAngleArc {centerX:secondCursor.width/2;centerY:secondCursor.height/2;radiusX:Math.max(.5,secondCursor.width/2-(root.ownClient.liquifyActive || root.singleCursorLine?1:root.ownClient.brushLibrary.cursorWidth));radiusY:Math.max(.5,secondCursor.height/2-(root.ownClient.liquifyActive || root.singleCursorLine?1:root.ownClient.brushLibrary.cursorWidth));startAngle:0;sweepAngle:360}
        }
        ShapePath {
            objectName:"secondaryImageBrushOuterPath"
            scale:Qt.size(secondCursor.width,secondCursor.height)
            strokeWidth:secondCursor.imageOutline?(root.singleCursorLine?root.fallbackWidth:root.cursorLineWidth+2):-1;strokeColor:root.cursorLineColor;fillColor:"transparent"
            capStyle:ShapePath.RoundCap
            PathSvg {path:secondCursor.imageOutline?root.ownClient.cursorSecondaryOutlinePath:""}
        }
        ShapePath {
            objectName:"secondaryImageBrushInnerPath"
            scale:Qt.size(secondCursor.width,secondCursor.height)
            strokeWidth:secondCursor.imageOutline && (!root.singleCursorLine || !canvas.gpuDisplay)?root.cursorLineWidth:-1;strokeColor:"white";fillColor:"transparent"
            capStyle:ShapePath.RoundCap
            PathSvg {path:secondCursor.imageOutline?root.ownClient.cursorSecondaryOutlinePath:""}
        }
    }
    Shape {
        objectName:"brushCursorOutline";z:10
        id:tipCursor
        readonly property bool imageOutline:!root.ownClient.liquifyActive && !root.ownClient.brushLibrary.cursorSimple && root.ownClient.cursorHasImage && root.ownClient.cursorOutlineReady
        readonly property bool simplified:root.ownClient.liquifyActive || root.ownClient.brushLibrary.cursorSimple || root.ownClient.cursorHasImage && !root.ownClient.cursorOutlineReady
        readonly property real aspect:simplified?1:canvas.brushCursorRoundness
        x:canvas.brushCursorRect.x;y:canvas.brushCursorRect.y+(canvas.brushCursorRect.height-height)/2
        width:canvas.brushCursorRect.width;height:canvas.brushCursorRect.height*aspect
        rotation:simplified?0:canvas.brushCursorAngle
        visible:!lettering.visible && !blur.visible && canvas.brushCursorVisible && canvas.brushCursorRect.width>0 && (root.ownClient.liquifyActive || root.ownClient.brushLibrary.cursorOutline)
        ShapePath {
            objectName:"brushCursorArcOuter";strokeWidth:tipCursor.imageOutline?-1:root.ownClient.liquifyActive?1:root.fallbackWidth;strokeColor:root.ownClient.liquifyActive?"black":root.cursorLineColor;fillColor:"transparent"
            PathAngleArc {centerX:tipCursor.width/2;centerY:tipCursor.height/2;radiusX:tipCursor.width/2;radiusY:tipCursor.height/2;startAngle:0;sweepAngle:360}
        }
        ShapePath {
            objectName:"brushCursorArcInner";strokeWidth:tipCursor.imageOutline || root.singleCursorLine && canvas.gpuDisplay && !root.ownClient.liquifyActive?-1:root.ownClient.liquifyActive?1:root.fallbackWidth;strokeColor:"white";fillColor:"transparent"
            PathAngleArc {centerX:tipCursor.width/2;centerY:tipCursor.height/2;radiusX:Math.max(.5,tipCursor.width/2-(root.ownClient.liquifyActive || root.singleCursorLine?1:root.ownClient.brushLibrary.cursorWidth));radiusY:Math.max(.5,tipCursor.height/2-(root.ownClient.liquifyActive || root.singleCursorLine?1:root.ownClient.brushLibrary.cursorWidth));startAngle:0;sweepAngle:360}
        }
        ShapePath {
            objectName:"imageBrushOuterPath"
            scale:Qt.size(tipCursor.width,tipCursor.height)
            strokeWidth:tipCursor.imageOutline?(root.singleCursorLine?root.fallbackWidth:root.cursorLineWidth+2):-1;strokeColor:root.cursorLineColor;fillColor:"transparent"
            capStyle:ShapePath.RoundCap
            PathSvg {path:tipCursor.imageOutline?root.ownClient.cursorOutlinePath:""}
        }
        ShapePath {
            objectName:"imageBrushInnerPath"
            scale:Qt.size(tipCursor.width,tipCursor.height)
            strokeWidth:tipCursor.imageOutline && (!root.singleCursorLine || !canvas.gpuDisplay)?root.cursorLineWidth:-1;strokeColor:"white";fillColor:"transparent"
            capStyle:ShapePath.RoundCap
            PathSvg {path:tipCursor.imageOutline?root.ownClient.cursorOutlinePath:""}
        }
    }
    }
    AdaptiveCursor {
        objectName:"adaptiveBrushCursor";z:10
        backgroundItem:canvasBackground;outlineItem:outlineSource
        active:canvas.gpuDisplay && root.visible && (tipCursor.visible || secondCursor.visible)
        function bounds(shape) {
            if(!shape.visible)return null
            if(!shape.imageOutline && shape.width>0 && shape.height>0){
                // A giant ellipse can surround the entire viewport with its
                // contour outside it. Avoid two full-window passes in that case.
                const inset=root.cursorLineWidth+4
                const rx=shape.width/2-inset,ry=shape.height/2-inset
                let inside=rx>0 && ry>0
                for(const corner of [Qt.point(0,0),Qt.point(root.width,0),Qt.point(0,root.height),Qt.point(root.width,root.height)]){
                    const p=shape.mapFromItem(outlineSource,corner)
                    inside=inside && Math.pow((p.x-shape.width/2)/rx,2)+Math.pow((p.y-shape.height/2)/ry,2)<1
                }
                if(inside)return null
            }
            return shape.mapToItem(outlineSource,Qt.rect(0,0,shape.width,shape.height))
        }
        captureRect: {
            // Explicit dependencies also track rotated ellipses and the second tip.
            const pose=[tipCursor.x,tipCursor.y,tipCursor.width,tipCursor.height,tipCursor.rotation,secondCursor.x,secondCursor.y,secondCursor.width,secondCursor.height,secondCursor.rotation]
            let a=bounds(tipCursor),b=bounds(secondCursor)
            if(!a && !b)return Qt.rect(0,0,0,0)
            if(!a)a=b
            if(!b)b=a
            const padding=root.cursorLineWidth+4
            const left=Math.max(0,Math.floor(Math.min(a.x,b.x)-padding)),top=Math.max(0,Math.floor(Math.min(a.y,b.y)-padding))
            const right=Math.min(root.width,Math.ceil(Math.max(a.x+a.width,b.x+b.width)+padding)),bottom=Math.min(root.height,Math.ceil(Math.max(a.y+a.height,b.y+b.height)+padding))
            return Qt.rect(left,top,Math.max(0,right-left),Math.max(0,bottom-top))
        }
    }
    Item {
        objectName:"brushCursorCenterCross";z:11
        x:canvas.cursorPosition.x-5;y:canvas.cursorPosition.y-5;width:10;height:10
        visible:!lettering.visible && !blur.visible && canvas.brushCursorVisible && !root.ownClient.liquifyActive && root.ownClient.brushLibrary.cursorCenter
        Rectangle {x:0;y:4;width:10;height:3;color:"black"}
        Rectangle {x:4;y:0;width:3;height:10;color:"black"}
        Rectangle {x:1;y:5;width:8;height:1;color:"white"}
        Rectangle {x:5;y:1;width:1;height:8;color:"white"}
    }
    Loader {
        objectName:"selectionOutlineLoader";anchors.fill:parent
        active:root.visible && (root.ownClient.selectionEnabled || canvas.selectionPreviewPoints.length>0 || canvas.selectionPreview.width>0 && canvas.selectionPreview.height>0)
        sourceComponent:SelectionPresentation {client:root.ownClient;canvasSurface:canvas}
    }
    EyedropperRing {
        objectName:"eyedropperSamplingRing";z:10
        x:canvas.cursorPosition.x-width/2;y:canvas.cursorPosition.y-height/2
        visible:canvas.samplingRingVisible
        sampledColor:canvas.sampledColor
        previousColor:canvas.previousSampleColor
    }
    Item {
        objectName:"eyedropperCursor";z:11
        x:canvas.cursorPosition.x-8;y:canvas.cursorPosition.y-8;width:17;height:17
        visible:!blur.visible && canvas.eyedropperCursorVisible
        Rectangle {x:0;y:7;width:17;height:3;color:"black"}
        Rectangle {x:7;y:0;width:3;height:17;color:"black"}
        Rectangle {x:1;y:8;width:15;height:1;color:"white"}
        Rectangle {x:8;y:1;width:1;height:15;color:"white"}
    }
    Item {
        objectName:"selectionContextArea";anchors.fill:parent;z:14
        enabled:root.ownClient.selectionEnabled && !root.editing && root.ownClient.ready && !root.ownClient.drawing && !root.ownClient.layerEditBusy && !root.ownClient.fileBusy && !root.savingBlocked
        TapHandler {
            acceptedButtons:Qt.RightButton
            onTapped:event=>{canvas.forceActiveFocus();selectionContext.popup(event.position.x,event.position.y)}
        }
    }
    GlassMenu {
        id:selectionContext;objectName:"selectionContextMenu"
        readonly property bool available:root.visible && root.ownClient.ready && root.ownClient.selectionEnabled && !root.editing && !root.ownClient.drawing && !root.ownClient.layerEditBusy && !root.ownClient.fileBusy && !root.savingBlocked
        onAvailableChanged:if(!available)close()
        Action {objectName:"contextDeselect";text:Theme.t("取消选择");enabled:selectionContext.available;onTriggered:root.ownClient.clearSelection()}
        Action {objectName:"contextInvertSelection";text:Theme.t("反向选择");enabled:selectionContext.available;onTriggered:root.ownClient.invertSelection()}
        MenuRule {}
        Action {objectName:"contextFeather";text:Theme.t("羽化…");enabled:selectionContext.available;onTriggered:selectionEditWindow.openFor(0)}
        MenuRule {}
        Action {objectName:"contextCopyLayer";text:Theme.t("通过复制创建图层");enabled:selectionContext.available;onTriggered:root.ownClient.selectionPixels(1)}
        Action {objectName:"contextCutLayer";text:Theme.t("通过剪切创建图层");enabled:selectionContext.available;onTriggered:root.ownClient.selectionPixels(2)}
        MenuRule {}
        Action {objectName:"contextFill";text:Theme.t("填充…");enabled:selectionContext.available;onTriggered:selectionEditWindow.openFor(3)}
        Action {objectName:"contextStroke";text:Theme.t("描边…");enabled:selectionContext.available;onTriggered:selectionEditWindow.openFor(4)}
        MenuRule {}
        Action {objectName:"contextFreeTransform";text:Theme.t("自由变换");enabled:selectionContext.available;onTriggered:{transformOverlay.mode=0;root.ownClient.beginTransform()}}
    }
    SelectionEditWindow {id:selectionEditWindow;controller:root.ownClient;transientParent:root.Window.window}
    CanvasResizeOverlay {id:resizeOverlay;anchors.fill:parent;z:25;controller:root.ownClient;canvasView:canvas;visible:root.mainWindow && root.mainWindow.canvasResizeTarget===root;onFinished:root.mainWindow.endCanvasResize()}
    component FilterBar: Rectangle {
        height:46;radius:7;color:Theme.surface;border.color:Theme.controlEdge
        MouseArea {anchors.fill:parent;hoverEnabled:true;acceptedButtons:Qt.AllButtons;onWheel:event=>event.accepted=true}
    }
    Loader {
        id:liquifyPanel
        active:root.ownClient.liquifyActive
        anchors.horizontalCenter:parent.horizontalCenter;y:14;z:40
        sourceComponent:FilterBar {
            width:Math.max(0,Math.min(root.width-16,liquifyBar.implicitWidth+24))
            LiquifyOptionsBar {
                id:liquifyBar;anchors.fill:parent;anchors.leftMargin:12;anchors.rightMargin:12
                controller:root.ownClient
            }
        }
    }
    Item {
        id:blur
        anchors.fill:parent; z:40
        property int kind:0
        property int defaultRadius:0
        readonly property int limit:kind===7?500:kind===8?100:kind===9?256:kind===10?300:1000
        readonly property int initialAmount:kind===7?50:kind===8?15:kind===9?12:kind===10?100:0
        readonly property bool percent:kind>=7 && kind!==9
        readonly property string effectName:kind>=7?[Theme.t("锐化"),Theme.t("杂色"),Theme.t("像素化"),Theme.t("查找边缘")][kind-7]:""
        function pathRoot(i){
            while(i>=0 && points[i] && points[i].parent>=0)i=points[i].parent
            return points[i] ? i : -1
        }
        readonly property int activePath:pathRoot(selected)
        readonly property int radius:activePath>=0 ? points[activePath].strength : defaultRadius
        readonly property int maxRadius:kind===5 ? points.reduce((v,p)=>p.parent<0?Math.max(v,p.strength):v,0) : radius
        property var points:[]
        property int selected:-1
        property bool handleFocused:false
        readonly property rect frame:canvas.documentRect
        function screen(p){return Qt.point(frame.x+p.x*frame.width,frame.y+p.y*frame.height)}
        function mid(i){
            const b=points[i], a=screen(points[b.parent]), end=screen(b)
            return Qt.point((a.x+end.x)/2-(end.y-a.y)*b.bend,(a.y+end.y)/2+(end.x-a.x)*b.bend)
        }
        function removePoint(){
            const at=selected
            if(at<0 || ending)return
            const list=points.map(p=>Object.assign({},p))
            list.splice(at,1)
            for(const p of list){
                if(p.parent===at){p.parent=-1;p.bend=0;p.strength=radius}
                else if(p.parent>at)p.parent--
            }
            selected=-1
            points=list
            schedule()
        }
        function setRadius(value){
            const next=Math.min(limit,Math.max(kind===9?1:0,Math.round(value)))
            if(activePath<0)defaultRadius=next
            else {
                const list=points.slice()
                list[activePath]=Object.assign({},list[activePath],{strength:next})
                points=list
            }
            radiusField.text=String(radius)
            schedule()
        }
        onRadiusChanged:radiusField.text=String(radius)
        property real cx:0.5
        property real cy:0.5
        property int ending:0
        property bool dirty:false
        readonly property var client:root.ownClient
        visible:kind>=3
        function schedule(){
            localPreview=client.adjustmentGpuPreview
            dirty=true
            if (!refresh.running) refresh.start()
        }
        function finish(commit){
            if (ending) return
            if(commit && radiusField.activeFocus)radiusField.applyValue()
            ending=commit?1:2
            process()
        }
        function process(){
            if (!kind || client.adjustmentBusy) return
            if (!client.adjustmentActive) {
                kind=0
                root.mainWindow.filterEditing=false
                canvas.forceActiveFocus()
                return
            }
            if (ending===2) {
                if (!client.finishAdjustment(false)) ending=0
                return
            }
            if (dirty) {
                dirty=false
                if (!client.updateAdjustmentControls(kind,{radius:maxRadius,frosted:kind===3 && frost.checked,mode:noiseMode.currentIndex,colored:coloredNoise.checked,points:points,cx:cx,cy:cy})) {
                    dirty=true
                    ending=0
                }
                return
            }
            if (ending===1 && (client.adjustmentFailed || !client.finishAdjustment(true))) ending=0
        }
        property bool localPreview:false
        Timer { id:refresh; interval:blur.client.adjustmentGpuPreview ? 8 : 32; onTriggered:blur.process() }
        Connections {
            target:blur.client
            enabled:blur.kind!==0
            function onStateChanged(){
                if (blur.localPreview && !blur.client.adjustmentGpuPreview && blur.client.adjustmentActive && !blur.ending)
                    blur.schedule()
                blur.localPreview=blur.client.adjustmentGpuPreview
                if (!blur.client.adjustmentBusy && (!blur.client.adjustmentActive || blur.ending || blur.dirty))
                    Qt.callLater(blur.process)
            }
        }
        Shortcut { sequence:"Escape"; enabled:blur.visible; onActivated:blur.finish(false) }
        Shortcut { sequence:"Return"; enabled:blur.visible && !radiusField.activeFocus; onActivated:blur.finish(true) }
        Shortcut { sequence:"Enter"; enabled:blur.visible && !radiusField.activeFocus; onActivated:blur.finish(true) }
        Shortcut { sequence:"Delete"; enabled:blur.visible && blur.selected>=0 && !radiusField.activeFocus; onActivated:blur.removePoint() }
        Repeater {
            model:blur.points.length
            delegate:Item {
                id:node
                required property int index
                readonly property var dataPoint:blur.points[index] || {x:0,y:0,parent:-1,bend:0}
                readonly property point endPoint:blur.screen(dataPoint)
                readonly property point fromPoint:dataPoint.parent<0 ? endPoint : blur.screen(blur.points[dataPoint.parent])
                readonly property point handle:dataPoint.parent<0 ? endPoint : blur.mid(index)
                anchors.fill:parent
                Shape {
                    visible:node.dataPoint.parent>=0
                    anchors.fill:parent
                    ShapePath {
                        strokeWidth:2.4; strokeColor:"#508aff"; fillColor:"transparent"
                        startX:node.fromPoint.x;startY:node.fromPoint.y
                        PathQuad {
                            x:node.endPoint.x;y:node.endPoint.y
                            controlX:2*node.handle.x-(node.fromPoint.x+x)/2
                            controlY:2*node.handle.y-(node.fromPoint.y+y)/2
                        }
                    }
                }
                Rectangle {
                    visible:node.dataPoint.parent>=0
                    width:12;height:12;radius:6
                    x:node.handle.x-6;y:node.handle.y-6
                    color:"white";border.color:"#508aff"
                    Rectangle {
                        visible:blur.handleFocused && blur.selected===node.index
                        anchors.centerIn:parent;width:5;height:5;radius:3;color:"#508aff"
                    }
                }
                Item {
                    readonly property point a:node.fromPoint
                    readonly property point b:node.endPoint
                    readonly property point h:node.handle
                    readonly property real span:Math.hypot(b.x-a.x,b.y-a.y)
                    visible:node.dataPoint.parent>=0 && span>20
                    x:b.x;y:b.y
                    rotation:Math.atan2(3*b.y+a.y-4*h.y,3*b.x+a.x-4*h.x)*180/Math.PI
                    Repeater {
                        model:[-32,32]
                        Rectangle {
                            required property real modelData
                            width:Math.min(16,parent.span*0.32);height:2.6;radius:1.3
                            x:-width-6;y:-height/2
                            transformOrigin:Item.Right
                            rotation:modelData
                            antialiasing:true;color:"#508aff"
                        }
                    }
                }
                Rectangle {
                    width:14;height:14;radius:7
                    x:node.endPoint.x-7;y:node.endPoint.y-7
                    color:"#f7f9ff";border.color:"#508aff"
                    Rectangle {
                        visible:!blur.handleFocused && blur.selected===node.index
                        anchors.centerIn:parent;width:6;height:6;radius:3;color:"#508aff"
                    }
                }
            }
        }
        MouseArea {
            id:dragBlur
            anchors.fill:parent;preventStealing:true;hoverEnabled:true
            cursorShape:canvas.spacePanning ? Qt.OpenHandCursor : Qt.ArrowCursor
            property point start
            property int initial
            property int hit:-1
            property bool curve:false
            property bool moved:false
            property int previous:-1
            function normalized(m){
                const r=blur.frame
                return Qt.point(Math.max(0,Math.min(1,(m.x-r.x)/r.width)),Math.max(0,Math.min(1,(m.y-r.y)/r.height)))
            }
            onPressed:m=>{
                // Give the canvas the whole gesture, including release after Space is lifted.
                if(canvas.spacePanning || canvas.spaceDown()){m.accepted=false;return}
                blur.forceActiveFocus()
                start=Qt.point(m.x,m.y);initial=blur.radius
                hit=-1;curve=false;moved=false
                if(blur.kind!==5 || blur.ending)return
                const near=p=>Math.hypot(p.x-m.x,p.y-m.y)<11
                for(let i=blur.points.length-1;i>=0;--i){
                    if(near(blur.screen(blur.points[i]))){hit=i;blur.handleFocused=false;blur.selected=i;return}
                }
                for(let i=0;i<blur.points.length;++i){
                    if(blur.points[i].parent>=0 && near(blur.mid(i))){hit=i;curve=true;blur.handleFocused=true;blur.selected=i;return}
                }

            }
            onReleased:{
                if(!moved && hit===-1 && blur.kind===5){
                    previous=blur.selected
                    blur.selected=-1
                }
            }
            onDoubleClicked:m=>{
                if(canvas.spacePanning || canvas.spaceDown()){m.accepted=false;return}
                if(blur.kind!==5 || blur.ending || hit>=0)return
                const r=blur.frame
                if(m.x<r.x || m.x>r.x+r.width || m.y<r.y || m.y>r.y+r.height)return
                const p=normalized(m)
                const link=previous<blur.points.length ? previous : -1
                blur.points=blur.points.concat([{x:p.x,y:p.y,parent:link,bend:0,strength:blur.defaultRadius}])
                hit=blur.points.length-1;blur.handleFocused=false;blur.selected=hit;moved=true
                blur.schedule()
            }
            onPositionChanged:m=>{
                if(!pressed || blur.ending || !(m.buttons & Qt.LeftButton))return
                const dx=m.x-start.x
                if(!moved && Math.hypot(dx,m.y-start.y)<2)return
                moved=true
                if(hit===-1){blur.setRadius(initial+dx*(m.modifiers & Qt.ShiftModifier ? .2 : m.modifiers & Qt.ControlModifier ? 5 : 1));return}
                const p=normalized(m)
                {
                    const list=blur.points.map(p=>Object.assign({},p)), b=list[hit]
                    if(!b)return
                    if(curve){
                        const a=blur.screen(list[b.parent]),end=blur.screen(b)
                        const u=end.x-a.x,v=end.y-a.y
                        b.bend=Math.max(-2,Math.min(2,((m.y-a.y)*u-(m.x-a.x)*v)/Math.max(1,u*u+v*v)))
                    }else{b.x=p.x;b.y=p.y}
                    blur.points=list
                }
                blur.schedule()
            }
        }
        FilterBar {
            anchors.horizontalCenter:parent.horizontalCenter;y:14
            width:controls.implicitWidth+24
            Row {
                id:controls;anchors.centerIn:parent;spacing:10
                Label {
                    height:28;verticalAlignment:Text.AlignVCenter;color:Theme.strongText
                    text:blur.kind>=7?blur.effectName:blur.kind===3?Theme.t("高斯模糊"):blur.kind===5?(blur.activePath>=0?Theme.t("路径强度"):Theme.t("路径模糊")):Theme.t("方框模糊")
                    font.weight:Font.DemiBold
                }
                Controls.CompactCheckBox {
                    id:frost
                    visible:blur.kind===3; enabled:!blur.ending
                    height:28;text:Theme.t("磨砂");tooltip:Theme.t("保留明暗交界处的细颗粒")
                    onClicked:blur.schedule()
                }
                Controls.CompactComboBox {
                    id:noiseMode
                    visible:blur.kind===8; enabled:!blur.ending
                    width:86;height:28;highPriorityMenu:true
                    model:[Theme.t("均匀"),Theme.t("高斯"),Theme.t("云纹")]
                    onActivated:blur.schedule()
                }
                Controls.CompactCheckBox {
                    id:coloredNoise
                    visible:blur.kind===8; enabled:!blur.ending
                    height:28;text:Theme.t("彩色")
                    onClicked:blur.schedule()
                }
                TextField {
                    id:radiusField
                    inputMethodHints:Qt.ImhDigitsOnly
                    width:60;height:28;text:"0";enabled:!blur.ending
                    padding:2;horizontalAlignment:TextInput.AlignHCenter;verticalAlignment:TextInput.AlignVCenter
                    color:Theme.strongText;selectByMouse:true
                    validator:IntValidator {bottom:blur.kind===9?1:0;top:blur.limit}
                    background:Rectangle {radius:4;color:Theme.field;border.color:radiusField.activeFocus?Theme.muted:Theme.controlEdge}
                    function applyValue(){blur.setRadius(text.length ? Number(text) : blur.radius)}
                    onActiveFocusChanged:if(activeFocus)selectAll();else if(blur.kind && !blur.ending)applyValue()
                    onAccepted:blur.forceActiveFocus()
                }
                Label {text:blur.percent?"%":"px";height:28;verticalAlignment:Text.AlignVCenter;color:Theme.muted}
                SettingsButton {text:Theme.t("重置");flatAction:true;enabled:!blur.ending
                    onClicked:{blur.points=[];blur.selected=-1;blur.cx=blur.cy=.5;frost.checked=false;noiseMode.currentIndex=0;coloredNoise.checked=false;blur.setRadius(blur.initialAmount)}}
                SettingsButton {text:Theme.t("取消");enabled:!blur.ending;onClicked:blur.finish(false)}
                SettingsButton {text:Theme.t("确定");primary:true;enabled:!blur.ending;onClicked:blur.finish(true)}
            }
            Item {
                id:track
                anchors.bottom:parent.bottom;width:parent.width;height:3;clip:true
                // Reveal the bottom slice of the same rounded geometry for all three colors.
                Rectangle {
                    anchors.bottom:parent.bottom;width:track.width;height:14;radius:7;color:Theme.controlEdge
                }
                Item {
                    id:fillBar
                    height:track.height;width:track.width*blur.radius/blur.limit;clip:true
                    Rectangle {
                        anchors.bottom:parent.bottom;width:track.width;height:14;radius:7;color:Theme.primaryButton
                    }
                    Item {
                        id:shine
                        width:Math.min(54,fillBar.width*.4);height:track.height;clip:true
                        visible:blur.client.adjustmentBusy
                        Rectangle {
                            x:-shine.x;anchors.bottom:parent.bottom;width:track.width;height:14;radius:7;color:"#9dc8ff"
                        }
                        NumberAnimation on x {
                            from:-shine.width;to:fillBar.width;duration:850;loops:Animation.Infinite
                            running:blur.visible && blur.client.adjustmentBusy && fillBar.width>0
                        }
                    }
                }
            }
        }
        Rectangle {
            anchors.horizontalCenter:parent.horizontalCenter;anchors.bottom:parent.bottom;anchors.bottomMargin:16
            width:hints.implicitWidth+24;height:34;radius:6;color:Theme.surface;opacity:.96
            Row {
                id:hints;anchors.centerIn:parent;spacing:10
                Repeater {
                    model:blur.kind>=7 ? [blur.kind===9?Theme.t("左右拖动调整色块大小"):Theme.t("左右拖动调整强度")] : blur.kind!==5 ? [Theme.t("左右拖动调整半径")]
                        : !blur.points.length ? [Theme.t("双击创建路径点")]
                        : dragBlur.pressed && dragBlur.curve ? [Theme.t("拖动中点调整曲率")]
                        : blur.selected<0 ? [Theme.t("单击选中路径点"),Theme.t("双击新建路径")]
                        : dragBlur.pressed && dragBlur.moved ? [dragBlur.hit<0?Theme.t("左右拖动调整路径强度"):Theme.t("拖动路径点")]
                        : [Theme.t("双击连接新点"),Theme.t("左右拖动调整强度"),Theme.t("Del 删除点")]
                    delegate:Row {
                        required property int index
                        required property string modelData
                        spacing:10
                        Rectangle {visible:index>0;width:1;height:12;anchors.verticalCenter:parent.verticalCenter;color:"#99d6dce5"}
                        Label {text:modelData;color:Theme.strongText;font.pixelSize:12}
                    }
                }
            }
        }
    }
    TextCanvas {
        id:lettering;anchors.fill:parent;z:24;canvas:root.canvasView;controller:root.ownClient
        enabled:root.canvasView.interactive && !root.savingBlocked && !root.editing
    }
    TransformOverlay {id:transformOverlay;enabled:canvas.interactive;opacity:canvas.interactive?1:0;anchors.fill:parent;z:15;controller:root.ownClient;canvasView:canvas}
    readonly property bool toolFocus:canvas.activeFocus || (lettering.visible && lettering.activeFocus && !lettering.drafting)
    Shortcut {
        sequence:ShortcutSettings.bindings.textTool; context:Qt.ApplicationShortcut
        enabled:root.visible && root.toolFocus && lettering.enabled && !root.ownClient.drawing && !ShortcutSettings.recording
        onActivated:lettering.activate()
    }
    Shortcut {
        sequence:ShortcutSettings.bindings.liquify;context:Qt.WindowShortcut
        enabled:root.visible && root.toolFocus && canvas.Window.window!==root.mainWindow && !root.editing && !root.ownClient.drawing && !root.ownClient.fileBusy && !root.ownClient.layerEditBusy && root.ownClient.ready
        onActivated:{lettering.leave();root.ownClient.beginLiquify()}
    }
    Shortcut {sequence: ShortcutSettings.bindings.transform;context:Qt.ApplicationShortcut;enabled:root.visible && root.toolFocus && canvas.Window.window!==root.mainWindow && !root.editing;onActivated:root.ownClient.beginTransform()}
    Shortcut {
        sequence: "Esc"
        context: Qt.ApplicationShortcut
        autoRepeat: false
        enabled: root.visible && root.ownClient.transformActive
        onActivated: root.ownClient.finishTransform(false)
    }
    Shortcut {sequences:["Return","Enter"];context:Qt.ApplicationShortcut;enabled:root.visible && root.ownClient.transformActive && !root.ownClient.textInputFocused;onActivated:root.ownClient.finishTransform(true)}
    Shortcut {sequence:"Escape";context:Qt.ApplicationShortcut;enabled:root.visible && root.ownClient.liquifyActive && !root.ownClient.drawing;onActivated:root.ownClient.finishLiquify(false)}
    Shortcut {sequences:["Return","Enter"];context:Qt.ApplicationShortcut;enabled:root.visible && !root.ownClient.textInputFocused && root.ownClient.liquifyActive && !root.ownClient.drawing && !root.ownClient.liquifyBusy;onActivated:root.ownClient.finishLiquify(true)}
    Shortcut {sequence: ShortcutSettings.bindings.smaller;context:Qt.ApplicationShortcut;enabled:root.visible && root.toolFocus && !root.ownClient.drawing;onActivated:{if(root.ownClient.liquifyActive)root.ownClient.liquifySize=Math.max(1,Math.min(root.ownClient.liquifySize-1,Math.round(root.ownClient.liquifySize/1.15)));else root.ownClient.brushRadius=Math.max(0.5,root.ownClient.brushRadius/1.15)}}
    Shortcut {sequence: ShortcutSettings.bindings.larger;context:Qt.ApplicationShortcut;enabled:root.visible && root.toolFocus && !root.ownClient.drawing;onActivated:{if(root.ownClient.liquifyActive)root.ownClient.liquifySize=Math.min(15000,Math.max(root.ownClient.liquifySize+1,Math.round(root.ownClient.liquifySize*1.15)));else root.ownClient.brushRadius=Math.min(root.ownClient.brushLibrary.maxDiameter/2,root.ownClient.brushRadius*1.15)}}
    TaskProgressOverlay {anchors.fill:parent;z:60;controller:root.ownClient}
    Shortcut {sequence: ShortcutSettings.bindings.undo;context:Qt.ApplicationShortcut;enabled:root.visible && root.toolFocus && canvas.Window.window!==root.mainWindow && !root.ownClient.drawing;onActivated:if(resizeOverlay.visible)resizeOverlay.undo();else root.ownClient.undo()}
    Shortcut {sequence:ShortcutSettings.bindings.redo;context:Qt.ApplicationShortcut;enabled:root.visible && root.toolFocus && canvas.Window.window!==root.mainWindow && !root.ownClient.drawing;onActivated:if(resizeOverlay.visible)resizeOverlay.redo();else root.ownClient.redo()}
    Shortcut { context:Qt.ApplicationShortcut; sequence:ShortcutSettings.bindings.bucket; enabled:root.visible && root.toolFocus && !root.ownClient.drawing; onActivated:{if(lettering.active)lettering.leave();root.ownClient.activateBucket() }}
    Shortcut { context:Qt.ApplicationShortcut; sequence:ShortcutSettings.bindings.wand; enabled:root.visible && root.toolFocus && !root.ownClient.drawing; onActivated:{if(lettering.active)lettering.leave();root.ownClient.activateWand() }}
    Shortcut { context:Qt.ApplicationShortcut; sequence:ShortcutSettings.bindings.smudge; enabled:root.visible && root.toolFocus && !root.ownClient.drawing; onActivated:{if(lettering.active)lettering.leave();root.ownClient.activateSmudge() }}
    Shortcut { context:Qt.ApplicationShortcut; sequence: ShortcutSettings.bindings.move; enabled: root.visible && (root.toolFocus); onActivated:{if(lettering.active)lettering.leave(); root.ownClient.activateMoveTool() }}
    Shortcut { context:Qt.ApplicationShortcut; sequence: ShortcutSettings.bindings.rectangle; enabled: root.visible && (root.toolFocus && !root.ownClient.drawing); onActivated:{if(lettering.active)lettering.leave();root.ownClient.selectionTool=1 }}
    Shortcut { context:Qt.ApplicationShortcut; sequence: ShortcutSettings.bindings.ellipse; enabled: root.visible && (root.toolFocus && !root.ownClient.drawing); onActivated:{if(lettering.active)lettering.leave();root.ownClient.selectionTool=root.ownClient.selectionTool===2?1:2 }}
    Shortcut { context:Qt.ApplicationShortcut; sequence:ShortcutSettings.bindings.lasso; enabled:root.visible && root.toolFocus && !root.ownClient.drawing && !root.ownClient.liquifyActive && !root.ownClient.transformActive; onActivated:{if(lettering.active)lettering.leave();root.ownClient.activateLasso() }}
    Shortcut { context:Qt.ApplicationShortcut; sequence:ShortcutSettings.bindings.cycleLasso; enabled:root.visible && root.toolFocus && !root.ownClient.drawing && !root.ownClient.liquifyActive && !root.ownClient.transformActive; onActivated:{if(lettering.active)lettering.leave();root.ownClient.selectionTool=root.ownClient.lassoShape===3?4:3 }}
    Shortcut { context:Qt.ApplicationShortcut; sequence: ShortcutSettings.bindings.selectAll; enabled: root.visible && (root.toolFocus && root.ownClient.ready && !root.ownClient.drawing && !root.ownClient.layerEditBusy); onActivated:root.ownClient.selectAll() }
    Shortcut { context:Qt.ApplicationShortcut; sequence: ShortcutSettings.bindings.deselect; enabled: root.visible && (root.toolFocus && root.ownClient.selectionEnabled && !root.ownClient.drawing && !root.ownClient.layerEditBusy); onActivated:root.ownClient.clearSelection() }
    Shortcut { context:Qt.ApplicationShortcut; sequence: ShortcutSettings.bindings.invert; enabled: root.visible && (root.toolFocus && root.ownClient.ready && !root.ownClient.drawing && !root.ownClient.layerEditBusy); onActivated:root.ownClient.invertSelection() }
    Shortcut { context:Qt.ApplicationShortcut; sequence: ShortcutSettings.bindings.brush; enabled: root.visible && (root.toolFocus); onActivated:{if(lettering.active)lettering.leave(); root.ownClient.activateBrush() }}
    Shortcut { context:Qt.ApplicationShortcut; sequence: ShortcutSettings.bindings.eraser; enabled: root.visible && (root.toolFocus); onActivated:{if(lettering.active)lettering.leave(); root.ownClient.activateEraser() }}
    Shortcut { context:Qt.ApplicationShortcut; sequence: ShortcutSettings.bindings.picker; enabled: root.visible && (root.toolFocus); onActivated:{if(lettering.active)lettering.leave(); root.ownClient.activateEyedropper() }}
    Shortcut {sequence:ShortcutSettings.bindings.fit;context:Qt.ApplicationShortcut;enabled:root.visible && root.toolFocus && canvas.Window.window!==root.mainWindow;onActivated:canvas.fitToView()}
}

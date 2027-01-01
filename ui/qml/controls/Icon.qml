import QtQuick
import QtQuick.Shapes
import "../theme"

Item {
    id: root
    property string name: "brush"
    readonly property bool solidLayerIcon: name==="layerEye" || name==="layerFolder" || name==="layerAlpha"
    readonly property bool toolGlyph: ["pressure","move","rectangleSelection","ellipseSelection","lassoSelection","polygonSelection","wand","brush","eraser","bucket","smudge","eyedropper","undo","redo"].includes(name)
    readonly property string detailPath: ({
        filterLayer:"M12 3C17.0 3 21 7 21 12C21 17 17 21 12 21Z",
        pressure:"M10 14L11.3 10.1L17.8 3.6L20.4 6.2L13.9 12.7ZM19 2.4L20.2 1.2Q20.8 .6 21.4 1.2L22.8 2.6Q23.4 3.2 22.8 3.8L21.6 5Z",
        brush:"M9 13C5 12 5 16 4.5 18Q4 20 2 21C7 22 12 20 11 15Z",
        bucket:"M3 12H20L12 20Q11 21 10 20ZM20 15Q16 21 20 21Q24 21 20 15Z",
        eraser:"M8 8L13 3Q14 2 15 3L21 9Q22 10 21 11L16 16Z",
        eyedropper:"M14 8L18.5 3.5C21 1 24 4 21.5 6.5L17 11ZM6 15H13L8 20L3 21Z",
        wand:"M3 18L11 10L14 13L6 21Z"
    })[name] || ""
    property color color: Theme.text
    implicitWidth: 20; implicitHeight: 20
    // Code-native vectors use a fixed view box; no font glyphs or icon-font dependency.
    readonly property var paths: ({
        copyLayers: "M8 8H21V21H8ZM4 16H3V3H16V5",
        cutLayers: "M8 7A3 3 0 1 1 2 7A3 3 0 1 1 8 7ZM8 17A3 3 0 1 1 2 17A3 3 0 1 1 8 17ZM7 9L21 20M7 15L21 4",
        typeLeft:"M3 4H21M3 9H15M3 14H21M3 19H12",
        typeCenter:"M3 4H21M6 9H18M3 14H21M7 19H17",
        typeRight:"M3 4H21M9 9H21M3 14H21M12 19H21",
        typeTop:"M3 3H21M8 7V21M16 7V16",
        typeMiddle:"M2 12H22M8 3V21M16 6V18",
        typeBottom:"M3 21H21M8 3V17M16 8V17",
        typeTool: "M4 7V4H20V7M12 4V20M8 20H16",
        layoutGrid: "M2 4H22V20H2ZM9 4V20M9 11H22",
        pathBlur: "M3 5A2 2 0 1 0 7 5A2 2 0 1 0 3 5ZM5 7Q6 19 21 16M16 12L21 16L17 21",
        layerEye: "M1 12Q12 -1 23 12Q12 25 1 12ZM7 12A5 5 0 1 0 17 12A5 5 0 1 0 7 12ZM10 12A2 2 0 1 0 14 12A2 2 0 1 0 10 12Z",
        layerFolder: "M2 5H10L12 7H22V20H2ZM4 7V10H20V9H11L9 7Z",
        layerLock: "M5 10H19V21H5ZM8 10V7A4 4 0 0 1 16 7V10M12 14V17",
        layerMove: "M2 12H22M12 2V22M5 9L2 12L5 15M19 9L22 12L19 15M9 5L12 2L15 5M9 19L12 22L15 19",
        layerAlpha: "M3 3H21V21H3ZM4 4H20V20H4ZM4 4H9V9H4ZM15 4H20V9H15ZM9 9H15V15H9ZM4 15H9V20H4ZM15 15H20V20H15Z",
        layerAdd: "M3 3H21V21H3ZM7 12H17M12 7V17",
        layerClip: "M5 4V12Q5 16 9 16H19M15 12L19 16L15 20",
        layerUnlink: "M9 5L6 8Q2 12 6 16L8 18M15 19L18 16Q22 12 18 8L16 6M3 3L21 21",
        message: "M6 4H18Q22 4 22 8V14Q22 18 18 18H11L5 22V18Q2 17.5 2 14V8Q2 4 6 4ZM7 9H17M7 13H14",
        warning: "M10.3 4Q12 1 13.7 4L22 18.5Q23 21 20.5 21H3.5Q1 21 2 18.5ZM12 9V14M12 17V17.3",
        saveFile: "M4 3H16L21 8V21H3V3ZM7 3V10H16V3M7 21V14H17V21",
        keyboard: "M2 5H22V19H2ZM5 9H6M9 9H10M13 9H14M17 9H18M5 12H6M9 12H10M13 12H14M17 12H18M8 15H16",
        newPage: "M2 5H8M5 2V8M9 5H16L22 11V21H5V9M16 5V11H22",
        clipboard: "M8 5H4V22H20V5H16M8 4H10Q12 0 14 4H16V7H8Z",
        photo: "M2 4H22V20H2ZM2 16L8 10L17 19M13 15L17 11L22 16M16 8a1.5 1.5 0 1 0 3 0a1.5 1.5 0 1 0 -3 0",
        savePreset: "M12 2V15M7 10L12 15L17 10M6 8H3V21H21V8H18",
        airbrush:"M3 9h6v6H3zM9 10l4-2v8l-4-2M16 9h.6M16 15h.6M19 12h.6M21 6h.6M21 18h.6M6 15v5",
        scatter:"M3 7a2 2 0 1 0 4 0a2 2 0 1 0 -4 0M11 5a1 1 0 1 0 2 0a1 1 0 1 0 -2 0M14 13a3 3 0 1 0 6 0a3 3 0 1 0 -6 0M5 17a2 2 0 1 0 4 0a2 2 0 1 0 -4 0",
        texture:"M4 4H20V20H4ZM4 12H20M12 4V20M4 9L9 4M15 20L20 15M4 15L7 12M12 7L15 4",
        taper:"M3 19Q8 4 21 5Q12 9 11 16Q8 22 3 19Z",
        strokeOutline:"M3 15L15 3L21 9L9 21H3ZM7 16L16 7",
        transform:"M4 4H20V20H4ZM4 4H7V7H4ZM17 4H20V7H17ZM4 17H7V20H4ZM17 17H20V20H17",
        warp:"M3 6Q12 1 21 6L19 18Q12 14 5 18ZM9 4L10 16M15 4L14 16M4 10Q12 6 20 10M5 14Q12 10 19 14M3 22Q12 17 21 22",
        link:"M9 8L6 8Q2 8 2 12Q2 16 6 16H9M15 8H18Q22 8 22 12Q22 16 18 16H15M7 12H17",
        relativePosition:"M3 20L12 3L21 20ZM12 10V16M9 16H15",
        liquify:"M3 7Q8 1 13 7Q18 13 21 7M3 17Q8 11 13 17Q18 23 21 17",
        liquifyPush:"M2 7Q6 2 9 7Q12 12 15 7M10 16H22M18 12L22 16L18 20",
        liquifyBloat:"M12 9V2M9 5L12 2L15 5M12 15V22M9 19L12 22L15 19M9 12H2M5 9L2 12L5 15M15 12H22M19 9L22 12L19 15",
        liquifyTwirl:"M20 7Q18 1 10 3Q2 5 4 14Q6 22 16 19Q22 17 19 11Q17 7 12 9Q8 11 11 14Q13 16 15 13M16 5L20 7L22 3",
        liquifyReconstruct:"M4 9Q6 3 12 3Q20 3 21 12Q20 21 12 21Q5 21 3 16M4 9L2 5M4 9L9 8M8 12H16M12 8V16",
        pressure:"M13 5.5A9 9 0 1 0 18.5 11M9.5 9A5 5 0 1 0 15 14.5",
        move: "M12 2V22M2 12H22M8.8 5.2L12 2L15.2 5.2M8.8 18.8L12 22L15.2 18.8M5.2 8.8L2 12L5.2 15.2M18.8 8.8L22 12L18.8 15.2",
        rectangleSelection: "M3 6V3H6M10 3H14M18 3H21V6M21 10V14M21 18V21H18M14 21H10M6 21H3V18M3 14V10",
        ellipseSelection: "M10 3Q12 2.5 14 3M17.5 4.6Q19 5.7 20 7.5M21 10.5Q21.3 12 21 13.5M20 16.5Q19 18.3 17.5 19.4M14 21Q12 21.5 10 21M6.5 19.4Q5 18.3 4 16.5M3 13.5Q2.7 12 3 10.5M4 7.5Q5 5.7 6.5 4.6",
        wand: "M3 18L14 7L17 10L6 21ZM11 10L14 13M7 3V8M4.5 5.5H9.5M19 2V6M17 4H21M19 13V18M16.5 15.5H21.5",
        bucket: "M3 11L11 3L20 12L12 20Q11 21 10 20L3 13Q2 12 3 11ZM5 2L12 9M3 12H20M20 15Q16 21 20 21Q24 21 20 15Z",
        smudge: "M9 20L3.5 13.5C2 11.5 4 10 6 11.5L9 14V4A1.8 1.8 0 0 1 12.6 4V10L18.5 11.5Q21 12.2 20 16L18.5 20ZM3 21H6M13 10V12M16 11V13",
        polygonSelection: "M4 15L6 5L18 3L21 13L12 19L4 15L7 21",
        selectionNew: "M4 4H18V18H4Z",
        selectionAdd: "M3 3H14V9H21V21H9V14H3Z",
        selectionSubtract: "M9 9H22V22H9Z",
        selectionIntersect: "M3 3H16V16H3Z M9 9H22V22H9Z M9 9H16V16H9Z",
        check: "M3 12L9 18L21 5",
        lassoSelection: "M9 16C4 15 2 12 3 8C4 4 9 2 14 3C19 4 22 7 21 11C20 15 15 17 11 16C8 15 6 17 7 19C8 21 11 20 11 18C11 15 9 13 7 12M10 20Q12 22 16 21",
        brush: "M9 13L17.8 3.2C20 1 23 4 20.8 6.2L11 15ZM9 13C5 12 5 16 4.5 18Q4 20 2 21C7 22 12 20 11 15M11 11L13 13",
        eraser: "M3 13L13 3Q14 2 15 3L21 9Q22 10 21 11L11 21H8L3 16Q1.5 14.5 3 13ZM8 8L16 16M11 21H22",
        eyedropper: "M12 6L18 12M14 8L18.5 3.5C21 1 24 4 21.5 6.5L17 11M13 7L4 16L3 21L8 20L17 11M6 15H13",
        undo: "M8 4L3 9L8 14M3 9H13C19 9 21 12 21 16Q21 18 20 20",
        redo: "M16 4L21 9L16 14M21 9H11C5 9 3 12 3 16Q3 18 4 20",
        imageImport: "M13 4H3V21H21V14M3 17L9 11L14 16L17 13L21 17M19 2V11M15.5 7.5L19 11L22.5 7.5M9 7.5A1 1 0 1 1 7 7.5A1 1 0 1 1 9 7.5Z",
        resetTip: "M4 4V10H10M4 10A8.5 8.5 0 1 1 5 17",
        removeTexture: "M12 4H3V21H20V13M3 16L8 11L14 17L17 14L20 17M16 3L22 9M22 3L16 9",
        importBrush: "M12 3V15M7 10L12 15L17 10M4 14V20H20V14",
        folder: "M3 6H10L12 8H21V20H3ZM3 6V4H10L12 6H21V8",
        trash: "M3 6H21M9 6V3H15V6M5 6L6 21H18L19 6M10 10V17M14 10V17",
        mask: "M2 5H22V19H2ZM16 12A4 4 0 1 1 8 12A4 4 0 1 1 16 12Z",
        filterLayer:"M12 3A9 9 0 1 1 12 21A9 9 0 1 1 12 3Z",
        filterCurves:"M3 3V21H21M4 17C14 17 8 6 20 5M10 10H14V14H10Z",
        filterLevels:"M2 20H22M5 17V13M9 17V6M13 17V3M17 17V8M21 17V15",
        filterHue:"M2 6H8M12 6H22M2 12H14M18 12H22M2 18H5M9 18H22M8 4H12V8H8ZM14 10H18V14H14ZM5 16H9V20H5Z",
        filterBalance:"M12 3V21M6 21H18M3 6H21M6 6L2 15Q6 19 10 15ZM18 6L14 15Q18 19 22 15Z",
        renamePreset: "M4 16L16 4Q17 3 18 4L20 6Q21 7 20 8L8 20L3 21ZM14 6L18 10M12 21H21",
        plus: "M12 4V20M4 12H20",
        minus: "M4 12H20",
        close: "M6 6L18 18M18 6L6 18",
        down: "M5 9L12 16L19 9",
        collapse: "M8 6L14 12L8 18M14 6L20 12L14 18",
        expand: "M16 6L10 12L16 18M10 6L4 12L10 18",
        float: "M13 3H21V11M21 3L11 13M9 5H3V21H19V15",
        dock: "M3 4H21V20H3ZM15 4V20M6 8H11M6 12H11M6 16H11",
        menu: "M4 6H20M4 12H20M4 18H20",
        layers: "M3 8L12 3L21 8L12 13ZM3 12L12 17L21 12M3 16L12 21L21 16",
        about: "M12 2A10 10 0 1 1 12 22A10 10 0 1 1 12 2M12 7V8M10 11H12V17M10 17H14",
        history: "M4 8A9 9 0 1 1 4 17M3 3V9H9M12 7V12L16 14",
        navigator: "M3 3H21V21H3ZM3 9H21M9 9V21M12 12H18V18H12Z",
        color: "M21 12A9 9 0 1 1 3 12A9 9 0 1 1 21 12ZM12 3V12L18 18M12 12L4 16",
        palette: "M12 3Q3 3 3 12Q3 21 12 21Q15 21 15 18Q15 16 18 16Q22 16 21 11Q20 3 12 3ZM8 7H8.1M14 7H14.1M18 11H18.1M6 12H6.1",
        eye: "M2 12Q12 1 22 12Q12 23 2 12ZM16 12A4 4 0 1 1 8 12A4 4 0 1 1 16 12",
        link: "M10 8L13 5Q18 1 21 5Q24 9 19 13L16 15M14 16L11 19Q6 23 3 19Q0 15 5 11L8 9M8 16L16 8",
        zoomIn: "M17 10A7 7 0 1 1 3 10A7 7 0 1 1 17 10ZM15 15L22 22M7 10H13M10 7V13",
        zoomOut: "M17 10A7 7 0 1 1 3 10A7 7 0 1 1 17 10ZM15 15L22 22M7 10H13",
        search: "M17 10A7 7 0 1 1 3 10A7 7 0 1 1 17 10ZM15 15L22 22",
        replayPlay: "M6 3L21 12L6 21Z",
        replayPause: "M5 4H9V20H5ZM15 4H19V20H15Z",
        replayBack: "M12 5L2 12L12 19ZM22 5L12 12L22 19Z",
        replayForward: "M2 5L12 12L2 19ZM12 5L22 12L12 19Z",
        page: "M4 3H15L20 8V21H4ZM15 3V8H20",
        fit: "M3 9V3H9M15 3H21V9M21 15V21H15M9 21H3V15",
        settings: "M4 6H20M4 12H20M4 18H20M8 3V9M16 9V15M10 15V21"
        ,minimize: "M5 12H19"
        ,maximize: "M5 5H19V19H5Z"
        ,restore: "M8 8V4H20V16H16M4 8H16V20H4Z"
    })
    Item {
        width: 24; height: 24
        anchors.centerIn: parent
        scale: Math.min(root.width,root.height)/24
        Shape {
            anchors.fill: parent
            id: glyphShape
            Component.onCompleted: {
                if ((root.toolGlyph || root.name.startsWith("layer") || ["filterLayer","mask","close","maximize","minimize","restore","warning","message","search","imageImport","resetTip","removeTexture"].includes(root.name)) && "preferredRendererType" in glyphShape)
                    glyphShape.preferredRendererType = Shape.CurveRenderer
            }
            ShapePath {
                strokeColor:"transparent";strokeWidth:0
                fillColor:root.name==="selectionSubtract" || root.detailPath.length ? root.color : "transparent"
                PathSvg {path:root.detailPath || "M3 3H16V9H9V16H3Z"}
            }
            ShapePath {
                strokeColor: root.solidLayerIcon ? "transparent" : root.color; strokeWidth: ["filterLayer","mask","close","maximize","minimize","restore"].includes(root.name) ? 2 : root.name==="pressure" ? 1.25 : ["newPage","photo","clipboard"].includes(root.name) ? 0.95 : root.toolGlyph ? 1.5 : 1.6
                capStyle: ShapePath.RoundCap; joinStyle: ShapePath.RoundJoin
                fillColor: root.solidLayerIcon || root.name.startsWith("replay") || root.name==="selectionNew" || root.name==="selectionAdd" ? root.color : "transparent"
                PathSvg { path: root.paths[root.name] || root.paths.page }
            }
        }
    }
}

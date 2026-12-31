pragma Singleton
import QtQuick
import QtCore as Core
import "English.js" as English
QtObject {
    readonly property QtObject shapePreferences: Core.Settings {
        category: "ShapeAssist"
        property bool enabled: false
        property int delay: 400
        property var allowed: [true,true,true,true,true,true]
    }
    property bool english: typeof UiLanguagePreference !== "undefined" && UiLanguagePreference.english
    function setEnglish(value) {
        if (typeof UiLanguagePreference !== "undefined") UiLanguagePreference.english = value
        else english = value
    }
    function t(source) { return english ? (English.strings[source] || source) : source }
    readonly property font dialogTitleFont: Qt.font({
        family: Qt.platform.os==="windows" ? "Microsoft YaHei UI" : Qt.application.font.family,
        pixelSize:16, bold:true
    })
    readonly property string numberFamily: Qt.platform.os === "windows" && Qt.fontFamilies().includes("Cascadia Mono")
                                          ? "Cascadia Mono" : Qt.application.font.family
    readonly property color background: "#17191c"
    readonly property color surface: "#242527"
    readonly property color raised: "#292a2c"
    readonly property color windowOutline: "#63666b"
    readonly property color line: "#1b1c1f"
    readonly property color dockSeparator: line
    readonly property color categorySeparator: "#3b3d42"
    readonly property color text: "#c5c6c8"
    readonly property color muted: "#a0a1a3"
    readonly property color strongText: "#edf2f5"
    readonly property color controlEdge: "#41454c"
    readonly property color primaryButton: "#3376ce"
    readonly property color accent: "#23b5ee"
    readonly property color selected: "#414245"
    readonly property color panelBar: "#191a1c"
    readonly property color floatingPanelBar: Qt.rgba(panelBar.r,panelBar.g,panelBar.b,.75)
    readonly property color input: "#18191b"
    readonly property color field: "#202123"
    readonly property color fieldEdge: "#393a3c"
    readonly property color listBase: "#212224"
    readonly property color documentStrip: "#1e1f21"
    readonly property color toolDivider: "#484848"
    readonly property color strip: "#262729"
    readonly property color tabInactive: "#18191b"
    readonly property int windowRadius: 10
    readonly property int panelTabRadius: 3
    readonly property int documentTabRadius: 10
    readonly property color hover: "#343537"
    readonly property color disabled: "#707174"
    readonly property int bodySize: 11
    readonly property int controlSize: 10
    readonly property int captionSize: 9
    readonly property int menuFontSize: bodySize
    readonly property int menuRowHeight: 23
    readonly property color menuRule: "#393c41"
    readonly property color menuHighlight: "#393a3d"
    readonly property color menuGlass: surface
    readonly property color menuBarGlass: Qt.rgba(panelBar.r,panelBar.g,panelBar.b,.75)
    readonly property int menuRadius: 10
}

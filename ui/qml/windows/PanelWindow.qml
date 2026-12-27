import QtQuick
import QtQuick.Controls
import "../theme"
ApplicationWindow {
    background:null
    font.pixelSize:Theme.bodySize
    palette.window:Theme.surface;palette.windowText:Theme.text;palette.base:Theme.background;palette.text:Theme.text
    palette.button:Theme.raised;palette.buttonText:Theme.text;palette.highlight:Theme.selected;palette.highlightedText:Theme.accent
}

import QtQuick
import QtQuick.Controls
import "../theme"

MenuSeparator {
    horizontalPadding: 7
    verticalPadding: 4
    contentItem: Rectangle {
        implicitWidth: 150
        implicitHeight: 1
        color: Theme.menuRule
    }
}

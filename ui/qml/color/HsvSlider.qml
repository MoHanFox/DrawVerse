import QtQuick
import QtQuick.Controls
import QtQuick.Shapes
import "Lab.js" as Lab
Slider {
    id: control
    property int axis: 0
    property real hue: 0
    property real saturation: 1
    property real brightness: 1
    property var labChannels:null
    function stopColor(t) {
        if(labChannels)return Lab.withChannel(labChannels,axis,from+t*(to-from))
        return Qt.hsva(axis===0 ? t : hue,axis===1 ? t : axis===0 ? 1 : saturation,axis===2 ? t : axis===0 ? 1 : brightness,1)
    }
    implicitHeight: 16; padding: 0
    background: Rectangle {
        x: control.leftPadding; y: control.topPadding+1
        width: control.availableWidth; height: 6
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop {position:0;color:control.stopColor(0)}
            GradientStop {position:1/6;color:control.stopColor(1/6)}
            GradientStop {position:2/6;color:control.stopColor(2/6)}
            GradientStop {position:.5;color:control.stopColor(.5)}
            GradientStop {position:4/6;color:control.stopColor(4/6)}
            GradientStop {position:5/6;color:control.stopColor(5/6)}
            GradientStop {position:1;color:control.stopColor(1)}
        }
    }
    handle: Item {
        x: control.leftPadding+control.visualPosition*(control.availableWidth-width)
        objectName:"hsvMarker:"+control.axis
        y:control.background.y+control.background.height+1
        width:8;height:6
        Shape {
            anchors.fill:parent
            ShapePath {
                strokeColor:"transparent";fillColor:"white"
                startX:4;startY:0
                PathLine {x:8;y:6}
                PathLine {x:0;y:6}
                PathLine {x:4;y:0}
            }
        }
    }
}

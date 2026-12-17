import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../theme"

ColumnLayout {
    id: root
    property string title: ""
    property string unit: ""
    property string tooltip: ""
    property string sliderName: objectName
    property string inputName: sliderName+"Input"
    property real value: 0
    property real from: 0
    property real to: 100
    property real sliderTo: to
    property int decimals: 0
    readonly property real precisionFactor: Math.pow(10,decimals)
    signal committed(real value)
    Layout.fillWidth: true
    Layout.minimumWidth: 0
    spacing: 2
    IntValidator {id:integerValidator;bottom:Math.ceil(root.from);top:Math.floor(root.to);locale:"C"}
    DoubleValidator {id:decimalValidator;bottom:root.from;top:root.to;decimals:root.decimals;locale:"C"}
    RowLayout {
        Layout.fillWidth: true
        Layout.minimumWidth: 0
        spacing: 3
        Label {id:valueCaption; objectName:root.sliderName+"Label";text:root.title;color:Theme.text;font.pixelSize:10;Layout.fillWidth:true;Layout.minimumWidth:0;elide:Text.ElideRight}
        CompactSpinBox {scrubLabel: valueCaption;
            objectName: root.inputName
            Layout.preferredWidth: 66
            Layout.minimumWidth: 66
            implicitHeight: 20
            editable: true
            from: Math.round(root.from*root.precisionFactor)
            to: Math.round(root.to*root.precisionFactor)
            stepSize: root.precisionFactor
            value: Math.round((slider.pressed ? slider.editedValue : root.value)*root.precisionFactor)
            validator: root.decimals===0?integerValidator:decimalValidator
            textFromValue: function(value,locale) {return Number(value/root.precisionFactor).toFixed(root.decimals).replace(/(\.[0-9]*?)0+$/, "$1").replace(/\.$/, "")}
            valueFromText: function(text,locale) {return Math.round(Number(text)*root.precisionFactor)}
            onValueModified: root.committed(value/root.precisionFactor)
            tooltip: root.tooltip
        }
        Label {visible:root.unit.length>0;text:root.unit;color:Theme.muted;font.pixelSize:9}
    }
    MappedSlider {
        id: slider
        objectName: root.sliderName
        Layout.fillWidth: true
        from: root.from
        to: root.sliderTo
        value: Math.min(to,root.value)
        stepSize:1/root.precisionFactor
        exponential: root.unit==="px" && root.sliderTo-root.from>=512
        onMoved: root.committed(Math.round(editedValue*root.precisionFactor)/root.precisionFactor)
        tooltip: root.tooltip
    }
}

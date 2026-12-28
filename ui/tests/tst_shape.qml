import QtQuick
import QtTest
import "../qml/canvas"

TestCase {
    name: "ShapeAssist"
    width: 600
    height: 400
    when: windowShown
    QtObject {
        id: mock
        property rect documentRect: Qt.rect(0, 0, 600, 400)
        property int documentWidth: 600
        property int activeLayer: 1
        property bool shapeBusy: false
        property bool drawing: true
        property bool eraser: false
        property color brushColor: "black"
        property real brushRadius: 2
        property int commits: 0
        function acceptShapePreview() { drawing = false }
        function paintShape(points) { if (points.length < 2) return false; ++commits; return true }
    }
    ShapeAssist { id: assist; client: mock; view: mock; anchors.fill: parent }
    function init() {
        assist.config.enabled = true
        mock.drawing = true
        mock.commits = 0
        assist.reset()
    }
    function test_line() {
        assist.start(Qt.point(10, 10))
        assist.move(Qt.point(200, 20), false)
        tryCompare(assist, "kind", 0, 1000)
        assist.move(Qt.point(300, 15), true)
        compare(Math.round(assist.handles[1].y), 10)
        assist.end()
        assist.commit()
        compare(mock.commits, 1)
    }
    function test_closed() {
        assist.start(Qt.point(0, 0))
        for (const p of [[100,0],[100,80],[0,80],[0,0]])
            assist.move(Qt.point(p[0],p[1]),false)
        assist.recognize()
        compare(assist.kind, 3)
        compare(assist.path().length, 5)
        assist.end()
        assist.reset()
        compare(mock.commits, 0)
    }
}

import QtQuick
import "../qml/controls"
import "../qml/brushes"
import "../qml/layers"

Item {
    id: fixture
    width: 720
    height: 480

    // Simulate publications and record preview requests without a worker.
    property var layers: []
    property int activeLayer: 1
    property var selectedLayers: [1]
    property var collapsedGroups: []
    property var layerThumbnails: ({})
    property bool ready: true
    property bool drawing: false
    property bool layerEditBusy: false
    property bool fileBusy: false
    property bool transformActive: false
    property bool liquifyActive: false
    property bool activeImage: false
    property bool canMergeLayers: false
    property string mergeLayersText: ""
    property bool brushFileBusy: false
    property string brushImportMessage: ""
    function requestLayerPreview(id) {}
    function releaseLayerPreview(id) {}

    property QtObject brushLibrary: QtObject {
        property string selectedId: "0"
        property string selectedName: "Brush 0"
        property var selectedBrushItems: []
        property real radius: 10
        property var cancelled: []
        property var requested: []
        property var organization: ({
            roots: Array.from({length:40}, (_,i)=>({kind:"preset",id:String(i)})).concat([{kind:"group",id:"a"},{kind:"group",id:"d"}]),
            groups: [
            {id:"a", items:[{kind:"group", id:"b"}], name:"A"},
            {id:"b", items:[{kind:"group", id:"c"}], name:"B"},
            {id:"c", items:[], name:"C"}, {id:"d", items:[], name:"D"}
        ]})
        signal settingsChanged()
        signal presetChanged(string id)
        signal presetsChanged()
        signal previewChanged(string id, string image)
        function presetRows() {
            const rows = []
            for (let i=0; i<40; ++i) rows.push({id:String(i), name:"Brush "+i, preview:""})
            return rows
        }
        function cancelPreview(id) { cancelled.push(id) }
        function requestPreview(id) { requested.push(id) }
    }
    PanelRowModel { id: rows; objectName: "testRows" }
    property int writes: 0
    Connections {
        target: rows
        function onRowsInserted() { ++fixture.writes }
        function onRowsRemoved() { ++fixture.writes }
        function onRowsMoved() { ++fixture.writes }
        function onDataChanged() { ++fixture.writes }
    }
    Component { id: panels
        Item {
            anchors.fill: parent
            BrushLibraryPanel { id: brushes; width:360; height:480 }
            LayersPanel { id: stack; x:360; width:360; height:480 }
            function checkPanels() {
                brushes.contextGroupId = "a"
                const blocked = brushes.blockedGroupTargets
                if (!blocked.has("a") || !blocked.has("b") || !blocked.has("c") || blocked.has("d"))
                    return "descendants"
                brushes.contextGroupId = "b"
                if (brushes.blockedGroupTargets.has("a")) return "context"
                for (const child of brushes.children) if (child.objectName === "brushPresetList") child.forceLayout()
                brushes.requestVisiblePreviews()
                const ids = brushes.visiblePreviewIds
                if (ids.length < 2 || ids.length >= 40) return "viewport"
                brushLibrary.cancelled = []
                brushes.visiblePreviewIds = [ids[0], "39"]
                brushes.requestVisiblePreviews()
                if (brushLibrary.cancelled.join() !== "39") return "cancel"
                if (stack.lowerSibling(layers[0])?.id !== 4 || stack.upperSibling(layers[3])?.id !== 1
                    || stack.lowerSibling(layers[1]) || stack.masksByOwner[1]?.id !== 3)
                    return "siblings"
                const list = stack.children.find(child=>child.objectName === "layerList")
                if (!list || list.count !== 3) return "initial layers"
                collapsedGroups = [1]
                if (list.count !== 2) return "collapse"
                const search = stack.children.find(child=>child.objectName === "layerSearch")
                layers = [layers[0], Object.assign({},layers[1],{name:"Needle"}), layers[2], layers[3]]
                search.text = "needle"
                if (list.count !== 2 || list.model.get(1).entry.name !== "Needle") return "search"
                search.children.find(child=>child.objectName === "layerSearchClear").clicked()
                if (search.text || search.rowCount !== 2 || !search.focus) return "clear layers"
                const brushSearch = brushes.children.find(child=>child.objectName === "brushSearch")
                brushSearch.text = "Brush 34"
                if (brushSearch.rowCount !== 1) return "filter brushes"
                brushSearch.children.find(child=>child.objectName === "brushSearchClear").clicked()
                if (brushSearch.text || brushSearch.rowCount !== 44 || !brushSearch.focus) return "clear brushes"
                if (stack.selected.id !== 1 || stack.selectedRoots.length !== 1) return "selection"
                layers = [Object.assign({}, layers[3], {name:"Changed"})]
                if (stack.upperSibling(layers[0]) || stack.masksByOwner[1]) return "stale index"
                return "ok"
            }
        }
    }
    property var view
    function start() {
        const base = {opacity:1, fill:1, visible:true, locks:0, effectiveLocks:0, blendMode:0,
                      depth:0, parent:0, group:false, mask:false, clipped:false, name:"Layer"}
        layers = [{id:1,group:true}, {id:2,parent:1,depth:1}, {id:3,parent:1,mask:true}, {id:4}]
            .map(row=>Object.assign({},base,row))
        view = panels.createObject(fixture)
    }
    function verifyPanels() { return view.checkPanels() }

    function verifyModel() {
        const full = []
        for (let i=0; i<1000; ++i) full.push({kind:"preset", id:String(i), index:i})
        rows.synchronize(full)
        writes = 0
        rows.synchronize(full.map(row=>Object.assign({},row)))
        if (writes !== 0) return "unchanged rows"
        rows.synchronize(full.slice(990))
        if (writes !== 1) return "batch removal"
        rows.synchronize(full)
        if (writes !== 2) return "batch insertion"
        if (rows.count !== 1000 || rows.get(990).entry.index !== 990) return "restore"
        const group = {kind:"group",id:"1",name:"G"}
        const next = [group, full[4], full[5], full[1], full[2]]
        rows.synchronize(next)
        rows.synchronize([full[1], full[2], group, full[4], Object.assign({},full[5],{index:77})])
        if (rows.count !== 5 || rows.get(0).entry.kind !== "preset"
            || rows.get(2).entry.name !== "G" || rows.get(4).entry.index !== 77) return "reorder"
        rows.synchronize([])
        return rows.count === 0 ? "ok" : "clear"
    }
}

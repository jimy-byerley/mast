import QtQuick 2.0
import QtTest 1.0
import "../../qml/cover"

TestCase {
    name: "cover"

    // stands for the MastModel
    QtObject {
        id: fake
        property var arcs: []
        property var arcTags: []
        property var ringEdges: [0.24, 0.43, 0.62, 0.81, 1]
        property real arcStart: 0.5
        property var ringNames: ["2G", "3G", "4G", "5G"]
        property real centre: 0.24
        property int buckets: 8
        property var axisMarks: [
            { position: 0, text: "-140" }, { position: 10 / 96, text: "" }, { position: 20 / 96, text: "-120" },
            { position: 40 / 96, text: "-100" }, { position: 60 / 96, text: "-80" }, { position: 80 / 96, text: "-60" }
        ]
        property string connectedId: "517275-6"
        property string connectedType: "4G"
        property string connectedStrength: "-86 dBm"
        property string connectedQuality: "-11 dB"
        property string network: "Operator"
        property string address: "10.0.0.1"
        property string latency: "23 ms"
    }

    Component {
        id: component
        CoverPage { width: 300; height: 480 }
    }

    property var cover

    function init() {
        fake.connectedId = "517275-6"
        fake.network = "Operator"
        fake.connectedQuality = "-11 dB"
        cover = component.createObject(null, { model: fake })
    }
    function cleanup() {
        cover.destroy()
    }

    function find(item, name) {
        if (item.objectName === name)
            return item
        for (var i = 0; i < item.children.length; i++) {
            var found = find(item.children[i], name)
            if (found)
                return found
        }
        return null
    }

    function test_the_connected_cell_its_type_and_the_address_show() {
        compare(find(cover, "name").text, "517275-6")
        compare(find(cover, "type").text, "4G  Operator")
        compare(find(cover, "address").text, "10.0.0.1")
        compare(find(cover, "latency").text, "23 ms")
        fake.network = ""
        compare(find(cover, "type").text, "4G")
    }

    function test_strength_and_quality_of_the_connected_cell_show() {
        compare(find(cover, "strength").text, "-86 dBm")
        compare(find(cover, "quality").text, "-11 dB")
        verify(find(cover, "strength").parent.visible)
    }

    function test_without_connection() {
        fake.connectedId = ""
        verify(!find(cover, "strength").parent.visible)
        compare(find(cover, "name").text, "Mast")
        compare(find(cover, "type").text, "not connected")
    }
}

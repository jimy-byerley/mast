import QtQuick 2.0
import QtTest 1.0
import "../../qml/components"

TestCase {
    name: "details"

    // stands for the MastModel
    QtObject {
        id: fake
        property var details: [
            { key: "rsrp", label: "RSRP", value: "-97 dBm", description: "strength" },
            { key: "rsrq", label: "RSRQ", value: "-12 dB", description: "quality" }
        ]
        property string detailsTitle: "517275-6"
        property string network: "Operator"
        property string address: "10.0.0.1"
        property string latency: "23 ms"
        property bool hasSelection: false
        property int cleared: 0
        function clearSelection() { cleared++ }
    }

    Component {
        id: component
        Details { width: 500; height: 400 }
    }
    SignalSpy {
        id: spy
        signalName: "described"
    }

    property var details

    function init() {
        fake.hasSelection = false
        fake.detailsTitle = "517275-6"
        fake.cleared = 0
        details = component.createObject(null, { model: fake })
        spy.target = details
        spy.clear()
    }
    function cleanup() {
        details.destroy()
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

    function test_a_tapped_metric_is_described() {
        details.describe(1)
        compare(spy.count, 1)
        compare(spy.signalArguments[0][0], "RSRQ")
        compare(spy.signalArguments[0][1], "quality")
    }

    function test_the_title_names_the_cell_and_its_operator() {
        compare(find(details.contentItem, "title").text, "517275-6  Operator")
        fake.hasSelection = true
        compare(find(details.contentItem, "title").text, "517275-6")
        fake.detailsTitle = ""
        compare(find(details.contentItem, "title").text, "Not connected")
    }

    function test_the_latency_shows_when_there_is_one() {
        var latency = find(details.contentItem, "latency")
        compare(latency.text, "23 ms")
        verify(latency.parent.visible)
        fake.latency = ""
        verify(!latency.parent.visible)
        fake.latency = "23 ms"
    }

    function test_the_address_of_the_phone_shows_when_there_is_one() {
        var address = find(details.contentItem, "address")
        compare(address.text, "10.0.0.1")
        verify(address.parent.visible)
        fake.address = ""
        verify(!address.parent.visible)
        fake.address = "10.0.0.1"
    }

    function test_the_selection_can_be_cleared() {
        var clear = find(details.contentItem, "clear")
        verify(!clear.visible)
        fake.hasSelection = true
        verify(clear.visible)
        clear.clicked(null)
        compare(fake.cleared, 1)
    }
}

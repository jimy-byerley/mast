import QtQuick 2.0
import QtTest 1.0
import Sailfish.Silica 1.0
import "../../qml/components"

TestCase {
    name: "connection"

    // stands for the MastModel
    QtObject {
        id: fake
        property string address: "10.0.0.1"
        property string latency: "23 ms"
    }

    Component {
        id: component
        Connection { width: 500 }
    }
    SignalSpy {
        id: spy
        signalName: "described"
    }

    property var connection

    function init() {
        fake.address = "10.0.0.1"
        fake.latency = "23 ms"
        connection = component.createObject(null, { model: fake })
        spy.target = connection
        spy.clear()
    }
    function cleanup() {
        connection.destroy()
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
    // the cell a text is in (the texts of a BackgroundItem are in an item of its own)
    function cellOf(text) {
        var cell = text.parent
        while (cell.inline === undefined)
            cell = cell.parent
        return cell
    }

    function test_the_latency_is_always_there() {
        var latency = find(connection, "latency")
        compare(latency.text, "23 ms")
        // still there, empty
        fake.latency = ""
        verify(cellOf(latency).visible)
        compare(latency.text, "")
    }

    function test_the_address_of_the_phone_is_always_there() {
        var address = find(connection, "address")
        compare(address.text, "10.0.0.1")
        fake.address = ""
        verify(cellOf(address).visible)
        compare(address.text, "")
    }

    function test_a_tapped_value_is_described() {
        cellOf(find(connection, "latency")).clicked(null)
        compare(spy.count, 1)
        compare(spy.signalArguments[0][0], "Latency")
        verify(spy.signalArguments[0][1].indexOf("8.8.8.8") > 0)
    }

    function test_a_value_is_beside_its_name_when_both_fit() {
        var address = find(connection, "address")
        var cell = cellOf(address)
        cell.width = 2000
        verify(cell.inline)
        verify(address.x > Theme.horizontalPageMargin)
        compare(address.y, 0)
        // not enough room: under its name
        cell.width = 100
        verify(!cell.inline)
        compare(address.x, Theme.horizontalPageMargin)
        verify(address.y > 0)
    }
}

import QtQuick 2.0
import QtTest 1.0
import Sailfish.Silica 1.0
import "../../qml/components"
import "../../qml/pages"

// saving, listing and viewing recordings
TestCase {
    name: "records"

    // stands for the MastModel
    QtObject {
        id: fake
        property bool viewing: false
        property string recordName: ""
        property real recordSaved: 0
        property var records: []
        property string notice: ""
        property var existing: ["walk"]
        property var calls: []
        function recordNameValid(name) { return name !== "" && name.indexOf("/") < 0 }
        function recordExists(name) { return existing.indexOf(name) >= 0 }
        function openRecord(name) {
            calls.push("open " + name)
            if (name === "broken") {
                notice = "broken cannot be opened"
                return false
            }
            viewing = true
            recordName = name
            return true
        }
        function closeRecord() {
            calls.push("close")
            viewing = false
            recordName = ""
        }
        function deleteRecord(name) {
            calls.push("delete " + name)
            records = records.filter(function(record) { return record.name !== name })
            return true
        }
    }

    Component {
        id: barComponent
        RecordBar { width: 500 }
    }
    Component {
        id: dialogComponent
        SaveDialog {}
    }
    Component {
        id: pageComponent
        RecordsPage {}
    }

    property var item

    function init() {
        fake.viewing = false
        fake.recordName = ""
        fake.recordSaved = 0
        fake.notice = ""
        fake.calls = []
        fake.records = [
            { name: "walk", modified: 1797345600000, size: "412 kB" },
            { name: "broken", modified: 1797340000000, size: "1 kB" }
        ]
        item = null
    }
    function cleanup() {
        if (item)
            item.destroy()
    }

    function find(item, name) {
        if (!item)
            return null
        if (item.objectName === name)
            return item
        // (not everything in a dialog is an item)
        if (!item.children)
            return null
        for (var i = 0; i < item.children.length; i++) {
            var found = find(item.children[i], name)
            if (found)
                return found
        }
        return null
    }

    function test_the_bar_only_shows_for_a_recording() {
        item = barComponent.createObject(null, { model: fake })
        verify(!item.visible)
        compare(item.height, 0)
        fake.recordSaved = 1797345600000
        fake.recordName = "walk"
        fake.viewing = true
        verify(item.visible)
        verify(item.height > 0)
        compare(find(item, "name").text, "walk")
        verify(find(item, "saved").text.indexOf("2026") >= 0)
    }

    function test_the_return_button_goes_back_to_the_live_recording() {
        fake.viewing = true
        item = barComponent.createObject(null, { model: fake })
        find(item, "return").clicked(null)
        compare(fake.calls, ["close"])
        verify(!item.visible)
    }

    function test_a_name_is_proposed() {
        item = dialogComponent.createObject(null, { model: fake })
        // the date and the time
        verify(/^\d{4}-\d{2}-\d{2} \d{2}h\d{2}$/.test(item.name), item.name)
        verify(item.canAccept)
        verify(!item.replaces)
    }

    function test_only_a_name_of_file_is_accepted() {
        item = dialogComponent.createObject(null, { model: fake })
        var field = find(item, "name")
        field.text = ""
        verify(!item.canAccept)
        field.text = "a/b"
        verify(!item.canAccept)
        field.text = "  garden  "
        verify(item.canAccept)
        compare(item.name, "garden")
    }

    function test_a_name_already_used_is_told() {
        item = dialogComponent.createObject(null, { model: fake })
        var before = find(item, "warning").text
        find(item, "name").text = "walk"
        verify(item.replaces)
        verify(item.canAccept)
        verify(find(item, "warning").text.indexOf("replaced") > 0)
        verify(find(item, "warning").text !== before)
    }

    function test_recordings_are_listed() {
        item = pageComponent.createObject(null, { model: fake })
        compare(find(item, "list").count, 2)
        fake.records = []
        compare(find(item, "list").count, 0)
    }

    function test_a_recording_is_opened() {
        item = pageComponent.createObject(null, { model: fake })
        item.open("walk")
        compare(fake.calls, ["open walk"])
        verify(fake.viewing)
    }

    function test_a_recording_that_does_not_open_is_told() {
        item = pageComponent.createObject(null, { model: fake })
        item.open("broken")
        verify(!fake.viewing)
        compare(fake.notice, "broken cannot be opened")
    }

    function test_a_recording_is_deleted() {
        item = pageComponent.createObject(null, { model: fake })
        item.remove("broken")
        compare(fake.calls, ["delete broken"])
        compare(find(item, "list").count, 1)
    }
}

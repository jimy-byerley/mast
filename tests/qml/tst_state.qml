import QtQuick 2.0
import QtTest 1.0
import "../../qml/components"

TestCase {
    name: "state"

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
        property var calls: []
        property var tracks: []
        function selectArcAt(x, y) { var all = calls; all.push([x, y]); calls = all }
        function selectTrack(track) { var all = tracks; all.push(track); tracks = all }
    }

    SignalSpy {
        id: swipes
        signalName: "swiped"
    }

    Component {
        id: component
        StateChart { width: 600; height: 500 }
    }

    property var chart

    function init() {
        fake.calls = []
        fake.tracks = []
        chart = component.createObject(null, { model: fake })
    }
    function cleanup() {
        chart.destroy()
    }

    function test_a_tap_is_given_in_chart_radius() {
        chart.tap(300 + chart.radius / 2, 250 - chart.radius)
        compare(fake.calls.length, 1)
        fuzzyCompare(fake.calls[0][0], 0.5, 1e-9)
        fuzzyCompare(fake.calls[0][1], -1, 1e-9)
    }

    function test_a_tap_on_an_identifier_selects_its_cell() {
        chart.labelBoxes = [{ x: 20, y: 40, width: 90, height: 20, track: 4 }]
        chart.tap(60, 50)
        compare(fake.tracks, [4])
        compare(fake.calls.length, 0)
        chart.tap(300, 250)
        compare(fake.tracks.length, 1)
        compare(fake.calls.length, 1)
    }

    function test_rings_are_squeezed_around_a_bigger_centre() {
        fuzzyCompare(chart.squeezed(0.24), 0.24, 1e-9)
        fuzzyCompare(chart.squeezed(0.62), 0.62, 1e-9)
        chart.hole = 0.5
        fuzzyCompare(chart.squeezed(0.24), 0.5, 1e-9)
        fuzzyCompare(chart.squeezed(1), 1, 1e-9)
        fuzzyCompare(chart.squeezed(0.62), 0.75, 1e-9)
        fuzzyCompare(chart.unsqueezed(0.75), 0.62, 1e-9)
        // a tap is given where the model knows it
        chart.tap(300 + chart.radius * 0.75, 250)
        fuzzyCompare(fake.calls[0][0], 0.62, 1e-9)
        fuzzyCompare(fake.calls[0][1], 0, 1e-9)
    }

    function test_a_swipe_asks_for_the_other_chart_and_selects_nothing() {
        swipes.target = chart
        swipes.clear()
        chart.press(100, 250)
        chart.release(400, 255)
        compare(swipes.count, 1)
        compare(fake.calls.length, 0)
        // a tap is not a swipe
        chart.press(300, 250)
        chart.release(301, 250)
        compare(swipes.count, 1)
        compare(fake.calls.length, 1)
    }

    function test_room_is_left_for_the_identifiers() {
        verify(chart.radius < 250)
        chart.showTags = false
        compare(chart.radius, 250)
    }

    function test_angles_start_at_the_top() {
        fuzzyCompare(chart.pixelX(0, 1), 300, 1e-6)
        fuzzyCompare(chart.pixelY(0, 1), 250 - chart.radius, 1e-6)
        fuzzyCompare(chart.pixelX(0.25, 0.5), 300 + chart.radius / 2, 1e-6)
        fuzzyCompare(chart.pixelY(0.5, 1), 250 + chart.radius, 1e-6)
    }

    function test_an_arc_starts_at_the_bottom() {
        var calls = []
        var context = {
            beginPath: function() { },
            closePath: function() { },
            arc: function(x, y, radius, from, to, back) { calls.push([radius, from, to, back]) }
        }
        chart.trace(context, { inner: 0.5, outer: 0.75, from: 0.1, sweep: 0.25 })
        compare(calls.length, 2)
        fuzzyCompare(calls[0][0], chart.squeezed(0.75) * chart.radius, 1e-9)
        // from its own start, not from the start of the axis
        fuzzyCompare(calls[0][1], Math.PI / 2 + 0.2 * Math.PI, 1e-9)
        fuzzyCompare(calls[0][2], Math.PI, 1e-9)
        compare(calls[0][3], false)
        fuzzyCompare(calls[1][0], chart.squeezed(0.5) * chart.radius, 1e-9)
        compare(calls[1][3], true)
    }
}

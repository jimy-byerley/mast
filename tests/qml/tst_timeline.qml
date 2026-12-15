import QtQuick 2.0
import QtTest 1.0
import "../../qml/components"

TestCase {
    id: test
    name: "timeline"

    // stands for the MastModel
    QtObject {
        id: fake
        property var lines: []
        property var dots: []
        property var tags: []
        property var addressTags: []
        property var timeTicks: []
        property bool following: true
        property int buckets: 8
        property var axisMarks: [
            { position: 0, text: "-140" }, { position: 10 / 96, text: "" }, { position: 20 / 96, text: "-120" },
            { position: 40 / 96, text: "-100" }, { position: 60 / 96, text: "-80" }, { position: 80 / 96, text: "-60" }
        ]
        property var calls: []
        function record(call) { var all = calls; all.push(call); calls = all }
        function setViewSize(length, breadth) { record(["size", length, breadth]) }
        function pan(fraction) { record(["pan", fraction]) }
        function zoom(factor, anchor) { record(["zoom", factor, anchor]) }
        function follow() { record(["follow"]) }
        function selectLineAt(time, strength) { record(["select", time, strength]) }
        function selectTrack(track) { record(["track", track]) }
    }

    SignalSpy {
        id: swipes
        signalName: "swiped"
    }

    Component {
        id: component
        TimelineChart { }
    }

    property var chart

    function make(width, height) {
        fake.calls = []
        chart = component.createObject(null, { width: width, height: height, model: fake })
    }
    function cleanup() {
        chart.destroy()
    }
    function last(name) {
        for (var i = fake.calls.length - 1; i >= 0; i--)
            if (fake.calls[i][0] === name)
                return fake.calls[i]
        return null
    }

    function test_time_runs_along_the_long_side() {
        make(400, 800)
        verify(chart.vertical)
        compare(last("size")[1], chart.plotHeight)
        compare(last("size")[2], chart.plotWidth)
        // newest at the bottom, above the marks of the strength axis. strongest on the right
        compare(chart.pixelY(0, 0), 0)
        compare(chart.pixelY(1, 0), 800 - chart.strip - chart.band)
        compare(chart.pixelX(0, 1), 400)
        chart.destroy()
        make(800, 400)
        verify(!chart.vertical)
        compare(last("size")[1], chart.plotWidth)
        // newest on the right, before the identifiers. strongest at the top
        compare(chart.pixelX(1, 0), 800 - chart.band)
        compare(chart.pixelY(0, 1), 0)
    }

    function test_pixels_and_fractions_agree() {
        make(400, 800)
        fuzzyCompare(chart.timeAt(chart.pixelX(0.3, 0.7), chart.pixelY(0.3, 0.7)), 0.3, 1e-9)
        fuzzyCompare(chart.strengthAt(chart.pixelX(0.3, 0.7), chart.pixelY(0.3, 0.7)), 0.7, 1e-9)
        chart.destroy()
        make(800, 400)
        fuzzyCompare(chart.timeAt(chart.pixelX(0.3, 0.7), chart.pixelY(0.3, 0.7)), 0.3, 1e-9)
        fuzzyCompare(chart.strengthAt(chart.pixelX(0.3, 0.7), chart.pixelY(0.3, 0.7)), 0.7, 1e-9)
    }

    function test_a_tap_selects() {
        make(800, 400)
        chart.press(chart.pixelX(0.5, 0.25), chart.pixelY(0.5, 0.25))
        chart.release(chart.pixelX(0.5, 0.25), chart.pixelY(0.5, 0.25))
        fuzzyCompare(last("select")[1], 0.5, 1e-9)
        fuzzyCompare(last("select")[2], 0.25, 1e-9)
        compare(last("pan"), null)
    }

    function test_a_tap_on_an_identifier_selects_its_cell() {
        make(800, 400)
        chart.labelBoxes = [{ x: 300, y: 100, width: 80, height: 20, track: 2 }]
        chart.press(340, 110)
        chart.release(340, 110)
        compare(last("track")[1], 2)
        compare(last("select"), null)
        // beside it: the line under the finger
        chart.press(500, 110)
        chart.release(500, 110)
        verify(last("select") !== null)
    }

    function test_a_drag_moves_the_time() {
        make(800, 400)
        chart.press(300, 200)
        chart.slide(300 + chart.plotWidth / 4, 210)
        // towards the newest side: the past comes in
        fuzzyCompare(last("pan")[1], 0.25, 1e-9)
        chart.release(500, 210)
        compare(last("select"), null)
        chart.destroy()

        make(400, 800)
        chart.press(200, 300)
        chart.slide(230, 300 - chart.plotHeight / 2)
        fuzzyCompare(last("pan")[1], -0.5, 1e-9)
    }

    function test_a_swipe_across_time_asks_for_the_other_chart() {
        make(400, 800)
        swipes.target = chart
        swipes.clear()
        var before = fake.calls.length
        // across: time runs down
        chart.press(100, 300)
        chart.slide(200, 305)
        chart.slide(350, 310)
        chart.release(350, 310)
        compare(swipes.count, 1)
        // nothing moved, nothing selected
        compare(fake.calls.length, before)
        // along time it is a drag
        chart.press(100, 300)
        chart.slide(105, 500)
        chart.release(105, 500)
        compare(swipes.count, 1)
        verify(last("pan") !== null)
    }

    function test_a_pinch_zooms_around_its_centre() {
        make(800, 400)
        chart.pinch(2, chart.pixelX(0.75, 0.5), 100)
        fuzzyCompare(last("zoom")[1], 0.5, 1e-9)
        fuzzyCompare(last("zoom")[2], 0.75, 1e-9)
    }

    function test_lines_are_traced_through_their_points() {
        make(800, 400)
        var path = []
        var context = {
            beginPath: function() { path.push("begin") },
            moveTo: function(x, y) { path.push(["move", x, y]) },
            lineTo: function(x, y) { path.push(["line", x, y]) }
        }
        chart.trace(context, [0, 0, 0.5, 1, 1, 0.5])
        compare(path.length, 4)
        compare(path[1], ["move", chart.plotX, chart.plotHeight])
        compare(path[2], ["line", chart.plotX + chart.plotWidth / 2, 0])
        compare(path[3][0], "line")
    }
}

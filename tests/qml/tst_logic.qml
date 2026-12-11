import QtQuick 2.0
import QtTest 1.0
import "../../qml/js/logic.js" as Logic

TestCase {
    name: "logic"

    function test_cssColor() {
        compare(Logic.cssColor(Qt.rgba(1, 0, 0.2, 1)), "rgba(255, 0, 51, 1)")
        compare(Logic.cssColor(Qt.rgba(0, 1, 0, 1), 0.5), "rgba(0, 255, 0, 0.5)")
    }

    function test_qualityCss() {
        var worst = Qt.rgba(1, 1, 1, 1)
        var best = Qt.rgba(1, 0, 0.2, 1)
        compare(Logic.qualityCss(0, 8, 1, "none", worst, best), "rgba(255, 255, 255, 1)")
        compare(Logic.qualityCss(7, 8, 1, "none", worst, best), "rgba(255, 0, 51, 1)")
        // in between
        var middle = Logic.qualityCss(3, 8, 0.5, "none", worst, best).match(/[\d.]+/g)
        verify(Number(middle[1]) > 0 && Number(middle[1]) < 255)
        compare(middle[3], "0.5")
        compare(Logic.qualityCss(-1, 8, 1, "none", worst, best), "none")
        compare(Logic.qualityCss(0, 1, 1, "none", worst, best), "rgba(255, 0, 51, 1)")
    }

    function test_trackAt() {
        var boxes = [{ x: 10, y: 10, width: 40, height: 10, track: 3 }, { x: 100, y: 10, width: 40, height: 10, track: 0 }]
        compare(Logic.trackAt(boxes, 20, 15, 0), 3)
        compare(Logic.trackAt(boxes, 120, 12, 0), 0)
        compare(Logic.trackAt(boxes, 70, 15, 0), -1)
        compare(Logic.trackAt(boxes, 55, 25, 6), 3)
        compare(Logic.trackAt([], 20, 15, 10), -1)
    }

    function test_canvasAngle() {
        fuzzyCompare(Logic.canvasAngle(0), -Math.PI / 2, 1e-9)
        fuzzyCompare(Logic.canvasAngle(0.25), 0, 1e-9)
        fuzzyCompare(Logic.canvasAngle(0.5), Math.PI / 2, 1e-9)
    }

    function test_strengthTicks() {
        var ticks = Logic.strengthTicks(-140, -44, 20)
        compare(ticks.length, 5)
        compare(ticks[0].value, -140)
        compare(ticks[0].position, 0)
        compare(ticks[4].value, -60)
        fuzzyCompare(ticks[4].position, 80 / 96, 1e-9)
    }

    function test_clock() {
        var date = new Date(2026, 11, 10, 9, 5, 7)
        compare(Logic.clock(date.getTime(), false), "09:05")
        compare(Logic.clock(date.getTime(), true), "09:05:07")
    }

    function test_boxes_overlap() {
        var box = { x: 10, y: 10, width: 20, height: 10 }
        verify(Logic.overlap(box, { x: 25, y: 15, width: 20, height: 10 }))
        verify(!Logic.overlap(box, { x: 30, y: 10, width: 20, height: 10 }))
        verify(!Logic.overlap(box, { x: 10, y: 20, width: 20, height: 10 }))
    }

    function test_a_free_place_is_kept() {
        var box = { x: 50, y: 0, width: 20, height: 10 }
        compare(Logic.avoid([], box, false, 5, 0, 100).x, 50)
        compare(Logic.avoid([{ x: 80, y: 0, width: 20, height: 10 }], box, false, 5, 0, 100).x, 50)
    }

    function test_a_taken_place_is_left_by_the_shortest_way() {
        var taken = [{ x: 50, y: 0, width: 20, height: 10 }]
        var moved = Logic.avoid(taken, { x: 55, y: 0, width: 20, height: 10 }, false, 5, 0, 100)
        compare(moved.x, 70)
        compare(moved.y, 0)
        // along the other direction
        moved = Logic.avoid(taken, { x: 55, y: 2, width: 20, height: 10 }, true, 4, 0, 100)
        compare(moved.x, 55)
        compare(moved.y, 10)
        // not out of the limits
        moved = Logic.avoid(taken, { x: 55, y: 0, width: 20, height: 10 }, false, 5, 0, 80)
        compare(moved.x, 30)
    }

    function test_without_room_the_place_is_kept() {
        var taken = [{ x: 0, y: 0, width: 100, height: 10 }]
        compare(Logic.avoid(taken, { x: 55, y: 0, width: 20, height: 10 }, false, 5, 0, 100).x, 55)
    }

    function test_a_full_row_goes_on_the_next_one() {
        // a row 100 wide holding a box of 60: no room for another of 60
        var placed = [{ x: 0, y: 0, width: 60, height: 10 }]
        var box = Logic.place(placed, { x: 20, y: 0, width: 60, height: 10 }, false, 10, 0, 100, 12, 3)
        compare(box.y, 12)
        compare(box.x, 20)
        // room on the first row is taken first
        var small = Logic.place(placed, { x: 50, y: 0, width: 30, height: 10 }, false, 10, 0, 100, 12, 3)
        compare(small.y, 0)
        compare(small.x, 60)
        // nowhere: left where it was
        var none = Logic.place(placed, { x: 20, y: 0, width: 60, height: 10 }, false, 10, 0, 100, 0, 3)
        compare(none.x, 20)
        compare(none.y, 0)
    }

    function test_hsl_and_back() {
        compare(Logic.hsl(Qt.rgba(1, 0, 0, 1)), [0, 1, 0.5])
        fuzzyCompare(Logic.hsl(Qt.rgba(0, 1, 0, 1))[0], 1 / 3, 1e-9)
        fuzzyCompare(Logic.hsl(Qt.rgba(0.2, 0.6, 0.6, 1))[0], 0.5, 1e-9)
        compare(Logic.hsl(Qt.rgba(0.5, 0.5, 0.5, 1))[1], 0)
        var color = Logic.rgb(0.5, 0.5, 0.4)
        fuzzyCompare(color.r, 0.2, 1e-6)
        fuzzyCompare(color.g, 0.6, 1e-6)
        fuzzyCompare(color.b, 0.6, 1e-6)
        var back = Logic.hsl(Logic.rgb(0.8, 0.7, 0.55))
        fuzzyCompare(back[0], 0.8, 1e-6)
        fuzzyCompare(back[1], 0.7, 1e-6)
        fuzzyCompare(back[2], 0.55, 1e-6)
    }

    function test_the_selection_color_is_opposite_to_the_accent() {
        // a blue accent gives an orange, a red one a cyan
        var orange = Logic.selectionColor(Qt.rgba(0, 0.5, 1, 1))
        verify(orange.r > orange.g && orange.g > orange.b)
        var cyan = Logic.hsl(Logic.selectionColor(Qt.rgba(1, 0, 0, 1)))
        fuzzyCompare(cyan[0], 0.5, 1e-6)
        // always vivid, whatever the accent
        var other = Logic.hsl(Logic.selectionColor(Logic.rgb(0.1, 0.2, 0.3)))
        fuzzyCompare(other[0], 0.6, 1e-6)
        fuzzyCompare(other[1], 1, 1e-6)
        fuzzyCompare(other[2], 0.6, 1e-6)
    }

    function test_mix() {
        // (Qt colors are stored on 16 bits)
        var middle = Logic.mix(Qt.rgba(1, 1, 1, 1), Qt.rgba(0, 0.5, 1, 1), 0.5)
        fuzzyCompare(middle.r, 0.5, 1e-4)
        fuzzyCompare(middle.g, 0.75, 1e-4)
        fuzzyCompare(middle.b, 1, 1e-4)
    }
}

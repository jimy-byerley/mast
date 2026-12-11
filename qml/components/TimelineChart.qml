import QtQuick 2.0
import Sailfish.Silica 1.0
import "../js/logic.js" as Logic

// strength of every access point over time
Item {
    id: chart

    // the MastModel, or anything with its properties and methods
    property var model
    // time runs along the long side: down when true (newest at the bottom), to the right otherwise
    property bool vertical: height > width

    property var lines: model ? model.lines : []
    onLinesChanged: canvas.requestPaint()

    readonly property int fontSize: Theme.fontSizeTiny
    // room taken by the marks of the axes
    readonly property real strip: Math.round(fontSize * 1.5)
    readonly property real wideStrip: Math.round(fontSize * (vertical ? 3.4 : 2.8))
    // where the lines are drawn
    readonly property real plotX: wideStrip
    // (the marks of the strength axis are at the bottom when time runs down, under the newest identifiers)
    readonly property real plotY: 0
    readonly property real plotWidth: Math.max(1, width - plotX)
    readonly property real plotHeight: Math.max(1, height - strip)
    // pixels along time and along strength
    readonly property real length: vertical ? plotHeight : plotWidth
    readonly property real breadth: vertical ? plotWidth : plotHeight
    onLengthChanged: resize()
    onBreadthChanged: resize()
    onModelChanged: resize()
    onVerticalChanged: canvas.requestPaint()

    // the quality scale goes from the normal color of the theme (worst) to its accent color (best).
    // for what is selected it goes to a selection color instead, starting from a light tint of it
    readonly property color textColor: Theme.primaryColor
    readonly property color accentColor: Theme.highlightColor
    onTextColorChanged: canvas.requestPaint()
    onAccentColorChanged: canvas.requestPaint()

    // where the identifiers were written, to select by them: {x, y, width, height, track}
    property var labelBoxes: []

    function resize() {
        if (model && width > 0 && height > 0)
            model.setViewSize(length, breadth)
    }

    // pixel of a place given as fractions of the time window and of the strength scale
    function pixelX(time, strength) {
        return vertical ? plotX + strength * plotWidth : plotX + time * plotWidth
    }
    function pixelY(time, strength) {
        return vertical ? plotY + time * plotHeight : plotY + (1 - strength) * plotHeight
    }
    function timeAt(x, y) {
        return vertical ? (y - plotY) / plotHeight : (x - plotX) / plotWidth
    }
    function strengthAt(x, y) {
        return vertical ? (x - plotX) / plotWidth : 1 - (y - plotY) / plotHeight
    }

    // touches. the functions the touch areas call are here so that tests can call them too
    property real lastX: 0
    property real lastY: 0
    property real travelled: 0
    function press(x, y) {
        lastX = x
        lastY = y
        travelled = 0
    }
    function slide(x, y) {
        var moved = vertical ? y - lastY : x - lastX
        lastX = x
        lastY = y
        travelled += Math.abs(moved)
        // dragging towards the newest side brings the past in
        if (travelled > Theme.startDragDistance && moved !== 0)
            model.pan(moved / length)
    }
    function release(x, y) {
        if (travelled > Theme.startDragDistance)
            return
        // an identifier, else a line
        var track = Logic.trackAt(labelBoxes, x, y, Theme.paddingMedium)
        if (track >= 0)
            model.selectTrack(track)
        else
            model.selectLineAt(timeAt(x, y), strengthAt(x, y))
    }
    // fingers moving apart by `ratio` around a point
    function pinch(ratio, x, y) {
        if (ratio > 0)
            model.zoom(1 / ratio, Math.max(0, Math.min(1, timeAt(x, y))))
    }

    // draw one piece of line
    function trace(context, points) {
        context.beginPath()
        for (var i = 0; i + 1 < points.length; i += 2) {
            var x = pixelX(points[i], points[i + 1])
            var y = pixelY(points[i], points[i + 1])
            if (i === 0)
                context.moveTo(x, y)
            else
                context.lineTo(x, y)
        }
    }

    Connections {
        target: Qt.application
        onActiveChanged: if (Qt.application.active) canvas.requestPaint()
    }

    Canvas {
        id: canvas
        anchors.fill: parent
        onAvailableChanged: if (available) requestPaint()
        onPaint: {
            var context = getContext("2d")
            context.reset()
            if (!chart.model)
                return
            var text = Logic.cssColor(chart.textColor)
            var faint = Logic.cssColor(chart.textColor, 0.15)
            var neutral = Logic.cssColor(Theme.secondaryColor, 0.6)
            var selected = Logic.selectionColor(chart.accentColor)
            var selection = Logic.cssColor(selected)
            var worstSelected = Logic.mix(chart.textColor, selected, 0.35)
            var count = chart.model.buckets
            var worst = chart.textColor
            var best = chart.accentColor
            context.font = chart.fontSize + "px " + Theme.fontFamily
            context.lineJoin = "round"
            context.lineCap = "round"

            // strength axis
            var levels = Logic.strengthTicks(chart.model.strengthMin, chart.model.strengthMax, 20)
            context.lineWidth = 1
            context.strokeStyle = faint
            context.fillStyle = Logic.cssColor(Theme.secondaryColor)
            for (var l = 0; l < levels.length; l++) {
                var level = levels[l]
                context.beginPath()
                context.moveTo(chart.pixelX(0, level.position), chart.pixelY(0, level.position))
                context.lineTo(chart.pixelX(1, level.position), chart.pixelY(1, level.position))
                context.stroke()
                if (chart.vertical) {
                    context.textAlign = l === 0 ? "left" : "center"
                    context.textBaseline = "middle"
                    context.fillText(level.value, chart.pixelX(0, level.position), chart.height - chart.strip / 2)
                } else {
                    context.textAlign = "right"
                    context.textBaseline = l === 0 ? "bottom" : "middle"
                    context.fillText(level.value, chart.plotX - Theme.paddingSmall, chart.pixelY(0, level.position))
                }
            }
            // time axis
            var ticks = chart.model.timeTicks
            for (var t = 0; t < ticks.length; t++) {
                var tick = ticks[t]
                context.beginPath()
                context.moveTo(chart.pixelX(tick.position, 0), chart.pixelY(tick.position, 0))
                context.lineTo(chart.pixelX(tick.position, 1), chart.pixelY(tick.position, 1))
                context.stroke()
                var label = Logic.clock(tick.time, tick.seconds)
                if (chart.vertical) {
                    context.textAlign = "right"
                    context.textBaseline = "middle"
                    context.fillText(label, chart.plotX - Theme.paddingSmall, chart.pixelY(tick.position, 0))
                } else {
                    context.textAlign = "center"
                    context.textBaseline = "middle"
                    context.fillText(label, chart.pixelX(tick.position, 0), chart.height - chart.strip / 2)
                }
            }

            // nothing is drawn over the marks of the axes
            context.save()
            context.beginPath()
            context.rect(chart.plotX, chart.plotY, chart.plotWidth, chart.plotHeight)
            context.clip()

            var lines = chart.lines
            var thin = Math.max(2, Theme.paddingSmall / 3)
            // the line of the access point the phone is attached to
            var thick = thin * 5
            context.lineCap = "round"
            for (var i = 0; i < lines.length; i++) {
                var line = lines[i]
                context.lineWidth = line.connected ? thick : thin
                context.strokeStyle = line.selected ? Logic.qualityCss(line.bucket, count, 1, selection, worstSelected, selected)
                                                    : Logic.qualityCss(line.bucket, count, 1, neutral, worst, best)
                chart.trace(context, line.points)
                context.stroke()
                if (line.points.length === 2) {
                    // a lone point
                    context.fillStyle = context.strokeStyle
                    context.beginPath()
                    context.arc(chart.pixelX(line.points[0], line.points[1]), chart.pixelY(line.points[0], line.points[1]),
                                context.lineWidth, 0, 2 * Math.PI, false)
                    context.fill()
                }
            }

            // round dots where the phone attached to an access point and where it left it
            var dots = chart.model.dots
            for (var o = 0; o < dots.length; o++) {
                context.fillStyle = dots[o].selected ? Logic.qualityCss(dots[o].bucket, count, 1, selection, worstSelected, selected)
                                                     : Logic.qualityCss(dots[o].bucket, count, 1, neutral, worst, best)
                context.beginPath()
                context.arc(chart.pixelX(dots[o].time, dots[o].strength), chart.pixelY(dots[o].time, dots[o].strength),
                            thick, 0, 2 * Math.PI, false)
                context.fill()
            }

            // identifiers at both ends of each line, written towards the inside and moved along
            // the strength axis when they would cover one another
            var gap = Theme.paddingSmall
            var tags = chart.model.tags
            var placed = []
            context.textAlign = "left"
            context.textBaseline = "top"
            for (var g = 0; g < tags.length; g++) {
                var tag = tags[g]
                var x = chart.pixelX(tag.time, tag.strength)
                var y = chart.pixelY(tag.time, tag.strength)
                var box = { width: context.measureText(tag.text).width + gap, height: chart.fontSize * 1.1 }
                if (chart.vertical) {
                    box.x = x - box.width / 2
                    box.y = tag.end ? y - gap - box.height : y + gap
                    box.x = Math.max(chart.plotX, Math.min(chart.width - box.width, box.x))
                    // long names do not all fit side by side: further rows go towards the lines
                    box = Logic.place(placed, box, false, chart.fontSize, chart.plotX, chart.width,
                                      (tag.end ? -1 : 1) * (box.height + gap / 2), 4)
                } else {
                    box.x = tag.end ? x - gap - box.width : x + gap
                    box.y = Math.max(chart.plotY, y - gap - box.height)
                    box = Logic.avoid(placed, box, true, chart.fontSize * 0.6, chart.plotY, chart.plotY + chart.plotHeight)
                }
                box.track = tag.track
                placed.push(box)
                context.fillStyle = tag.selected ? selection : text
                context.fillText(tag.text, box.x, box.y)
            }
            // addresses of the phone where they changed: a dot on the line, the address beside it
            chart.labelBoxes = placed.slice()
            var addresses = chart.model.addressTags
            context.fillStyle = text
            for (var d = 0; d < addresses.length; d++) {
                context.beginPath()
                context.arc(chart.pixelX(addresses[d].time, addresses[d].strength),
                            chart.pixelY(addresses[d].time, addresses[d].strength), thin * 2.5, 0, 2 * Math.PI, false)
                context.fill()
            }
            for (var a = 0; a < addresses.length; a++) {
                var address = addresses[a]
                var ax = chart.pixelX(address.time, address.strength)
                var ay = chart.pixelY(address.time, address.strength)
                var place = { width: context.measureText(address.text).width + gap, height: chart.fontSize * 1.1 }
                if (chart.vertical) {
                    place.x = ax + 3 * gap
                    if (place.x + place.width > chart.width)
                        place.x = ax - 3 * gap - place.width
                    place.y = ay - place.height / 2
                    place = Logic.avoid(placed, place, true, chart.fontSize * 0.6, chart.plotY, chart.plotY + chart.plotHeight)
                } else {
                    place.x = Math.min(ax + gap, chart.width - place.width)
                    place.y = ay + 2 * gap
                    place = Logic.avoid(placed, place, true, chart.fontSize * 0.6, chart.plotY, chart.plotY + chart.plotHeight)
                }
                placed.push(place)
                context.fillStyle = Logic.cssColor(Theme.secondaryColor)
                context.fillText(address.text, place.x, place.y)
            }
            context.restore()
        }
    }

    PinchArea {
        id: pinchArea
        property real last: 1
        anchors.fill: parent
        onPinchStarted: last = 1
        onPinchUpdated: {
            chart.pinch(pinch.scale / last, pinch.center.x, pinch.center.y)
            last = pinch.scale
        }

        MouseArea {
            anchors.fill: parent
            preventStealing: true
            onPressed: chart.press(mouse.x, mouse.y)
            onPositionChanged: if (pressed) chart.slide(mouse.x, mouse.y)
            onReleased: chart.release(mouse.x, mouse.y)
        }
    }

    // back to the newest point
    IconButton {
        id: followButton
        objectName: "follow"
        visible: chart.model ? !chart.model.following : false
        anchors {
            right: parent.right
            bottom: parent.bottom
            bottomMargin: chart.strip
        }
        icon.source: chart.vertical ? "image://theme/icon-m-page-down" : "image://theme/icon-m-next"
        onClicked: chart.model.follow()
    }
}

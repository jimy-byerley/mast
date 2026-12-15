import QtQuick 2.0
import Sailfish.Silica 1.0
import "../js/logic.js" as Logic

// rings with one arc per access point, for one instant
Item {
    id: chart

    // the MastModel, or anything with its properties and methods
    // name and unit of what is drawn along the axis
    readonly property string axisName: model && model.axisName ? model.axisName : ""
    property var model
    // identifiers around the chart, with their arrows. without them the chart takes all the room
    property bool showTags: true

    // a finger went across the chart: asks for the other chart
    signal swiped()
    // radius of the empty centre, in chart radius. the rings are squeezed around a bigger one
    property real hole: model ? model.centre : 0
    onHoleChanged: canvas.requestPaint()

    property var arcs: model ? model.arcs : []
    onArcsChanged: canvas.requestPaint()

    readonly property int fontSize: Theme.fontSizeTiny
    readonly property real centreX: width / 2
    readonly property real centreY: height / 2
    readonly property real radius: showTags
                                   ? Math.max(1, Math.min(width / 2 - fontSize * 5, height / 2 - fontSize * 3))
                                   : Math.max(1, Math.min(width, height) / 2)
    onRadiusChanged: canvas.requestPaint()
    onShowTagsChanged: canvas.requestPaint()

    // the quality scale goes from the normal color of the theme (worst) to its accent color (best).
    // for what is selected it goes to a selection color instead, starting from a light tint of it
    readonly property color textColor: Theme.primaryColor
    readonly property color accentColor: Theme.highlightColor
    onTextColorChanged: canvas.requestPaint()
    onAccentColorChanged: canvas.requestPaint()

    // where the identifiers were written, to select by them: {x, y, width, height, track}
    property var labelBoxes: []

    function repaint() {
        canvas.requestPaint()
    }

    // where a distance from the centre given by the model is drawn, the centre being `hole` wide
    function squeezed(distance) {
        return hole + (distance - model.centre) / (1 - model.centre) * (1 - hole)
    }
    // and the other way
    function unsqueezed(distance) {
        return distance < hole ? 0 : model.centre + (distance - hole) / (1 - hole) * (1 - model.centre)
    }

    // touches: a tap selects, a longer move asks for the other chart
    property real pressX: 0
    property real pressY: 0
    function press(x, y) {
        pressX = x
        pressY = y
    }
    function release(x, y) {
        var moved = Math.max(Math.abs(x - pressX), Math.abs(y - pressY))
        if (moved > Theme.itemSizeMedium)
            swiped()
        else if (moved <= Theme.startDragDistance)
            tap(x, y)
    }

    // select what is under a touch
    function tap(x, y) {
        // an identifier, else an arc
        var track = Logic.trackAt(labelBoxes, x, y, Theme.paddingMedium)
        if (track >= 0)
            return model.selectTrack(track)
        var distance = Math.sqrt((x - centreX) * (x - centreX) + (y - centreY) * (y - centreY)) / radius
        var scale = distance > 0 ? unsqueezed(distance) / distance : 0
        model.selectArcAt((x - centreX) / radius * scale, (y - centreY) / radius * scale)
    }

    // pixel at an angle (turns, 0 at the top, clockwise) and a distance (in chart radius) from the centre
    function pixelX(turn, distance) {
        return centreX + Math.cos(Logic.canvasAngle(turn)) * distance * radius
    }
    function pixelY(turn, distance) {
        return centreY + Math.sin(Logic.canvasAngle(turn)) * distance * radius
    }

    // outline of an arc: from the start of the axis, or from its own start for a channel
    function trace(context, arc) {
        var from = Logic.canvasAngle(model.arcStart + (arc.from || 0))
        // a full turn would draw nothing
        var to = Logic.canvasAngle(model.arcStart + Math.min(arc.sweep, 0.999))
        context.beginPath()
        context.arc(centreX, centreY, squeezed(arc.outer) * radius, from, to, false)
        context.arc(centreX, centreY, squeezed(arc.inner) * radius, to, from, true)
        context.closePath()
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
            var neutral = Logic.cssColor(Theme.secondaryColor, 0.6)
            var selected = Logic.selectionColor(chart.accentColor)
            var selection = Logic.cssColor(selected)
            var worstSelected = Logic.mix(chart.textColor, selected, 0.35)
            var count = chart.model.buckets
            var worst = chart.textColor
            var best = chart.accentColor
            var names = chart.model.ringNames
            context.font = chart.fontSize + "px " + Theme.fontFamily

            // the rings, named beside the line the arcs start from: nothing moves there
            var edges = []
            for (var r = 0; r < chart.model.ringEdges.length; r++)
                edges.push(chart.squeezed(chart.model.ringEdges[r]))
            // the disc all rings are on, slightly lighter than what is around
            context.fillStyle = Logic.cssColor(chart.textColor, 0.07)
            context.beginPath()
            context.arc(chart.centreX, chart.centreY, edges[edges.length - 1] * chart.radius, 0, 2 * Math.PI, false)
            context.arc(chart.centreX, chart.centreY, edges[0] * chart.radius, 2 * Math.PI, 0, true)
            context.fill()
            context.lineWidth = Math.max(1.5, Theme.paddingSmall / 4)
            context.strokeStyle = Logic.cssColor(chart.textColor, 0.5)
            context.fillStyle = Logic.cssColor(Theme.secondaryColor)
            context.textAlign = "left"
            context.textBaseline = "middle"
            for (var e = 0; e < edges.length; e++) {
                context.beginPath()
                context.arc(chart.centreX, chart.centreY, edges[e] * chart.radius, 0, 2 * Math.PI, false)
                context.stroke()
                if (chart.showTags && e + 1 < edges.length)
                    context.fillText(names[e], chart.pixelX(chart.model.arcStart, (edges[e] + edges[e + 1]) / 2) + Theme.paddingSmall,
                                     chart.pixelY(chart.model.arcStart, (edges[e] + edges[e + 1]) / 2))
            }
            // where the arcs start
            context.beginPath()
            context.moveTo(chart.pixelX(chart.model.arcStart, edges[0]), chart.pixelY(chart.model.arcStart, edges[0]))
            context.lineTo(chart.pixelX(chart.model.arcStart, 1), chart.pixelY(chart.model.arcStart, 1))
            context.stroke()

            // longest first: shorter ones show through and over them
            var arcs = chart.arcs
            for (var i = 0; i < arcs.length; i++) {
                var arc = arcs[i]
                // the cover does not show the selection
                var chosen = arc.selected && chart.showTags
                context.fillStyle = chosen ? Logic.qualityCss(arc.bucket, count, 0.7, Logic.cssColor(selected, 0.7), worstSelected, selected)
                                           : Logic.qualityCss(arc.bucket, count, 0.55, neutral, worst, best)
                chart.trace(context, arc)
                context.fill()
                // no outline on the cover
                if (chart.showTags) {
                    context.lineWidth = 1
                    context.strokeStyle = chosen ? Logic.qualityCss(arc.bucket, count, 1, selection, worstSelected, selected)
                                                 : Logic.qualityCss(arc.bucket, count, 1, neutral, worst, best)
                    context.stroke()
                }
            }
            // marks of the scale around the chart, a number every other one
            var marks = chart.model.axisMarks
            // number of the start of the axis: written with the name of the axis
            var first = ""
            context.lineWidth = 1
            context.strokeStyle = Logic.cssColor(chart.textColor, 0.35)
            context.fillStyle = Logic.cssColor(Theme.secondaryColor, 0.7)
            context.textAlign = "center"
            context.textBaseline = "middle"
            for (var m = 0; m < marks.length; m++) {
                var at = chart.model.arcStart + marks[m].position
                var numbered = marks[m].text !== ""
                context.beginPath()
                context.moveTo(chart.pixelX(at, 1), chart.pixelY(at, 1))
                context.lineTo(chart.pixelX(at, numbered ? 1.035 : 1.02), chart.pixelY(at, numbered ? 1.035 : 1.02))
                context.stroke()
                if (numbered && marks[m].position < 0.001)
                    first = marks[m].text
                // (the end of the scale is where the arcs start: no number there)
                else if (numbered && chart.showTags && marks[m].position < 0.999)
                    context.fillText(marks[m].text, chart.pixelX(at, 1.035) + Math.cos(Logic.canvasAngle(at)) * chart.fontSize * 1.1,
                                     chart.pixelY(at, 1.035) + Math.sin(Logic.canvasAngle(at)) * chart.fontSize * 0.8)
            }

            if (!chart.showTags)
                return
            // name of the axis where it starts, after the number there: centred on the end of the line
            // arcs start from, where it takes the least of the room of the identifiers
            context.fillText(first === "" ? chart.axisName : first + "  " + chart.axisName, chart.pixelX(chart.model.arcStart, 1.035),
                             chart.pixelY(chart.model.arcStart, 1.035) + chart.fontSize * 0.8)
            var tags = chart.model.arcTags
            var boxes = []
            for (var t = 0; t < tags.length; t++) {
                var tag = tags[t]
                var color = tag.selected ? selection : text
                var tipX = chart.pixelX(tag.tipTurn, chart.squeezed(tag.tipRadius))
                var tipY = chart.pixelY(tag.tipTurn, chart.squeezed(tag.tipRadius))
                // past the strength marks
                var x = chart.pixelX(tag.turn, 1.08) + Math.cos(Logic.canvasAngle(tag.turn)) * chart.fontSize * 2.4
                var y = chart.pixelY(tag.turn, 1.08) + Math.sin(Logic.canvasAngle(tag.turn)) * chart.fontSize * 1.6
                context.strokeStyle = color
                context.fillStyle = color
                context.lineWidth = 1.5
                context.beginPath()
                context.moveTo(x, y)
                context.lineTo(tipX, tipY)
                context.stroke()
                context.beginPath()
                context.arc(tipX, tipY, Theme.paddingSmall / 2, 0, 2 * Math.PI, false)
                context.fill()
                // written away from the chart
                var right = x >= chart.centreX
                context.textBaseline = "middle"
                // kept inside the chart: the room on the sides is short for an identifier at mid height
                var wide = context.measureText(tag.text).width + Theme.paddingSmall
                var left = Math.max(0, Math.min(chart.width - wide, right ? x : x - wide))
                context.textAlign = "left"
                context.fillText(tag.text, left + Theme.paddingSmall / 2, y)
                boxes.push({ x: left, y: y - chart.fontSize / 2, width: wide, height: chart.fontSize, track: tag.track })
            }
            chart.labelBoxes = boxes
        }
    }

    MouseArea {
        anchors.fill: parent
        enabled: chart.showTags
        preventStealing: true
        onPressed: chart.press(mouse.x, mouse.y)
        onReleased: chart.release(mouse.x, mouse.y)
    }
}

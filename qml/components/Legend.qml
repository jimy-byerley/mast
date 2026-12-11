import QtQuick 2.0
import Sailfish.Silica 1.0

// what colors and widths mean on the charts
Column {
    id: legend

    // number of colors of the scale
    property int buckets: 8
    // what gives the color, and what is drawn: `strength` or `quality`
    property string colored: "strength"
    property string plotted: "quality"
    // for the state chart: arcs instead of lines
    property bool arcs: false

    readonly property color worst: Theme.primaryColor
    readonly property color best: Theme.highlightColor
    readonly property real sample: Theme.fontSizeTiny * 2.2
    readonly property real thin: Math.max(2, Theme.paddingSmall / 3)

    // color of a step of the scale
    function step(index) {
        var ratio = buckets > 1 ? index / (buckets - 1) : 1
        return Qt.rgba(worst.r + (best.r - worst.r) * ratio, worst.g + (best.g - worst.g) * ratio,
                       worst.b + (best.b - worst.b) * ratio, 1)
    }

    spacing: Theme.paddingSmall / 2

    Label {
        text: legend.colored
        color: Theme.secondaryColor
        font.pixelSize: Theme.fontSizeTiny
    }
    Row {
        id: scale
        Repeater {
            model: legend.buckets
            Rectangle {
                width: Math.round(Theme.fontSizeTiny * 0.75)
                height: Math.round(Theme.fontSizeTiny * 0.5)
                color: legend.step(index)
            }
        }
    }
    Item {
        width: scale.width
        height: low.height
        Label {
            id: low
            text: legend.colored === "strength" ? "weak" : "poor"
            color: Theme.secondaryColor
            font.pixelSize: Theme.fontSizeTiny
        }
        Label {
            anchors.right: parent.right
            text: legend.colored === "strength" ? "strong" : "good"
            color: Theme.secondaryColor
            font.pixelSize: Theme.fontSizeTiny
        }
    }
    Repeater {
        model: [
            { width: legend.arcs ? legend.thin * 6 : legend.thin * 5, text: "connected" },
            { width: legend.arcs ? legend.thin * 3 : legend.thin, text: "seen" }
        ]
        Row {
            spacing: Theme.paddingSmall
            Item {
                width: legend.sample
                height: name.height
                Rectangle {
                    anchors.centerIn: parent
                    width: parent.width
                    height: modelData.width
                    radius: legend.arcs ? 0 : height / 2
                    color: legend.step(legend.buckets - 1)
                    opacity: legend.arcs ? 0.55 : 1
                }
            }
            Label {
                id: name
                text: modelData.text
                color: Theme.secondaryColor
                font.pixelSize: Theme.fontSizeTiny
            }
        }
    }
    Label {
        text: legend.arcs ? "length: " + legend.plotted : ""
        visible: text !== ""
        color: Theme.secondaryColor
        font.pixelSize: Theme.fontSizeTiny
    }
}

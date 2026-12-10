import QtQuick 2.0
import Sailfish.Silica 1.0
import "../components"

// network type and chart type buttons, the chart, details of the selected access point
Page {
    id: page

    // the MastModel
    property var model
    readonly property bool timeline: model ? model.chartType === "timeline" : true
    readonly property bool empty: model ? model.lines.length === 0 && model.arcs.length === 0 : true

    allowedOrientations: Orientation.All

    Row {
        id: bar
        x: Theme.horizontalPageMargin
        height: Theme.itemSizeSmall
        spacing: Theme.paddingMedium

        // network types. only cells for now
        IconButton {
            anchors.verticalCenter: parent.verticalCenter
            icon.source: "image://theme/icon-m-mobile-network"
            highlighted: true
        }
        IconButton {
            anchors.verticalCenter: parent.verticalCenter
            icon.source: "image://theme/icon-m-wlan"
            enabled: false
        }
        IconButton {
            anchors.verticalCenter: parent.verticalCenter
            icon.source: "image://theme/icon-m-bluetooth"
            enabled: false
        }
    }
    // the other chart
    IconButton {
        id: chartButton
        objectName: "chartType"
        anchors {
            right: parent.right
            rightMargin: Theme.horizontalPageMargin
            verticalCenter: bar.verticalCenter
        }
        icon.source: Qt.resolvedUrl(page.timeline ? "../icons/state.svg" : "../icons/timeline.svg")
        icon.sourceSize.width: Theme.iconSizeMedium
        icon.sourceSize.height: Theme.iconSizeMedium
        onClicked: page.model.setChartType(page.timeline ? "state" : "timeline")
    }

    Item {
        id: block
        y: bar.height
        width: page.isLandscape ? Math.round(page.width * 0.62) : page.width
        height: page.isLandscape ? page.height - y : Math.round((page.height - y) * 0.6)

        TimelineChart {
            anchors {
                fill: parent
                rightMargin: Theme.paddingMedium
                bottomMargin: Theme.paddingSmall
            }
            model: page.model
            visible: page.timeline
        }
        StateChart {
            id: stateChart
            anchors.fill: parent
            model: page.model
            visible: !page.timeline
        }
        // where lines and arcs seldom go: the strong side of the timeline, and the lower right of
        // the state chart, which only arcs longer than three quarters of a turn reach
        Legend {
            x: parent.width - width - Theme.paddingLarge
            y: page.timeline
               // in portrait the identifiers of the oldest ends are along the top
               ? Theme.paddingLarge * (page.isLandscape ? 2 : 3)
               : Math.min(parent.height - height - Theme.paddingMedium,
                          parent.height / 2 + Math.max(stateChart.radius + stateChart.fontSize * 2 - height,
                                                       stateChart.radius * 0.8))
            buckets: page.model ? page.model.buckets : 8
            arcs: !page.timeline
            visible: !page.empty
        }
        Label {
            anchors.centerIn: parent
            width: parent.width - 2 * Theme.horizontalPageMargin
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            visible: text !== ""
            text: page.model && page.model.error !== "" ? page.model.error : (page.empty ? "No cell seen yet" : "")
            color: Theme.secondaryHighlightColor
            font.pixelSize: Theme.fontSizeLarge
        }
    }

    Details {
        x: page.isLandscape ? block.width : 0
        y: page.isLandscape ? bar.height : block.y + block.height
        width: page.width - x
        height: page.height - y
        model: page.model
        onDescribed: {
            explanation.title = label
            explanation.text = description
        }
    }

    // what a metric means, until the next tap
    MouseArea {
        id: explanation
        property string title
        property string text
        anchors.fill: parent
        visible: text !== ""
        onClicked: text = ""

        Rectangle {
            anchors.fill: parent
            color: Theme.rgba("black", 0.6)
        }
        Rectangle {
            anchors.centerIn: parent
            width: Math.min(parent.width - 2 * Theme.horizontalPageMargin, Theme.itemSizeHuge * 4)
            height: words.height + 2 * Theme.paddingLarge
            radius: Theme.paddingMedium
            color: Theme.rgba(Theme.highlightDimmerColor, 0.95)

            Column {
                id: words
                x: Theme.paddingLarge
                y: Theme.paddingLarge
                width: parent.width - 2 * x
                spacing: Theme.paddingMedium

                Label {
                    width: parent.width
                    text: explanation.title
                    color: Theme.highlightColor
                    font.pixelSize: Theme.fontSizeLarge
                    wrapMode: Text.Wrap
                }
                Label {
                    width: parent.width
                    text: explanation.text
                    color: Theme.primaryColor
                    font.pixelSize: Theme.fontSizeSmall
                    wrapMode: Text.Wrap
                }
            }
        }
    }
}

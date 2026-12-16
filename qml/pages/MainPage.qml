import QtQuick 2.0
import Sailfish.Silica 1.0
import "../components"

// network type buttons, the connection of the phone, the chart (a swipe across it shows the other
// one), details of the selected access point
Page {
    id: page

    // the MastModel
    property var model
    readonly property bool timeline: model ? model.chartType === "timeline" : false
    readonly property string network: model ? model.networkType : "cell"
    // a recording is shown, not what is recorded now
    readonly property bool viewing: model ? model.viewing : false
    // the legend of the charts is asked for with a button
    property bool legendShown: false
    readonly property bool empty: model ? model.lines.length === 0 && model.arcs.length === 0 : true

    allowedOrientations: Orientation.All

    // save what is recorded now, of every network, under a name asked for
    function save() {
        var dialog = pageStack.push(Qt.resolvedUrl("SaveDialog.qml"), { model: page.model })
        dialog.accepted.connect(function() {
            if (!page.model.saveRecord(dialog.name)) {
                explanation.title = "Not saved"
                explanation.text = page.model.notice
            }
        })
    }
    function records() {
        page.model.listRecords()
        pageStack.push(Qt.resolvedUrl("RecordsPage.qml"), { model: page.model })
    }

    // the page does not scroll: this is only for the menu. the charts keep the drags that start
    // on them, so it is pulled from anywhere else
    SilicaFlickable {
        id: flickable
        anchors.fill: parent
        contentWidth: width
        contentHeight: height

        PullDownMenu {
            MenuItem {
                text: "Recordings"
                onClicked: page.records()
            }
            MenuItem {
                text: "Save recording"
                visible: !page.viewing
                onClicked: page.save()
            }
        }

        Row {
            id: bar
            x: Theme.horizontalPageMargin
            height: Theme.itemSizeSmall
            spacing: Theme.paddingMedium

            // network types. all are recorded, one is shown. no bluetooth yet
            IconButton {
                objectName: "cell"
                anchors.verticalCenter: parent.verticalCenter
                icon.source: "image://theme/icon-m-mobile-network"
                highlighted: down || page.network === "cell"
                onClicked: page.model.setNetworkType("cell")
            }
            IconButton {
                objectName: "wifi"
                anchors.verticalCenter: parent.verticalCenter
                icon.source: "image://theme/icon-m-wlan"
                highlighted: down || page.network === "wifi"
                onClicked: page.model.setNetworkType("wifi")
            }
            IconButton {
                anchors.verticalCenter: parent.verticalCenter
                icon.source: "image://theme/icon-m-bluetooth"
                enabled: false
            }
        }
        // (the two buttons every network has are at the end: they stay in place when the network changes)
        // what the charts draw along their axis: the quality, or the channel
        IconButton {
            id: plotButton
            objectName: "plotted"
            anchors {
                right: legendButton.left
                rightMargin: Theme.paddingMedium
                verticalCenter: bar.verticalCenter
            }
            icon.source: "image://theme/icon-m-media-radio"
            highlighted: down || (page.model ? page.model.plotted === "channel" : false)
            onClicked: page.model.setPlotted(page.model.plotted === "channel" ? "quality" : "channel")
        }
        // what the colors and widths of the chart mean
        IconButton {
            id: legendButton
            objectName: "legend"
            anchors {
                right: parent.right
                rightMargin: Theme.horizontalPageMargin
                verticalCenter: bar.verticalCenter
            }
            icon.source: "image://theme/icon-m-question"
            highlighted: down || page.legendShown
            onClicked: page.legendShown = !page.legendShown
        }
        // scan at every reading. off, wifi is only scanned when asked with the button beside:
        // a scan costs power, and readings then only have what the system saw by itself
        IconButton {
            id: scanButton
            objectName: "scan"
            anchors {
                right: refreshButton.left
                rightMargin: Theme.paddingMedium
                verticalCenter: bar.verticalCenter
            }
            visible: page.network === "wifi" && !page.viewing
            icon.source: "image://theme/icon-m-sync"
            highlighted: down || (page.model ? page.model.scanning : false)
            opacity: highlighted ? 1.0 : Theme.opacityLow
            onClicked: page.model.setScanning(!page.model.scanning)
        }
        // scan now
        IconButton {
            id: refreshButton
            objectName: "refresh"
            anchors {
                right: plotButton.left
                rightMargin: Theme.paddingMedium
                verticalCenter: bar.verticalCenter
            }
            visible: page.network === "wifi" && !page.viewing
            enabled: page.model ? !page.model.refreshing : false
            icon.source: "image://theme/icon-m-refresh"
            onClicked: page.model.refresh()

            BusyIndicator {
                anchors.centerIn: parent
                size: BusyIndicatorSize.Medium
                running: refreshButton.visible && !refreshButton.enabled
            }
        }
        // the recording that is viewed, and the way back
        RecordBar {
            id: recordBar
            y: bar.height
            width: block.width
            model: page.model
        }
        // above the chart
        Connection {
            id: connection
            y: recordBar.y + recordBar.height
            width: block.width
            model: page.model
            onDescribed: {
                explanation.title = label
                explanation.text = description
            }
        }
        Item {
            id: block
            y: connection.y + connection.height
            width: page.isLandscape ? Math.round(page.width * 0.62) : page.width
            height: page.isLandscape ? page.height - y : Math.round((page.height - bar.height) * 0.6) - connection.height - recordBar.height

            TimelineChart {
                anchors {
                    fill: parent
                    rightMargin: Theme.paddingMedium
                    bottomMargin: Theme.paddingSmall
                }
                model: page.model
                visible: page.timeline
                onSwiped: page.model.setChartType("state")
            }
            StateChart {
                id: stateChart
                anchors.fill: parent
                model: page.model
                visible: !page.timeline
                onSwiped: page.model.setChartType("timeline")
            }
            // where lines and arcs seldom go: the strong side of the timeline, and the lower right of
            // the state chart, which only arcs longer than three quarters of a turn reach
            Legend {
                // (in landscape the identifiers of the newest ends are on the right: it goes in the middle)
                x: page.timeline && page.isLandscape ? Math.round((parent.width - width) / 2) : parent.width - width - Theme.paddingLarge
                y: page.timeline
                   // in portrait the identifiers of the oldest ends are along the top
                   ? Theme.paddingLarge * (page.isLandscape ? 2 : 3)
                   : Math.min(parent.height - height - Theme.paddingMedium,
                              parent.height / 2 + Math.max(stateChart.radius + stateChart.fontSize * 2 - height,
                                                           stateChart.radius * 0.8))
                buckets: page.model ? page.model.buckets : 8
                arcs: !page.timeline
                colored: page.model ? page.model.colored : "strength"
                plotted: page.model ? page.model.plotted : "quality"
                visible: page.legendShown && !page.empty
            }
            Label {
                anchors.centerIn: parent
                width: parent.width - 2 * Theme.horizontalPageMargin
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                visible: text !== ""
                text: page.model && page.model.error !== "" ? page.model.error : (page.empty ? (page.viewing ? "Nothing of this network in the recording" : page.network === "wifi" ? "No access point seen yet" : "No cell seen yet") : "")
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

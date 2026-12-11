import QtQuick 2.0
import Sailfish.Silica 1.0

// every value known about one access point, each explained on a tap
SilicaFlickable {
    id: root

    // the MastModel, or anything with its properties and methods
    property var model
    property var rows: model ? model.details : []

    // a metric was tapped: its name and what it means
    signal described(string label, string description)

    function describe(index) {
        described(rows[index].label, rows[index].description)
    }

    clip: true
    contentHeight: column.height

    Column {
        id: column
        width: parent.width

        Item {
            width: parent.width
            height: Theme.itemSizeExtraSmall

            Label {
                id: title
                objectName: "title"
                anchors {
                    left: parent.left
                    leftMargin: Theme.horizontalPageMargin
                    right: clear.visible ? clear.left : parent.right
                    rightMargin: Theme.paddingMedium
                    verticalCenter: parent.verticalCenter
                }
                text: {
                    if (!root.model || root.model.detailsTitle === "")
                        return "Not connected"
                    var network = root.model.network
                    return root.model.detailsTitle + (network !== "" && !root.model.hasSelection ? "  " + network : "")
                }
                color: Theme.highlightColor
                font.pixelSize: Theme.fontSizeMedium
                truncationMode: TruncationMode.Fade
            }
            // back to the connected access point
            IconButton {
                id: clear
                objectName: "clear"
                visible: root.model ? root.model.hasSelection : false
                anchors {
                    right: parent.right
                    rightMargin: Theme.paddingMedium
                    verticalCenter: parent.verticalCenter
                }
                icon.source: "image://theme/icon-m-clear"
                onClicked: root.model.clearSelection()
            }
        }

        // address of the phone on the network, whatever is selected
        Item {
            width: parent.width
            height: Theme.itemSizeExtraSmall * 0.75
            visible: root.model ? root.model.address !== "" : false

            Label {
                id: addressName
                anchors {
                    left: parent.left
                    leftMargin: Theme.horizontalPageMargin
                    verticalCenter: parent.verticalCenter
                }
                text: "Address"
                color: Theme.secondaryHighlightColor
                font.pixelSize: Theme.fontSizeSmall
            }
            Label {
                objectName: "address"
                anchors {
                    left: addressName.right
                    leftMargin: Theme.paddingMedium
                    right: parent.right
                    rightMargin: Theme.horizontalPageMargin
                    verticalCenter: parent.verticalCenter
                }
                horizontalAlignment: Text.AlignRight
                text: root.model ? root.model.address : ""
                color: Theme.highlightColor
                font.pixelSize: Theme.fontSizeSmall
                truncationMode: TruncationMode.Fade
            }
        }

        // time to reach the internet through the network
        BackgroundItem {
            width: parent.width
            height: Theme.itemSizeExtraSmall * 0.75
            visible: root.model ? root.model.latency !== "" : false
            onClicked: root.described("Latency", "Time for a packet to go to the internet and come back through this network: "
                                      + "the time a connection to a public DNS server (8.8.8.8) takes to open, measured every 30 seconds at most. "
                                      + "Under 50 ms is good, above 150 ms calls and games suffer. "
                                      + "It only shows for the network the internet is reached through.")

            Label {
                id: latencyName
                anchors {
                    left: parent.left
                    leftMargin: Theme.horizontalPageMargin
                    verticalCenter: parent.verticalCenter
                }
                text: "Latency"
                color: Theme.secondaryHighlightColor
                font.pixelSize: Theme.fontSizeSmall
            }
            Label {
                objectName: "latency"
                anchors {
                    left: latencyName.right
                    leftMargin: Theme.paddingMedium
                    right: parent.right
                    rightMargin: Theme.horizontalPageMargin
                    verticalCenter: parent.verticalCenter
                }
                horizontalAlignment: Text.AlignRight
                text: root.model ? root.model.latency : ""
                color: Theme.highlightColor
                font.pixelSize: Theme.fontSizeSmall
            }
        }

        Repeater {
            model: root.rows

            BackgroundItem {
                width: column.width
                height: Theme.itemSizeExtraSmall * 0.75
                onClicked: root.describe(index)

                Label {
                    id: name
                    anchors {
                        left: parent.left
                        leftMargin: Theme.horizontalPageMargin
                        verticalCenter: parent.verticalCenter
                    }
                    text: modelData.label
                    color: Theme.secondaryColor
                    font.pixelSize: Theme.fontSizeSmall
                }
                Label {
                    anchors {
                        left: name.right
                        leftMargin: Theme.paddingMedium
                        right: parent.right
                        rightMargin: Theme.horizontalPageMargin
                        verticalCenter: parent.verticalCenter
                    }
                    horizontalAlignment: Text.AlignRight
                    text: modelData.value
                    color: highlighted ? Theme.highlightColor : Theme.primaryColor
                    font.pixelSize: Theme.fontSizeSmall
                    truncationMode: TruncationMode.Fade
                }
            }
        }
    }

    VerticalScrollDecorator { }
}

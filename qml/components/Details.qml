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

    // the value is given with the name: it may be cut where it shows
    function describe(index) {
        described(rows[index].label + "  " + rows[index].value, rows[index].description)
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

        // two columns, as most values are short. a long one is cut: it is whole in its description
        Grid {
            width: parent.width
            columns: 2

            Repeater {
                model: root.rows

                DetailCell {
                    width: column.width / 2
                    label: modelData.label
                    value: modelData.value
                    onClicked: root.describe(index)
                }
            }
        }
    }

    VerticalScrollDecorator { }
}

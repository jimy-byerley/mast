import QtQuick 2.0
import Sailfish.Silica 1.0

// list of the saved recordings, to open one
Page {
    id: page

    // the MastModel
    property var model

    allowedOrientations: Orientation.All

    // show a recording and go back to the charts
    function open(name) {
        if (model.openRecord(name) && pageContainer)
            pageContainer.pop()
    }
    function remove(name) {
        model.deleteRecord(name)
    }

    SilicaListView {
        id: list
        objectName: "list"
        anchors.fill: parent
        model: page.model ? page.model.records : []

        header: Column {
            width: list.width

            PageHeader {
                title: "Recordings"
            }
            // why one could not be opened or deleted
            Label {
                objectName: "notice"
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * x
                wrapMode: Text.Wrap
                visible: text !== ""
                text: page.model ? page.model.notice : ""
                color: Theme.errorColor
                font.pixelSize: Theme.fontSizeSmall
                bottomPadding: Theme.paddingMedium
            }
        }

        delegate: ListItem {
            id: item
            contentHeight: Theme.itemSizeMedium
            onClicked: page.open(modelData.name)

            menu: ContextMenu {
                MenuItem {
                    text: "Delete"
                    onClicked: {
                        var name = modelData.name
                        item.remorseAction("Deleting", function() { page.remove(name) })
                    }
                }
            }

            Label {
                id: title
                x: Theme.horizontalPageMargin
                y: Theme.paddingMedium
                width: parent.width - 2 * x
                text: modelData.name
                color: item.highlighted ? Theme.highlightColor : Theme.primaryColor
                truncationMode: TruncationMode.Fade
            }
            Label {
                x: Theme.horizontalPageMargin
                anchors.top: title.bottom
                width: parent.width - 2 * x
                text: Qt.formatDateTime(new Date(modelData.modified), "d MMM yyyy hh:mm") + "   " + modelData.size
                color: item.highlighted ? Theme.secondaryHighlightColor : Theme.secondaryColor
                font.pixelSize: Theme.fontSizeExtraSmall
            }
        }

        ViewPlaceholder {
            enabled: list.count === 0
            text: "No recording saved yet"
            hintText: "Pull down the main page to save one"
        }
        VerticalScrollDecorator {}
    }
}

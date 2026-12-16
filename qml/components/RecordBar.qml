import QtQuick 2.0
import Sailfish.Silica 1.0

// shown while a recording is viewed: its name, when it was saved, and the way back to what is
// recorded now. takes no room otherwise
Item {
    id: bar

    // the MastModel
    property var model
    readonly property bool viewing: model ? model.viewing : false

    height: viewing ? Theme.itemSizeExtraSmall : 0
    visible: viewing

    IconButton {
        id: back
        objectName: "return"
        x: Theme.horizontalPageMargin
        anchors.verticalCenter: parent.verticalCenter
        icon.source: "image://theme/icon-m-back"
        onClicked: bar.model.closeRecord()
    }
    Label {
        id: name
        objectName: "name"
        anchors {
            left: back.right
            leftMargin: Theme.paddingMedium
            verticalCenter: parent.verticalCenter
        }
        width: Math.min(implicitWidth, bar.width - x - saved.implicitWidth - Theme.paddingMedium - Theme.horizontalPageMargin)
        text: bar.model ? bar.model.recordName : ""
        color: Theme.highlightColor
        truncationMode: TruncationMode.Fade
    }
    Label {
        id: saved
        objectName: "saved"
        anchors {
            left: name.right
            leftMargin: Theme.paddingMedium
            baseline: name.baseline
        }
        text: bar.viewing ? Qt.formatDateTime(new Date(bar.model.recordSaved), "d MMM yyyy hh:mm") : ""
        color: Theme.secondaryHighlightColor
        font.pixelSize: Theme.fontSizeExtraSmall
    }
}

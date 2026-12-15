import QtQuick 2.0
import Sailfish.Silica 1.0
import "../components"

// the access point the phone is attached to, the state chart with the strength and quality of
// that access point in its middle, the address of the phone and its latency
CoverBackground {
    id: cover

    // the MastModel
    property var model
    readonly property bool connected: model ? model.connectedId !== "" : false

    // a canvas loses what it drew while it is not shown
    onStatusChanged: if (status === Cover.Active) ring.repaint()

    Column {
        id: names
        x: Theme.paddingMedium
        y: Theme.paddingMedium
        width: parent.width - 2 * x

        Label {
            objectName: "name"
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            text: cover.connected ? cover.model.connectedId : "Mast"
            color: Theme.highlightColor
            font.pixelSize: Theme.fontSizeSmall
            truncationMode: TruncationMode.Fade
        }
        // technology and operator
        Label {
            objectName: "type"
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            visible: text !== ""
            text: {
                if (!cover.connected)
                    return cover.model ? "not connected" : ""
                return cover.model.network !== "" ? cover.model.connectedType + "  " + cover.model.network : cover.model.connectedType
            }
            color: Theme.primaryColor
            font.pixelSize: Theme.fontSizeExtraSmall
            truncationMode: TruncationMode.Fade
        }
    }

    StateChart {
        id: ring
        anchors {
            top: names.bottom
            topMargin: Theme.paddingMedium
            horizontalCenter: parent.horizontalCenter
        }
        width: Math.max(0, Math.min(parent.width - 2 * Theme.paddingMedium, parent.height - y - foot.height - 2 * Theme.paddingMedium))
        height: width
        model: cover.model
        showTags: false
        // room for the strength and quality
        hole: 0.56

        Column {
            anchors.centerIn: parent
            width: ring.hole * ring.width - 2 * Theme.paddingSmall
            visible: cover.connected

            // the quality is what the chart draws: it is the big one
            Label {
                objectName: "quality"
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                visible: text !== ""
                text: cover.model ? cover.model.connectedQuality : ""
                color: Theme.highlightColor
                font.pixelSize: Theme.fontSizeMedium
                fontSizeMode: Text.HorizontalFit
            }
            Label {
                objectName: "strength"
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                visible: text !== ""
                text: cover.model ? cover.model.connectedStrength : ""
                color: Theme.secondaryColor
                font.pixelSize: Theme.fontSizeExtraSmall
                fontSizeMode: Text.HorizontalFit
            }
        }
    }

    // address of the phone on the network, and time to reach the internet through it
    Column {
        id: foot
        anchors {
            top: ring.bottom
            topMargin: Theme.paddingSmall
        }
        x: Theme.paddingMedium
        width: parent.width - 2 * x

        Label {
            objectName: "address"
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            visible: text !== ""
            text: cover.model ? cover.model.address : ""
            color: Theme.secondaryColor
            font.pixelSize: Theme.fontSizeExtraSmall
            truncationMode: TruncationMode.Fade
        }
        Label {
            objectName: "latency"
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            visible: text !== ""
            text: cover.model ? cover.model.latency : ""
            color: Theme.secondaryColor
            font.pixelSize: Theme.fontSizeExtraSmall
        }
    }
}

import QtQuick 2.0
import Sailfish.Silica 1.0

// name given to a recording being saved. the one who opened it saves when it is accepted
Dialog {
    id: dialog

    // the MastModel
    property var model
    // the name chosen
    readonly property string name: field.text.trim()
    readonly property bool valid: model ? model.recordNameValid(name) : false
    // a recording has this name already: it would be replaced
    readonly property bool replaces: valid && model.recordExists(name)

    canAccept: valid

    Column {
        width: parent.width

        DialogHeader {
            acceptText: dialog.replaces ? "Replace" : "Save"
        }
        TextField {
            id: field
            objectName: "name"
            width: parent.width
            label: "Name of the recording"
            placeholderText: label
            text: Qt.formatDateTime(new Date(), "yyyy-MM-dd hh'h'mm")
            errorHighlight: !dialog.valid
            inputMethodHints: Qt.ImhNoPredictiveText
            EnterKey.enabled: dialog.valid
            EnterKey.iconSource: "image://theme/icon-m-enter-accept"
            EnterKey.onClicked: dialog.accept()
        }
        Label {
            objectName: "warning"
            x: Theme.horizontalPageMargin
            width: parent.width - 2 * x
            wrapMode: Text.Wrap
            color: Theme.secondaryHighlightColor
            font.pixelSize: Theme.fontSizeSmall
            text: dialog.replaces ? "A recording has this name: it will be replaced."
                : dialog.valid ? "The last 2 hours of every network type are saved in Documents/Mast."
                : "This name cannot be used for a file."
        }
    }
}

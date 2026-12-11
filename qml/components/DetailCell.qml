import QtQuick 2.0
import Sailfish.Silica 1.0

// one value of the details: after its name on the same line when both fit, under it otherwise
BackgroundItem {
    id: cell

    property string label
    property string value
    // one of the values shown whatever is selected
    property bool accent: false
    // name the value is found by in tests
    property alias valueName: valueLabel.objectName

    // room for the texts
    readonly property real room: width - Theme.horizontalPageMargin - Theme.paddingSmall
    readonly property bool inline: name.implicitWidth + Theme.paddingMedium + valueLabel.implicitWidth <= room

    height: (inline ? valueLabel.height : name.height + valueLabel.height) + Theme.paddingSmall

    Label {
        id: name
        x: Theme.horizontalPageMargin
        // on the line of the value: their texts on the same baseline
        y: cell.inline ? valueLabel.y + valueLabel.baselineOffset - baselineOffset : 0
        width: Math.min(implicitWidth, cell.room)
        text: cell.label
        color: cell.accent ? Theme.secondaryHighlightColor : Theme.secondaryColor
        font.pixelSize: Theme.fontSizeExtraSmall
        truncationMode: TruncationMode.Fade
    }
    Label {
        id: valueLabel
        x: cell.inline ? name.x + name.width + Theme.paddingMedium : name.x
        y: cell.inline ? 0 : name.height
        width: Math.min(implicitWidth, cell.room - (cell.inline ? name.width + Theme.paddingMedium : 0))
        text: cell.value
        color: cell.accent || cell.highlighted ? Theme.highlightColor : Theme.primaryColor
        font.pixelSize: Theme.fontSizeSmall
        truncationMode: TruncationMode.Fade
    }
}

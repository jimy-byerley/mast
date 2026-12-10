import QtQuick 2.0
import Sailfish.Silica 1.0
import Mast 1.0
import "pages"
import "cover"

ApplicationWindow {
    id: app

    // the cover is on screen
    property bool coverShown: false
    // readings are further apart while neither the app nor its cover shows
    readonly property bool shown: Qt.application.active || coverShown
    onShownChanged: monitor.setShown(shown)

    MastModel { id: monitor }

    initialPage: Component { MainPage { model: monitor } }
    cover: Component {
        CoverPage {
            model: monitor
            onStatusChanged: app.coverShown = status === Cover.Active
        }
    }
    allowedOrientations: defaultAllowedOrientations

    Component.onCompleted: monitor.start()
}

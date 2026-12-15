import QtQuick 2.0
import Sailfish.Silica 1.0

// the connection of the phone to the network shown, whatever is selected: its address and the
// time to reach the internet. both stay there, empty when there is none
Row {
    id: root

    // the MastModel, or anything with its properties
    property var model

    // a value was tapped: its name and what it means
    signal described(string label, string description)

    // address of the phone on the network
    DetailCell {
        width: root.width / 2
        accent: true
        label: "Address"
        value: root.model ? root.model.address : ""
        valueName: "address"
        onClicked: root.described("Address " + value, "Address of the phone on this network.")
    }
    // time to reach the internet through the network. empty when it is reached another way
    DetailCell {
        width: root.width / 2
        accent: true
        label: "Latency"
        value: root.model ? root.model.latency : ""
        valueName: "latency"
        onClicked: root.described("Latency", "Time for a packet to go to the internet and come back through this network: "
                                  + "the time a connection to a public DNS server (8.8.8.8) takes to open, measured every 30 seconds at most. "
                                  + "Under 50 ms is good, above 150 ms calls and games suffer. "
                                  + "It is empty when the internet is reached through another network, and says no reply when nothing answers within 2 seconds.")
    }
}

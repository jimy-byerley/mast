# goal

make a antena monitoring utility covering
- cell networks (2G, 3G, 4G)
- wifi access points
- bluetooth devices

## non-goal

- tune transmission settings
- measure connections that are not networks


# technical stack

- language: rust
- gui: QML with sailfish silica and qmetaobject-rs
- package: rpm, targetting chum repo
- dbus and linux virtual file system to get all infos


# layout

main page has 
- buttons at the top for the 3 network types supported: cell, wifi, bluetooth (icons)
- button to change the chart type
- button to save recording (with a name given)
- button to show the list of records and open one

timeline chart
- long direction of screen is time
- short direction is signal strength
- line color is a linrange for signal quality
- refresh depends on the network type but adds points to the chart
- every access point has one line, it can get interrupted when disappears from what the phone sees, then it shows its idenfiier on both line ends
- phone's address change on the network (eg IP) should show a label on connected line
- currently connected access point has a fat line in the ranges we are connected to it
- strength is a fixed scale axis
- time is a scrollable and zoomable axis, automatically moving its window on new points

current state chart
- pie chart with concentric rings: 2G, 3G, 4G, 5G from inside to outside
- all access points represented with a angular region each starting bottom (transparent overlapping regions)
- angular region proportionate to signal strength
- color proportionate to signal quality
- arrows pointing to end of areas, showing ids of each. redistributed around the ring to not overlap
- larger ring for the access point currently connected to

selecting a line in timeline chart or a angular region in the state char shows detailed current infos about this spot on the bottom of the screen
- all infos that the system provides
- clicking one of the metrics pops a description of what it means

under no selection it shows it for current connected access point

sliding the page down gives option to save or load a file

# history

the app is recording last 2h
- kept in RAM until manual saving
- records timeline in all network modes and current state

refresh frequency depends on the network type
- seconds for cell network
- minutes for wifi and bluetooth network (plus a refresh now button)

viewing a record 
- add a return button to the top
- keeps recording in the background

# cover in desktop opened apps

in desktop cover it, this app shows only the current state pie with only the id of currently connected access point

if it affects battery, the recording should lower its frequency when the app is in background

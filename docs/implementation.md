# implementation choices

choices marked *(to confirm)* were made during the implementation and are listed in the journal

## done so far

- cell networks only, live recording only. the wifi and bluetooth buttons are shown disabled. the save and records buttons, and viewing a record, are not there yet

## reading the cells

- D-Bus is used from rust with the `dbus` crate (binding of libdbus, blocking calls), linked to the libdbus of the system *(to confirm)*
- no signals: one thread (`src/recorder.rs`) keeps one connection to the system bus for the life of the app and reads everything again at each interval. oFono only refreshes the cells for a client that stays connected
- at each reading, for every modem: its cells (`org.nemomobile.ofono.CellInfo`), the name of the operator (`org.ofono.NetworkRegistration`) and the address of the active internet context (`org.ofono.ConnectionManager`). the modem path is never assumed
- cells of all modems are shown together. with two SIMs in use there are two connected cells; the details and the cover show the first one *(to confirm)*
- a cell is the same over time when it has the same technology, channel (`earfcn`, `uarfcn`, `arfcn`) and code (`pci`, `psc`, `bsic`): this is all that is known of a neighbour, so its line goes on when the phone attaches to it *(to confirm)*
- identifier of a cell: station and sector from its cell id (`517275-6`) once the phone has been attached to it, as the full identity is only given then; `PCI 106` before. the identity is kept when the phone leaves the cell
- interval: 5 s while the app or its cover is on screen, 30 s otherwise *(to confirm)*. nothing keeps the phone awake: with the screen off the phone sleeps and the recording has gaps
- `MAST_FAKE=1` in the environment replaces oFono by made up cells (`src/source/fake.rs`) and fills half an hour of past, for the emulator which has no modem. the scripts set it, nothing else does

## strength and quality

- strength is in dBm on a scale fixed from -140 to -44: `-rsrp` in 4G, `-113 + 2 x signalStrength` in 2G and 3G *(to confirm, 2G and 3G not seen on a phone yet)*
- quality goes from 0 to 1: in 4G from `rsrq`, -3 dB being the best and -20 dB the worst; in 2G and 3G from `bitErrorRate` (0 best, 7 worst). without a value the line is grey *(to confirm)*
- the color scale has 8 steps from the normal color of the theme (worst) to its accent color (best)

## history

- `src/history/` keeps one track per cell: runs of consecutive readings. a cell missing from a reading ends its run; so do two readings more than 90 s apart, so that a sleep of the phone is not drawn as a line
- a track is forgotten 2 hours after the cell was last seen
- the state chart shows the newest reading only

## charts

- geometry is computed in rust without Qt (`src/chart/`), QML only draws on a `Canvas`, as in saillight. canvases are only given colors as text and repaint when the app comes back in front
- the marks of the strength axis are at the bottom in portrait, under the identifiers of the newest ends, and on the left in landscape
- timeline: time runs along the long side of the chart, newest at the bottom in portrait and at the right in landscape *(to confirm)*. it shows 10 minutes at start, from 1 minute to 2 hours by pinching
- dragging along time moves the window. it follows the newest point again when dragged back to it, or with the button that shows when it does not
- a line is cut in pieces of one color and one width; points falling on the same pixel are merged
- the line of the connected cell is 5 times wider, with a round dot where the phone attached to the cell and where it left it
- identifiers are at both ends of what shows of each run, and moved along the strength axis when they would cover one another
- an address label is put where the address of the phone changed, on the line connected at that time
- state chart: rings 2G to 5G from the centre, named beside the line the arcs start from, arcs start at the bottom and go clockwise, a full turn being the top of the strength scale. the connected cell takes the whole width of its ring, the others half of it *(to confirm)*
- a tap selects the cell whose identifier is under the finger, else the nearest line within 40 pixels, or the shortest arc under the finger. identifiers are drawn on the canvas: their places are kept at each painting to answer taps. a tap elsewhere, or the cross in the details, goes back to the connected cell
- a selected cell that is not received anymore keeps its last values, with the time it was last seen
- a legend (`Legend.qml`) sits where lines and arcs seldom go: the strong side of the timeline, the lower right of the state chart
- the state chart has strength marks around it, one every 10 dBm and a number every 20; identifiers are further out
- the theme has no color for a selection, so one is made: vivid, with the hue opposite to the accent. what is selected has no outline: its quality scale goes to the selection color instead of the accent, and starts from a light tint of it (35%) instead of the normal color, so that a selected cell of poor quality still shows. its identifier is written in the selection color
- the button changing the chart shows the other chart, with icons of the app (`qml/icons/`)

## details

- the address of the phone on the network is the first line, whatever cell is selected. it is also on the cover, under the identifier of the connected cell, its technology and the operator
- the cover also has the strength of the connected cell and its quality as the modem gives it (`rsrq`, or the bit error rate in 2G and 3G), in the middle of the chart as on the cover of saillight: the rings are squeezed around a bigger centre there (`hole` of `StateChart.qml`). arcs have no outline on the cover

- every value oFono gives, with a name, a unit and a description (`describe` in `src/source/cell.rs`). derived values are added where they help: station and sector of a cell id, band of a 4G channel, distance of a timing advance
- a tap on a value shows its description over the page until the next tap

## tests

- rust: `scripts/target-cargo.sh test`. the model is tested without a GUI by giving it readings directly
- QML: `scripts/target-qmltest.sh`. components take the model as a property, tests give them a stand-in
- in the emulator: `scripts/emulator-run.sh`, and `scripts/emulator-drive.sh` to go through states without touches

## versions

- crates are limited to versions building with the rust of the Sailfish SDK (1.75). `Cargo.lock` is written by the cargo of the build target (`scripts/target-cargo.sh generate-lockfile`)

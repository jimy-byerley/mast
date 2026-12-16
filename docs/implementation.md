# implementation choices

choices marked *(to confirm)* were made during the implementation and are listed in the journal

## done so far

- cell networks and wifi, recorded live, saved to recordings and viewed from them. the bluetooth button is shown disabled
- every network type is recorded from the start of the app, each by its own thread with its own history (`Network` in `src/source/mod.rs`); the buttons only choose which one shows. each keeps its own selection and its own error. the time window is shared

## reading the cells

- D-Bus is used from rust with the `dbus` crate (binding of libdbus, blocking calls), linked to the libdbus of the system *(to confirm)*
- no signals: one thread (`src/recorder.rs`) keeps one connection to the system bus for the life of the app and reads everything again at each interval. oFono only refreshes the cells for a client that stays connected
- at each reading, for every modem: its cells (`org.nemomobile.ofono.CellInfo`), the name of the operator (`org.ofono.NetworkRegistration`) and the address of the active internet context (`org.ofono.ConnectionManager`). the modem path is never assumed
- cells of all modems are shown together. with two SIMs in use there are two connected cells; the details and the cover show the first one *(to confirm)*
- a cell is the same over time when it has the same technology, channel (`earfcn`, `uarfcn`, `arfcn`) and code (`pci`, `psc`, `bsic`): this is all that is known of a neighbour, so its line goes on when the phone attaches to it *(to confirm)*
- identifier of a cell: station and sector from its cell id (`517275-6`) once the phone has been attached to it, as the full identity is only given then; `PCI 106` before. the identity is kept when the phone leaves the cell
- interval for cells: 5 s while the app or its cover is on screen, 30 s otherwise *(to confirm)*. nothing keeps the phone awake: with the screen off the phone sleeps and the recording has gaps
- `MAST_FAKE=1` in the environment replaces oFono and ConnMan by made up cells and access points (`src/source/fake.rs`) and fills half an hour of past, for the emulator which has no modem and no wifi. the scripts set it, nothing else does

## reading wifi

- from ConnMan (`net.connman.Manager.GetServices`), the only source an app has: wpa_supplicant only answers to root. nothing of it was seen on a phone yet *(all of this section: to confirm on the C2)*
- ConnMan has one service per network (name and security), with the access point it would use. an access point is the same over time when it has the same hardware address (`BSSID`); the path of the service is used when the address is not given. of several access points with one name only one shows at a time, and a change of access point starts another line
- its identifier is the name of the network, or `hidden` and the end of its address
- a scan costs power: a reading only takes what ConnMan saw by itself, unless it was asked with the refresh button, or the scan button is on (off at start, not remembered). a scan is asked to ConnMan (`net.connman.Technology.Scan`) and waited for; refused, the reading goes on without. wifi is never switched on by the app: off, the chart says so
- interval: 1 minute while the app or its cover is on screen, 5 minutes otherwise. two readings more than 400 s apart are not joined
- the address of the phone is the one of the connected service. for the access point in use, the link quality and level of `/proc/net/wireless` are added to the details
- rings of the state chart: the bands 2.4 GHz, 5 GHz and 6 GHz from the centre *(to confirm)*. without a frequency an access point goes in the first one

## strength and quality

- cell strength is in dBm on a scale fixed from -140 to -44: `-rsrp` in 4G, in 2G and 3G from `signalStrength` as 3GPP 27.007 defines it: `-113 + 2 x level` from 0 to 31, `level - 216` from 100 to 191, which the C2 gives for the 3G cell it is attached to *(the second range: to confirm; 2G not seen on a phone yet)*
- cell quality goes from 0 to 1: in 4G from `rsrq`, -3 dB being the best and -25 dB the worst; in 2G and 3G from `bitErrorRate` (0 best, 7 worst). the C2 does not give it in 3G (255, or nothing for neighbours). a 2G or 3G cell without it gets an estimate (`estimate` in `src/source/cell.rs`): its share of all that is received on its channel, from the strengths of the cells seen on it and a noise of -105 dBm, in dB on the scale of `rsrq`. it is shown as `Estimated quality` *(to confirm)*
- a value out of its range is kept, not dropped: the details show it as retrieved, the charts bring it to the end of their scale. only the values meaning unknown (99, 255) give nothing
- wifi strength is in dBm on a scale fixed from -100 to -30: the `Strength` of ConnMan (0 to 100) minus 120
- wifi quality is an estimate, as ConnMan measures none: the margin of the access point above the strongest other one on an overlapping channel (2.4 GHz channels less than 5 apart, same channel in the other bands), or above -95 dBm when it is alone. 5 dB is the worst, 40 dB the best *(to confirm)*
- the charts draw quality along their axis (length of the arcs, place of the lines) and strength gives the color. a button draws the channel instead of the quality, strength still giving the color; it is not remembered
- the channel axis is by frequency, computed from the channel numbers (`frequency` in `src/source/cell.rs`). for cells: 600 to 4000 MHz on a logarithmic scale, marked with the bands of Europe (700, 800, 900, 1800, 2100, 2600, 3500); a channel of another band has no line. for wifi: each band has its part of the axis (2.4 GHz 30%, 5 GHz 50%, 6 GHz 20%), marked with frequencies in MHz as for cells; the channel number is in the details. access points on a same channel are drawn over one another *(scales: to confirm)*
- in the state chart a channel is not an arc from the start of the axis: it is the part of the axis the channel takes, around its frequency. neither oFono nor ConnMan give the width, so it is assumed: 0.2 MHz in 2G, 5 in 3G, 10 in 4G, 20 in 5G and in wifi. an arc is at least 1.2 % of the turn, which every cell channel is narrower than: cell arcs all have that width *(to confirm)*
- the quality axis is in dB: `rsrq` from -25 to -3 for cells (the bit error rate of 2G and 3G is put on it), the margin from 5 to 40 for wifi. an access point without quality has no line and no arc; it is still in the history
- the color scale has 8 steps from the normal color of the theme (worst) to its accent color (best). the colors change over the middle half of the range only (25% to 75%), for more contrast: all is the worst color under it and the best one above

## history

- `src/history/` keeps one track per cell or access point: runs of consecutive readings. one missing from a reading ends its run; so do two readings more than 90 s apart (400 s for wifi), so that a sleep of the phone is not drawn as a line
- a track is forgotten 2 hours after the cell was last seen
- the state chart shows the newest reading only

## recordings

- a recording is one JSON file, `<name>.json` in `~/Documents/Mast`, holding every network type (`src/history/record.rs`). chosen by the architect over CSV, JSON lines, SQLite, a binary format, MCAP, Arrow and Parquet: it holds the whole recording in one file that a script or a text editor reads. written and read with `serde_json`
- it has what the history has in memory: for each access point what tells it from the others, its last reading with all its values, and its runs of points; the changes of address of the phone; the name of the operator. not the values at every past moment, not the latency. about 0.3 MB for 2 hours
- layout, version 1: `format` (`mast`), `version`, `app` (version of the app), `saved`, and `networks` by name (`cell`, `wifi`), each with `latest`, `network`, `address`, `addresses` and `tracks`. a track has `tech` (the name of its ring, `4G`, `5 GHz`), `channel`, `code`, `label`, `name`, `connected`, `last_time`, `strength`, `quality`, `frequency`, `values` and `segments`; a point is `[time, strength in dBm, quality from 0 to 1 or null, frequency in MHz or null, attached 0 or 1]`. times are seconds since 1970, to the millisecond
- a file of a later version, of another format or that cannot be read is not opened, and the list of recordings says why. fields that are missing are taken as empty, so that a file written by hand or by a script opens
- the name of a recording is the name of its file: no `/`, no control character, not starting with a dot, at most 80 characters. the dialog proposes the date and the time. saving under a name already used replaces, after the dialog said so. the file is written beside and renamed, so a save that fails leaves nothing
- the menu pulled down from the main page has `Save recording` and `Recordings`. there are no buttons for them at the top: with wifi the bar already has 7 buttons, the width of the C2 in portrait *(to confirm)*. the charts keep the drags that start on them, so the menu is pulled from the rest of the page
- the list of recordings is what the folder has, the newest first, with the date and the size of each file; a long press gives `Delete`, which waits 5 s for a cancel
- viewing a recording: the charts, the details, the address and the cover show it instead of what is recorded now, which goes on being recorded. a strip under the buttons has the return button, the name and the date it was saved. the time window goes to the end of the recording, the state chart shows its newest reading. errors of the live reading and the wifi scan and refresh buttons do not show. on return the time window and the selections are as they were before
- saving while a recording is viewed is not offered: what is saved is always what is recorded now

## charts

- geometry is computed in rust without Qt (`src/chart/`), QML only draws on a `Canvas`, as in saillight. canvases are only given colors as text and repaint when the app comes back in front
- the marks of the strength axis are at the bottom in portrait, under the identifiers of the newest ends, and on the left in landscape
- timeline: time runs along the long side of the chart, newest at the bottom in portrait and at the right in landscape *(to confirm)*. it shows 10 minutes at start, from 1 minute to 2 hours by pinching
- dragging along time moves the window. it follows the newest point again when dragged back to it, or with the button that shows when it does not
- a line is cut in pieces of one color and one width; points falling on the same pixel are merged
- the line of the connected cell is 5 times wider, from the first reading the phone was attached at to the last one, with a round dot at both
- identifiers are only at the newest end of what shows of each run, past its last point: under it in portrait, at its right in landscape, in a band kept free between the lines and the edge. they are moved along the axis when they would cover one another; in portrait a second row is used when the first is full
- an address label is put where the address of the phone changed, on the line connected at that time
- state chart: rings 2G to 5G from the centre, named beside the line the arcs start from, arcs start at the bottom and go clockwise, a full turn being the top of the strength scale. the connected cell takes the whole width of its ring, the others half of it *(to confirm)*
- a tap selects the cell whose identifier is under the finger, else the nearest line within 40 pixels, or the shortest arc under the finger. identifiers are drawn on the canvas: their places are kept at each painting to answer taps. a tap elsewhere, or the cross in the details, goes back to the connected cell
- a selected cell that is not received anymore keeps its last values, with the time it was last seen
- the legend is hidden until asked with its button. it (`Legend.qml`) sits where lines and arcs seldom go: the strong side of the timeline (the middle of it in landscape, away from the identifiers), the lower right of the state chart
- the state chart has strength marks around it, one every 10 dBm and a number every 20; identifiers are further out. two identifiers are kept apart by 5.5 % of the turn at the top and bottom of the chart and 30 % of that on its sides, where they are one above the other; those pointing to the same place are spread on both sides of it
- the theme has no color for a selection, so one is made: vivid, with the hue opposite to the accent. what is selected has no outline: its quality scale goes to the selection color instead of the accent, and starts from a light tint of it (35%) instead of the normal color, so that a selected cell of poor quality still shows. its identifier is written in the selection color
- the state chart shows first. a swipe across the chart shows the other chart: across time on the timeline (sideways in portrait, up or down in landscape), any way on the state chart. there is no button for it

## details

- the details are in two columns. a value is on the line of its name when both fit in the column, under it otherwise; one still too long is cut, and whole in the title of its description
- the address of the phone on the network and the latency are in a row above the chart, whatever cell is selected
- the cover has the identifier of the connected cell, its technology and the operator above the chart; the address and the latency under it
- the cover also has the strength of the connected cell and its quality as the modem gives it (`rsrq`, or the bit error rate in 2G and 3G; the margin for wifi), in the middle of the chart as on the cover of saillight: the rings are squeezed around a bigger centre there (`hole` of `StateChart.qml`). arcs have no outline on the cover. the cover shows the network type chosen in the app
- latency is beside the address: the time a TCP connection to 8.8.8.8 port 53 takes to open (`src/source/latency.rs`), as an app cannot send a ping. measured at a reading when the last measure is older than 30 s. it is only measured for the network the internet goes through, the one whose address the system picks to reach 8.8.8.8: empty for the others, `no reply` when nothing answers within 2 s. the address and the latency are always shown, above the chart (`Connection.qml`), empty when there is none. it is not recorded over time
- every value oFono or ConnMan gives, with a name, a unit and a description (`describe` in `src/source/cell.rs` and `wifi.rs`). derived values are added where they help: station and sector of a cell id, band of a 4G channel, distance of a timing advance
- a tap on a value shows its description over the page until the next tap

## tests

- rust: `scripts/target-cargo.sh test`. the model is tested without a GUI by giving it readings directly
- QML: `scripts/target-qmltest.sh`. components take the model as a property, tests give them a stand-in
- in the emulator: `scripts/emulator-run.sh`, and `scripts/emulator-drive.sh` to go through states without touches

## versions

- crates are limited to versions building with the rust of the Sailfish SDK (1.75). `Cargo.lock` is written by the cargo of the build target (`scripts/target-cargo.sh generate-lockfile`)

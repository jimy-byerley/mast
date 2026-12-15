# Mast: research notes on 3G/4G inspection on Sailfish OS (Jolla C2)

Date: 2026-12-09

Status: desk research only. Nothing here has been checked on a C2. Items marked
**to verify** need a run on the device.

## 1. Where the data comes from

Sailfish exposes the modem through Jolla's oFono fork on the system D-Bus
(service `org.ofono`, modem path usually `/ril_0`). The C2 is 2G/3G/4G only, so
there is no NR data.

| Interface | What it gives |
|---|---|
| `org.ofono.NetworkRegistration` | Serving cell summary: `Strength` (0–100 %), `Technology` (gsm/umts/lte), `Status`, operator name, MCC/MNC, LAC, CellId |
| `org.ofono.ConnectionManager` | Data bearer, attach state, contexts |
| `org.nemomobile.ofono.CellInfo` / `org.nemomobile.ofono.Cell` | Jolla extension: list of cells (serving + neighbours) with per-cell radio metrics |
| `org.ofono.NetworkMonitor` | Standard oFono serving-cell information; CellMon uses it, so it exists on Sailfish |
| Sailfish MDM base station API | Official API exposing RSRP, RSRQ, PCI, TAC and cell ID |

From Qt/QML: `libqofono` covers the standard interfaces, `libqofonoext` wraps the
cell info ones (`QOfonoExtCellWatcher`, `QOfonoExtCell`; class names from memory,
**to verify**). `nemo-qml-plugin-dbus` allows direct D-Bus calls from QML.

## 2. Per-cell properties (`org.nemomobile.ofono.Cell`)

- **LTE:** `mcc`, `mnc`, `ci`, `pci`, `tac`, `earfcn`, `signalStrength`, `rsrp`,
  `rsrq`, `rssnr`, `cqi`, `timingAdvance`
- **3G (WCDMA):** `mcc`, `mnc`, `lac`, `cid`, `psc`, `uarfcn`, `signalStrength`,
  `bitErrorRate`
- **2G (GSM):** `mcc`, `mnc`, `lac`, `cid`, `arfcn`, `bsic`, `signalStrength`,
  `bitErrorRate`, `timingAdvance`

Values are raw modem (RIL) numbers:

- `rsrp` typically arrives as a positive number; negate it for dBm.
- `rssnr` is in tenths of a dB.
- `INT_MAX` means "not reported".

## 3. What is and is not available

| Wanted | Available? | Notes |
|---|---|---|
| Connection quality (serving cell) | Yes | `NetworkRegistration` plus the serving `Cell` object |
| Number of cells seen | Partially | `CellInfo.GetCells` returns serving cell plus whatever neighbours the modem reports |
| Quality per cell | Partially | See neighbour limits below |
| Distance per cell | No direct value | Timing advance or database lookup, see below |
| Device antennas, MIMO rank, carrier aggregation | No | Not exposed by oFono |

### Neighbour cells

- Neighbours usually carry only `pci`/`earfcn` and signal levels, without the
  global cell identity.
- A Sailfish forum thread reports that on LTE only the registered cell has valid
  values, while on GSM neighbours are listed but only the registered one has
  MCC/MNC. That was on other hardware.
- What the C2's Unisoc modem reports: **to verify**.

### Distance

- LTE timing advance: roughly 78 m per unit. GSM: about 550 m per unit. 3G: none.
- Serving cell only. Many modems report it only while actively connected, or not
  at all. **To verify** on the C2.
- Alternative: resolve `mcc/mnc/tac/ci` in a cell database (OpenCelliD, BeaconDB)
  and compute the distance to a GPS fix. Works for the serving cell, poorly for
  neighbours without a global ID.

### App sandbox

Whether a Sailjail-sandboxed app can call the CellInfo interface without extra
permissions: **to verify**.

## 4. Commands to run on the device

```sh
dbus-send --system --print-reply --dest=org.ofono / org.ofono.Manager.GetModems
dbus-send --system --print-reply --dest=org.ofono /ril_0 org.ofono.NetworkRegistration.GetProperties
dbus-send --system --print-reply --dest=org.ofono /ril_0 org.nemomobile.ofono.CellInfo.GetCells
# then, for each path returned:
dbus-send --system --print-reply --dest=org.ofono <cell_path> org.nemomobile.ofono.Cell.GetAll
```

## 4b. Checked on the C2 (2026-12-09, one location, phone idle)

- The modem path is not fixed: the active SIM was on `/ril_1`; `/ril_0` only
  had the SIM and call interfaces and returned no cells.
- `CellInfo.GetCells` subscribes the caller and enables a 5 s refresh, but
  replies with the list as it was at that instant, and updates stop when no
  subscriber is left (oFono `cell-info-dbus.c`). A one-shot `dbus-send` returns
  an empty list; a client that stays connected got the cell after about 3 s.
- Callable as `defaultuser` outside any sandbox. Sailjail: still **to verify**.
- Result: one cell only, the serving one. No neighbours.
  `lte, registered, mcc 208, mnc 20, ci 132422406, pci 106, tac 30127,
  earfcn 6200, signalStrength 31, rsrp 97, rsrq 12, rssnr 0`
- `rsrp` and `rsrq` are positive; negate for dBm / dB (-97 dBm, -12 dB).
- `timingAdvance` and `cqi` were absent (omitted when the modem reports none).
- `signalStrength` 31 and `rssnr` 0 look like placeholder values: **to verify**.
- `NetworkMonitor.GetServingCellInformation` gave RSRQ 96 (outside the 0-34
  range) and RSRP 13 a minute earlier; treat it as unreliable next to CellInfo.
- Second run, other side of the building: 3 cells. Serving `ci 136296199,
  pci 169, rsrp 83, rsrq 21`; neighbours `pci 66, rsrp 78, rsrq 16` and
  `pci 238, rsrp 83, rsrq 22`, all on earfcn 6200. So neighbours are reported,
  with only `pci`, `earfcn`, `signalStrength`, `rsrp`, `rsrq`, `rssnr` (no
  mcc/mnc/ci/tac). The single cell of the first run was the location.
- Not yet tried: during active data or a call, on 3G/2G, in another location.

### 3G on the C2 (2026-12-15)

Read with `Cell.GetAll`, phone attached to a 3G cell of band 8:

- serving cell: `mcc 208, mnc 20, lac 20091, cid 98913988, psc 97, uarfcn 2950,
  signalStrength 138, bitErrorRate 255`
- neighbour: `psc 285, uarfcn 2950, signalStrength 14` only
- `signalStrength` is not always 0..31: 138 is in the 100..191 range of 3GPP 27.007
  (received code power, level - 216 dBm, so -78 dBm). The neighbour uses the 0..31 scale
  (-113 + 2 x 14 = -85 dBm). **Interpretation, not confirmed by another measure.**
- `bitErrorRate` 255 means unknown, and neighbours have none: **no quality at all in 3G**
  from this modem (no Ec/No either).

## 5. Existing apps

None of these were installed or tested. No app was found that shows RSRP/RSRQ,
neighbour cells and distance together.

| App | Where | What it does | Caveats |
|---|---|---|---|
| CellMon | OpenRepos node 11401 | Signal strength, 2G/3G/4G band and actual frequency, connection status. Pure QML, reads `org.ofono.NetworkMonitor` | Beta; releases 0.1 to 0.3 from mid-2021; no source repository found |
| Catcher Catcher | OpenRepos node 12496; GitHub `JimKnopfIoT/harbour-catchercatcher` (repo not opened) | Fake base station detection: polls oFono over D-Bus every few seconds, optional root helper | aarch64, Sailfish OS 5.0+; German UI; version 0.1.2; focus is detection, not signal monitoring |
| D-Bus Inspector | Linked from the CellMon page | Generic QML D-Bus browser, usable to look at raw oFono data | Not cell-specific |

OpenRepos was down on 2026-12-09 (503 or timeout on every page, homepage
included), so the listings could not be re-read and name clashes for "Mast"
could not be checked.

## 6. Name

Working name: **Mast** (ship's mast and cell mast), package `harbour-mast`.
Check OpenRepos and Chum for an existing "Mast" once OpenRepos is back.

## Sources

- [CellMon on OpenRepos](https://openrepos.net/node/11401)
- [Catcher Catcher on OpenRepos](https://openrepos.net/node/12496)
- [Sailfish MDM base station API](https://sailfishos.org/develop/docs/sailfish-mdm/sailfish-mdm-basestation.html)
- [Forum: org.nemomobile.ofono cell info properties](https://forum.sailfishos.org/t/org-nemomobile-ofono-cell-info-properties/23020)
- [Sailfish docs: Cellular Positioning](https://docs.sailfishos.org/Reference/Core_Areas_and_APIs/Networking/Cellular_Positioning)
- [Sailfish docs: Cellular Modem Abstraction](https://docs.sailfishos.org/Reference/Core_Areas_and_APIs/Networking/Cellular_Modem_Abstraction/)

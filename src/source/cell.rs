//! cells seen by the modems, from oFono (org.nemomobile.ofono.CellInfo, org.ofono.NetworkRegistration)

use std::collections::BTreeMap;
use std::time::Duration;

use dbus::arg::{prop_cast, PropMap, RefArg};
use dbus::blocking::Connection;
use dbus::Path;

use super::latency::Latency;
use super::{ApKey, Reading, Snapshot, Source, Tech};

const SERVICE: &str = "org.ofono";
const TIMEOUT: Duration = Duration::from_secs(3);

/// LTE downlink channel ranges of the bands met in Europe: first channel, last channel, band,
/// frequency of the first channel in MHz
const LTE_BANDS: [(i64, i64, u32, f64); 9] = [
    (0, 599, 1, 2110.0),
    (1200, 1949, 3, 1805.0),
    (2750, 3449, 7, 2620.0),
    (3450, 3799, 8, 925.0),
    (6150, 6449, 20, 791.0),
    (9210, 9659, 28, 758.0),
    (9870, 9919, 31, 462.5),
    (37750, 38249, 38, 2570.0),
    (38650, 39649, 40, 2300.0),
];

fn lte_band(earfcn: i64) -> Option<u32> {
    LTE_BANDS
        .iter()
        .find(|(first, last, _, _)| (*first..=*last).contains(&earfcn))
        .map(|(_, _, band, _)| *band)
}

/// downlink frequency of a channel, MHz. nothing for a channel of a band not met in Europe
pub fn frequency(tech: Tech, channel: i64) -> Option<f64> {
    let number = channel as f64;
    match tech {
        // 200 kHz apart: GSM 900 and its extension, GSM 1800
        Tech::Gsm => match channel {
            0..=124 => Some(935.0 + 0.2 * number),
            975..=1023 => Some(935.0 + 0.2 * (number - 1024.0)),
            512..=885 => Some(1805.2 + 0.2 * (number - 512.0)),
            _ => None,
        },
        // 200 kHz steps: band 1 (2100), band 8 (900) which has an offset
        Tech::Umts => match channel {
            10562..=10838 => Some(number / 5.0),
            2937..=3088 => Some(number / 5.0 + 340.0),
            _ => None,
        },
        // 100 kHz steps from the start of the band
        Tech::Lte => LTE_BANDS
            .iter()
            .find(|(first, last, _, _)| (*first..=*last).contains(&channel))
            .map(|(first, _, _, low)| low + 0.1 * (channel - first) as f64),
        // 5 kHz steps up to 3 GHz, 15 kHz above
        Tech::Nr => match channel {
            0..=599_999 => Some(0.005 * number),
            600_000..=2_016_666 => Some(3000.0 + 0.015 * (number - 600_000.0)),
            _ => None,
        },
        _ => None,
    }
}

/// strength in dBm of the `signalStrength` of a 2G or 3G cell, as 3GPP 27.007 defines the levels:
/// 0 to 31 in steps of 2 dB from -113 dBm; 100 to 191 the received code power, from -116 dBm in
/// steps of 1 dB, which the modem of the C2 gives for the 3G cell it is attached to. the rest is unknown
///
/// a level past the end of its range is converted the same way rather than lost, so that the
/// details show what the modem gave: charts bring it to the end of their scale. a negative one is
/// taken as dBm already. only the values meaning unknown give nothing
fn level_dbm(level: i64) -> Option<f64> {
    match level {
        99 | 255 | i64::MIN..=-200 | 256.. => None,
        ..=-1 => Some(level as f64),
        0..=98 => Some(-113.0 + 2.0 * level as f64),
        100..=254 => Some(level as f64 - 216.0),
    }
}

/// what a cell alone on its channel is compared to, dBm
const NOISE: f64 = -105.0;

/// give a quality to the 2G and 3G cells the modem gives none for (the C2 never does in 3G):
/// an estimate of the share of the cell in all that is received on its channel, from the
/// strengths of the cells seen on it. in dB it is put on the scale of `rsrq`
pub fn estimate(readings: &mut [Reading]) {
    let power = |dbm: f64| 10f64.powf(dbm / 10.0);
    let seen: Vec<(Tech, i64, f64)> =
        readings.iter().filter_map(|reading| Some((reading.key.tech, reading.key.channel, reading.strength?))).collect();
    for reading in readings {
        let (Some(strength), None, Tech::Gsm | Tech::Umts) = (reading.strength, reading.quality, reading.key.tech) else { continue };
        let total: f64 = seen
            .iter()
            .filter(|(tech, channel, _)| *tech == reading.key.tech && *channel == reading.key.channel)
            .map(|(_, _, other)| power(*other))
            .sum::<f64>()
            + power(NOISE);
        let share = strength - 10.0 * total.log10();
        let (worst, best) = super::Network::Cell.quality_scale();
        reading.quality = Some(((share - worst) / (best - worst)).clamp(0.0, 1.0));
        reading.values.push(("estimate".to_owned(), format!("{share:.0} dB")));
    }
}

/// oFono reports powers and ratios as positive numbers, to be negated
fn negative(value: i64) -> f64 {
    -(value.abs() as f64)
}

/// one cell from what `org.nemomobile.ofono.Cell.GetAll` answers.
///
/// `kind` is the cell type (`gsm`, `wcdma`, `lte`, `nr`). values the modem does not report are
/// absent from `props`
pub fn reading(kind: &str, registered: bool, props: &BTreeMap<String, i64>) -> Option<Reading> {
    let get = |name: &str| props.get(name).copied();
    let (tech, channel, code, code_name) = match kind {
        "gsm" => (Tech::Gsm, get("arfcn"), get("bsic"), "BSIC"),
        "wcdma" => (Tech::Umts, get("uarfcn"), get("psc"), "PSC"),
        "lte" => (Tech::Lte, get("earfcn"), get("pci"), "PCI"),
        "nr" => (Tech::Nr, get("nrarfcn"), get("pci"), "PCI"),
        _ => return None,
    };
    let (strength, quality) = match tech {
        Tech::Lte | Tech::Nr => {
            let (power, ratio) = if tech == Tech::Lte { ("rsrp", "rsrq") } else { ("ssRsrp", "ssRsrq") };
            (
                get(power).map(negative),
                // -3 dB is the best there is, the scale goes down to -25 dB (`Network::quality_scale`)
                get(ratio).map(|ratio| ((negative(ratio) + 25.0) / 22.0).clamp(0.0, 1.0)),
            )
        }
        // (the others are not cells)
        _ => (
            get("signalStrength").and_then(level_dbm),
            // 0 (best) to 7, 99 or 255 when unknown
            get("bitErrorRate").filter(|rate| (0..99).contains(rate)).map(|rate| 1.0 - rate.min(7) as f64 / 7.0),
        ),
    };
    let name = match tech {
        // a cell id holds the station (eNB) and its sector
        Tech::Lte => get("ci").map(|ci| format!("{}-{}", ci >> 8, ci & 0xff)),
        Tech::Nr => get("nci").map(|nci| nci.to_string()),
        Tech::Umts => get("cid").map(|cid| (cid & 0xffff).to_string()),
        _ => get("cid").map(|cid| cid.to_string()),
    };
    let label = match code {
        Some(code) => format!("{code_name} {code}"),
        None => tech.name().to_owned(),
    };

    let mut values = vec![
        ("type".to_owned(), tech.name().to_owned()),
        ("registered".to_owned(), if registered { "yes" } else { "no" }.to_owned()),
    ];
    if let Some(strength) = strength {
        values.push(("strength".to_owned(), format!("{strength:.0} dBm")));
    }
    for (key, value) in props {
        let value = *value;
        let text = match key.as_str() {
            "rsrp" | "ssRsrp" | "csiRsrp" => format!("{:.0} dBm", negative(value)),
            "rsrq" | "ssRsrq" | "csiRsrq" => format!("{:.0} dB", negative(value)),
            "rssnr" => format!("{:.1} dB", value as f64 / 10.0),
            "ci" => format!("{value} (station {}, sector {})", value >> 8, value & 0xff),
            "earfcn" => match (lte_band(value), frequency(Tech::Lte, value)) {
                (Some(band), Some(frequency)) => format!("{value} (band {band}, {frequency:.0} MHz)"),
                _ => value.to_string(),
            },
            "uarfcn" | "arfcn" | "nrarfcn" => match frequency(tech, value) {
                Some(frequency) => format!("{value} ({frequency:.0} MHz)"),
                None => value.to_string(),
            },
            "timingAdvance" => match tech {
                Tech::Lte => format!("{value} (about {} m)", value * 78),
                Tech::Gsm => format!("{value} (about {} m)", value * 550),
                _ => value.to_string(),
            },
            _ => value.to_string(),
        };
        values.push((key.clone(), text));
    }

    Some(Reading {
        key: ApKey { tech, channel: channel.unwrap_or(-1), code: code.unwrap_or(-1) },
        connected: registered,
        strength,
        quality,
        frequency: channel.and_then(|channel| frequency(tech, channel)),
        label,
        name,
        values,
    })
}

/// name shown for a metric, and what it means
pub fn describe(key: &str) -> (&'static str, &'static str) {
    match key {
        "type" => ("Technology", "Generation of the network this cell belongs to: 2G (GSM), 3G (UMTS), 4G (LTE) or 5G (NR)."),
        "registered" => ("Connected", "Whether the phone is attached to this cell. The other cells are neighbours the phone measures to decide when to change cell."),
        "strength" => ("Strength", "Power received from this cell, the value giving the color on the charts. From -44 dBm (next to the antenna) down to -140 dBm (nothing left). Each 10 dB less is ten times less power."),
        "mcc" => ("Country code", "Mobile country code of the operator, for instance 208 for France."),
        "mnc" => ("Network code", "Mobile network code: with the country code it identifies the operator."),
        "ci" => ("Cell id", "Identity of the cell in the operator's network. It holds the number of the station (eNB) and the number of the sector or band on that station."),
        "nci" => ("Cell id", "Identity of the 5G cell in the operator's network."),
        "cid" => ("Cell id", "Identity of the cell in its location area."),
        "pci" => ("Physical cell id", "Code (0 to 503 in 4G) telling the cells of a same channel apart. It is all the phone knows about a neighbour cell, and it is reused across the country."),
        "psc" => ("Scrambling code", "Code (0 to 511) telling the 3G cells of a same channel apart."),
        "bsic" => ("Station code", "Base station identity code, telling the 2G cells of a same channel apart."),
        "tac" => ("Tracking area", "Group of cells the network pages together to reach the phone. Changing area makes the phone report to the network."),
        "lac" => ("Location area", "Group of cells the network pages together to reach the phone."),
        "earfcn" => ("Channel", "Number of the 4G radio channel (EARFCN), which gives the band. Low bands such as 20 (800 MHz) or 28 (700 MHz) carry far and through walls but are narrow; high bands such as 3 (1800 MHz) or 7 (2600 MHz) are faster and shorter in range."),
        "uarfcn" => ("Channel", "Number of the 3G radio channel (UARFCN), which gives the band."),
        "arfcn" => ("Channel", "Number of the 2G radio channel (ARFCN), which gives the band."),
        "nrarfcn" => ("Channel", "Number of the 5G radio channel (NR-ARFCN), which gives the band."),
        "estimate" => ("Estimated quality", "The modem measures no quality for this cell, so this is an estimate, the value drawn on the charts: the share of this cell in everything received on its channel, from the strengths of the cells seen on it. 0 dB when it is alone, lower when other cells are as strong."),
        "signalStrength" => ("Signal level", "Raw level given by the modem. In 2G and 3G it goes from 0 to 31 in steps of 2 dB starting at -113 dBm, or from 100 to 191 in steps of 1 dB starting at -116 dBm. In 4G this modem seems to always answer 31."),
        "rsrp" => ("RSRP", "Reference signal received power: strength of this cell alone. Above -80 dBm is excellent, -80 to -95 good, -95 to -110 fair, below -110 poor."),
        "rsrq" => ("RSRQ", "Reference signal received quality, the value drawn on the charts: how clean the signal is among everything received on the channel. Above -10 dB is good, -10 to -15 fair, below -15 poor. It drops with interference from other cells and when the cell is busy."),
        "rssnr" => ("Signal to noise", "Reference signal to noise ratio. Above 20 dB is excellent, below 0 dB poor. This modem seems to always answer 0."),
        "cqi" => ("Channel quality", "Channel quality indicator the phone reports to the cell, 0 to 15. The cell picks the transmission speed from it."),
        "timingAdvance" => ("Timing advance", "How early the phone has to transmit for its signal to arrive on time, which grows with the distance to the antenna: about 78 m per unit in 4G, 550 m in 2G."),
        "bitErrorRate" => ("Bit error rate", "Share of wrong bits received, 0 (best) to 7; 99 or 255 when the modem does not know it. It is the quality drawn on the charts in 2G and 3G."),
        "ssRsrp" => ("SS-RSRP", "Strength of the 5G cell, measured on its synchronization signal."),
        "ssRsrq" => ("SS-RSRQ", "Quality of the 5G cell, measured on its synchronization signal."),
        "ssSinr" => ("SS-SINR", "Signal to interference and noise ratio of the 5G cell."),
        "csiRsrp" => ("CSI-RSRP", "Strength of the 5G cell, measured on its channel state reference signal."),
        "csiRsrq" => ("CSI-RSRQ", "Quality of the 5G cell, measured on its channel state reference signal."),
        "csiSinr" => ("CSI-SINR", "Signal to interference and noise ratio, measured on the channel state reference signal."),
        _ => ("", "Value reported by the modem."),
    }
}

/// the cells of every modem, read from oFono on the system bus.
///
/// the connection is kept for the life of the source: oFono only refreshes the cells while a
/// client that asked for them stays connected
pub struct OfonoSource {
    bus: Connection,
    latency: Latency,
}

impl OfonoSource {
    pub fn new() -> Result<Self, String> {
        let bus = Connection::new_system().map_err(|error| format!("no system bus: {error}"))?;
        Ok(OfonoSource { bus, latency: Latency::default() })
    }

    fn cells(&self, modem: &Path, readings: &mut Vec<Reading>) {
        let proxy = self.bus.with_proxy(SERVICE, modem, TIMEOUT);
        let cells: Result<(Vec<Path>,), dbus::Error> =
            proxy.method_call("org.nemomobile.ofono.CellInfo", "GetCells", ());
        let Ok((cells,)) = cells else { return };
        for cell in cells {
            let proxy = self.bus.with_proxy(SERVICE, &cell, TIMEOUT);
            let all: Result<(i32, String, bool, PropMap), dbus::Error> =
                proxy.method_call("org.nemomobile.ofono.Cell", "GetAll", ());
            let Ok((_, kind, registered, props)) = all else { continue };
            let props: BTreeMap<String, i64> = props
                .iter()
                .filter_map(|(key, value)| Some((key.clone(), value.0.as_i64()?)))
                .collect();
            readings.extend(reading(&kind, registered, &props));
        }
    }

    /// name of the operator the modem is registered to
    fn network(&self, modem: &Path) -> Option<String> {
        let proxy = self.bus.with_proxy(SERVICE, modem, TIMEOUT);
        let (props,): (PropMap,) =
            proxy.method_call("org.ofono.NetworkRegistration", "GetProperties", ()).ok()?;
        prop_cast::<String>(&props, "Name").cloned().filter(|name| !name.is_empty())
    }

    /// address of the phone on its active mobile data connection
    fn address(&self, modem: &Path) -> Option<String> {
        let proxy = self.bus.with_proxy(SERVICE, modem, TIMEOUT);
        let (contexts,): (Vec<(Path, PropMap)>,) =
            proxy.method_call("org.ofono.ConnectionManager", "GetContexts", ()).ok()?;
        for (_, props) in &contexts {
            if prop_cast::<bool>(props, "Active") != Some(&true) {
                continue;
            }
            if prop_cast::<String>(props, "Type").map(String::as_str) != Some("internet") {
                continue;
            }
            for settings in ["Settings", "IPv6.Settings"] {
                let found = props.get(settings).and_then(|settings| entry(&settings.0, "Address"));
                if found.is_some() {
                    return found;
                }
            }
        }
        None
    }
}

/// text under `key` in a dictionary whose type is only known when it is read
pub(super) fn entry(dict: &dyn RefArg, key: &str) -> Option<String> {
    let mut items = dict.as_iter()?;
    while let Some(name) = items.next() {
        let value = items.next()?;
        if name.as_str() == Some(key) {
            return value.as_str().map(str::to_owned).filter(|text| !text.is_empty());
        }
    }
    None
}

impl Source for OfonoSource {
    fn poll(&mut self, time: f64, _thorough: bool) -> Result<Snapshot, String> {
        let proxy = self.bus.with_proxy(SERVICE, "/", TIMEOUT);
        let (modems,): (Vec<(Path, PropMap)>,) = proxy
            .method_call("org.ofono.Manager", "GetModems", ())
            .map_err(|error| format!("oFono does not answer: {error}"))?;
        let mut snapshot = Snapshot { time, ..Snapshot::default() };
        for (modem, props) in &modems {
            // the modem path is not fixed: the SIM in use can be on any of them
            let has = |interface: &str| {
                prop_cast::<Vec<String>>(props, "Interfaces")
                    .map_or(false, |interfaces| interfaces.iter().any(|name| name == interface))
            };
            if has("org.nemomobile.ofono.CellInfo") {
                // (cells are estimated modem by modem: each has its own antenna and operator)
                let first = snapshot.readings.len();
                self.cells(modem, &mut snapshot.readings);
                estimate(&mut snapshot.readings[first..]);
            }
            if snapshot.network.is_none() && has("org.ofono.NetworkRegistration") {
                snapshot.network = self.network(modem);
            }
            if snapshot.address.is_none() && has("org.ofono.ConnectionManager") {
                snapshot.address = self.address(modem);
            }
        }
        snapshot.latency = self.latency.get(snapshot.address.as_deref(), time);
        Ok(snapshot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn props(items: &[(&str, i64)]) -> BTreeMap<String, i64> {
        items.iter().map(|(key, value)| ((*key).to_owned(), *value)).collect()
    }

    fn value<'a>(reading: &'a Reading, key: &str) -> Option<&'a str> {
        reading.values.iter().find(|(name, _)| name == key).map(|(_, text)| text.as_str())
    }

    /// the serving cell read on a Jolla C2 on 2026-12-09
    #[test]
    fn serving_lte_cell() {
        let cell = reading(
            "lte",
            true,
            &props(&[
                ("mcc", 208), ("mnc", 20), ("ci", 132422406), ("pci", 106), ("tac", 30127),
                ("earfcn", 6200), ("signalStrength", 31), ("rsrp", 97), ("rsrq", 12), ("rssnr", 0),
            ]),
        )
        .unwrap();
        assert_eq!(cell.key, ApKey { tech: Tech::Lte, channel: 6200, code: 106 });
        assert!(cell.connected);
        assert_eq!(cell.strength, Some(-97.0));
        assert!((cell.quality.unwrap() - 13.0 / 22.0).abs() < 1e-9);
        assert_eq!(cell.label, "PCI 106");
        assert_eq!(cell.name.as_deref(), Some("517275-6"));
        assert_eq!(value(&cell, "rsrp"), Some("-97 dBm"));
        assert_eq!(value(&cell, "rsrq"), Some("-12 dB"));
        assert_eq!(value(&cell, "earfcn"), Some("6200 (band 20, 796 MHz)"));
        assert_eq!(value(&cell, "ci"), Some("132422406 (station 517275, sector 6)"));
        assert_eq!(value(&cell, "timingAdvance"), None);
    }

    /// a neighbour read on the same phone: no identity beyond its code and channel
    #[test]
    fn neighbour_lte_cell() {
        let cell = reading(
            "lte",
            false,
            &props(&[("pci", 66), ("earfcn", 6200), ("signalStrength", 31), ("rsrp", 78), ("rsrq", 16), ("rssnr", 0)]),
        )
        .unwrap();
        assert_eq!(cell.key, ApKey { tech: Tech::Lte, channel: 6200, code: 66 });
        assert!(!cell.connected);
        assert_eq!(cell.strength, Some(-78.0));
        assert_eq!(cell.name, None);
        assert_eq!(cell.label, "PCI 66");
    }

    #[test]
    fn quality_is_bounded() {
        let quality = |rsrq| reading("lte", false, &props(&[("rsrq", rsrq)])).unwrap().quality.unwrap();
        assert_eq!(quality(3), 1.0);
        assert_eq!(quality(1), 1.0);
        assert_eq!(quality(25), 0.0);
        assert_eq!(quality(30), 0.0);
    }

    #[test]
    fn older_generations() {
        let cell = reading(
            "wcdma",
            true,
            &props(&[("lac", 1200), ("cid", 70000 + 65536), ("psc", 301), ("uarfcn", 10787), ("signalStrength", 14), ("bitErrorRate", 99)]),
        )
        .unwrap();
        assert_eq!(cell.key, ApKey { tech: Tech::Umts, channel: 10787, code: 301 });
        assert_eq!(cell.strength, Some(-85.0));
        assert_eq!(cell.quality, None);
        assert_eq!(cell.label, "PSC 301");

        let cell = reading("gsm", false, &props(&[("arfcn", 77), ("bsic", 12), ("signalStrength", 99), ("bitErrorRate", 0)])).unwrap();
        assert_eq!(cell.key.tech, Tech::Gsm);
        assert_eq!(cell.strength, None);
        assert_eq!(cell.quality, Some(1.0));
    }

    #[test]
    fn unknown_type_is_left_out() {
        assert_eq!(reading("unknown", false, &props(&[])), None);
    }

    #[test]
    fn every_reported_metric_is_described() {
        for key in ["type", "registered", "strength", "mcc", "mnc", "ci", "pci", "tac", "earfcn", "signalStrength", "rsrp", "rsrq", "rssnr", "cqi", "timingAdvance", "lac", "cid", "psc", "uarfcn", "bitErrorRate", "arfcn", "bsic"] {
            let (label, description) = describe(key);
            assert!(!label.is_empty(), "{key}");
            assert!(!description.is_empty(), "{key}");
        }
    }

    #[test]
    fn channels_have_a_frequency() {
        let close = |found: Option<f64>, expected: f64| (found.unwrap() - expected).abs() < 1e-6;
        // band 20 as on the C2, band 3, band 7
        assert!(close(frequency(Tech::Lte, 6200), 796.0));
        assert!(close(frequency(Tech::Lte, 1300), 1815.0));
        assert!(close(frequency(Tech::Lte, 3350), 2680.0));
        assert_eq!(frequency(Tech::Lte, 70000), None);
        assert!(close(frequency(Tech::Umts, 10787), 2157.4));
        assert!(close(frequency(Tech::Umts, 3011), 942.2));
        assert!(close(frequency(Tech::Gsm, 62), 947.4));
        assert!(close(frequency(Tech::Gsm, 1000), 930.2));
        assert!(close(frequency(Tech::Gsm, 700), 1842.8));
        assert!(close(frequency(Tech::Nr, 636_666), 3549.99));
        assert!(close(frequency(Tech::Nr, 156_510), 782.55));
        assert_eq!(frequency(Tech::Wifi5, 36), None);
    }

    /// the two 3G cells captured on the C2 on 2026-12-15
    #[test]
    fn wcdma_cells_of_the_c2() {
        let serving = reading(
            "wcdma",
            true,
            &props(&[("mcc", 208), ("mnc", 20), ("lac", 20091), ("cid", 98913988), ("psc", 97), ("uarfcn", 2950), ("signalStrength", 138), ("bitErrorRate", 255)]),
        )
        .unwrap();
        assert_eq!(serving.key, ApKey { tech: Tech::Umts, channel: 2950, code: 97 });
        assert!(serving.connected);
        // a level above 100 is a code power
        assert_eq!(serving.strength, Some(-78.0));
        // the modem does not know the error rate: none before the estimate
        assert_eq!(serving.quality, None);
        // band 8
        assert_eq!(serving.frequency, Some(930.0));

        let neighbour = reading("wcdma", false, &props(&[("psc", 285), ("uarfcn", 2950), ("signalStrength", 14)])).unwrap();
        assert_eq!(neighbour.strength, Some(-85.0));
        assert_eq!(neighbour.quality, None);
        assert_eq!(neighbour.label, "PSC 285");
    }

    #[test]
    fn unknown_levels_give_no_strength() {
        assert_eq!(level_dbm(99), None);
        assert_eq!(level_dbm(255), None);
        assert_eq!(level_dbm(i32::MAX as i64), None);
        assert_eq!(level_dbm(0), Some(-113.0));
        assert_eq!(level_dbm(191), Some(-25.0));
        // past the end of the range: converted the same way, charts clamp
        assert_eq!(level_dbm(40), Some(-33.0));
        assert_eq!(level_dbm(200), Some(-16.0));
        assert_eq!(super::super::Network::Cell.strength_fraction(-16.0), 1.0);
        // already dBm
        assert_eq!(level_dbm(-78), Some(-78.0));
    }

    #[test]
    fn cells_without_quality_get_an_estimate() {
        let wcdma = |psc: i64, level: i64, uarfcn: i64| {
            reading("wcdma", false, &props(&[("psc", psc), ("uarfcn", uarfcn), ("signalStrength", level)])).unwrap()
        };
        // -78 and -85 dBm on one channel, -85 dBm alone on another
        let mut cells = vec![wcdma(97, 138, 2950), wcdma(285, 14, 2950), wcdma(3, 14, 10787)];
        let mut measured = reading("wcdma", false, &props(&[("psc", 4), ("uarfcn", 2950), ("signalStrength", 131), ("bitErrorRate", 7)])).unwrap();
        measured.strength = None;
        cells.push(measured);
        cells.push(reading("lte", false, &props(&[("pci", 5), ("earfcn", 6200), ("rsrp", 90)])).unwrap());
        estimate(&mut cells);
        let value = |cell: &Reading| cell.values.iter().find(|(key, _)| key == "estimate").map(|(_, text)| text.clone());
        // the strongest takes most of the channel, the other is 7 dB under it
        assert_eq!(value(&cells[0]).as_deref(), Some("-1 dB"));
        assert_eq!(value(&cells[1]).as_deref(), Some("-8 dB"));
        assert!(cells[0].quality.unwrap() > cells[1].quality.unwrap());
        assert!((cells[1].quality.unwrap() - (25.0 - 7.8) / 22.0).abs() < 0.01);
        // alone: nothing but noise under it
        assert_eq!(value(&cells[2]).as_deref(), Some("-0 dB"));
        assert_eq!(cells[2].quality, Some(1.0));
        // a measured quality is kept, and 4G is left alone
        assert_eq!(cells[3].quality, Some(0.0));
        assert_eq!(value(&cells[3]), None);
        assert_eq!(cells[4].quality, None);
    }
}

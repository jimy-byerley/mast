//! made up cells, to try the app where there is no modem (the SDK emulator).
//! only used when the `MAST_FAKE` environment variable is set

use std::collections::BTreeMap;

use super::cell::reading;
use super::{Snapshot, Source};

pub struct FakeSource;

/// a slow wave between -1 and 1
fn wave(time: f64, period: f64, phase: f64) -> f64 {
    (time / period * std::f64::consts::TAU + phase).sin()
}

impl Source for FakeSource {
    fn poll(&mut self, time: f64) -> Result<Snapshot, String> {
        let lte = |pci: i64, ci: Option<i64>, registered: bool, rsrp: f64, rsrq: f64| {
            let mut props = BTreeMap::new();
            let mut set = |key: &str, value: i64| props.insert(key.to_owned(), value);
            set("pci", pci);
            set("earfcn", 6200);
            set("signalStrength", 31);
            set("rsrp", (-rsrp).round() as i64);
            set("rsrq", (-rsrq).round() as i64);
            set("rssnr", 0);
            if let Some(ci) = ci.filter(|_| registered) {
                set("mcc", 208);
                set("mnc", 20);
                set("tac", 30127);
                set("ci", ci);
            }
            reading("lte", registered, &props)
        };
        // the phone goes back and forth between two cells
        let first = (time / 420.0).rem_euclid(1.0) < 0.6;
        let mut readings = Vec::new();
        readings.extend(lte(169, Some(136296199), first, -84.0 + 6.0 * wave(time, 300.0, 0.0), -13.0 + 5.0 * wave(time, 170.0, 1.0)));
        readings.extend(lte(66, Some(132422406), !first, -88.0 + 9.0 * wave(time, 420.0, 2.0), -11.0 + 4.0 * wave(time, 230.0, 0.5)));
        // a weak neighbour that comes and goes
        if wave(time, 500.0, 0.3) > -0.2 {
            readings.extend(lte(238, None, false, -106.0 + 5.0 * wave(time, 140.0, 4.0), -18.0 + 2.0 * wave(time, 90.0, 0.0)));
        }
        let mut props = BTreeMap::new();
        props.insert("uarfcn".to_owned(), 10787);
        props.insert("psc".to_owned(), 301);
        props.insert("signalStrength".to_owned(), (12.0 + 4.0 * wave(time, 260.0, 1.5)).round() as i64);
        props.insert("bitErrorRate".to_owned(), (3.0 + 3.0 * wave(time, 200.0, 0.0)).round() as i64);
        readings.extend(reading("wcdma", false, &props));

        Ok(Snapshot {
            time,
            readings,
            address: Some(format!("10.64.{}.17", (time / 900.0) as i64 % 250)),
            network: Some("Fake Telecom".to_owned()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_cell_is_connected_at_any_time() {
        let mut source = FakeSource;
        for step in 0..400 {
            let snapshot = source.poll(step as f64 * 5.0).unwrap();
            assert_eq!(snapshot.readings.iter().filter(|reading| reading.connected).count(), 1);
            assert!(snapshot.readings.len() >= 3);
        }
    }
}

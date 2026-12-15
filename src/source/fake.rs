//! made up cells and wifi access points, to try the app where there is no modem and no wifi
//! (the SDK emulator).
//! only used when the `MAST_FAKE` environment variable is set. `MAST_FAKE=crowd` adds a dozen of
//! access points

use std::collections::BTreeMap;

use super::cell::reading;
use super::wifi::{self, Service};
use super::{Snapshot, Source};

pub struct FakeSource;
pub struct FakeWifi;

/// a slow wave between -1 and 1
fn wave(time: f64, period: f64, phase: f64) -> f64 {
    (time / period * std::f64::consts::TAU + phase).sin()
}

impl Source for FakeSource {
    fn poll(&mut self, time: f64, _thorough: bool) -> Result<Snapshot, String> {
        let lte = |pci: i64, earfcn: i64, ci: Option<i64>, registered: bool, rsrp: f64, rsrq: f64| {
            let mut props = BTreeMap::new();
            let mut set = |key: &str, value: i64| props.insert(key.to_owned(), value);
            set("pci", pci);
            set("earfcn", earfcn);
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
        readings.extend(lte(169, 6200, Some(136296199), first, -84.0 + 6.0 * wave(time, 300.0, 0.0), -13.0 + 5.0 * wave(time, 170.0, 1.0)));
        readings.extend(lte(66, 6200, Some(132422406), !first, -88.0 + 9.0 * wave(time, 420.0, 2.0), -11.0 + 4.0 * wave(time, 230.0, 0.5)));
        // a weak neighbour that comes and goes
        if wave(time, 500.0, 0.3) > -0.2 {
            readings.extend(lte(238, 1300, None, false, -106.0 + 5.0 * wave(time, 140.0, 4.0), -18.0 + 2.0 * wave(time, 90.0, 0.0)));
        }
        let mut props = BTreeMap::new();
        props.insert("uarfcn".to_owned(), 10787);
        props.insert("psc".to_owned(), 301);
        props.insert("signalStrength".to_owned(), (12.0 + 4.0 * wave(time, 260.0, 1.5)).round() as i64);
        // as on the C2: no error rate, the quality is estimated
        props.insert("bitErrorRate".to_owned(), 255);
        readings.extend(reading("wcdma", false, &props));
        super::cell::estimate(&mut readings);

        Ok(Snapshot {
            time,
            readings,
            address: Some(format!("10.64.{}.17", (time / 900.0) as i64 % 250)),
            network: Some("Fake Telecom".to_owned()),
            latency: Some(48.0 + 20.0 * wave(time, 240.0, 1.0)),
        })
    }
}

impl Source for FakeWifi {
    fn poll(&mut self, time: f64, _thorough: bool) -> Result<Snapshot, String> {
        let service = |name: &str, bssid: &str, frequency: i64, dbm: f64, state: &str| Service {
            path: format!("/net/connman/service/wifi_{}", bssid.replace(':', "")),
            name: Some(name.to_owned()),
            strength: Some((dbm + 120.0).round() as i64),
            state: state.to_owned(),
            bssid: Some(bssid.to_owned()),
            frequency: Some(frequency),
            max_rate: Some(54_000_000),
            security: vec![if name == "Cafe" { "none" } else { "psk" }.to_owned()],
            hidden: name.is_empty(),
            address: Some("192.168.1.23".to_owned()).filter(|_| state == "online"),
            ..Service::default()
        };
        // the phone moves between the two bands of the same box
        let fast = (time / 1500.0).rem_euclid(1.0) < 0.55;
        let used = |yes: bool| if yes { "online" } else { "idle" };
        let mut services = vec![
            service("Maison-5G", "a4:2b:b0:10:20:31", 5180, -62.0 + 8.0 * wave(time, 1100.0, 0.0), used(fast)),
            service("Maison", "a4:2b:b0:10:20:30", 2437, -51.0 + 5.0 * wave(time, 900.0, 1.0), used(!fast)),
            service("Livebox-7C40", "58:2f:f7:3a:7c:40", 2437, -68.0 + 7.0 * wave(time, 700.0, 2.0), "idle"),
            service("Cafe", "00:1d:aa:5e:01:10", 2462, -79.0 + 4.0 * wave(time, 800.0, 0.5), "idle"),
            service("Bbox-4F1A", "c8:91:f9:4f:1a:02", 5500, -81.0 + 5.0 * wave(time, 1300.0, 3.0), "idle"),
        ];
        // a hidden one that comes and goes
        if wave(time, 1700.0, 0.3) > -0.3 {
            services.push(service("", "a4:2b:b0:01:9c:e1", 5180, -74.0 + 6.0 * wave(time, 600.0, 4.0), "idle"));
        }
        // a building full of boxes, to see how the charts take many
        if std::env::var_os("MAST_FAKE").is_some_and(|value| value == "crowd") {
            let channels = [2412, 2412, 2437, 2462, 2462, 2422, 5180, 5220, 5260, 5500, 5540, 5745];
            for (index, frequency) in channels.into_iter().enumerate() {
                let phase = index as f64;
                services.push(service(
                    &format!("Freebox-{:04X}", 0x3a51 * (index + 7) & 0xffff),
                    &format!("f4:ca:e5:00:10:{index:02x}"),
                    frequency,
                    -66.0 - 2.0 * phase + 5.0 * wave(time, 500.0 + 90.0 * phase, phase),
                    "idle",
                ));
            }
        }
        Ok(Snapshot {
            time,
            readings: wifi::readings(&services),
            address: Some("192.168.1.23".to_owned()),
            network: None,
            latency: Some(14.0 + 5.0 * wave(time, 400.0, 2.0)),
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
            let snapshot = source.poll(step as f64 * 5.0, false).unwrap();
            assert_eq!(snapshot.readings.iter().filter(|reading| reading.connected).count(), 1);
            assert!(snapshot.readings.len() >= 3);
        }
    }

    #[test]
    fn one_access_point_is_connected_at_any_time() {
        let mut source = FakeWifi;
        for step in 0..200 {
            let snapshot = source.poll(step as f64 * 60.0, false).unwrap();
            assert_eq!(snapshot.readings.iter().filter(|reading| reading.connected).count(), 1);
            assert!(snapshot.readings.len() >= 5);
        }
    }
}

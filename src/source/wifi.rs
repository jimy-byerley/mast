//! wifi access points, from ConnMan (net.connman.Manager, net.connman.Technology) and
//! `/proc/net/wireless` for the link in use.
//!
//! ConnMan has one service per network (name and security) and gives for it the access point
//! it would use, so of several access points of a same network only one shows at a time

use std::collections::HashSet;
use std::time::Duration;

use dbus::arg::{prop_cast, PropMap};
use dbus::blocking::Connection;
use dbus::Path;

use super::cell::entry;
use super::latency::Latency;
use super::{ApKey, Reading, Snapshot, Source, Tech};

const SERVICE: &str = "net.connman";
const TIMEOUT: Duration = Duration::from_secs(3);
/// a scan goes through every channel
const SCAN_TIMEOUT: Duration = Duration::from_secs(30);
/// ConnMan gives strength as dBm + 120, between 0 and 100
const STRENGTH_OFFSET: f64 = -120.0;
/// what an access point is compared to when nothing else is on its channel, dBm
const NOISE: f64 = -95.0;
/// margins giving the worst and the best quality, dB
const MARGIN_WORST: f64 = 5.0;
const MARGIN_BEST: f64 = 40.0;

/// a wifi service as ConnMan describes it. what it does not tell is absent
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Service {
    pub path: String,
    pub name: Option<String>,
    /// 0 to 100
    pub strength: Option<i64>,
    pub state: String,
    /// `aa:bb:cc:dd:ee:ff`
    pub bssid: Option<String>,
    /// MHz
    pub frequency: Option<i64>,
    /// bit/s
    pub max_rate: Option<i64>,
    pub security: Vec<String>,
    pub encryption: Option<String>,
    pub hidden: bool,
    /// address of the phone on it
    pub address: Option<String>,
    /// network interface it is used through
    pub interface: Option<String>,
}

impl Service {
    fn connected(&self) -> bool {
        self.state == "ready" || self.state == "online"
    }

    fn dbm(&self) -> Option<f64> {
        // (not bounded: details show what the system gave, charts clamp to their scale)
        self.strength.map(|strength| strength as f64 + STRENGTH_OFFSET)
    }
}

fn band(frequency: Option<i64>) -> Tech {
    match frequency {
        Some(frequency) if frequency >= 5925 => Tech::Wifi6,
        Some(frequency) if frequency >= 3000 => Tech::Wifi5,
        // also when the frequency is not told
        _ => Tech::Wifi24,
    }
}

/// channel number of a frequency in MHz
pub fn channel(frequency: i64) -> Option<i64> {
    match frequency {
        2484 => Some(14),
        2412..=2472 => Some((frequency - 2407) / 5),
        5160..=5885 => Some((frequency - 5000) / 5),
        5955..=7115 => Some((frequency - 5950) / 5),
        _ => None,
    }
}

/// whether two access points disturb one another: 2.4 GHz channels are 5 MHz apart and
/// about 20 MHz wide, the others do not overlap
fn overlap(a: &Service, b: &Service) -> bool {
    match (a.frequency, b.frequency) {
        (Some(first), Some(second)) if band(a.frequency) == band(b.frequency) => {
            (first - second).abs() < if band(a.frequency) == Tech::Wifi24 { 25 } else { 20 }
        }
        _ => false,
    }
}

/// what tells an access point from another: its hardware address, else the path of its service
fn code(service: &Service) -> i64 {
    let address = service.bssid.as_deref().map(|bssid| bssid.replace(':', ""));
    if let Some(address) = address.filter(|address| address.len() == 12).and_then(|address| i64::from_str_radix(&address, 16).ok()) {
        return address;
    }
    // FNV-1a, above the 48 bits of an address
    let hash = service.path.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| (hash ^ byte as u64).wrapping_mul(0x0000_0100_0000_01b3));
    ((hash >> 2) | (1 << 61)) as i64
}

/// the access points of the services that are received.
///
/// quality is an estimate: how far the access point is above the strongest other one on an
/// overlapping channel, or above the usual noise when it is alone. ConnMan gives no measure of it
pub fn readings(services: &[Service]) -> Vec<Reading> {
    let mut seen = HashSet::new();
    let mut readings = Vec::new();
    for service in services {
        let Some(strength) = service.dbm() else { continue };
        let tech = band(service.frequency);
        let key = ApKey { tech, channel: 0, code: code(service) };
        if !seen.insert(key) {
            continue;
        }
        let others = services
            .iter()
            .filter(|other| !std::ptr::eq(*other, service) && overlap(service, other))
            .filter_map(Service::dbm);
        let count = others.clone().count();
        let floor = others.fold(NOISE, f64::max);
        let margin = strength - floor;

        let name = service.name.clone().filter(|name| !name.is_empty());
        let label = name.unwrap_or_else(|| match &service.bssid {
            Some(bssid) if bssid.len() >= 5 => format!("hidden {}", &bssid[bssid.len() - 5..]),
            _ => "hidden".to_owned(),
        });
        let yes = |value: bool| if value { "yes" } else { "no" }.to_owned();
        let mut values = vec![
            ("band".to_owned(), tech.name().to_owned()),
            ("connected".to_owned(), yes(service.connected())),
            ("strength".to_owned(), format!("{strength:.0} dBm")),
            ("margin".to_owned(), format!("{margin:.0} dB")),
        ];
        let mut add = |key: &str, value: String| values.push((key.to_owned(), value));
        if let Some(frequency) = service.frequency {
            add("channel", match channel(frequency) {
                Some(channel) => format!("{channel} ({frequency} MHz)"),
                None => format!("{frequency} MHz"),
            });
            add("sharing", count.to_string());
        }
        if let Some(bssid) = &service.bssid {
            add("bssid", bssid.clone());
        }
        if !service.security.is_empty() {
            add("security", service.security.join(", "));
        }
        if let Some(encryption) = service.encryption.clone().filter(|encryption| !encryption.is_empty()) {
            add("encryption", encryption);
        }
        if let Some(rate) = service.max_rate.filter(|rate| *rate > 0) {
            add("maxRate", format!("{:.0} Mbit/s", rate as f64 / 1e6));
        }
        add("hidden", yes(service.hidden));
        add("state", service.state.clone());
        if let Some(level) = service.strength {
            add("level", level.to_string());
        }
        readings.push(Reading {
            key,
            connected: service.connected(),
            strength: Some(strength),
            quality: Some(((margin - MARGIN_WORST) / (MARGIN_BEST - MARGIN_WORST)).clamp(0.0, 1.0)),
            frequency: service.frequency.map(|frequency| frequency as f64),
            label,
            name: None,
            values,
        });
    }
    readings
}

/// quality and level (dBm) of the link of an interface, from the text of `/proc/net/wireless`
pub fn link(text: &str, interface: &str) -> Option<(f64, f64)> {
    let line = text.lines().find_map(|line| line.trim_start().strip_prefix(interface)?.strip_prefix(':'))?;
    let mut fields = line.split_whitespace().skip(1).map(|field| field.trim_end_matches('.').parse::<f64>());
    Some((fields.next()?.ok()?, fields.next()?.ok()?))
}

/// name shown for a value, and what it means
pub fn describe(key: &str) -> (&'static str, &'static str) {
    match key {
        "band" => ("Band", "Frequency band of the access point: 2.4 GHz goes further and through walls, 5 GHz and 6 GHz are faster and less crowded."),
        "connected" => ("Connected", "Whether the phone is using this access point."),
        "strength" => ("Strength", "Power received from this access point, the value giving the color on the charts. Above -50 dBm is excellent, -70 dBm is enough for most uses, under -80 dBm the connection becomes unreliable."),
        "margin" => ("Margin", "Estimated quality, the value drawn on the charts: how far this access point is above the strongest other one on an overlapping channel, or above the usual noise (-95 dBm) when it is alone. Under 10 dB the connection suffers, above 25 dB it is comfortable. The system gives no measured quality for wifi."),
        "channel" => ("Channel", "Radio channel of the access point and its frequency. In 2.4 GHz only channels 1, 6 and 11 do not overlap."),
        "sharing" => ("Others on the channel", "Number of other networks received on the same or an overlapping channel. They share the air time with this one."),
        "bssid" => ("BSSID", "Hardware address of the access point. Several access points can serve the same network name; only the one the phone would use is shown."),
        "security" => ("Security", "How the network is protected: none (open), wep (broken), psk (password), ieee8021x (enterprise login), wps."),
        "encryption" => ("Encryption", "Cipher protecting the traffic."),
        "maxRate" => ("Maximum rate", "Highest basic rate the access point announces. The real speed depends on the wifi generation and on the signal."),
        "hidden" => ("Hidden", "Whether the access point does not announce its name."),
        "state" => ("State", "State of the connection to this network: idle (not used), association and configuration (connecting), ready (connected), online (connected, internet reachable), failure."),
        "level" => ("Signal level", "Strength as the system gives it, from 0 to 100: the strength in dBm plus 120."),
        "linkQuality" => ("Link quality", "Quality of the link in use as the wifi driver rates it, usually out of 70."),
        "linkLevel" => ("Link level", "Strength of the link in use as the wifi driver measures it now."),
        _ => ("", "Value reported by the system."),
    }
}

/// the wifi networks ConnMan sees, read on the system bus
pub struct WifiSource {
    bus: Connection,
    latency: Latency,
}

impl WifiSource {
    pub fn new() -> Result<Self, String> {
        let bus = Connection::new_system().map_err(|error| format!("no system bus: {error}"))?;
        Ok(WifiSource { bus, latency: Latency::default() })
    }

    /// path of the wifi technology, when wifi is on
    fn technology(&self) -> Result<Path<'static>, String> {
        let proxy = self.bus.with_proxy(SERVICE, "/", TIMEOUT);
        let (technologies,): (Vec<(Path, PropMap)>,) = proxy
            .method_call("net.connman.Manager", "GetTechnologies", ())
            .map_err(|error| format!("ConnMan does not answer: {error}"))?;
        let (path, props) = technologies
            .into_iter()
            .find(|(_, props)| prop_cast::<String>(props, "Type").map(String::as_str) == Some("wifi"))
            .ok_or("This device has no wifi")?;
        if prop_cast::<bool>(&props, "Powered") != Some(&true) {
            return Err("Wifi is off".to_owned());
        }
        Ok(path)
    }

    fn services(&self) -> Result<Vec<Service>, String> {
        let proxy = self.bus.with_proxy(SERVICE, "/", TIMEOUT);
        let (services,): (Vec<(Path, PropMap)>,) = proxy
            .method_call("net.connman.Manager", "GetServices", ())
            .map_err(|error| format!("ConnMan does not answer: {error}"))?;
        Ok(services
            .iter()
            .filter(|(_, props)| prop_cast::<String>(props, "Type").map(String::as_str) == Some("wifi"))
            .map(|(path, props)| service(path, props))
            .collect())
    }
}

/// what is used of the properties of a ConnMan service
fn service(path: &Path, props: &PropMap) -> Service {
    let text = |key: &str| props.get(key).and_then(|value| value.0.as_str()).map(str::to_owned);
    let number = |key: &str| props.get(key).and_then(|value| value.0.as_i64());
    let inside = |dict: &str, key: &str| props.get(dict).and_then(|value| entry(&value.0, key));
    Service {
        path: path.to_string(),
        name: text("Name"),
        strength: number("Strength"),
        state: text("State").unwrap_or_default(),
        bssid: text("BSSID"),
        frequency: number("Frequency"),
        max_rate: number("MaxRate"),
        security: prop_cast::<Vec<String>>(props, "Security").cloned().unwrap_or_default(),
        encryption: text("EncryptionMode"),
        hidden: prop_cast::<bool>(props, "Hidden") == Some(&true),
        address: inside("IPv4", "Address").or_else(|| inside("IPv6", "Address")),
        interface: inside("Ethernet", "Interface"),
    }
}

impl Source for WifiSource {
    fn poll(&mut self, time: f64, thorough: bool) -> Result<Snapshot, String> {
        let technology = self.technology()?;
        if thorough {
            // answers when the scan is done. a refused scan still leaves what ConnMan saw by itself
            let scan: Result<(), dbus::Error> =
                self.bus.with_proxy(SERVICE, technology, SCAN_TIMEOUT).method_call("net.connman.Technology", "Scan", ());
            drop(scan);
        }
        let services = self.services()?;
        let mut readings = readings(&services);
        let used = services.iter().find(|service| service.connected() && service.strength.is_some());
        // the driver knows more of the link in use
        let measured = used
            .and_then(|service| service.interface.as_deref())
            .and_then(|interface| link(&std::fs::read_to_string("/proc/net/wireless").ok()?, interface));
        if let (Some((quality, level)), Some(reading)) = (measured, readings.iter_mut().find(|reading| reading.connected)) {
            reading.values.push(("linkQuality".to_owned(), format!("{quality:.0}")));
            reading.values.push(("linkLevel".to_owned(), format!("{level:.0} dBm")));
        }
        let address = used.and_then(|service| service.address.clone());
        let latency = self.latency.get(address.as_deref(), time);
        Ok(Snapshot { time, readings, address, network: None, latency })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn service(name: &str, strength: i64, frequency: i64, bssid: &str) -> Service {
        Service {
            path: format!("/net/connman/service/wifi_{name}"),
            name: Some(name.to_owned()),
            strength: Some(strength),
            state: "idle".to_owned(),
            bssid: Some(bssid.to_owned()),
            frequency: Some(frequency),
            ..Service::default()
        }
    }

    fn value<'a>(reading: &'a Reading, key: &str) -> Option<&'a str> {
        reading.values.iter().find(|(name, _)| name == key).map(|(_, text)| text.as_str())
    }

    #[test]
    fn a_service_gives_an_access_point() {
        let mut home = service("Home", 62, 5180, "a4:2b:b0:01:02:03");
        home.state = "online".to_owned();
        home.security = vec!["psk".to_owned(), "wps".to_owned()];
        home.max_rate = Some(54_000_000);
        let found = readings(&[home]);
        assert_eq!(found.len(), 1);
        let reading = &found[0];
        assert_eq!(reading.key, ApKey { tech: Tech::Wifi5, channel: 0, code: 0xa42b_b001_0203 });
        assert!(reading.connected);
        assert_eq!(reading.strength, Some(-58.0));
        assert_eq!(reading.frequency, Some(5180.0));
        assert_eq!(reading.label, "Home");
        assert_eq!(value(reading, "band"), Some("5 GHz"));
        assert_eq!(value(reading, "channel"), Some("36 (5180 MHz)"));
        assert_eq!(value(reading, "security"), Some("psk, wps"));
        assert_eq!(value(reading, "maxRate"), Some("54 Mbit/s"));
        assert_eq!(value(reading, "level"), Some("62"));
        // alone on its channel: 37 dB above the noise
        assert_eq!(value(reading, "margin"), Some("37 dB"));
        assert_eq!(value(reading, "sharing"), Some("0"));
        assert!((reading.quality.unwrap() - 32.0 / 35.0).abs() < 1e-9);
    }

    #[test]
    fn a_service_that_is_not_received_is_left_out() {
        let mut saved = service("Office", 0, 2437, "00:11:22:33:44:55");
        saved.strength = None;
        assert!(readings(&[saved]).is_empty());
    }

    #[test]
    fn quality_drops_with_a_strong_neighbour_on_an_overlapping_channel() {
        let services = [
            service("One", 60, 2437, "00:00:00:00:00:01"),
            // channel 8 overlaps channel 6, channel 11 does not
            service("Two", 50, 2447, "00:00:00:00:00:02"),
            service("Three", 70, 2462, "00:00:00:00:00:03"),
            // same number of MHz away in another band
            service("Four", 90, 5180, "00:00:00:00:00:04"),
        ];
        let found = readings(&services);
        assert_eq!(value(&found[0], "margin"), Some("10 dB"));
        assert_eq!(value(&found[0], "sharing"), Some("1"));
        // the weaker one is under its strongest neighbour, on channel 11
        assert_eq!(value(&found[1], "margin"), Some("-20 dB"));
        assert_eq!(found[1].quality, Some(0.0));
        assert_eq!(value(&found[2], "margin"), Some("20 dB"));
        assert_eq!(found[3].quality, Some(1.0));
    }

    #[test]
    fn channels() {
        assert_eq!(channel(2412), Some(1));
        assert_eq!(channel(2472), Some(13));
        assert_eq!(channel(2484), Some(14));
        assert_eq!(channel(5180), Some(36));
        assert_eq!(channel(5825), Some(165));
        assert_eq!(channel(5955), Some(1));
        assert_eq!(channel(900), None);
        assert_eq!(band(Some(2462)), Tech::Wifi24);
        assert_eq!(band(Some(5500)), Tech::Wifi5);
        assert_eq!(band(Some(6115)), Tech::Wifi6);
    }

    #[test]
    fn without_address_or_frequency_the_service_still_shows() {
        let mut bare = service("", 40, 0, "");
        bare.bssid = None;
        bare.frequency = None;
        bare.hidden = true;
        let mut other = bare.clone();
        other.path.push('2');
        let found = readings(&[bare.clone(), other, bare]);
        // the same service twice is one access point
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].label, "hidden");
        assert_eq!(found[0].key.tech, Tech::Wifi24);
        assert_ne!(found[0].key, found[1].key);
        assert!(found[0].key.code > 0xffff_ffff_ffff);
        assert_eq!(value(&found[0], "channel"), None);
        assert_eq!(value(&found[0], "margin"), Some("15 dB"));
    }

    #[test]
    fn a_hidden_access_point_is_named_by_the_end_of_its_address() {
        let found = readings(&[service("", 40, 2412, "a4:2b:b0:01:9c:e1")]);
        assert_eq!(found[0].label, "hidden 9c:e1");
    }

    #[test]
    fn the_link_is_read_from_proc() {
        let text = "Inter-| sta-|   Quality        |   Discarded packets               | Missed | WE\n \
                    face | tus | link level noise |  nwid  crypt   frag  retry   misc | beacon | 22\n \
                    wlan0: 0000   58.  -52.  -256        0      0      0      0      0        0\n";
        assert_eq!(link(text, "wlan0"), Some((58.0, -52.0)));
        assert_eq!(link(text, "wlan1"), None);
        assert_eq!(link(text, "wlan"), None);
    }
}

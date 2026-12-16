//! what a network type provides: the access points seen now and the one connected to
pub mod bluetooth;
pub mod cell;
pub mod fake;
pub mod latency;
pub mod wifi;

/// what is monitored
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Network {
    #[default]
    Cell,
    Wifi,
}

impl Network {
    pub const ALL: [Network; 2] = [Network::Cell, Network::Wifi];

    pub fn index(self) -> usize {
        self as usize
    }

    /// its name for QML
    pub fn id(self) -> &'static str {
        match self {
            Network::Cell => "cell",
            Network::Wifi => "wifi",
        }
    }

    pub fn from_id(id: &str) -> Option<Network> {
        Network::ALL.into_iter().find(|network| network.id() == id)
    }

    /// the rings of its state chart, from the centre
    pub fn rings(self) -> &'static [Tech] {
        match self {
            Network::Cell => &[Tech::Gsm, Tech::Umts, Tech::Lte, Tech::Nr],
            Network::Wifi => &[Tech::Wifi24, Tech::Wifi5, Tech::Wifi6],
        }
    }

    /// ends of its strength scale, dBm
    pub fn scale(self) -> (f64, f64) {
        match self {
            Network::Cell => (-140.0, -44.0),
            Network::Wifi => (-100.0, -30.0),
        }
    }

    /// what the ends of the quality scale (0 and 1) are in the unit shown on the charts, dB:
    /// `rsrq` for cells (2G and 3G have a bit error rate, put on the same scale), margin for wifi
    pub fn quality_scale(self) -> (f64, f64) {
        match self {
            Network::Cell => (-25.0, -3.0),
            Network::Wifi => (5.0, 40.0),
        }
    }

    /// time between two readings while the app or its cover shows, and while they do not, seconds
    pub fn intervals(self) -> (u64, u64) {
        match self {
            Network::Cell => (5, 30),
            // a reading is a scan: it costs power and disturbs the connection a little
            Network::Wifi => (60, 300),
        }
    }

    /// two snapshots further apart than this are not joined by a line, seconds
    pub fn max_step(self) -> f64 {
        match self {
            Network::Cell => 90.0,
            Network::Wifi => 400.0,
        }
    }

    /// place of a strength on its scale, 0 to 1
    pub fn strength_fraction(self, strength: f64) -> f64 {
        let (min, max) = self.scale();
        ((strength - min) / (max - min)).clamp(0.0, 1.0)
    }
}

/// generation of a cell network or band of a wifi one: a ring of the state chart
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Tech {
    Gsm,
    Umts,
    Lte,
    Nr,
    Wifi24,
    Wifi5,
    Wifi6,
}

impl Tech {
    pub fn ring(self) -> usize {
        match self {
            Tech::Gsm => 0,
            Tech::Umts => 1,
            Tech::Lte => 2,
            Tech::Nr => 3,
            Tech::Wifi24 => 0,
            Tech::Wifi5 => 1,
            Tech::Wifi6 => 2,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Tech::Gsm => "2G",
            Tech::Umts => "3G",
            Tech::Lte => "4G",
            Tech::Nr => "5G",
            Tech::Wifi24 => "2.4 GHz",
            Tech::Wifi5 => "5 GHz",
            Tech::Wifi6 => "6 GHz",
        }
    }

    pub fn from_name(name: &str) -> Option<Tech> {
        const ALL: [Tech; 7] = [Tech::Gsm, Tech::Umts, Tech::Lte, Tech::Nr, Tech::Wifi24, Tech::Wifi5, Tech::Wifi6];
        ALL.into_iter().find(|tech| tech.name() == name)
    }
}

/// what tells an access point from another over time.
///
/// for a cell: its technology, radio channel and code on that channel, the only things known
/// of a cell the phone is not attached to.
/// for a wifi access point: its band and its hardware address as `code`
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ApKey {
    pub tech: Tech,
    pub channel: i64,
    pub code: i64,
}

/// one access point at one instant
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub key: ApKey,
    /// the phone is attached to it
    pub connected: bool,
    /// dBm
    pub strength: Option<f64>,
    /// 0 (worst) to 1 (best)
    pub quality: Option<f64>,
    /// what it emits on, MHz
    pub frequency: Option<f64>,
    /// identifier always available, eg. `PCI 106`
    pub label: String,
    /// identifier from its full identity, only known for a cell the phone is or was attached to
    pub name: Option<String>,
    /// everything the system reports: key of the metric, text to show
    pub values: Vec<(String, String)>,
}

/// everything seen at one instant
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Snapshot {
    /// seconds since the unix epoch
    pub time: f64,
    pub readings: Vec<Reading>,
    /// address of the phone on the network
    pub address: Option<String>,
    /// name of the operator
    pub network: Option<String>,
    /// time to reach the internet through this network, milliseconds. infinite when nothing
    /// answers, none when the internet is not reached through this network
    pub latency: Option<f64>,
}

pub trait Source {
    /// what is seen now. `time` is put in the snapshot.
    /// `thorough` allows what costs power: a wifi scan
    fn poll(&mut self, time: f64, thorough: bool) -> Result<Snapshot, String>;
}

/// name shown for a value of a reading, and what it means
pub fn describe(network: Network, key: &str) -> (&'static str, &'static str) {
    match network {
        Network::Cell => cell::describe(key),
        Network::Wifi => wifi::describe(key),
    }
}

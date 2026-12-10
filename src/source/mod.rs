//! what a network type provides: the access points seen now and the one connected to
pub mod bluetooth;
pub mod cell;
pub mod fake;
pub mod wifi;

/// generation of a cell network, also the ring of the state chart (inside to outside)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Tech {
    Gsm,
    Umts,
    Lte,
    Nr,
}

impl Tech {
    pub fn ring(self) -> usize {
        match self {
            Tech::Gsm => 0,
            Tech::Umts => 1,
            Tech::Lte => 2,
            Tech::Nr => 3,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Tech::Gsm => "2G",
            Tech::Umts => "3G",
            Tech::Lte => "4G",
            Tech::Nr => "5G",
        }
    }
}

/// what tells an access point from another over time.
///
/// for a cell: its technology, radio channel and code on that channel, the only things known
/// of a cell the phone is not attached to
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
}

pub trait Source {
    /// what is seen now. `time` is put in the snapshot
    fn poll(&mut self, time: f64) -> Result<Snapshot, String>;
}

/// strength scale shared by the charts, dBm
pub const STRENGTH_MIN: f64 = -140.0;
pub const STRENGTH_MAX: f64 = -44.0;

/// place of a strength on the fixed scale, 0 to 1
pub fn strength_fraction(strength: f64) -> f64 {
    ((strength - STRENGTH_MIN) / (STRENGTH_MAX - STRENGTH_MIN)).clamp(0.0, 1.0)
}

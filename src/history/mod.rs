//! the last 2 hours of every network type, kept in memory
pub mod record;

use crate::source::{ApKey, Network, Reading, Snapshot};

/// how long readings are kept, seconds
pub const KEPT: f64 = 2.0 * 3600.0;
#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub time: f64,
    /// dBm
    pub strength: f64,
    pub quality: Option<f64>,
    /// MHz
    pub frequency: Option<f64>,
    pub connected: bool,
}

/// one access point over time
#[derive(Clone, Debug)]
pub struct Track {
    pub key: ApKey,
    /// its last reading, with the name it had when it was known
    pub last: Reading,
    pub last_time: f64,
    /// runs of consecutive snapshots it was seen in, oldest first, none empty
    pub segments: Vec<Vec<Point>>,
}

impl Track {
    /// identifier shown on the charts
    pub fn id(&self) -> &str {
        self.last.name.as_deref().unwrap_or(&self.last.label)
    }
}

#[derive(Default)]
pub struct History {
    /// what it records: gives the strength scale, the rings, and how far apart readings may be
    pub kind: Network,
    /// in the order they were first seen
    pub tracks: Vec<Track>,
    /// address of the phone in the newest snapshot
    pub address: Option<String>,
    /// when the address of the phone changed, and to what
    pub addresses: Vec<(f64, String)>,
    /// time of the previous snapshot
    previous: Option<f64>,
    pub network: Option<String>,
    /// time to reach the internet in the newest snapshot, milliseconds
    pub latency: Option<f64>,
}

impl History {
    pub fn new(kind: Network) -> History {
        History { kind, ..History::default() }
    }

    /// time of the newest snapshot
    pub fn latest(&self) -> Option<f64> {
        self.previous
    }

    /// time of the oldest point kept
    pub fn earliest(&self) -> Option<f64> {
        self.tracks
            .iter()
            .filter_map(|track| Some(track.segments.first()?.first()?.time))
            .min_by(f64::total_cmp)
    }

    pub fn track(&self, key: ApKey) -> Option<usize> {
        self.tracks.iter().position(|track| track.key == key)
    }

    /// whether the track was in the newest snapshot
    pub fn current(&self, track: &Track) -> bool {
        self.previous == Some(track.last_time)
    }

    /// the access point the phone is attached to in the newest snapshot
    pub fn connected(&self) -> Option<usize> {
        self.tracks.iter().position(|track| self.current(track) && track.last.connected)
    }

    pub fn push(&mut self, snapshot: Snapshot) {
        let time = snapshot.time;
        // a line only goes on from the snapshot right before, when that one is not too old
        let joined = self.previous.filter(|previous| time - previous <= self.kind.max_step() && time > *previous);
        for mut reading in snapshot.readings {
            let index = match self.track(reading.key) {
                Some(index) => index,
                None => {
                    self.tracks.push(Track { key: reading.key, last: reading.clone(), last_time: time, segments: Vec::new() });
                    self.tracks.len() - 1
                }
            };
            let track = &mut self.tracks[index];
            // the full identity is only given while attached: it is kept afterwards
            if reading.name.is_none() {
                reading.name = track.last.name.take();
            }
            if let Some(strength) = reading.strength {
                let point = Point { time, strength, quality: reading.quality, frequency: reading.frequency, connected: reading.connected };
                let goes_on = track
                    .segments
                    .last()
                    .and_then(|segment| segment.last())
                    .map_or(false, |last| Some(last.time) == joined);
                match track.segments.last_mut() {
                    Some(segment) if goes_on => segment.push(point),
                    _ => track.segments.push(vec![point]),
                }
            }
            track.last = reading;
            track.last_time = time;
        }
        if let Some(address) = &snapshot.address {
            if self.addresses.last().map_or(true, |(_, last)| last != address) {
                self.addresses.push((time, address.clone()));
            }
        }
        self.address = snapshot.address;
        self.latency = snapshot.latency;
        if snapshot.network.is_some() {
            self.network = snapshot.network;
        }
        self.previous = Some(time);
        self.forget(time - KEPT);
    }

    /// drop what is older than `limit`
    fn forget(&mut self, limit: f64) {
        for track in &mut self.tracks {
            for segment in &mut track.segments {
                segment.retain(|point| point.time >= limit);
            }
            track.segments.retain(|segment| !segment.is_empty());
        }
        self.tracks.retain(|track| track.last_time >= limit);
        // the address in use at the limit is kept
        while self.addresses.len() > 1 && self.addresses[1].0 <= limit {
            self.addresses.remove(0);
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::source::Tech;

    pub fn cell(code: i64, connected: bool, strength: f64) -> Reading {
        Reading {
            key: ApKey { tech: Tech::Lte, channel: 6200, code },
            connected,
            strength: Some(strength),
            quality: Some(0.5),
            frequency: Some(806.0),
            label: format!("PCI {code}"),
            name: connected.then(|| format!("cell{code}")),
            values: Vec::new(),
        }
    }

    pub fn snapshot(time: f64, readings: Vec<Reading>) -> Snapshot {
        Snapshot { time, readings, ..Snapshot::default() }
    }

    #[test]
    fn a_cell_seen_without_break_is_one_segment() {
        let mut history = History::default();
        for step in 0..4 {
            history.push(snapshot(step as f64 * 5.0, vec![cell(1, true, -90.0)]));
        }
        assert_eq!(history.tracks.len(), 1);
        assert_eq!(history.tracks[0].segments.len(), 1);
        assert_eq!(history.tracks[0].segments[0].len(), 4);
        assert_eq!(history.latest(), Some(15.0));
        assert_eq!(history.earliest(), Some(0.0));
    }

    #[test]
    fn a_cell_that_disappears_starts_a_new_segment() {
        let mut history = History::default();
        history.push(snapshot(0.0, vec![cell(1, true, -90.0), cell(2, false, -100.0)]));
        history.push(snapshot(5.0, vec![cell(1, true, -90.0)]));
        history.push(snapshot(10.0, vec![cell(1, true, -90.0), cell(2, false, -101.0)]));
        let second = &history.tracks[1];
        assert_eq!(second.segments.len(), 2);
        assert_eq!(history.tracks[0].segments.len(), 1);
        assert!(history.current(second));
    }

    #[test]
    fn a_long_pause_breaks_every_line() {
        let mut history = History::default();
        history.push(snapshot(0.0, vec![cell(1, true, -90.0)]));
        history.push(snapshot(5.0, vec![cell(1, true, -90.0)]));
        history.push(snapshot(5.0 + 90.0 + 1.0, vec![cell(1, true, -90.0)]));
        assert_eq!(history.tracks[0].segments.len(), 2);
    }

    #[test]
    fn the_name_learned_while_connected_is_kept() {
        let mut history = History::default();
        history.push(snapshot(0.0, vec![cell(1, false, -90.0)]));
        assert_eq!(history.tracks[0].id(), "PCI 1");
        history.push(snapshot(5.0, vec![cell(1, true, -90.0)]));
        assert_eq!(history.tracks[0].id(), "cell1");
        assert_eq!(history.connected(), Some(0));
        history.push(snapshot(10.0, vec![cell(1, false, -90.0)]));
        assert_eq!(history.tracks[0].id(), "cell1");
        assert_eq!(history.connected(), None);
        // the line is not cut by the change
        assert_eq!(history.tracks[0].segments.len(), 1);
    }

    #[test]
    fn a_cell_without_strength_has_no_point() {
        let mut history = History::default();
        let mut silent = cell(1, true, 0.0);
        silent.strength = None;
        history.push(snapshot(0.0, vec![silent]));
        assert_eq!(history.tracks.len(), 1);
        assert!(history.tracks[0].segments.is_empty());
        assert_eq!(history.earliest(), None);
    }

    #[test]
    fn only_two_hours_are_kept() {
        let mut history = History::default();
        history.push(snapshot(0.0, vec![cell(1, true, -90.0), cell(2, false, -100.0)]));
        let mut time = 0.0;
        while time < KEPT + 100.0 {
            time += 60.0;
            history.push(snapshot(time, vec![cell(1, true, -90.0)]));
        }
        // the second cell was last seen more than two hours ago
        assert_eq!(history.tracks.len(), 1);
        assert!(history.earliest().unwrap() >= time - KEPT);
        assert_eq!(history.tracks[0].segments.len(), 1);
    }

    #[test]
    fn address_changes_are_recorded_once() {
        let mut history = History::default();
        for (step, address) in ["10.0.0.1", "10.0.0.1", "10.0.0.2", "10.0.0.2"].iter().enumerate() {
            let mut now = snapshot(step as f64 * 5.0, vec![cell(1, true, -90.0)]);
            now.address = Some((*address).to_owned());
            history.push(now);
        }
        assert_eq!(history.address.as_deref(), Some("10.0.0.2"));
        history.push(snapshot(20.0, vec![cell(1, true, -90.0)]));
        assert_eq!(history.address, None);
        assert_eq!(history.addresses, vec![(0.0, "10.0.0.1".to_owned()), (10.0, "10.0.0.2".to_owned())]);
    }
}

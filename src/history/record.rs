//! named recordings: saving the history to a file, listing and opening them.
//!
//! a recording is one JSON file holding every network type, `<name>.json` in `~/Documents/Mast`
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use super::{History, Point, Track};
use crate::source::{ApKey, Network, Reading, Tech};

/// what the `format` of a file must be
const FORMAT: &str = "mast";
/// version of the layout written. a file of a later one is not opened
const VERSION: u32 = 1;
const EXTENSION: &str = "json";
/// longest name of a recording, characters
const NAME_MAX: usize = 80;

/// time, strength (dBm), quality (0 to 1), frequency (MHz), attached (0 or 1)
type FilePoint = (f64, f64, Option<f64>, Option<f64>, u8);

#[derive(Serialize, Deserialize)]
struct File {
    format: String,
    version: u32,
    /// version of the app that wrote it
    #[serde(default)]
    app: String,
    /// when it was saved, seconds since the unix epoch
    #[serde(default)]
    saved: f64,
    /// by `Network::id`
    networks: BTreeMap<String, FileNetwork>,
}

#[derive(Serialize, Deserialize, Default)]
struct FileNetwork {
    /// time of the newest reading
    #[serde(default)]
    latest: Option<f64>,
    /// name of the operator
    #[serde(default)]
    network: Option<String>,
    /// address of the phone at the newest reading
    #[serde(default)]
    address: Option<String>,
    /// when the address of the phone changed, and to what
    #[serde(default)]
    addresses: Vec<(f64, String)>,
    #[serde(default)]
    tracks: Vec<FileTrack>,
}

/// one access point: what tells it from the others, its last reading, its points
#[derive(Serialize, Deserialize)]
struct FileTrack {
    /// `Tech::name`
    tech: String,
    channel: i64,
    code: i64,
    label: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    connected: bool,
    last_time: f64,
    #[serde(default)]
    strength: Option<f64>,
    #[serde(default)]
    quality: Option<f64>,
    #[serde(default)]
    frequency: Option<f64>,
    #[serde(default)]
    values: Vec<(String, String)>,
    #[serde(default)]
    segments: Vec<Vec<FilePoint>>,
}

/// times are written to the millisecond
fn stamp(time: f64) -> f64 {
    (time * 1000.0).round() / 1000.0
}

/// JSON has no infinite number nor NaN
fn finite(value: Option<f64>) -> Option<f64> {
    value.filter(|value| value.is_finite())
}

fn to_file(history: &History) -> FileNetwork {
    let tracks = history
        .tracks
        .iter()
        .map(|track| FileTrack {
            tech: track.key.tech.name().to_owned(),
            channel: track.key.channel,
            code: track.key.code,
            label: track.last.label.clone(),
            name: track.last.name.clone(),
            connected: track.last.connected,
            last_time: stamp(track.last_time),
            strength: finite(track.last.strength),
            quality: finite(track.last.quality),
            frequency: finite(track.last.frequency),
            values: track.last.values.clone(),
            segments: track
                .segments
                .iter()
                .map(|segment| {
                    segment
                        .iter()
                        .filter(|point| point.strength.is_finite() && point.time.is_finite())
                        .map(|point| (stamp(point.time), point.strength, finite(point.quality), finite(point.frequency), point.connected as u8))
                        .collect()
                })
                .collect(),
        })
        .collect();
    FileNetwork {
        latest: history.previous.map(stamp),
        network: history.network.clone(),
        address: history.address.clone(),
        addresses: history.addresses.iter().map(|(time, address)| (stamp(*time), address.clone())).collect(),
        tracks,
    }
}

fn from_file(kind: Network, file: FileNetwork) -> Result<History, String> {
    let mut history = History::new(kind);
    for track in file.tracks {
        let tech = Tech::from_name(&track.tech).ok_or_else(|| format!("it has a network of an unknown kind: {}", track.tech))?;
        let key = ApKey { tech, channel: track.channel, code: track.code };
        let segments: Vec<Vec<Point>> = track
            .segments
            .into_iter()
            .map(|segment| {
                segment
                    .into_iter()
                    .map(|(time, strength, quality, frequency, connected)| Point { time, strength, quality, frequency, connected: connected != 0 })
                    .collect::<Vec<Point>>()
            })
            .filter(|segment| !segment.is_empty())
            .collect();
        history.tracks.push(Track {
            key,
            last: Reading {
                key,
                connected: track.connected,
                strength: track.strength,
                quality: track.quality,
                frequency: track.frequency,
                label: track.label,
                name: track.name,
                values: track.values,
            },
            last_time: track.last_time,
            segments,
        });
    }
    history.previous = file.latest;
    history.network = file.network;
    history.address = file.address;
    history.addresses = file.addresses;
    Ok(history)
}

/// a recording that was opened
pub struct Record {
    pub name: String,
    /// when it was saved, seconds since the unix epoch
    pub saved: f64,
    /// one per network, in the order of `Network::ALL`
    pub histories: [History; 2],
}

/// a recording in the folder
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    /// when the file was last written, seconds since the unix epoch
    pub modified: f64,
    /// bytes
    pub size: u64,
}

/// where recordings are kept
pub fn folder() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    home.join("Documents").join("Mast")
}

/// whether a recording can have this name: it is the name of its file
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name == name.trim()
        && name.chars().count() <= NAME_MAX
        && !name.starts_with('.')
        && !name.chars().any(|letter| letter == '/' || letter == '\0' || letter.is_control())
}

fn path(folder: &Path, name: &str) -> Result<PathBuf, String> {
    if valid_name(name) {
        Ok(folder.join(format!("{name}.{EXTENSION}")))
    } else {
        Err("This name cannot be used for a file".to_owned())
    }
}

pub fn exists(folder: &Path, name: &str) -> bool {
    path(folder, name).map_or(false, |path| path.exists())
}

/// write the histories as the recording `name`, replacing the one that has this name.
/// `time` is now
pub fn save(folder: &Path, name: &str, histories: &[History; 2], time: f64) -> Result<(), String> {
    let path = path(folder, name)?;
    let file = File {
        format: FORMAT.to_owned(),
        version: VERSION,
        app: env!("CARGO_PKG_VERSION").to_owned(),
        saved: stamp(time),
        networks: histories.iter().map(|history| (history.kind.id().to_owned(), to_file(history))).collect(),
    };
    let text = serde_json::to_string(&file).map_err(|error| format!("Not saved: {error}"))?;
    fs::create_dir_all(folder).map_err(|error| format!("Not saved: {}: {error}", folder.display()))?;
    // (a save that fails must not leave half a recording, nor break the one it replaces)
    let part = path.with_extension(format!("{EXTENSION}.part"));
    let written = fs::write(&part, text).and_then(|()| fs::rename(&part, &path));
    written.map_err(|error| {
        let _ = fs::remove_file(&part);
        format!("Not saved: {error}")
    })
}

/// read what a recording file holds
pub fn parse(name: &str, text: &str) -> Result<Record, String> {
    let file: File = serde_json::from_str(text).map_err(|error| format!("{name} is not a recording of Mast: {error}"))?;
    if file.format != FORMAT {
        return Err(format!("{name} is not a recording of Mast"));
    }
    if file.version > VERSION {
        return Err(format!("{name} was saved by a newer version of Mast ({})", file.app));
    }
    let mut networks = file.networks;
    let mut histories = Network::ALL.map(History::new);
    for kind in Network::ALL {
        if let Some(network) = networks.remove(kind.id()) {
            histories[kind.index()] = from_file(kind, network).map_err(|error| format!("{name} cannot be opened: {error}"))?;
        }
    }
    Ok(Record { name: name.to_owned(), saved: file.saved, histories })
}

pub fn load(folder: &Path, name: &str) -> Result<Record, String> {
    let text = fs::read_to_string(path(folder, name)?).map_err(|error| format!("{name} cannot be opened: {error}"))?;
    parse(name, &text)
}

/// the recordings of the folder, the newest first
pub fn list(folder: &Path) -> Vec<Entry> {
    let Ok(files) = fs::read_dir(folder) else { return Vec::new() };
    let mut entries: Vec<Entry> = files
        .filter_map(|file| {
            let file = file.ok()?;
            let path = file.path();
            if path.extension()?.to_str()? != EXTENSION {
                return None;
            }
            let name = path.file_stem()?.to_str()?.to_owned();
            let about = file.metadata().ok()?;
            if !about.is_file() || !valid_name(&name) {
                return None;
            }
            let modified = about.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs_f64();
            Some(Entry { name, modified, size: about.len() })
        })
        .collect();
    entries.sort_by(|a, b| b.modified.total_cmp(&a.modified).then_with(|| a.name.cmp(&b.name)));
    entries
}

pub fn delete(folder: &Path, name: &str) -> Result<(), String> {
    fs::remove_file(path(folder, name)?).map_err(|error| format!("{name} was not deleted: {error}"))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::chart::{state, timeline, Metric};
    use crate::history::tests::{cell, snapshot};

    /// an empty folder of its own for a test, removed when dropped
    pub struct Scratch(pub PathBuf);

    impl Scratch {
        pub fn new(test: &str) -> Scratch {
            let path = std::env::temp_dir().join(format!("mast-test-{}-{test}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            Scratch(path)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// a cell history with a cell that leaves and comes back, and a change of address
    fn histories() -> [History; 2] {
        let mut histories = Network::ALL.map(History::new);
        for step in 0..30 {
            let time = 1_000_000.0 + step as f64 * 5.0;
            let mut connected = cell(1, true, -90.0 - step as f64 * 0.25);
            connected.values = vec![("rsrp".to_owned(), "90".to_owned()), ("rsrq".to_owned(), "11".to_owned())];
            let mut readings = vec![connected];
            if !(10..15).contains(&step) {
                let mut neighbour = cell(2, false, -110.0);
                neighbour.quality = None;
                readings.push(neighbour);
            }
            let mut now = snapshot(time, readings);
            now.address = Some(if step < 20 { "10.0.0.1" } else { "10.0.0.2" }.to_owned());
            now.network = Some("Operator".to_owned());
            now.latency = Some(f64::INFINITY);
            histories[0].push(now);
        }
        let mut access = cell(7, true, -60.0);
        access.key = ApKey { tech: Tech::Wifi5, channel: 36, code: 0x0011_2233_4455 };
        histories[1].push(snapshot(1_000_100.0, vec![access]));
        histories
    }

    fn same(a: &History, b: &History) {
        assert_eq!(a.kind, b.kind);
        assert_eq!(a.latest(), b.latest());
        assert_eq!(a.earliest(), b.earliest());
        assert_eq!(a.address, b.address);
        assert_eq!(a.addresses, b.addresses);
        assert_eq!(a.network, b.network);
        assert_eq!(a.connected(), b.connected());
        assert_eq!(a.tracks.len(), b.tracks.len());
        for (one, other) in a.tracks.iter().zip(&b.tracks) {
            assert_eq!(one.key, other.key);
            assert_eq!(one.last, other.last);
            assert_eq!(one.last_time, other.last_time);
            assert_eq!(one.segments, other.segments);
        }
    }

    #[test]
    fn a_recording_comes_back_as_it_was_saved() {
        let scratch = Scratch::new("back");
        let histories = histories();
        save(&scratch.0, "walk", &histories, 1_000_200.0).unwrap();
        let record = load(&scratch.0, "walk").unwrap();
        assert_eq!(record.name, "walk");
        assert_eq!(record.saved, 1_000_200.0);
        same(&histories[0], &record.histories[0]);
        same(&histories[1], &record.histories[1]);
        assert_eq!(record.histories[0].tracks[1].segments.len(), 2);
        // the latency is not recorded
        assert_eq!(record.histories[0].latency, None);
    }

    #[test]
    fn a_recording_draws_the_same_charts() {
        let scratch = Scratch::new("charts");
        let histories = histories();
        save(&scratch.0, "walk", &histories, 1_000_200.0).unwrap();
        let record = load(&scratch.0, "walk").unwrap();
        let (live, read) = (&histories[0], &record.histories[0]);
        let end = live.latest().unwrap();
        assert_eq!(
            timeline::layout(live, Metric::Quality, end - 600.0, end, 500).lines,
            timeline::layout(read, Metric::Quality, end - 600.0, end, 500).lines
        );
        assert_eq!(state::layout(live, Metric::Quality), state::layout(read, Metric::Quality));
    }

    #[test]
    fn times_are_kept_to_the_millisecond() {
        let scratch = Scratch::new("times");
        let mut histories = Network::ALL.map(History::new);
        histories[0].push(snapshot(1_797_345_600.123_456, vec![cell(1, true, -90.0)]));
        save(&scratch.0, "now", &histories, 0.0).unwrap();
        let record = load(&scratch.0, "now").unwrap();
        let history = &record.histories[0];
        assert_eq!(history.latest(), Some(1_797_345_600.123));
        // still the newest reading
        assert!(history.current(&history.tracks[0]));
        assert_eq!(history.connected(), Some(0));
    }

    #[test]
    fn the_file_is_plain_json() {
        let scratch = Scratch::new("json");
        save(&scratch.0, "walk", &histories(), 1_000_200.0).unwrap();
        let text = fs::read_to_string(scratch.0.join("walk.json")).unwrap();
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["format"], "mast");
        assert_eq!(value["version"], 1);
        let track = &value["networks"]["cell"]["tracks"][0];
        assert_eq!(track["tech"], "4G");
        assert_eq!(track["segments"][0][0], serde_json::json!([1_000_000.0, -90.0, 0.5, 806.0, 1]));
        assert_eq!(value["networks"]["wifi"]["tracks"][0]["code"], 0x0011_2233_4455_i64);
        assert!(!scratch.0.join("walk.json.part").exists());
    }

    #[test]
    fn what_is_not_a_recording_is_refused() {
        assert!(parse("x", "not json").err().unwrap().contains("not a recording"));
        assert!(parse("x", r#"{"format": "other", "version": 1, "networks": {}}"#).err().unwrap().contains("not a recording"));
        let newer = parse("x", r#"{"format": "mast", "version": 2, "app": "9.0.0", "networks": {}}"#).err().unwrap();
        assert!(newer.contains("newer version"), "{newer}");
        let unknown = r#"{"format": "mast", "version": 1, "networks": {"cell": {"tracks": [
            {"tech": "7G", "channel": 1, "code": 1, "label": "x", "last_time": 1.0}]}}}"#;
        assert!(parse("x", unknown).err().unwrap().contains("7G"));
    }

    #[test]
    fn a_file_with_only_what_is_needed_opens() {
        let record = parse("x", r#"{"format": "mast", "version": 1, "networks": {"wifi": {"tracks": [
            {"tech": "2.4 GHz", "channel": 6, "code": 1, "label": "home", "last_time": 5.0, "segments": [[[5.0, -60.0, null, null, 0]]]}]}}}"#)
        .unwrap();
        assert!(record.histories[0].tracks.is_empty());
        assert_eq!(record.histories[1].tracks[0].segments[0][0].strength, -60.0);
        assert_eq!(record.histories[1].kind, Network::Wifi);
    }

    #[test]
    fn names_are_file_names() {
        for good in ["walk", "2026-12-15 14h32", "été à la gare", "a.b"] {
            assert!(valid_name(good), "{good}");
        }
        let long = "x".repeat(81);
        for bad in ["", " ", "a/b", "../a", ".hidden", "a\nb", " a", "a ", long.as_str()] {
            assert!(!valid_name(bad), "{bad:?}");
        }
        let scratch = Scratch::new("names");
        assert!(save(&scratch.0, "a/b", &histories(), 0.0).is_err());
        assert!(load(&scratch.0, "../a").is_err());
        assert!(!scratch.0.exists());
    }

    #[test]
    fn recordings_are_listed_and_deleted() {
        let scratch = Scratch::new("list");
        assert_eq!(list(&scratch.0), Vec::new());
        let histories = histories();
        save(&scratch.0, "one", &histories, 0.0).unwrap();
        save(&scratch.0, "two", &histories, 0.0).unwrap();
        fs::write(scratch.0.join("notes.txt"), "x").unwrap();
        let mut names: Vec<String> = list(&scratch.0).into_iter().map(|entry| entry.name).collect();
        names.sort();
        assert_eq!(names, ["one", "two"]);
        assert!(list(&scratch.0)[0].size > 100);
        assert!(exists(&scratch.0, "one"));
        delete(&scratch.0, "one").unwrap();
        assert!(!exists(&scratch.0, "one"));
        assert_eq!(list(&scratch.0).len(), 1);
        assert!(delete(&scratch.0, "one").is_err());
    }

    #[test]
    fn saving_again_replaces() {
        let scratch = Scratch::new("replace");
        let mut histories = histories();
        save(&scratch.0, "walk", &histories, 0.0).unwrap();
        histories[0].push(snapshot(1_000_500.0, vec![cell(3, true, -80.0)]));
        save(&scratch.0, "walk", &histories, 0.0).unwrap();
        assert_eq!(list(&scratch.0).len(), 1);
        assert_eq!(load(&scratch.0, "walk").unwrap().histories[0].latest(), Some(1_000_500.0));
    }

    #[test]
    fn a_save_that_fails_says_why() {
        let scratch = Scratch::new("fail");
        // a file where the folder should be
        fs::write(&scratch.0, "x").unwrap();
        let error = save(&scratch.0, "walk", &histories(), 0.0).unwrap_err();
        assert!(error.starts_with("Not saved"), "{error}");
        fs::remove_file(&scratch.0).unwrap();
    }
}

//! the recording and the charts, as QML sees them

use std::path::PathBuf;
use std::time::Duration;

use qmetaobject::prelude::*;
use qmetaobject::{QPointer, QVariantList, QVariantMap};

use super::view::{Chart, View};
use crate::chart::{self, state, timeline, Metric};
use crate::history::record::{self, Record};
use crate::history::History;
use crate::recorder::{self, Recorder};
use crate::source::cell::OfonoSource;
use crate::source::fake::{FakeSource, FakeWifi};
use crate::source::wifi::WifiSource;
use crate::source::{self, ApKey, Network, Snapshot, Source};

/// how far from a line a tap still selects it, pixels
const REACH: f64 = 40.0;
/// smallest angle between two identifiers at the top and bottom of the state chart, turns
const TAG_GAP: f64 = 0.055;
/// steps between the marks of the time axis, seconds
const TICKS: [f64; 10] = [10.0, 30.0, 60.0, 120.0, 300.0, 600.0, 900.0, 1800.0, 3600.0, 7200.0];

fn insert(map: &mut QVariantMap, key: &str, value: impl Into<QVariant>) {
    map.insert(QString::from(key), value.into());
}

fn text(map: &mut QVariantMap, key: &str, value: &str) {
    insert(map, key, QString::from(value));
}

fn ring_edges(kind: Network) -> QVariantList {
    let rings = kind.rings().len();
    (0..=rings)
        .map(|ring| QVariant::from(if ring == 0 { state::CENTRE } else { state::ring_radii(ring - 1, rings).1 }))
        .collect()
}

fn axis_marks(metric: Metric, kind: Network) -> QVariantList {
    metric
        .marks(kind)
        .iter()
        .map(|mark| {
            let mut map = QVariantMap::default();
            insert(&mut map, "position", mark.position);
            text(&mut map, "text", mark.text.as_deref().unwrap_or(""));
            QVariant::from(map)
        })
        .collect()
}

fn latency_text(latency: f64) -> String {
    if latency.is_finite() {
        format!("{latency:.0} ms")
    } else {
        "no reply".to_owned()
    }
}

fn ring_names(kind: Network) -> QVariantList {
    kind.rings().iter().map(|tech| QVariant::from(QString::from(tech.name()))).collect()
}

/// the history the charts show: the one of the recording that is viewed, or the live one.
/// (a function of the fields and not of the model, for what it borrows)
fn shown<'a>(viewed: &'a Option<Record>, histories: &'a [History; 2], kind: Network) -> &'a History {
    match viewed {
        Some(record) => &record.histories[kind.index()],
        None => &histories[kind.index()],
    }
}

/// size of a file as it is shown
fn size_text(bytes: u64) -> String {
    if bytes < 1_000_000 {
        format!("{} kB", (bytes + 999) / 1000)
    } else {
        format!("{:.1} MB", bytes as f64 / 1e6)
    }
}

#[allow(non_snake_case)]
#[derive(QObject)]
pub struct MastModel {
    base: qt_base_class!(trait QObject),

    /// `timeline` or `state`
    chartType: qt_property!(QString; NOTIFY view_changed),
    /// what the charts show: `cell` or `wifi`. everything is recorded whatever shows
    networkType: qt_property!(QString; NOTIFY view_changed),
    /// what the charts draw along their axis, `quality` or `channel`, and what gives the color
    plotted: qt_property!(QString; NOTIFY view_changed),
    colored: qt_property!(QString; NOTIFY view_changed),
    /// marks of the axis `{position, text}`, the text empty for a mark without a number
    axisMarks: qt_property!(QVariantList; NOTIFY view_changed),
    /// name and unit of the axis, eg. `quality (dB)`: written where the axis starts
    axisName: qt_property!(QString; NOTIFY view_changed),
    /// radii separating the rings of its state chart, from the centre, and the names of the rings
    ringEdges: qt_property!(QVariantList; NOTIFY view_changed),
    ringNames: qt_property!(QVariantList; NOTIFY view_changed),
    view_changed: qt_signal!(),

    /// timeline: pieces of lines `{track, connected, bucket, selected, points: [time, strength, ...]}`
    lines: qt_property!(QVariantList; NOTIFY timeline_changed),
    /// round ends of the stretches the phone was attached to `{time, strength, bucket, selected}`
    dots: qt_property!(QVariantList; NOTIFY timeline_changed),
    /// identifiers at the ends of the lines `{track, time, strength, text, end, selected}`
    tags: qt_property!(QVariantList; NOTIFY timeline_changed),
    /// addresses of the phone `{time, strength, text}`
    addressTags: qt_property!(QVariantList; NOTIFY timeline_changed),
    /// marks of the time axis `{position, time (ms since the epoch), seconds (to be shown)}`
    timeTicks: qt_property!(QVariantList; NOTIFY timeline_changed),
    /// the time window moves with the newest point
    following: qt_property!(bool; NOTIFY timeline_changed),
    timeline_changed: qt_signal!(),

    /// state chart: `{ring, inner, outer, sweep, bucket, connected, selected, text}`
    arcs: qt_property!(QVariantList; NOTIFY state_changed),
    /// identifiers around the state chart `{track, turn, tipTurn, tipRadius, text, selected}`
    arcTags: qt_property!(QVariantList; NOTIFY state_changed),
    /// identifier of the access point the phone is attached to
    connectedId: qt_property!(QString; NOTIFY state_changed),
    /// its technology or band, eg. `4G`
    connectedType: qt_property!(QString; NOTIFY state_changed),
    /// its strength and the value its quality comes from, eg. `-86 dBm` and `-11 dB`
    connectedStrength: qt_property!(QString; NOTIFY state_changed),
    connectedQuality: qt_property!(QString; NOTIFY state_changed),
    /// name of the operator, for cells
    network: qt_property!(QString; NOTIFY state_changed),
    /// address of the phone on the network, empty when it has none
    address: qt_property!(QString; NOTIFY state_changed),
    /// time to reach the internet through the network, eg. `23 ms`, or `no reply`. empty when the
    /// internet is not reached through it
    latency: qt_property!(QString; NOTIFY state_changed),
    state_changed: qt_signal!(),

    /// the selected access point, or the connected one: `{key, label, value, description}`
    details: qt_property!(QVariantList; NOTIFY details_changed),
    detailsTitle: qt_property!(QString; NOTIFY details_changed),
    /// something is selected
    hasSelection: qt_property!(bool; NOTIFY details_changed),
    details_changed: qt_signal!(),

    /// why nothing can be read, empty when all is well
    error: qt_property!(QString; NOTIFY error_changed),
    /// a reading was asked for with `refresh` and has not come yet
    refreshing: qt_property!(bool; NOTIFY error_changed),
    /// wifi is scanned at every reading, not only when asked with `refresh`
    scanning: qt_property!(bool; NOTIFY error_changed),
    error_changed: qt_signal!(),

    /// a recording is shown instead of what is recorded now
    viewing: qt_property!(bool; NOTIFY records_changed),
    recordName: qt_property!(QString; NOTIFY records_changed),
    /// when it was saved, milliseconds since the unix epoch
    recordSaved: qt_property!(f64; NOTIFY records_changed),
    /// the saved recordings, newest first: `name`, `modified` (milliseconds), `size` (text)
    records: qt_property!(QVariantList; NOTIFY records_changed),
    /// why the last save, opening or deletion failed, until the next one
    notice: qt_property!(QString; NOTIFY records_changed),
    records_changed: qt_signal!(),

    /// number of colors of the quality scale
    buckets: qt_property!(i32; CONST),
    /// place of the start of the arcs, and radius of the empty centre of the state chart
    arcStart: qt_property!(f64; CONST),
    centre: qt_property!(f64; CONST),

    start: qt_method!(fn(&mut self)),
    setChartType: qt_method!(fn(&mut self, chart: QString)),
    setNetworkType: qt_method!(fn(&mut self, network: QString)),
    setPlotted: qt_method!(fn(&mut self, plotted: QString)),
    refresh: qt_method!(fn(&mut self)),
    setScanning: qt_method!(fn(&mut self, scanning: bool)),
    setViewSize: qt_method!(fn(&mut self, length: f64, breadth: f64)),
    pan: qt_method!(fn(&mut self, fraction: f64)),
    zoom: qt_method!(fn(&mut self, factor: f64, anchor: f64)),
    follow: qt_method!(fn(&mut self)),
    selectLineAt: qt_method!(fn(&mut self, time: f64, strength: f64)),
    selectArcAt: qt_method!(fn(&mut self, x: f64, y: f64)),
    selectTrack: qt_method!(fn(&mut self, track: i32)),
    clearSelection: qt_method!(fn(&mut self)),
    setShown: qt_method!(fn(&mut self, shown: bool)),
    saveRecord: qt_method!(fn(&mut self, name: QString) -> bool),
    openRecord: qt_method!(fn(&mut self, name: QString) -> bool),
    closeRecord: qt_method!(fn(&mut self)),
    deleteRecord: qt_method!(fn(&mut self, name: QString) -> bool),
    listRecords: qt_method!(fn(&mut self)),
    recordExists: qt_method!(fn(&self, name: QString) -> bool),
    recordNameValid: qt_method!(fn(&self, name: QString) -> bool),

    /// one per network, in the order of `Network::ALL`
    histories: [History; 2],
    /// the recording shown instead of them
    viewed: Option<Record>,
    /// the time window and the selections of the live recording, while a recording is viewed
    live: Option<(View, [Option<ApKey>; 2])>,
    /// where recordings are kept
    folder: PathBuf,
    recorders: Vec<Recorder>,
    errors: [String; 2],
    asked: [bool; 2],
    /// what is selected in each network. the one of the network shown is in `view`
    selections: [Option<ApKey>; 2],
    kind: Network,
    metric: Metric,
    view: View,
    shown: bool,
    /// what was last drawn, for the hit tests
    drawn_lines: Vec<timeline::Line>,
    drawn_arcs: Vec<state::Arc>,
}

impl Default for MastModel {
    fn default() -> Self {
        MastModel {
            base: Default::default(),
            chartType: QString::from("state"),
            networkType: QString::from(Network::Cell.id()),
            plotted: QString::from(chart::PLOTTED.name()),
            colored: QString::from(chart::PLOTTED.other().name()),
            axisMarks: axis_marks(chart::PLOTTED, Network::Cell),
            axisName: QString::from(chart::PLOTTED.title(Network::Cell)),
            ringEdges: ring_edges(Network::Cell),
            ringNames: ring_names(Network::Cell),
            view_changed: Default::default(),
            lines: Default::default(),
            dots: Default::default(),
            tags: Default::default(),
            addressTags: Default::default(),
            timeTicks: Default::default(),
            following: true,
            timeline_changed: Default::default(),
            arcs: Default::default(),
            arcTags: Default::default(),
            connectedId: Default::default(),
            connectedType: Default::default(),
            connectedStrength: Default::default(),
            connectedQuality: Default::default(),
            network: Default::default(),
            address: Default::default(),
            latency: Default::default(),
            state_changed: Default::default(),
            details: Default::default(),
            detailsTitle: Default::default(),
            hasSelection: false,
            details_changed: Default::default(),
            error: Default::default(),
            refreshing: false,
            scanning: false,
            error_changed: Default::default(),
            viewing: false,
            recordName: Default::default(),
            recordSaved: 0.0,
            records: Default::default(),
            notice: Default::default(),
            records_changed: Default::default(),
            buckets: chart::BUCKETS as i32,
            arcStart: state::START,
            centre: state::CENTRE,
            start: Default::default(),
            setChartType: Default::default(),
            setNetworkType: Default::default(),
            setPlotted: Default::default(),
            refresh: Default::default(),
            setScanning: Default::default(),
            setViewSize: Default::default(),
            pan: Default::default(),
            zoom: Default::default(),
            follow: Default::default(),
            selectLineAt: Default::default(),
            selectArcAt: Default::default(),
            selectTrack: Default::default(),
            clearSelection: Default::default(),
            setShown: Default::default(),
            saveRecord: Default::default(),
            openRecord: Default::default(),
            closeRecord: Default::default(),
            deleteRecord: Default::default(),
            listRecords: Default::default(),
            recordExists: Default::default(),
            recordNameValid: Default::default(),
            histories: Network::ALL.map(History::new),
            viewed: None,
            live: None,
            folder: record::folder(),
            recorders: Vec::new(),
            errors: Default::default(),
            asked: [false; 2],
            selections: [None; 2],
            kind: Network::Cell,
            metric: chart::PLOTTED,
            view: View::default(),
            shown: true,
            drawn_lines: Vec::new(),
            drawn_arcs: Vec::new(),
        }
    }
}

impl MastModel {
    /// a new reading of a network, or why there is none
    pub fn receive(&mut self, kind: Network, result: Result<Snapshot, String>) {
        self.asked[kind.index()] = false;
        self.errors[kind.index()] = match result {
            Ok(snapshot) => {
                self.histories[kind.index()].push(snapshot);
                // (a recording that is viewed does not move)
                if kind == self.kind && self.viewed.is_none() {
                    self.publish();
                }
                String::new()
            }
            Err(error) => error,
        };
        self.publish_error();
    }

    fn publish_axis(&mut self) {
        self.plotted = QString::from(self.metric.name());
        self.colored = QString::from(self.metric.other().name());
        self.axisMarks = axis_marks(self.metric, self.kind);
        self.axisName = QString::from(self.metric.title(self.kind));
    }

    fn publish_error(&mut self) {
        // what the live source says is not about the recording that is viewed
        let error = if self.viewed.is_some() { "" } else { self.errors[self.kind.index()].as_str() };
        let asked = self.asked[self.kind.index()] && self.viewed.is_none();
        if self.error.to_string() != error || self.refreshing != asked {
            self.error = QString::from(error);
            self.refreshing = asked;
            self.error_changed();
        }
    }

    /// oldest and newest recorded times
    fn bounds(&self) -> (f64, f64) {
        let history = shown(&self.viewed, &self.histories, self.kind);
        let latest = history.latest().unwrap_or_else(recorder::now);
        (history.earliest().unwrap_or(latest), latest)
    }

    fn publish(&mut self) {
        self.publish_timeline();
        self.publish_state();
        self.publish_details();
    }

    fn publish_timeline(&mut self) {
        let history = shown(&self.viewed, &self.histories, self.kind);
        let (_, latest) = self.bounds();
        let (start, end) = self.view.window(latest);
        let selected = self.view.selected.and_then(|key| history.track(key));
        let timeline = timeline::layout(history, self.metric, start, end, self.view.length as usize);

        self.lines = timeline
            .lines
            .iter()
            .map(|line| {
                let mut map = QVariantMap::default();
                insert(&mut map, "track", line.track as i32);
                insert(&mut map, "connected", line.connected);
                insert(&mut map, "bucket", line.bucket);
                insert(&mut map, "selected", Some(line.track) == selected);
                let points: QVariantList =
                    line.points.iter().flat_map(|(time, strength)| [QVariant::from(*time), QVariant::from(*strength)]).collect();
                insert(&mut map, "points", points);
                QVariant::from(map)
            })
            .collect();
        self.dots = timeline
            .dots
            .iter()
            .map(|dot| {
                let mut map = QVariantMap::default();
                insert(&mut map, "time", dot.time);
                insert(&mut map, "strength", dot.strength);
                insert(&mut map, "bucket", dot.bucket);
                insert(&mut map, "selected", Some(dot.track) == selected);
                QVariant::from(map)
            })
            .collect();
        let tag = |tag: &timeline::Tag| {
            let mut map = QVariantMap::default();
            insert(&mut map, "track", tag.track as i32);
            insert(&mut map, "time", tag.time);
            insert(&mut map, "strength", tag.strength);
            text(&mut map, "text", &tag.text);
            insert(&mut map, "end", tag.end);
            insert(&mut map, "selected", Some(tag.track) == selected);
            QVariant::from(map)
        };
        self.tags = timeline.tags.iter().map(tag).collect();
        self.addressTags = timeline.addresses.iter().map(tag).collect();

        // the widest step giving at least 3 marks
        let step = TICKS.iter().copied().rev().find(|step| (end - start) / step >= 3.0).unwrap_or(TICKS[0]);
        let mut ticks = QVariantList::default();
        let mut time = (start / step).ceil() * step;
        while time <= end {
            let mut map = QVariantMap::default();
            insert(&mut map, "position", (time - start) / (end - start));
            insert(&mut map, "time", time * 1000.0);
            insert(&mut map, "seconds", step < 60.0);
            ticks.push(QVariant::from(map));
            time += step;
        }
        self.timeTicks = ticks;
        self.following = self.view.following();
        self.drawn_lines = timeline.lines;
        self.timeline_changed();
    }

    fn publish_state(&mut self) {
        let history = shown(&self.viewed, &self.histories, self.kind);
        let selected = self.view.selected.and_then(|key| history.track(key));
        let arcs = state::layout(history, self.metric);
        self.arcs = arcs
            .iter()
            .map(|arc| {
                let mut map = QVariantMap::default();
                insert(&mut map, "ring", arc.ring as i32);
                insert(&mut map, "inner", arc.inner);
                insert(&mut map, "outer", arc.outer);
                insert(&mut map, "from", arc.from);
                insert(&mut map, "sweep", arc.sweep);
                insert(&mut map, "bucket", chart::bucket(arc.shade));
                insert(&mut map, "connected", arc.connected);
                insert(&mut map, "selected", Some(arc.track) == selected);
                text(&mut map, "text", &arc.text);
                QVariant::from(map)
            })
            .collect();
        self.arcTags = state::tags(&arcs, TAG_GAP)
            .iter()
            .map(|tag| {
                let mut map = QVariantMap::default();
                insert(&mut map, "track", arcs[tag.arc].track as i32);
                insert(&mut map, "turn", tag.turn);
                insert(&mut map, "tipTurn", tag.tip_turn);
                insert(&mut map, "tipRadius", tag.tip_radius);
                text(&mut map, "text", &arcs[tag.arc].text);
                insert(&mut map, "selected", Some(arcs[tag.arc].track) == selected);
                QVariant::from(map)
            })
            .collect();
        let connected = history.connected().map(|index| &history.tracks[index]);
        self.connectedId = QString::from(connected.map_or("", |track| track.id()));
        self.connectedType = QString::from(connected.map_or("", |track| track.key.tech.name()));
        let strength = connected.and_then(|track| track.last.strength).map(|strength| format!("{strength:.0} dBm"));
        self.connectedStrength = QString::from(strength.as_deref().unwrap_or(""));
        // the value the color comes from
        let quality = connected.and_then(|track| {
            let value = |key: &str| track.last.values.iter().find(|(name, _)| name == key).map(|(_, text)| text.clone());
            value("rsrq")
                .or_else(|| value("ssRsrq"))
                .or_else(|| value("bitErrorRate").map(|rate| format!("BER {rate}")))
                .or_else(|| value("estimate"))
                .or_else(|| value("margin"))
        });
        self.connectedQuality = QString::from(quality.as_deref().unwrap_or(""));
        self.address = QString::from(history.address.as_deref().unwrap_or(""));
        self.latency = QString::from(history.latency.map(latency_text).unwrap_or_default().as_str());
        self.network = QString::from(history.network.as_deref().unwrap_or(""));
        self.drawn_arcs = arcs;
        self.state_changed();
    }

    fn publish_details(&mut self) {
        let history = shown(&self.viewed, &self.histories, self.kind);
        // a selected access point that is not recorded anymore is not selected anymore
        if self.view.selected.map_or(false, |key| history.track(key).is_none()) {
            self.view.selected = None;
        }
        let selected = self.view.selected.and_then(|key| history.track(key));
        let shown = selected.or_else(|| history.connected()).map(|index| &history.tracks[index]);
        let mut rows = QVariantList::default();
        let mut title = String::new();
        if let Some(track) = shown {
            title = track.id().to_owned();
            let mut row = |key: &str, label: &str, value: &str, description: &str| {
                let mut map = QVariantMap::default();
                text(&mut map, "key", key);
                text(&mut map, "label", label);
                text(&mut map, "value", value);
                text(&mut map, "description", description);
                rows.push(QVariant::from(map));
            };
            if !history.current(track) {
                let ago = (history.latest().unwrap_or(track.last_time) - track.last_time).round();
                row(
                    "seen",
                    "Last seen",
                    &format!("{} min {} s ago", (ago / 60.0).floor(), ago % 60.0),
                    "It is not received anymore. The values below are the last ones it had.",
                );
            }
            for (key, value) in &track.last.values {
                let (label, description) = source::describe(self.kind, key);
                row(key, if label.is_empty() { key } else { label }, value, description);
            }
        }
        self.details = rows;
        self.detailsTitle = QString::from(title.as_str());
        self.hasSelection = selected.is_some();
        self.details_changed();
    }

    fn select(&mut self, track: Option<usize>) {
        let history = shown(&self.viewed, &self.histories, self.kind);
        let key = track.and_then(|index| history.tracks.get(index)).map(|track| track.key);
        if key != self.view.selected {
            self.view.selected = key;
            self.publish();
        }
    }

    /// say what shows: a recording, or what is recorded now
    fn publish_records(&mut self, notice: &str) {
        self.viewing = self.viewed.is_some();
        self.recordName = QString::from(self.viewed.as_ref().map_or("", |record| record.name.as_str()));
        self.recordSaved = self.viewed.as_ref().map_or(0.0, |record| record.saved * 1000.0);
        self.notice = QString::from(notice);
        self.records = record::list(&self.folder)
            .iter()
            .map(|entry| {
                let mut map = QVariantMap::default();
                text(&mut map, "name", &entry.name);
                insert(&mut map, "modified", entry.modified * 1000.0);
                text(&mut map, "size", &size_text(entry.size));
                QVariant::from(map)
            })
            .collect();
        self.records_changed();
    }

    fn interval(&self, kind: Network) -> Duration {
        let (shown, hidden) = kind.intervals();
        Duration::from_secs(if self.shown { shown } else { hidden })
    }
}

#[allow(non_snake_case)]
impl MastModel {
    /// start recording every network. to be called once, from QML
    fn start(&mut self) {
        if !self.recorders.is_empty() {
            return;
        }
        let fake = std::env::var_os("MAST_FAKE").is_some();
        for kind in Network::ALL {
            if fake {
                // half an hour of made up past, to have something to look at
                let now = recorder::now();
                let step = kind.intervals().0 as f64;
                let mut source: Box<dyn Source> = if kind == Network::Wifi { Box::new(FakeWifi) } else { Box::new(FakeSource) };
                for back in (1..=(1800.0 / step) as u32).rev() {
                    let snapshot = source.poll(now - back as f64 * step, false).expect("a fake source always answers");
                    self.histories[kind.index()].push(snapshot);
                }
            }
            let this = QPointer::from(&*self);
            let deliver = qmetaobject::queued_callback(move |result: Result<Snapshot, String>| {
                if let Some(this) = this.as_pinned() {
                    this.borrow_mut().receive(kind, result);
                }
            });
            let recorder = Recorder::start(
                move || -> Result<Box<dyn Source>, String> {
                    Ok(match (kind, fake) {
                        (Network::Cell, true) => Box::new(FakeSource),
                        (Network::Wifi, true) => Box::new(FakeWifi),
                        (Network::Cell, false) => Box::new(OfonoSource::new()?),
                        (Network::Wifi, false) => Box::new(WifiSource::new()?),
                    })
                },
                self.interval(kind),
                deliver,
            );
            recorder.set_thorough(kind == Network::Wifi && self.scanning);
            self.recorders.push(recorder);
        }
        self.publish();
    }

    /// show another network. what is selected in each one is kept
    fn setNetworkType(&mut self, network: QString) {
        let Some(kind) = Network::from_id(&network.to_string()).filter(|kind| *kind != self.kind) else { return };
        self.selections[self.kind.index()] = self.view.selected.take();
        self.kind = kind;
        self.view.selected = self.selections[kind.index()];
        self.networkType = QString::from(kind.id());
        self.publish_axis();
        self.ringEdges = ring_edges(kind);
        self.ringNames = ring_names(kind);
        self.view_changed();
        self.publish();
        self.publish_error();
    }

    /// draw something else along the axis of the charts: `quality` or `channel`
    fn setPlotted(&mut self, plotted: QString) {
        let Some(metric) = Metric::from_name(&plotted.to_string()).filter(|metric| *metric != self.metric) else { return };
        self.metric = metric;
        self.publish_axis();
        self.view_changed();
        self.publish();
    }

    /// scan wifi at every reading, or only when asked. a scan costs power
    fn setScanning(&mut self, scanning: bool) {
        if scanning != self.scanning {
            self.scanning = scanning;
            if let Some(recorder) = self.recorders.get(Network::Wifi.index()) {
                recorder.set_thorough(scanning);
            }
            self.error_changed();
        }
    }

    /// read the network shown now, without waiting for its interval, scanning if it is wifi
    fn refresh(&mut self) {
        if let Some(recorder) = self.recorders.get(self.kind.index()) {
            recorder.refresh();
            self.asked[self.kind.index()] = true;
            self.publish_error();
        }
    }

    fn setChartType(&mut self, chart: QString) {
        let chart = if chart.to_string() == "state" { Chart::State } else { Chart::Timeline };
        if chart != self.view.chart {
            self.view.chart = chart;
            self.chartType = QString::from(if chart == Chart::State { "state" } else { "timeline" });
            self.view_changed();
        }
    }

    /// pixels of the timeline along time and along strength
    fn setViewSize(&mut self, length: f64, breadth: f64) {
        if length > 0.0 && breadth > 0.0 && (length != self.view.length || breadth != self.view.breadth) {
            self.view.length = length;
            self.view.breadth = breadth;
            self.publish_timeline();
        }
    }

    /// move the time window by a fraction of its length, positive towards the past
    fn pan(&mut self, fraction: f64) {
        let (earliest, latest) = self.bounds();
        self.view.pan(fraction, earliest, latest);
        self.publish_timeline();
    }

    /// multiply the length of the time window, the fraction `anchor` of it staying in place
    fn zoom(&mut self, factor: f64, anchor: f64) {
        let (earliest, latest) = self.bounds();
        self.view.zoom(factor, anchor, earliest, latest);
        self.publish_timeline();
    }

    fn follow(&mut self) {
        self.view.end = None;
        self.publish_timeline();
    }

    /// select the line passing at these fractions of the time window and of the strength scale
    fn selectLineAt(&mut self, time: f64, strength: f64) {
        let track = timeline::hit(&self.drawn_lines, time, strength, self.view.length, self.view.breadth, REACH);
        self.select(track);
    }

    /// select the arc at this place, in units of the chart radius from its centre
    fn selectArcAt(&mut self, x: f64, y: f64) {
        let track = state::hit(&self.drawn_arcs, self.kind.rings().len(), x, y).map(|index| self.drawn_arcs[index].track);
        self.select(track);
    }

    /// select an access point by its number in the lines and identifiers
    fn selectTrack(&mut self, track: i32) {
        self.select(usize::try_from(track).ok());
    }

    fn clearSelection(&mut self) {
        self.select(None);
    }

    /// whether the app or its cover is on screen: readings are further apart when it is not
    fn setShown(&mut self, shown: bool) {
        self.shown = shown;
        for (kind, recorder) in Network::ALL.into_iter().zip(&self.recorders) {
            recorder.set_interval(self.interval(kind));
        }
    }
}

#[allow(non_snake_case)]
impl MastModel {
    /// save what is recorded now, of every network, under a name. a recording of that name is
    /// replaced. false when it failed: `notice` says why
    fn saveRecord(&mut self, name: QString) -> bool {
        let saved = record::save(&self.folder, name.to_string().trim(), &self.histories, recorder::now());
        self.publish_records(saved.as_ref().err().map_or("", |error| error.as_str()));
        saved.is_ok()
    }

    /// show a recording instead of what is recorded now, which goes on being recorded
    fn openRecord(&mut self, name: QString) -> bool {
        match record::load(&self.folder, &name.to_string()) {
            Ok(record) => {
                // (the first recording opened keeps what the live one looked like)
                if self.live.is_none() {
                    self.selections[self.kind.index()] = self.view.selected;
                    self.live = Some((self.view.clone(), self.selections));
                }
                self.viewed = Some(record);
                self.selections = [None; 2];
                self.view.selected = None;
                self.view.end = None;
                self.publish_records("");
                self.publish();
                self.publish_error();
                true
            }
            Err(error) => {
                self.publish_records(&error);
                false
            }
        }
    }

    /// back to what is recorded now
    fn closeRecord(&mut self) {
        if self.viewed.take().is_none() {
            return;
        }
        if let Some((view, selections)) = self.live.take() {
            self.selections = selections;
            self.view.selected = selections[self.kind.index()];
            self.view.span = view.span;
            self.view.end = view.end;
        }
        self.publish_records("");
        self.publish();
        self.publish_error();
    }

    fn deleteRecord(&mut self, name: QString) -> bool {
        let deleted = record::delete(&self.folder, &name.to_string());
        self.publish_records(deleted.as_ref().err().map_or("", |error| error.as_str()));
        deleted.is_ok()
    }

    /// read the folder of the recordings again
    fn listRecords(&mut self) {
        let notice = self.notice.to_string();
        self.publish_records(&notice);
    }

    fn recordExists(&self, name: QString) -> bool {
        record::exists(&self.folder, name.to_string().trim())
    }

    fn recordNameValid(&self, name: QString) -> bool {
        record::valid_name(name.to_string().trim())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::tests::{cell, snapshot};
    use crate::source::Tech;

    const STRENGTH_MIN: f64 = -140.0;
    const STRENGTH_MAX: f64 = -44.0;

    fn model() -> MastModel {
        let mut model = MastModel::default();
        // (tests place cells by their strength)
        model.metric = Metric::Strength;
        model.publish_axis();
        model.setViewSize(1000.0, 500.0);
        for step in 0..=20 {
            let mut now = snapshot(step as f64 * 5.0, vec![cell(1, true, -92.0), cell(2, false, -130.0)]);
            now.address = Some("10.0.0.1".to_owned());
            now.latency = Some(23.4);
            now.network = Some("Operator".to_owned());
            model.receive(Network::Cell, Ok(now));
        }
        model
    }

    fn field(row: &QVariant, key: &str) -> String {
        let map = row.to_qvariantmap();
        let found = (&map).into_iter().find(|(name, _)| name.to_string() == key).map(|(_, value)| value.to_qbytearray().to_string());
        found.unwrap_or_default()
    }

    #[test]
    fn a_reading_fills_the_charts() {
        let model = model();
        assert_eq!(model.lines.len(), 2);
        assert_eq!(model.tags.len(), 2);
        assert_eq!(model.addressTags.len(), 1);
        assert_eq!(model.arcs.len(), 2);
        assert_eq!(model.arcTags.len(), 2);
        assert_eq!(model.connectedId.to_string(), "cell1");
        assert_eq!(model.connectedType.to_string(), "4G");
        assert_eq!(model.connectedStrength.to_string(), "-92 dBm");
        assert_eq!(model.connectedQuality.to_string(), "");
        assert_eq!(model.network.to_string(), "Operator");
        assert_eq!(model.address.to_string(), "10.0.0.1");
        assert_eq!(model.latency.to_string(), "23 ms");
        assert_eq!(model.dots.len(), 2);
        assert!(model.following);
        assert!(model.timeTicks.len() >= 3);
        assert_eq!(model.error.to_string(), "");
    }

    #[test]
    fn details_are_those_of_the_connected_cell_by_default() {
        let model = model();
        assert_eq!(model.detailsTitle.to_string(), "cell1");
        assert!(!model.hasSelection);
    }

    #[test]
    fn a_tap_on_a_line_selects_it() {
        let mut model = model();
        // the second cell is at the bottom of the scale
        model.selectLineAt(0.9, (-130.0 - STRENGTH_MIN) / (STRENGTH_MAX - STRENGTH_MIN));
        assert!(model.hasSelection);
        assert_eq!(model.detailsTitle.to_string(), "PCI 2");
        let selected: Vec<String> = (&model.lines).into_iter().map(|line| field(line, "selected")).collect();
        assert_eq!(selected, ["false", "true"]);
        // a tap away from every line
        model.selectLineAt(0.5, 0.99);
        assert!(!model.hasSelection);
        assert_eq!(model.detailsTitle.to_string(), "cell1");
    }

    #[test]
    fn an_identifier_selects_its_cell() {
        let mut model = model();
        let track = field(&(&model.tags).into_iter().last().unwrap().clone(), "track");
        assert_eq!(track, "1");
        model.selectTrack(1);
        assert_eq!(model.detailsTitle.to_string(), "PCI 2");
        model.selectTrack(-1);
        assert!(!model.hasSelection);
        model.selectTrack(99);
        assert!(!model.hasSelection);
    }

    #[test]
    fn a_tap_on_an_arc_selects_it() {
        let mut model = model();
        let radius = (state::ring_radii(2, 4).0 + state::ring_radii(2, 4).1) / 2.0;
        // just after the start of the arcs, where the shortest one still is
        let angle = (state::START + 0.02) * std::f64::consts::TAU;
        model.selectArcAt(radius * angle.sin(), -radius * angle.cos());
        assert_eq!(model.detailsTitle.to_string(), "PCI 2");
        model.clearSelection();
        assert!(!model.hasSelection);
    }

    #[test]
    fn a_cell_that_left_keeps_its_last_values() {
        let mut model = model();
        model.selectLineAt(0.9, (-130.0 - STRENGTH_MIN) / (STRENGTH_MAX - STRENGTH_MIN));
        model.receive(Network::Cell, Ok(snapshot(105.0, vec![cell(1, true, -92.0)])));
        assert_eq!(model.detailsTitle.to_string(), "PCI 2");
        assert_eq!(field(&(&model.details).into_iter().next().unwrap().clone(), "key"), "seen");
        assert_eq!(model.arcs.len(), 1);
    }

    #[test]
    fn panning_stops_following_and_follow_resumes() {
        let mut model = model();
        model.zoom(0.1, 0.5);
        model.pan(0.5);
        assert!(!model.following);
        model.follow();
        assert!(model.following);
    }

    #[test]
    fn an_error_is_shown_until_a_reading_comes() {
        let mut model = model();
        model.receive(Network::Cell, Err("oFono does not answer".to_owned()));
        assert_eq!(model.error.to_string(), "oFono does not answer");
        assert_eq!(model.lines.len(), 2);
        model.receive(Network::Cell, Ok(snapshot(110.0, vec![cell(1, true, -92.0)])));
        assert_eq!(model.error.to_string(), "");
    }

    #[test]
    fn the_quality_of_the_connected_cell_is_the_value_of_the_modem() {
        let mut model = MastModel::default();
        let mut lte = cell(1, true, -92.0);
        lte.values = vec![("rsrp".to_owned(), "-92 dBm".to_owned()), ("rsrq".to_owned(), "-11 dB".to_owned())];
        model.receive(Network::Cell, Ok(snapshot(0.0, vec![lte])));
        assert_eq!(model.connectedQuality.to_string(), "-11 dB");
        let mut umts = cell(1, true, -92.0);
        umts.values = vec![("bitErrorRate".to_owned(), "2".to_owned())];
        model.receive(Network::Cell, Ok(snapshot(5.0, vec![umts])));
        assert_eq!(model.connectedQuality.to_string(), "BER 2");
        model.receive(Network::Cell, Ok(snapshot(10.0, vec![cell(2, false, -100.0)])));
        assert_eq!(model.connectedQuality.to_string(), "");
        assert_eq!(model.connectedStrength.to_string(), "");
    }

    #[test]
    fn the_chart_type_changes() {
        let mut model = model();
        // the state chart shows first
        assert_eq!(model.chartType.to_string(), "state");
        model.setChartType(QString::from("timeline"));
        assert_eq!(model.chartType.to_string(), "timeline");
        model.setChartType(QString::from("state"));
        assert_eq!(model.chartType.to_string(), "state");
    }

    fn access_point(code: i64, connected: bool, strength: f64) -> crate::source::Reading {
        let mut reading = cell(code, connected, strength);
        reading.key.tech = Tech::Wifi5;
        reading.label = format!("wifi{code}");
        reading.name = None;
        reading.values = vec![("margin".to_owned(), "21 dB".to_owned())];
        reading
    }

    #[test]
    fn every_network_is_recorded_and_one_is_shown() {
        let mut model = model();
        model.receive(Network::Wifi, Ok(snapshot(100.0, vec![access_point(7, true, -60.0)])));
        // cells still show
        assert_eq!(model.networkType.to_string(), "cell");
        assert_eq!(model.arcs.len(), 2);
        assert_eq!(model.ringNames.len(), 4);
        assert_eq!(field(&model.axisMarks[0], "text"), "-140");

        model.setNetworkType("wifi".into());
        assert_eq!(model.networkType.to_string(), "wifi");
        assert_eq!(model.arcs.len(), 1);
        assert_eq!(model.connectedId.to_string(), "wifi7");
        assert_eq!(model.connectedType.to_string(), "5 GHz");
        assert_eq!(model.connectedQuality.to_string(), "21 dB");
        assert_eq!(model.ringNames.len(), 3);
        assert_eq!(model.ringEdges.len(), 4);
        assert_eq!(field(&model.axisMarks[0], "text"), "-100");
        assert_eq!(field(&model.details[0], "label"), "Margin");
        // a cell reading does not change what shows
        model.receive(Network::Cell, Ok(snapshot(105.0, vec![cell(1, true, -92.0)])));
        assert_eq!(model.connectedId.to_string(), "wifi7");

        model.setNetworkType("cell".into());
        assert_eq!(model.connectedId.to_string(), "cell1");
        assert_eq!(model.arcs.len(), 1);
        model.setNetworkType("bluetooth".into());
        assert_eq!(model.networkType.to_string(), "cell");
    }

    #[test]
    fn each_network_keeps_its_selection_and_its_error() {
        let mut model = model();
        model.receive(Network::Wifi, Ok(snapshot(100.0, vec![access_point(7, true, -60.0), access_point(8, false, -70.0)])));
        model.selectTrack(1);
        assert_eq!(model.detailsTitle.to_string(), "PCI 2");
        model.setNetworkType("wifi".into());
        assert!(!model.hasSelection);
        model.selectTrack(1);
        assert_eq!(model.detailsTitle.to_string(), "wifi8");
        model.receive(Network::Cell, Err("no modem".to_owned()));
        assert_eq!(model.error.to_string(), "");
        model.setNetworkType("cell".into());
        assert_eq!(model.detailsTitle.to_string(), "PCI 2");
        assert_eq!(model.error.to_string(), "no modem");
        model.receive(Network::Wifi, Err("Wifi is off".to_owned()));
        assert_eq!(model.error.to_string(), "no modem");
        model.setNetworkType("wifi".into());
        assert_eq!(model.detailsTitle.to_string(), "wifi8");
        assert_eq!(model.error.to_string(), "Wifi is off");
    }

    #[test]
    fn quality_is_what_the_charts_draw() {
        let mut model = MastModel::default();
        model.setViewSize(1000.0, 500.0);
        assert_eq!(model.plotted.to_string(), "quality");
        assert_eq!(model.colored.to_string(), "strength");
        assert_eq!(field(&model.axisMarks[0], "text"), "-25");
        assert_eq!(model.axisName.to_string(), "quality (dB)");
        let mut without = cell(2, false, -100.0);
        without.quality = None;
        model.receive(Network::Cell, Ok(snapshot(0.0, vec![cell(1, true, -44.0), without])));
        // the one without quality is not drawn, and is still in the details when selected
        assert_eq!(model.arcs.len(), 1);
        assert_eq!(field(&model.arcs[0], "sweep"), "0.5");
        assert_eq!(field(&model.arcs[0], "bucket"), "7");
        model.selectTrack(1);
        assert_eq!(model.detailsTitle.to_string(), "PCI 2");
        model.setNetworkType("wifi".into());
        assert_eq!(field(&model.axisMarks[1], "text"), "10");
    }

    #[test]
    fn the_channel_can_be_drawn_instead_of_the_quality() {
        let mut model = MastModel::default();
        model.setViewSize(1000.0, 500.0);
        let mut low = cell(1, true, -44.0);
        low.frequency = Some(796.0);
        let mut high = cell(2, false, -100.0);
        high.frequency = Some(2650.0);
        high.quality = None;
        model.receive(Network::Cell, Ok(snapshot(0.0, vec![low, high])));
        assert_eq!(model.arcs.len(), 1);

        model.setPlotted("channel".into());
        assert_eq!(model.plotted.to_string(), "channel");
        assert_eq!(model.colored.to_string(), "strength");
        assert_eq!(field(&model.axisMarks[0], "text"), "700");
        assert_eq!(model.axisName.to_string(), "frequency (MHz)");
        // both have a channel: each arc is the part of the axis its channel takes, the higher one
        // further around. strength still gives the color
        assert_eq!(model.arcs.len(), 2);
        assert_eq!(field(&model.arcs[0], "text"), "cell1");
        assert_eq!(field(&model.arcs[0], "bucket"), "7");
        assert_eq!(field(&model.arcs[1], "text"), "PCI 2");
        let number = |arc: usize, name: &str| field(&model.arcs[arc], name).parse::<f64>().unwrap();
        assert!(number(0, "from") > 0.0 && number(0, "from") < number(0, "sweep"));
        assert!(number(1, "from") > number(0, "sweep"));
        model.setPlotted("nothing".into());
        assert_eq!(model.plotted.to_string(), "channel");
        model.setPlotted("quality".into());
        assert_eq!(model.arcs.len(), 1);
    }

    #[test]
    fn a_latency_without_reply_says_so() {
        let mut model = MastModel::default();
        let mut now = snapshot(0.0, vec![cell(1, true, -90.0)]);
        now.latency = Some(f64::INFINITY);
        model.receive(Network::Cell, Ok(now));
        assert_eq!(model.latency.to_string(), "no reply");
        model.receive(Network::Cell, Ok(snapshot(5.0, vec![cell(1, true, -90.0)])));
        assert_eq!(model.latency.to_string(), "");
    }

    /// a model keeping its recordings in a folder of the test
    fn recording(test: &str) -> (MastModel, crate::history::record::tests::Scratch) {
        let scratch = crate::history::record::tests::Scratch::new(test);
        let mut model = model();
        model.folder = scratch.0.clone();
        (model, scratch)
    }

    #[test]
    fn a_recording_is_saved_and_listed() {
        let (mut model, _scratch) = recording("model-save");
        assert!(model.recordNameValid("walk".into()));
        assert!(!model.recordNameValid("a/b".into()));
        assert!(!model.recordExists("walk".into()));
        assert!(model.saveRecord(" walk ".into()));
        assert!(model.recordExists("walk".into()));
        assert_eq!(model.records.len(), 1);
        assert_eq!(field(&model.records[0], "name"), "walk");
        assert!(field(&model.records[0], "size").ends_with(" kB"));
        assert_eq!(model.notice.to_string(), "");
        assert!(!model.viewing);
        assert!(model.deleteRecord("walk".into()));
        assert_eq!(model.records.len(), 0);
    }

    #[test]
    fn a_failure_is_told() {
        let (mut model, _scratch) = recording("model-fail");
        assert!(!model.saveRecord("a/b".into()));
        assert!(model.notice.to_string() != "");
        assert!(!model.openRecord("nothing".into()));
        assert!(model.notice.to_string().contains("nothing"));
        assert!(!model.viewing);
        // until the next thing that works
        assert!(model.saveRecord("walk".into()));
        assert_eq!(model.notice.to_string(), "");
    }

    #[test]
    fn a_recording_shows_while_recording_goes_on() {
        let (mut model, _scratch) = recording("model-view");
        assert!(model.saveRecord("walk".into()));
        // the live recording goes on with another cell, and a window that was moved
        model.selectTrack(1);
        model.zoom(0.1, 0.5);
        model.pan(0.5);
        assert!(!model.following);
        for step in 21..=40 {
            model.receive(Network::Cell, Ok(snapshot(step as f64 * 5.0, vec![cell(3, true, -70.0)])));
        }
        assert_eq!(model.connectedId.to_string(), "cell3");

        assert!(model.openRecord("walk".into()));
        assert!(model.viewing);
        assert_eq!(model.recordName.to_string(), "walk");
        assert!(model.recordSaved > 0.0);
        assert_eq!(model.connectedId.to_string(), "cell1");
        assert_eq!(model.connectedStrength.to_string(), "-92 dBm");
        assert_eq!(model.arcs.len(), 2);
        assert_eq!(model.address.to_string(), "10.0.0.1");
        assert_eq!(model.latency.to_string(), "");
        assert!(model.following);
        assert!(!model.hasSelection);

        // what is received meanwhile is recorded, and does not show
        let ticks = model.timeTicks.len();
        model.receive(Network::Cell, Ok(snapshot(205.0, vec![cell(4, true, -60.0)])));
        model.receive(Network::Cell, Err("no modem".to_owned()));
        assert_eq!(model.connectedId.to_string(), "cell1");
        assert_eq!(model.timeTicks.len(), ticks);
        assert_eq!(model.error.to_string(), "");
        model.selectTrack(0);
        assert_eq!(model.detailsTitle.to_string(), "cell1");

        model.closeRecord();
        assert!(!model.viewing);
        assert_eq!(model.recordName.to_string(), "");
        assert_eq!(model.connectedId.to_string(), "cell4");
        assert_eq!(model.error.to_string(), "no modem");
        // as it was looked at before
        assert!(!model.following);
        assert_eq!(model.detailsTitle.to_string(), "PCI 2");
        assert!(model.hasSelection);
    }

    #[test]
    fn a_recording_has_every_network() {
        let (mut model, _scratch) = recording("model-networks");
        model.receive(Network::Wifi, Ok(snapshot(100.0, vec![access_point(1, true, -50.0)])));
        assert!(model.saveRecord("both".into()));
        model.receive(Network::Wifi, Ok(snapshot(160.0, vec![access_point(1, true, -50.0), access_point(2, false, -70.0)])));
        assert!(model.openRecord("both".into()));
        model.setNetworkType("wifi".into());
        assert_eq!(model.arcs.len(), 1);
        model.closeRecord();
        assert_eq!(model.arcs.len(), 2);
    }
}

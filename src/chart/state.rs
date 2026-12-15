//! current state chart: rings with one arc per access point.
//!
//! lengths are in units of the chart radius, angles in turns: 0 at the top, clockwise

use std::f64::consts::TAU;

use super::Metric;
use crate::history::History;

/// radius of the empty disc in the middle
pub const CENTRE: f64 = 0.24;
/// where the axis starts, and every arc but those of channels: the bottom
pub const START: f64 = 0.5;
/// part of its ring an arc takes when the phone is not attached to it
const THIN: f64 = 0.5;

/// inner and outer radius of a ring, out of `rings`
pub fn ring_radii(ring: usize, rings: usize) -> (f64, f64) {
    let width = (1.0 - CENTRE) / rings.max(1) as f64;
    (CENTRE + width * ring as f64, CENTRE + width * (ring + 1) as f64)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Arc {
    pub track: usize,
    pub ring: usize,
    pub inner: f64,
    pub outer: f64,
    /// where the arc starts, from the bottom, clockwise, in turns: 0 but for a channel
    pub from: f64,
    /// where it ends, counted the same way
    pub sweep: f64,
    /// what its identifier points to: its end, the middle of a channel
    pub tip: f64,
    /// what gives its color, 0 to 1
    pub shade: Option<f64>,
    pub connected: bool,
    pub text: String,
}

/// where the identifier of an arc goes
#[derive(Clone, Debug, PartialEq)]
pub struct Tag {
    pub arc: usize,
    /// angle of the text, on a circle around the chart
    pub turn: f64,
    /// what the arrow points to: the end of the arc
    pub tip_turn: f64,
    pub tip_radius: f64,
}

/// the access points of the newest snapshot: `metric` gives the length of their arcs, from the
/// bottom. a channel is drawn as the part of the axis it takes instead. one without the metric has
/// no arc
pub fn layout(history: &History, metric: Metric) -> Vec<Arc> {
    let mut arcs: Vec<Arc> = history
        .tracks
        .iter()
        .enumerate()
        .filter(|(_, track)| history.current(track))
        .filter_map(|(index, track)| {
            let strength = track.last.strength?;
            let ring = track.key.tech.ring();
            let (inner, outer) = ring_radii(ring, history.kind.rings().len());
            let margin = if track.last.connected { 0.0 } else { (outer - inner) * (1.0 - THIN) / 2.0 };
            let (from, sweep) = match metric {
                Metric::Channel => super::channel_span(history.kind, track.key.tech, track.last.frequency?),
                _ => (0.0, metric.of(history.kind, strength, track.last.quality, track.last.frequency)?),
            };
            Some(Arc {
                track: index,
                ring,
                inner: inner + margin,
                outer: outer - margin,
                from,
                sweep,
                tip: if metric == Metric::Channel { (from + sweep) / 2.0 } else { sweep },
                shade: metric.other().of(history.kind, strength, track.last.quality, track.last.frequency),
                connected: track.last.connected,
                text: track.id().to_owned(),
            })
        })
        .collect();
    // longest first, so shorter ones are drawn over them
    arcs.sort_by(|a, b| (b.sweep - b.from).total_cmp(&(a.sweep - a.from)));
    arcs
}

/// part of the gap two identifiers need on the sides of the chart, where they are one above the
/// other, of the one they need at its top and bottom, where they are side by side
const SIDE: f64 = 0.3;

/// gap identifiers need around this angle, of `gap` at the top and the bottom
fn gap_at(turn: f64, gap: f64) -> f64 {
    gap * (SIDE + (1.0 - SIDE) * (turn * TAU).cos().abs())
}

/// one identifier per arc, moved as little as it takes for two not to be written over one another,
/// those pointing to the same place spread on both sides of it:
/// never closer than `gap` turns at the top and bottom of the chart, less on its sides where they
/// are one above the other
pub fn tags(arcs: &[Arc], gap: f64) -> Vec<Tag> {
    let mut tags: Vec<Tag> = arcs
        .iter()
        .enumerate()
        .map(|(index, arc)| {
            let end = (START + arc.tip).rem_euclid(1.0);
            Tag { arc: index, turn: end, tip_turn: end, tip_radius: (arc.inner + arc.outer) / 2.0 }
        })
        .collect();
    if tags.len() < 2 {
        return tags;
    }
    let gap = gap.min(1.0 / tags.len() as f64);
    // angles from the bottom, where arcs start, so the order around the chart is the order of lengths
    let from_start = |turn: f64| (turn - START).rem_euclid(1.0);
    tags.sort_by(|a, b| from_start(a.turn).total_cmp(&from_start(b.turn)));
    let wanted: Vec<f64> = tags.iter().map(|tag| from_start(tag.turn)).collect();
    let mut places = wanted.clone();
    // (the gaps depend on where identifiers end up: a few rounds settle them)
    for _ in 0..4 {
        // room taken before each identifier by those preceding it
        let mut before = vec![0.0; places.len()];
        for index in 1..places.len() {
            before[index] = before[index - 1] + gap_at((places[index - 1] + places[index]) / 2.0 + START, gap);
        }
        // identifiers too close are moved together, as little as possible: each group is centred
        // on what its identifiers point to. groups are (sum, count) of places less the room before
        let mut groups: Vec<(f64, usize)> = Vec::new();
        for index in 0..places.len() {
            groups.push((wanted[index] - before[index], 1));
            while groups.len() > 1 {
                let (last, previous) = (groups[groups.len() - 1], groups[groups.len() - 2]);
                if previous.0 / previous.1 as f64 <= last.0 / last.1 as f64 {
                    break;
                }
                groups.pop();
                *groups.last_mut().unwrap() = (previous.0 + last.0, previous.1 + last.1);
            }
        }
        let mut index = 0;
        for (sum, count) in groups {
            for _ in 0..count {
                places[index] = sum / count as f64 + before[index];
                index += 1;
            }
        }
    }
    // a full turn of them: the last ones do not come back over the first
    let last = places.len() - 1;
    let most = places[0] + 1.0 - gap_at(places[0] + START, gap);
    if places[last] > most {
        let scale = (most - places[0]) / (places[last] - places[0]);
        let first = places[0];
        for place in &mut places {
            *place = first + (*place - first) * scale;
        }
    }
    for (tag, place) in tags.iter_mut().zip(places) {
        tag.turn = (place + START).rem_euclid(1.0);
    }
    tags
}

/// angle of a point seen from the centre, y pointing down
pub fn turn_of(x: f64, y: f64) -> f64 {
    (x.atan2(-y) / TAU).rem_euclid(1.0)
}

/// the arc under a point: the shortest of those passing there, as it is the one drawn on top.
/// a thin arc answers on the whole width of its ring, one of `rings`
pub fn hit(arcs: &[Arc], rings: usize, x: f64, y: f64) -> Option<usize> {
    let radius = x.hypot(y);
    let along = (turn_of(x, y) - START).rem_euclid(1.0);
    arcs.iter()
        .enumerate()
        .filter(|(_, arc)| {
            let (inner, outer) = ring_radii(arc.ring, rings);
            radius >= inner && radius <= outer && along >= arc.from && along <= arc.sweep
        })
        .min_by(|(_, a), (_, b)| (a.sweep - a.from).total_cmp(&(b.sweep - b.from)))
        .map(|(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::tests::{cell, snapshot};
    const STRENGTH_MIN: f64 = -140.0;
    const STRENGTH_MAX: f64 = -44.0;
    const RINGS: usize = 4;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    fn sample() -> History {
        let mut history = History::default();
        let span = STRENGTH_MAX - STRENGTH_MIN;
        history.push(snapshot(0.0, vec![cell(9, false, STRENGTH_MAX)]));
        history.push(snapshot(
            5.0,
            vec![cell(1, true, STRENGTH_MIN + span * 0.25), cell(2, false, STRENGTH_MIN + span * 0.75)],
        ));
        history
    }

    #[test]
    fn rings_fill_the_chart() {
        assert!(close(ring_radii(0, RINGS).0, CENTRE));
        assert!(close(ring_radii(RINGS - 1, RINGS).1, 1.0));
        assert!(close(ring_radii(1, RINGS).1, ring_radii(2, RINGS).0));
    }

    #[test]
    fn only_what_is_seen_now_has_an_arc() {
        let arcs = layout(&sample(), Metric::Strength);
        assert_eq!(arcs.len(), 2);
        // longest first
        assert!(close(arcs[0].sweep, 0.75));
        assert!(close(arcs[1].sweep, 0.25));
        assert_eq!(arcs[1].text, "cell1");
        assert_eq!(arcs[0].ring, 2);
    }

    #[test]
    fn the_connected_arc_takes_its_whole_ring() {
        let arcs = layout(&sample(), Metric::Strength);
        let (inner, outer) = ring_radii(2, RINGS);
        assert!(arcs[1].connected);
        assert!(close(arcs[1].inner, inner) && close(arcs[1].outer, outer));
        assert!(arcs[0].inner > inner && arcs[0].outer < outer);
    }

    #[test]
    fn angles_start_at_the_top() {
        assert!(close(turn_of(0.0, -1.0), 0.0));
        assert!(close(turn_of(1.0, 0.0), 0.25));
        assert!(close(turn_of(0.0, 1.0), 0.5));
        assert!(close(turn_of(-1.0, 0.0), 0.75));
    }

    #[test]
    fn the_shortest_arc_under_the_point_is_hit() {
        let arcs = layout(&sample(), Metric::Strength);
        let radius = (ring_radii(2, RINGS).0 + ring_radii(2, RINGS).1) / 2.0;
        // left of the chart: a quarter turn after the bottom, both arcs pass there
        assert_eq!(hit(&arcs, RINGS, -radius * 0.95, radius * 0.3), Some(1));
        // top: only the long one
        assert_eq!(hit(&arcs, RINGS, 0.01, -radius), Some(0));
        // lower right: past the end of both
        assert_eq!(hit(&arcs, RINGS, radius * 0.7, radius * 0.7), None);
        // other rings and the centre are empty
        assert_eq!(hit(&arcs, RINGS, 0.0, 0.0), None);
        assert_eq!(hit(&arcs, RINGS, 0.01, -(ring_radii(0, RINGS).0 + 0.02)), None);
    }

    #[test]
    fn identifiers_point_to_the_end_of_their_arc() {
        let arcs = layout(&sample(), Metric::Strength);
        let tags = tags(&arcs, 0.05);
        assert_eq!(tags.len(), 2);
        let short = tags.iter().find(|tag| tag.arc == 1).unwrap();
        assert!(close(short.tip_turn, 0.75));
        assert!(close(short.turn, 0.75));
        assert!(close(short.tip_radius, (ring_radii(2, RINGS).0 + ring_radii(2, RINGS).1) / 2.0));
    }

    #[test]
    fn identifiers_are_pushed_apart() {
        let mut history = History::default();
        history.push(snapshot(
            0.0,
            (0..5).map(|code| cell(code, code == 0, -90.0 - code as f64 * 0.1)).collect(),
        ));
        let arcs = layout(&history, Metric::Strength);
        let gap = 0.06;
        let tags = tags(&arcs, gap);
        let mut turns: Vec<f64> = tags.iter().map(|tag| (tag.turn - START).rem_euclid(1.0)).collect();
        turns.sort_by(f64::total_cmp);
        // (these are near the top of the chart: about the whole gap; less on its sides)
        for pair in turns.windows(2) {
            let needed = gap_at(pair[0] + START, gap).min(gap_at(pair[1] + START, gap));
            assert!(pair[1] - pair[0] >= needed - 1e-3, "{turns:?}");
            assert!(pair[1] - pair[0] <= gap + 1e-9, "{turns:?}");
        }
        // spread on both sides of what they point to
        let ends: f64 = arcs.iter().map(|arc| arc.sweep).sum::<f64>() / arcs.len() as f64;
        assert!((turns.iter().sum::<f64>() / turns.len() as f64 - ends).abs() < 1e-3, "{turns:?}");
        assert!(close(gap_at(0.0, gap), gap) && close(gap_at(0.5, gap), gap));
        assert!(close(gap_at(0.25, gap), gap * SIDE) && close(gap_at(0.75, gap), gap * SIDE));
        // arrows still point to the real ends
        for tag in &tags {
            assert!(close(tag.tip_turn, (START + arcs[tag.arc].sweep).rem_euclid(1.0)));
        }
    }

    #[test]
    fn a_channel_is_an_arc_around_its_place() {
        let mut history = History::default();
        let mut low = cell(1, true, -90.0);
        low.frequency = Some(796.0);
        let mut high = cell(2, false, -100.0);
        high.frequency = Some(2650.0);
        // (no channel known: no arc)
        let mut unknown = cell(3, false, -100.0);
        unknown.frequency = None;
        history.push(snapshot(0.0, vec![low, high, unknown]));
        let arcs = layout(&history, Metric::Channel);
        assert_eq!(arcs.len(), 2);
        let (low, high) = (&arcs[0], &arcs[1]);
        // not from the start of the axis, and the higher channel further around
        assert!(low.from > 0.0 && low.sweep > low.from);
        assert!(high.from > low.sweep);
        assert!(close(low.tip, (low.from + low.sweep) / 2.0));
        // its identifier points to its middle
        let tags = tags(&arcs, 0.01);
        assert!(close(tags[0].tip_turn, (START + low.tip).rem_euclid(1.0)));
        // touched on the arc only, not between the start of the axis and it
        let radius = (low.inner + low.outer) / 2.0;
        let point = |along: f64| {
            let angle = (START + along) * TAU;
            (radius * angle.sin(), -radius * angle.cos())
        };
        let (x, y) = point(low.tip);
        assert_eq!(hit(&arcs, RINGS, x, y), Some(0));
        let (x, y) = point(low.from / 2.0);
        assert_eq!(hit(&arcs, RINGS, x, y), None);
    }
}

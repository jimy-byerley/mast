//! current state chart: rings with one arc per access point.
//!
//! lengths are in units of the chart radius, angles in turns: 0 at the top, clockwise

use std::f64::consts::TAU;

use super::Metric;
use crate::history::History;

/// radius of the empty disc in the middle
pub const CENTRE: f64 = 0.24;
/// where every arc starts: the bottom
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
    /// length of the arc from the bottom, clockwise, in turns
    pub sweep: f64,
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

/// the access points of the newest snapshot: `metric` gives the length of their arcs.
/// one without it has no arc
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
            Some(Arc {
                track: index,
                ring,
                inner: inner + margin,
                outer: outer - margin,
                sweep: metric.of(history.kind, strength, track.last.quality, track.last.frequency)?,
                shade: metric.other().of(history.kind, strength, track.last.quality, track.last.frequency),
                connected: track.last.connected,
                text: track.id().to_owned(),
            })
        })
        .collect();
    // longest first, so shorter ones are drawn over them
    arcs.sort_by(|a, b| b.sweep.total_cmp(&a.sweep));
    arcs
}

/// one identifier per arc, pushed apart so that two are never closer than `gap` turns
pub fn tags(arcs: &[Arc], gap: f64) -> Vec<Tag> {
    let mut tags: Vec<Tag> = arcs
        .iter()
        .enumerate()
        .map(|(index, arc)| {
            let end = (START + arc.sweep).rem_euclid(1.0);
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
    let mut places: Vec<f64> = tags.iter().map(|tag| from_start(tag.turn)).collect();
    for _ in 0..8 {
        // push forward what is too close to what precedes, then back what went past the full turn
        for index in 1..places.len() {
            places[index] = places[index].max(places[index - 1] + gap);
        }
        let last = places.len() - 1;
        places[last] = places[last].min(places[0] + 1.0 - gap);
        for index in (0..last).rev() {
            places[index] = places[index].min(places[index + 1] - gap);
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
            radius >= inner && radius <= outer && along <= arc.sweep
        })
        .min_by(|(_, a), (_, b)| a.sweep.total_cmp(&b.sweep))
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
        for pair in turns.windows(2) {
            assert!(pair[1] - pair[0] >= gap - 1e-9, "{turns:?}");
        }
        assert!(turns[turns.len() - 1] - turns[0] <= 1.0 - gap + 1e-9);
        // arrows still point to the real ends
        for tag in &tags {
            assert!(close(tag.tip_turn, (START + arcs[tag.arc].sweep).rem_euclid(1.0)));
        }
    }
}

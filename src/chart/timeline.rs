//! timeline chart: one line per access point, its strength or its quality over time.
//!
//! positions are fractions: of the time window (0 oldest, 1 newest) and of the scale of what is
//! drawn (0 worst, 1 best; called `strength` below whatever it is). the other one of strength and
//! quality gives the color. QML puts time along the long side of the screen

use super::{bucket, Metric};
use crate::history::History;

/// a piece of line drawn in one go: same color and same width all along
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub track: usize,
    pub connected: bool,
    /// color on the scale, -1 for none
    pub bucket: i32,
    /// time and place on the axis of each point
    pub points: Vec<(f64, f64)>,
}

/// text at the newest end of a line, or on it
#[derive(Clone, Debug, PartialEq)]
pub struct Tag {
    pub track: usize,
    pub time: f64,
    pub strength: f64,
    pub text: String,
    /// at the newest end of the line
    pub end: bool,
}

/// round end of a stretch of line the phone was attached to
#[derive(Clone, Debug, PartialEq)]
pub struct Dot {
    pub track: usize,
    pub time: f64,
    pub strength: f64,
    /// color on the quality scale, -1 for none
    pub bucket: i32,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Timeline {
    pub lines: Vec<Line>,
    /// where the phone attached to an access point, and where it left it
    pub dots: Vec<Dot>,
    /// identifier of each access point at the newest end of what is shown of each of its lines
    pub tags: Vec<Tag>,
    /// addresses of the phone, where they changed on the connected line
    pub addresses: Vec<Tag>,
}

/// what shows of the history between the times `start` and `end`.
///
/// `columns` is the number of pixels along time: points falling on the same one are merged.
/// `metric` is drawn along the axis; a reading without it cuts the line
pub fn layout(history: &History, metric: Metric, start: f64, end: f64, columns: usize) -> Timeline {
    let mut timeline = Timeline::default();
    if end <= start {
        return timeline;
    }
    let place = |time: f64| (time - start) / (end - start);
    let columns = columns.max(1) as f64;

    /// a point of the history as it is drawn
    struct Plot {
        time: f64,
        level: f64,
        shade: Option<f64>,
        connected: bool,
    }
    let kind = history.kind;

    for (index, track) in history.tracks.iter().enumerate() {
        let mut segments: Vec<Vec<Plot>> = Vec::new();
        for segment in &track.segments {
            let mut going = false;
            for point in segment {
                let Some(level) = metric.of(kind, point.strength, point.quality, point.frequency) else {
                    going = false;
                    continue;
                };
                let plot = Plot { time: point.time, level, shade: metric.other().of(kind, point.strength, point.quality, point.frequency), connected: point.connected };
                match segments.last_mut() {
                    Some(last) if going => last.push(plot),
                    _ => segments.push(vec![plot]),
                }
                going = true;
            }
        }
        for segment in &segments {
            // what is in the window, with one point more on each side so lines reach the edges
            let first = segment.partition_point(|point| point.time < start).saturating_sub(1);
            let last = (segment.partition_point(|point| point.time <= end) + 1).min(segment.len());
            let shown = &segment[first..last];
            if shown.is_empty() || shown[shown.len() - 1].time < start || shown[0].time > end {
                continue;
            }

            let mut line: Option<Line> = None;
            let mut column = f64::NEG_INFINITY;
            let mut previous = (0.0, 0.0);
            for (rank, point) in shown.iter().enumerate() {
                let position = (place(point.time), point.level);
                let color = bucket(point.shade);
                let same = line.as_ref().map_or(false, |line| line.connected == point.connected && line.bucket == color);
                if same {
                    // several points on one pixel: only the first and the last of the segment matter
                    let here = (position.0 * columns).floor();
                    if here == column && rank + 1 < shown.len() {
                        continue;
                    }
                    column = here;
                    line.as_mut().unwrap().points.push(position);
                } else {
                    // a piece ends where the next one starts, so the line has no hole. the wide piece
                    // of a connection ends at its last reading: the way to the next one is not wide
                    let mut points = vec![position];
                    if let Some(mut done) = line.take() {
                        if done.connected && !point.connected {
                            points.insert(0, previous);
                        } else {
                            done.points.push(position);
                        }
                        timeline.lines.push(done);
                    }
                    column = (position.0 * columns).floor();
                    line = Some(Line { track: index, connected: point.connected, bucket: color, points });
                }
                previous = position;
            }
            timeline.lines.extend(line);

            for (rank, point) in shown.iter().enumerate() {
                let starts = rank == 0 || !shown[rank - 1].connected;
                let ends = rank + 1 == shown.len() || !shown[rank + 1].connected;
                if point.connected && (starts || ends) {
                    timeline.dots.push(Dot {
                        track: index,
                        time: place(point.time),
                        strength: point.level,
                        bucket: bucket(point.shade),
                    });
                }
            }

            // the identifier at the newest end of what shows, on the line
            let last = &shown[shown.len() - 1];
            let level = match shown.len().checked_sub(2).map(|before| &shown[before]) {
                // the line leaves the window: where it crosses its edge
                Some(before) if last.time > end && last.time > before.time => {
                    before.level + (last.level - before.level) * ((end - before.time) / (last.time - before.time)).clamp(0.0, 1.0)
                }
                _ => last.level,
            };
            timeline.tags.push(Tag { track: index, time: place(last.time.min(end)), strength: level, text: track.id().to_owned(), end: true });
        }
    }

    for (time, address) in &history.addresses {
        if *time < start || *time > end {
            continue;
        }
        // on the line connected at that time
        let on = history.tracks.iter().enumerate().find_map(|(index, track)| {
            let point = track.segments.iter().flatten().find(|point| point.time >= *time)?;
            let level = metric.of(kind, point.strength, point.quality, point.frequency)?;
            (point.connected && point.time - time < kind.max_step()).then_some((index, level))
        });
        if let Some((track, strength)) = on {
            timeline.addresses.push(Tag { track, time: place(*time), strength, text: address.clone(), end: false });
        }
    }
    timeline
}

/// the track whose line passes closest to a point, within `reach` pixels.
///
/// `x` is along time and `y` along strength, both fractions; `width` and `height` are the sizes
/// in pixels of these two directions
pub fn hit(lines: &[Line], x: f64, y: f64, width: f64, height: f64, reach: f64) -> Option<usize> {
    let mut best: Option<(f64, usize)> = None;
    for line in lines {
        let mut distance = f64::INFINITY;
        if let [only] = line.points.as_slice() {
            distance = ((only.0 - x) * width).hypot((only.1 - y) * height);
        }
        for pair in line.points.windows(2) {
            let (ax, ay) = (pair[0].0 * width, pair[0].1 * height);
            let (bx, by) = (pair[1].0 * width, pair[1].1 * height);
            let (px, py) = (x * width, y * height);
            let (dx, dy) = (bx - ax, by - ay);
            let length = dx * dx + dy * dy;
            let along = if length > 0.0 { (((px - ax) * dx + (py - ay) * dy) / length).clamp(0.0, 1.0) } else { 0.0 };
            distance = distance.min((px - ax - along * dx).hypot(py - ay - along * dy));
        }
        if distance <= reach && best.map_or(true, |(nearest, _)| distance < nearest) {
            best = Some((distance, line.track));
        }
    }
    best.map(|(_, track)| track)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::tests::{cell, snapshot};
    const STRENGTH_MIN: f64 = -140.0;
    const STRENGTH_MAX: f64 = -44.0;

    const MIDDLE: f64 = (STRENGTH_MIN + STRENGTH_MAX) / 2.0;

    fn steady() -> History {
        let mut history = History::default();
        for step in 0..=20 {
            history.push(snapshot(step as f64 * 5.0, vec![cell(1, true, MIDDLE), cell(2, false, STRENGTH_MIN)]));
        }
        history
    }

    #[test]
    fn positions_are_fractions_of_the_window() {
        let timeline = layout(&steady(), Metric::Strength, 0.0, 100.0, 1000);
        assert_eq!(timeline.lines.len(), 2);
        let line = &timeline.lines[0];
        assert!(line.connected);
        assert_eq!(line.points.len(), 21);
        assert_eq!(line.points[0], (0.0, 0.5));
        assert_eq!(line.points[20], (1.0, 0.5));
        assert_eq!(timeline.lines[1].points[0], (0.0, 0.0));
        assert!(!timeline.lines[1].connected);
        assert_eq!(timeline.dots.len(), 2);
        assert!(timeline.dots.iter().all(|dot| dot.track == 0 && dot.strength == 0.5));
    }

    #[test]
    fn points_of_one_pixel_are_merged() {
        let timeline = layout(&steady(), Metric::Strength, 0.0, 100.0, 4);
        let line = &timeline.lines[0];
        assert!(line.points.len() <= 6, "{}", line.points.len());
        assert_eq!(line.points[0].0, 0.0);
        assert_eq!(line.points[line.points.len() - 1].0, 1.0);
    }

    #[test]
    fn lines_reach_the_edges_of_the_window() {
        let timeline = layout(&steady(), Metric::Strength, 22.0, 58.0, 1000);
        let line = &timeline.lines[0];
        assert!(line.points[0].0 < 0.0);
        assert!(line.points[line.points.len() - 1].0 > 1.0);
        // the identifier stays inside, at the newest end
        let tags: Vec<&Tag> = timeline.tags.iter().filter(|tag| tag.track == 0).collect();
        assert_eq!(tags.len(), 1);
        assert_eq!((tags[0].time, tags[0].end), (1.0, true));
        assert_eq!(tags[0].text, "cell1");
        assert_eq!(tags[0].strength, 0.5);
    }

    #[test]
    fn nothing_shows_out_of_the_window() {
        let timeline = layout(&steady(), Metric::Strength, 500.0, 600.0, 1000);
        assert!(timeline.lines.is_empty());
        assert!(timeline.tags.is_empty());
    }

    #[test]
    fn a_line_is_cut_where_the_connection_changes() {
        let mut history = History::default();
        for step in 0..10 {
            history.push(snapshot(step as f64 * 5.0, vec![cell(1, step < 5, MIDDLE)]));
        }
        let timeline = layout(&history, Metric::Strength, 0.0, 45.0, 1000);
        assert_eq!(timeline.lines.len(), 2);
        assert!(timeline.lines[0].connected);
        assert!(!timeline.lines[1].connected);
        // the pieces touch
        assert_eq!(timeline.lines[0].points.last(), timeline.lines[1].points.first());
        // still one line: one identifier
        assert_eq!(timeline.tags.len(), 1);
        // the connected stretch has a dot at each end
        let dots: Vec<f64> = timeline.dots.iter().map(|dot| dot.time).collect();
        assert_eq!(dots, [0.0, 20.0 / 45.0]);
    }

    #[test]
    fn each_segment_has_its_identifiers() {
        let mut history = History::default();
        for step in 0..12 {
            let mut cells = vec![cell(1, true, MIDDLE)];
            if !(4..8).contains(&step) {
                cells.push(cell(2, false, STRENGTH_MIN));
            }
            history.push(snapshot(step as f64 * 5.0, cells));
        }
        let timeline = layout(&history, Metric::Strength, 0.0, 55.0, 1000);
        let ends: Vec<f64> = timeline.tags.iter().filter(|tag| tag.track == 1).map(|tag| tag.time).collect();
        assert_eq!(ends, [15.0 / 55.0, 1.0]);
        assert_eq!(timeline.lines.iter().filter(|line| line.track == 1).count(), 2);
    }

    #[test]
    fn quality_can_be_drawn_and_strength_gives_the_color() {
        let mut history = History::default();
        for step in 0..6 {
            let mut reading = cell(1, true, STRENGTH_MAX);
            // no quality in the middle
            reading.quality = if step == 2 || step == 3 { None } else { Some(0.25) };
            history.push(snapshot(step as f64 * 5.0, vec![reading]));
        }
        let timeline = layout(&history, Metric::Quality, 0.0, 25.0, 1000);
        // the line is cut where there is nothing to draw
        assert_eq!(timeline.lines.len(), 2);
        assert_eq!(timeline.tags.len(), 2);
        assert_eq!(timeline.lines[0].points, [(0.0, 0.25), (0.2, 0.25)]);
        assert_eq!(timeline.lines[1].points, [(0.8, 0.25), (1.0, 0.25)]);
        assert_eq!(timeline.lines[0].bucket, bucket(Some(1.0)));
    }

    #[test]
    fn address_changes_are_on_the_connected_line() {
        let mut history = History::default();
        for step in 0..10 {
            let mut now = snapshot(step as f64 * 5.0, vec![cell(2, false, STRENGTH_MIN), cell(1, true, MIDDLE)]);
            now.address = Some(if step < 6 { "10.0.0.1" } else { "10.0.0.2" }.to_owned());
            history.push(now);
        }
        let timeline = layout(&history, Metric::Strength, 0.0, 45.0, 1000);
        assert_eq!(timeline.addresses.len(), 2);
        assert_eq!(timeline.addresses[1].text, "10.0.0.2");
        assert_eq!(timeline.addresses[1].track, 1);
        assert_eq!(timeline.addresses[1].strength, 0.5);
        assert!((timeline.addresses[1].time - 30.0 / 45.0).abs() < 1e-9);
    }

    #[test]
    fn the_nearest_line_is_hit() {
        let timeline = layout(&steady(), Metric::Strength, 0.0, 100.0, 1000);
        assert_eq!(hit(&timeline.lines, 0.5, 0.52, 1000.0, 500.0, 20.0), Some(0));
        assert_eq!(hit(&timeline.lines, 0.5, 0.03, 1000.0, 500.0, 20.0), Some(1));
        assert_eq!(hit(&timeline.lines, 0.5, 0.25, 1000.0, 500.0, 20.0), None);
    }

    #[test]
    fn the_wide_piece_ends_at_the_last_connected_reading() {
        let mut history = History::default();
        for step in 0..=4 {
            history.push(snapshot(step as f64 * 5.0, vec![cell(1, step == 1 || step == 2, MIDDLE)]));
        }
        let timeline = layout(&history, Metric::Strength, 0.0, 20.0, 1000);
        let pieces: Vec<(bool, f64, f64)> =
            timeline.lines.iter().map(|line| (line.connected, line.points[0].0, line.points[line.points.len() - 1].0)).collect();
        // wide from the reading it attached at to the last one it was attached at
        assert_eq!(pieces, vec![(false, 0.0, 0.25), (true, 0.25, 0.5), (false, 0.5, 1.0)]);
    }
}

//! what the user looks at: which chart, which part of the time, which access point. no Qt here

use crate::source::ApKey;

/// shortest and longest time the timeline can show, seconds
pub const SPAN_MIN: f64 = 60.0;
pub const SPAN_MAX: f64 = crate::history::KEPT;
const SPAN_START: f64 = 600.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chart {
    Timeline,
    State,
}

#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub chart: Chart,
    /// length of the time window, seconds
    pub span: f64,
    /// end of the time window. none when it follows the newest point
    pub end: Option<f64>,
    pub selected: Option<ApKey>,
    /// pixels of the timeline along time and along strength
    pub length: f64,
    pub breadth: f64,
}

impl Default for View {
    fn default() -> Self {
        View { chart: Chart::Timeline, span: SPAN_START, end: None, selected: None, length: 1.0, breadth: 1.0 }
    }
}

impl View {
    /// start and end of the time window, `latest` being the time of the newest point
    pub fn window(&self, latest: f64) -> (f64, f64) {
        let end = self.end.unwrap_or(latest);
        (end - self.span, end)
    }

    pub fn following(&self) -> bool {
        self.end.is_none()
    }

    /// move the window by a fraction of its length, positive towards the past.
    /// `earliest` and `latest` are the times of the oldest and newest points
    pub fn pan(&mut self, fraction: f64, earliest: f64, latest: f64) {
        let end = self.window(latest).1 - fraction * self.span;
        self.place(end, earliest, latest);
    }

    /// multiply the length of the window by `factor`, the time at the fraction `anchor` of the
    /// window staying where it is
    pub fn zoom(&mut self, factor: f64, anchor: f64, earliest: f64, latest: f64) {
        if !(factor > 0.0) {
            return;
        }
        let (start, end) = self.window(latest);
        let fixed = start + anchor.clamp(0.0, 1.0) * self.span;
        let was_following = self.following();
        self.span = (self.span * factor).clamp(SPAN_MIN, SPAN_MAX);
        if was_following {
            return;
        }
        let end = fixed + (end - fixed) * (self.span / (end - start));
        self.place(end, earliest, latest);
    }

    /// set the end of the window, kept on the recorded times. reaching the newest point follows it
    fn place(&mut self, end: f64, earliest: f64, latest: f64) {
        let oldest = (earliest + self.span).min(latest);
        let end = end.max(oldest);
        self.end = if end >= latest { None } else { Some(end) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_follows_the_newest_point() {
        let view = View::default();
        assert!(view.following());
        assert_eq!(view.window(1000.0), (400.0, 1000.0));
        assert_eq!(view.window(1005.0), (405.0, 1005.0));
    }

    #[test]
    fn panning_to_the_past_stops_following() {
        let mut view = View::default();
        view.pan(0.5, 0.0, 5000.0);
        assert_eq!(view.end, Some(4700.0));
        // new points do not move it
        assert_eq!(view.window(5005.0), (4100.0, 4700.0));
        // back to the newest point: following again
        view.pan(-0.6, 0.0, 5005.0);
        assert!(view.following());
    }

    #[test]
    fn panning_stops_at_the_oldest_point() {
        let mut view = View::default();
        view.pan(100.0, 1000.0, 5000.0);
        assert_eq!(view.window(5000.0), (1000.0, 1600.0));
        // a history shorter than the window cannot be moved
        let mut view = View::default();
        view.pan(0.5, 4900.0, 5000.0);
        assert!(view.following());
    }

    #[test]
    fn zoom_keeps_the_anchor_in_place() {
        let mut view = View::default();
        view.pan(2.0, 0.0, 5000.0);
        let (start, end) = view.window(5000.0);
        let anchor = start + 0.25 * (end - start);
        view.zoom(0.5, 0.25, 0.0, 5000.0);
        let (start, end) = view.window(5000.0);
        assert_eq!(end - start, 300.0);
        assert!((start + 0.25 * (end - start) - anchor).abs() < 1e-9);
    }

    #[test]
    fn zoom_is_bounded_and_keeps_following() {
        let mut view = View::default();
        view.zoom(0.001, 0.5, 0.0, 5000.0);
        assert_eq!(view.span, SPAN_MIN);
        assert!(view.following());
        view.zoom(1e9, 0.5, 0.0, 5000.0);
        assert_eq!(view.span, SPAN_MAX);
        view.zoom(-1.0, 0.5, 0.0, 5000.0);
        assert_eq!(view.span, SPAN_MAX);
    }
}

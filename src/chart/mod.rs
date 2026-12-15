//! chart geometry, computed without Qt: QML only draws what is computed here
pub mod state;
pub mod timeline;

use crate::source::{Network, Tech};

/// what a chart draws of an access point
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Metric {
    Strength,
    Quality,
    Channel,
}

/// what the charts draw along their axis at start
pub const PLOTTED: Metric = Metric::Quality;

/// a mark of the axis: its place from 0 to 1, and its number when it has one
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub position: f64,
    pub text: Option<String>,
}

/// frequencies at the ends of the axis of cell channels, MHz. the scale is logarithmic: the
/// bands under 1 GHz are as many as those above
const CELL_SPAN: (f64, f64) = (600.0, 4000.0);
/// the bands cells use in Europe, MHz. the ones with a number on the axis
const CELL_BANDS: [(f64, bool); 7] =
    [(700.0, true), (800.0, false), (900.0, true), (1800.0, true), (2100.0, false), (2600.0, true), (3500.0, true)];
/// the wifi bands: first and last frequency in MHz, and the part of the axis each takes
const WIFI_BANDS: [(f64, f64, f64, f64); 3] =
    [(2400.0, 2500.0, 0.0, 0.3), (5150.0, 5900.0, 0.3, 0.8), (5925.0, 7125.0, 0.8, 1.0)];
/// frequencies with a number on the axis of wifi channels, MHz. (none near its end: on the state
/// chart the name of the axis is written there)
const WIFI_MARKS: [f64; 8] = [2400.0, 2450.0, 5200.0, 5400.0, 5600.0, 5800.0, 6000.0, 6500.0];

/// part of the axis a channel takes at least, so that the narrow ones can be seen and touched
const NARROWEST: f64 = 0.012;

/// width of a channel, MHz. neither oFono nor ConnMan give it: 2G and 3G have one width, the
/// others are given their narrowest usual one
fn channel_width(tech: Tech) -> f64 {
    match tech {
        Tech::Gsm => 0.2,
        Tech::Umts => 5.0,
        Tech::Lte => 10.0,
        Tech::Nr => 20.0,
        Tech::Wifi24 | Tech::Wifi5 | Tech::Wifi6 => 20.0,
    }
}

/// the part of the channel axis a channel takes around its centre `frequency`: where it starts
/// and ends, 0 to 1
pub fn channel_span(kind: Network, tech: Tech, frequency: f64) -> (f64, f64) {
    let half = channel_width(tech) / 2.0;
    let (from, to) = (channel_fraction(kind, frequency - half), channel_fraction(kind, frequency + half));
    if to - from >= NARROWEST {
        return (from, to);
    }
    // widened around its centre, kept on the axis
    let from = (channel_fraction(kind, frequency) - NARROWEST / 2.0).clamp(0.0, 1.0 - NARROWEST);
    (from, from + NARROWEST)
}

/// place of a frequency on the channel axis, 0 to 1
fn channel_fraction(kind: Network, frequency: f64) -> f64 {
    match kind {
        Network::Cell => {
            let (low, high) = CELL_SPAN;
            ((frequency / low).ln() / (high / low).ln()).clamp(0.0, 1.0)
        }
        Network::Wifi => {
            // each band has its part of the axis
            let (first, last, from, to) =
                WIFI_BANDS.into_iter().find(|(_, last, _, _)| frequency <= *last).unwrap_or(WIFI_BANDS[WIFI_BANDS.len() - 1]);
            from + (to - from) * ((frequency - first) / (last - first)).clamp(0.0, 1.0)
        }
    }
}

impl Metric {
    pub fn name(self) -> &'static str {
        match self {
            Metric::Strength => "strength",
            Metric::Quality => "quality",
            Metric::Channel => "channel",
        }
    }

    pub fn from_name(name: &str) -> Option<Metric> {
        [Metric::Strength, Metric::Quality, Metric::Channel].into_iter().find(|metric| metric.name() == name)
    }

    /// what gives the color when this is drawn: strength, or quality when strength is drawn
    pub fn other(self) -> Metric {
        match self {
            Metric::Strength => Metric::Quality,
            Metric::Quality | Metric::Channel => Metric::Strength,
        }
    }

    /// its value for a reading, from 0 to 1 (worst to best, or lowest to highest channel)
    pub fn of(self, kind: Network, strength: f64, quality: Option<f64>, frequency: Option<f64>) -> Option<f64> {
        match self {
            Metric::Strength => Some(kind.strength_fraction(strength)),
            Metric::Quality => quality.map(|quality| quality.clamp(0.0, 1.0)),
            Metric::Channel => frequency.map(|frequency| channel_fraction(kind, frequency)),
        }
    }

    /// name and unit of its axis, as written on the charts
    pub fn title(self, kind: Network) -> &'static str {
        match (self, kind) {
            (Metric::Strength, _) => "strength (dBm)",
            (Metric::Quality, _) => "quality (dB)",
            (Metric::Channel, _) => "frequency (MHz)",
        }
    }

    /// the marks of its axis
    pub fn marks(self, kind: Network) -> Vec<Mark> {
        let (min, max, step) = match self {
            Metric::Strength => (kind.scale().0, kind.scale().1, 20.0),
            Metric::Quality => {
                let (worst, best) = kind.quality_scale();
                (worst, best, if best - worst > 25.0 { 10.0 } else { 5.0 })
            }
            Metric::Channel => {
                return match kind {
                    // the bands, named by their frequency
                    Network::Cell => CELL_BANDS
                        .into_iter()
                        .map(|(band, named)| Mark { position: channel_fraction(kind, band), text: named.then(|| format!("{band:.0}")) })
                        .collect(),
                    Network::Wifi => WIFI_MARKS
                        .into_iter()
                        .map(|frequency| Mark { position: channel_fraction(kind, frequency), text: Some(format!("{frequency:.0}")) })
                        .collect(),
                }
            }
        };
        // a mark every half step, a number every step
        let half = step / 2.0;
        let mut marks = Vec::new();
        let mut rank = (min / half).ceil();
        while rank * half <= max {
            let value = rank * half;
            marks.push(Mark { position: (value - min) / (max - min), text: (rank % 2.0 == 0.0).then(|| format!("{value:.0}")) });
            rank += 1.0;
        }
        marks
    }
}

/// number of colors the color scale is drawn with
pub const BUCKETS: usize = 8;

/// the colors change over the middle half of the range, for more contrast: under `FROM` all is
/// the worst color, above `TO` all is the best one
const FROM: f64 = 0.25;
const TO: f64 = 0.75;

/// color of a value between 0 and 1, as an index on the scale from worst to best. -1 when there is none
pub fn bucket(quality: Option<f64>) -> i32 {
    match quality {
        Some(quality) => {
            let spread = ((quality - FROM) / (TO - FROM)).clamp(0.0, 1.0);
            ((spread * BUCKETS as f64) as usize).min(BUCKETS - 1) as i32
        }
        None => -1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_change_over_the_middle_half_of_the_range() {
        assert_eq!(bucket(None), -1);
        assert_eq!(bucket(Some(0.0)), 0);
        assert_eq!(bucket(Some(0.25)), 0);
        assert_eq!(bucket(Some(0.5)), 4);
        assert_eq!(bucket(Some(0.74)), 7);
        assert_eq!(bucket(Some(1.0)), 7);
        assert_eq!(bucket(Some(2.0)), 7);
    }

    #[test]
    fn marks_of_the_strength_and_quality_axes() {
        let marks = Metric::Strength.marks(Network::Cell);
        // -140 to -44: a mark every 10, a number every 20
        assert_eq!(marks.len(), 10);
        assert_eq!(marks[0], Mark { position: 0.0, text: Some("-140".to_owned()) });
        assert_eq!(marks[1].text, None);
        assert_eq!(marks[2].text.as_deref(), Some("-120"));
        assert!((marks[2].position - 20.0 / 96.0).abs() < 1e-9);
        let numbers: Vec<String> = Metric::Quality.marks(Network::Wifi).into_iter().filter_map(|mark| mark.text).collect();
        assert_eq!(numbers, ["10", "20", "30", "40"]);
        let numbers: Vec<String> = Metric::Quality.marks(Network::Cell).into_iter().filter_map(|mark| mark.text).collect();
        assert_eq!(numbers, ["-25", "-20", "-15", "-10", "-5"]);
    }

    #[test]
    fn channels_are_placed_by_frequency() {
        let of = |kind, frequency| Metric::Channel.of(kind, -80.0, None, Some(frequency)).unwrap();
        // cells: lower frequencies first, the low bands not squeezed
        assert!(of(Network::Cell, 800.0) < of(Network::Cell, 1800.0));
        assert!(of(Network::Cell, 900.0) - of(Network::Cell, 700.0) > 0.1);
        assert_eq!(of(Network::Cell, 100.0), 0.0);
        // wifi: each band on its part of the axis
        assert!((of(Network::Wifi, 2450.0) - 0.15).abs() < 1e-9);
        assert!(of(Network::Wifi, 5180.0) > 0.3 && of(Network::Wifi, 5825.0) < 0.8);
        assert!(of(Network::Wifi, 6000.0) > 0.8);
        assert_eq!(Metric::Channel.of(Network::Wifi, -80.0, Some(0.5), None), None);
        // strength still gives the color
        assert_eq!(Metric::Channel.other(), Metric::Strength);
        let marks = Metric::Channel.marks(Network::Wifi);
        assert_eq!(marks[1].text.as_deref(), Some("2450"));
        assert_eq!(Metric::Channel.title(Network::Wifi), Metric::Channel.title(Network::Cell));
        assert!(marks.windows(2).all(|pair| pair[0].position < pair[1].position));
        assert_eq!(Metric::Channel.marks(Network::Cell).iter().filter(|mark| mark.text.is_some()).count(), 5);
    }

    #[test]
    fn a_channel_takes_its_width_of_the_axis() {
        // wifi channel 1: 2402 to 2422 MHz of the 100 MHz taking 0.3 of the axis
        let (from, to) = channel_span(Network::Wifi, Tech::Wifi24, 2412.0);
        assert!((from - 0.006).abs() < 1e-9 && (to - 0.066).abs() < 1e-9);
        // channels 1 and 6 do not overlap, 1 and 3 do
        assert!(channel_span(Network::Wifi, Tech::Wifi24, 2437.0).0 > to);
        assert!(channel_span(Network::Wifi, Tech::Wifi24, 2422.0).0 < to);
        // a cell channel is too narrow to see: widened around its place
        let (from, to) = channel_span(Network::Cell, Tech::Lte, 796.0);
        let centre = Metric::Channel.of(Network::Cell, -90.0, None, Some(796.0)).unwrap();
        assert!((to - from - NARROWEST).abs() < 1e-9);
        assert!(((from + to) / 2.0 - centre).abs() < 1e-9);
        // kept on the axis
        let (from, to) = channel_span(Network::Cell, Tech::Nr, 4000.0);
        assert!(from >= 0.0 && (to - 1.0).abs() < 1e-9);
    }
}

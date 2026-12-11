//! chart geometry, computed without Qt: QML only draws what is computed here
pub mod state;
pub mod timeline;

use crate::source::Network;

/// what a chart draws of an access point
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Metric {
    Strength,
    Quality,
}

/// what the charts draw along their axis. the other one gives the color
pub const PLOTTED: Metric = Metric::Quality;

impl Metric {
    pub fn other(self) -> Metric {
        match self {
            Metric::Strength => Metric::Quality,
            Metric::Quality => Metric::Strength,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Metric::Strength => "strength",
            Metric::Quality => "quality",
        }
    }

    /// its value for a reading, from 0 (worst) to 1 (best)
    pub fn of(self, kind: Network, strength: f64, quality: Option<f64>) -> Option<f64> {
        match self {
            Metric::Strength => Some(kind.strength_fraction(strength)),
            Metric::Quality => quality.map(|quality| quality.clamp(0.0, 1.0)),
        }
    }

    /// what 0 and 1 are in the unit shown, the step between the marks of the axis, and the unit
    pub fn axis(self, kind: Network) -> (f64, f64, f64, &'static str) {
        match self {
            Metric::Strength => (kind.scale().0, kind.scale().1, 20.0, "dBm"),
            Metric::Quality => {
                let (worst, best) = kind.quality_scale();
                (worst, best, if best - worst > 20.0 { 10.0 } else { 5.0 }, "dB")
            }
        }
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
}

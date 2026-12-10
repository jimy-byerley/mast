//! chart geometry, computed without Qt: QML only draws what is computed here
pub mod state;
pub mod timeline;

/// number of colors the quality scale is drawn with
pub const BUCKETS: usize = 8;

/// color of a quality, as an index on the scale from worst to best. -1 when there is none
pub fn bucket(quality: Option<f64>) -> i32 {
    match quality {
        Some(quality) => ((quality.clamp(0.0, 1.0) * BUCKETS as f64) as usize).min(BUCKETS - 1) as i32,
        None => -1,
    }
}

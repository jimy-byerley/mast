//! the thread reading the source again and again

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::source::{Snapshot, Source};

/// seconds since the unix epoch
pub fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |elapsed| elapsed.as_secs_f64())
}

/// what the owner of a recorder keeps: the recording stops when it is dropped
pub struct Recorder {
    stop: Arc<AtomicBool>,
    interval: Arc<AtomicU64>,
    /// asked to read without waiting for the interval
    hurry: Arc<AtomicBool>,
    /// every reading may do what costs power, not only those asked for
    thorough: Arc<AtomicBool>,
}

impl Recorder {
    /// read the source made by `open` every `interval`, and give each result to `deliver`.
    ///
    /// the source is made on the thread and lives there: a D-Bus connection does not change thread.
    /// `deliver` is called on that thread too
    pub fn start(
        open: impl FnOnce() -> Result<Box<dyn Source>, String> + Send + 'static,
        interval: Duration,
        deliver: impl Fn(Result<Snapshot, String>) + Send + 'static,
    ) -> Recorder {
        let stop = Arc::new(AtomicBool::new(false));
        let period = Arc::new(AtomicU64::new(interval.as_millis() as u64));
        let hurry = Arc::new(AtomicBool::new(false));
        let thorough = Arc::new(AtomicBool::new(false));
        let recorder = Recorder { stop: stop.clone(), interval: period.clone(), hurry: hurry.clone(), thorough: thorough.clone() };
        thread::Builder::new()
            .name("mast-recorder".to_owned())
            .spawn(move || {
                let mut source = match open() {
                    Ok(source) => source,
                    Err(error) => return deliver(Err(error)),
                };
                // the reading to come was asked for
                let mut asked = false;
                while !stop.load(Ordering::Relaxed) {
                    let started = Instant::now();
                    let result = source.poll(now(), asked || thorough.load(Ordering::Relaxed));
                    // asked for while reading: this reading answers it
                    hurry.store(false, Ordering::Relaxed);
                    deliver(result);
                    // short naps, to notice soon a stop, a shorter interval or a reading asked for now
                    asked = false;
                    while !stop.load(Ordering::Relaxed)
                        && !asked
                        && started.elapsed() < Duration::from_millis(period.load(Ordering::Relaxed))
                    {
                        thread::sleep(Duration::from_millis(50));
                        asked = hurry.swap(false, Ordering::Relaxed);
                    }
                }
            })
            .expect("a thread can be started");
        recorder
    }

    /// whether the readings of the interval are thorough. those asked with `refresh` always are
    pub fn set_thorough(&self, thorough: bool) {
        self.thorough.store(thorough, Ordering::Relaxed);
    }

    /// read now, thoroughly. a reading already going on is not followed by another
    pub fn refresh(&self) {
        self.hurry.store(true, Ordering::Relaxed);
    }

    pub fn set_interval(&self, interval: Duration) {
        self.interval.store(interval.as_millis() as u64, Ordering::Relaxed);
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    struct Counter(u32);

    impl Source for Counter {
        fn poll(&mut self, time: f64, thorough: bool) -> Result<Snapshot, String> {
            self.0 += 1;
            Ok(Snapshot { time, network: Some(self.0.to_string()), address: Some(thorough.to_string()), ..Snapshot::default() })
        }
    }

    const WAIT: Duration = Duration::from_secs(5);

    #[test]
    fn snapshots_keep_coming_until_dropped() {
        let (sender, receiver) = mpsc::channel();
        let recorder = Recorder::start(
            || Ok(Box::new(Counter(0)) as Box<dyn Source>),
            Duration::from_millis(60),
            move |result| drop(sender.send(result)),
        );
        let first = receiver.recv_timeout(WAIT).unwrap().unwrap();
        assert_eq!(first.address.as_deref(), Some("false"));
        let second = receiver.recv_timeout(WAIT).unwrap().unwrap();
        assert_eq!(first.network.as_deref(), Some("1"));
        assert_eq!(second.network.as_deref(), Some("2"));
        assert!(second.time >= first.time);
        drop(recorder);
        // the thread ends and lets go of the sender
        while receiver.recv_timeout(WAIT).is_ok() {}
        assert!(matches!(receiver.recv_timeout(WAIT), Err(mpsc::RecvTimeoutError::Disconnected)));
    }

    #[test]
    fn a_source_that_cannot_be_made_is_reported() {
        let (sender, receiver) = mpsc::channel();
        let _recorder = Recorder::start(
            || Err("no modem".to_owned()),
            Duration::from_millis(60),
            move |result| drop(sender.send(result)),
        );
        assert_eq!(receiver.recv_timeout(WAIT).unwrap(), Err("no modem".to_owned()));
        assert!(matches!(receiver.recv_timeout(WAIT), Err(mpsc::RecvTimeoutError::Disconnected)));
    }

    #[test]
    fn a_reading_can_be_asked_for_now() {
        let (sender, receiver) = mpsc::channel();
        let recorder = Recorder::start(
            || Ok(Box::new(Counter(0)) as Box<dyn Source>),
            Duration::from_secs(3600),
            move |result| drop(sender.send(result)),
        );
        receiver.recv_timeout(WAIT).unwrap().unwrap();
        recorder.refresh();
        let asked = receiver.recv_timeout(WAIT).unwrap().unwrap();
        assert_eq!(asked.network.as_deref(), Some("2"));
        // only the reading asked for is thorough, unless all are
        assert_eq!(asked.address.as_deref(), Some("true"));
        recorder.set_interval(Duration::from_millis(10));
        assert_eq!(receiver.recv_timeout(WAIT).unwrap().unwrap().address.as_deref(), Some("false"));
        recorder.set_thorough(true);
        receiver.recv_timeout(WAIT).unwrap().unwrap();
        assert_eq!(receiver.recv_timeout(WAIT).unwrap().unwrap().address.as_deref(), Some("true"));
    }

    #[test]
    fn the_interval_can_be_shortened_while_waiting() {
        let (sender, receiver) = mpsc::channel();
        let recorder = Recorder::start(
            || Ok(Box::new(Counter(0)) as Box<dyn Source>),
            Duration::from_secs(3600),
            move |result| drop(sender.send(result)),
        );
        receiver.recv_timeout(WAIT).unwrap().unwrap();
        recorder.set_interval(Duration::from_millis(10));
        receiver.recv_timeout(WAIT).unwrap().unwrap();
    }
}

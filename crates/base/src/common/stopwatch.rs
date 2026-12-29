// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/stopwatch.ts.

use std::sync::Mutex;
use std::time::Instant;

struct StopWatchState {
    start_time: Instant,
    stop_time: Option<Instant>,
}

/// Measures elapsed time in milliseconds.
pub struct StopWatch {
    state: Mutex<StopWatchState>,
}

impl StopWatch {
    /// Creates a stopwatch. The `high_resolution` flag is accepted for API parity; both modes use
    /// the monotonic clock.
    pub fn new(high_resolution: Option<bool>) -> Self {
        let _ = high_resolution;
        Self {
            state: Mutex::new(StopWatchState {
                start_time: Instant::now(),
                stop_time: None,
            }),
        }
    }

    /// Creates a stopwatch. Same as [`StopWatch::new`].
    pub fn create(high_resolution: Option<bool>) -> Self {
        Self::new(high_resolution)
    }

    /// Stops the stopwatch at the current time.
    pub fn stop(&self) {
        let mut state = self.state.lock().unwrap();
        state.stop_time = Some(Instant::now());
    }

    /// Resets the start time and clears the stop time.
    pub fn reset(&self) {
        let mut state = self.state.lock().unwrap();
        state.start_time = Instant::now();
        state.stop_time = None;
    }

    /// Returns the elapsed time in milliseconds. When stopped, returns the time between start and
    /// stop.
    pub fn elapsed(&self) -> f64 {
        let state = self.state.lock().unwrap();
        let end = state.stop_time.unwrap_or_else(Instant::now);
        end.duration_since(state.start_time).as_secs_f64() * 1000.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn stopwatch_measures_and_stops() {
        let watch = StopWatch::create(None);
        thread::sleep(Duration::from_millis(10));
        let running = watch.elapsed();
        assert!(running >= 5.0);

        watch.stop();
        let stopped = watch.elapsed();
        thread::sleep(Duration::from_millis(5));
        assert_eq!(watch.elapsed(), stopped);
    }

    #[test]
    fn stopwatch_reset_starts_again() {
        let watch = StopWatch::new(Some(false));
        thread::sleep(Duration::from_millis(10));
        watch.stop();
        watch.reset();
        let elapsed = watch.elapsed();
        assert!(elapsed < 500.0);
    }
}

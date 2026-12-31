// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/performance.ts.
//!
//! The TypeScript file chooses between the browser and Node.js performance APIs. The Rust port
//! stores marks in a process wide list and uses the system clock in milliseconds for the start
//! time when no explicit start time is given.

use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

/// A named performance mark.
#[derive(Debug, Clone, PartialEq)]
pub struct PerformanceMark {
    pub name: String,
    pub start_time: f64,
}

fn marks_storage() -> &'static Mutex<Vec<PerformanceMark>> {
    static MARKS: OnceLock<Mutex<Vec<PerformanceMark>>> = OnceLock::new();
    MARKS.get_or_init(|| Mutex::new(Vec::new()))
}

fn now_milliseconds() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs_f64() * 1000.0)
        .unwrap_or(0.0)
}

/// Adds a performance mark. The start time defaults to the current system time in milliseconds.
pub fn mark(name: &str, start_time: Option<f64>) {
    let mut marks = marks_storage().lock().unwrap();
    marks.push(PerformanceMark {
        name: name.to_string(),
        start_time: start_time.unwrap_or_else(now_milliseconds),
    });
}

/// Clears all marks, or only the marks with the exact name.
pub fn clear_marks(name: Option<&str>) {
    let mut marks = marks_storage().lock().unwrap();
    match name {
        Some(name) => marks.retain(|entry| entry.name != name),
        None => marks.clear(),
    }
}

/// Returns all marks sorted by start time.
pub fn get_marks() -> Vec<PerformanceMark> {
    let mut marks = marks_storage().lock().unwrap().clone();
    marks.sort_by(|a, b| a.start_time.total_cmp(&b.start_time));
    marks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_clears_and_sorts_marks() {
        clear_marks(None);
        mark("b", Some(20.0));
        mark("a", Some(10.0));
        mark("b", Some(30.0));
        let marks = get_marks();
        assert_eq!(marks.len(), 3);
        assert_eq!(marks[0].name, "a");
        assert_eq!(marks[1].start_time, 20.0);
        assert_eq!(marks[2].start_time, 30.0);

        clear_marks(Some("b"));
        let marks = get_marks();
        assert_eq!(marks.len(), 1);
        assert_eq!(marks[0].name, "a");

        mark("with-default", None);
        assert_eq!(get_marks().len(), 2);
        clear_marks(None);
        assert!(get_marks().is_empty());
    }
}

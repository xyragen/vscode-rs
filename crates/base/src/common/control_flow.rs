// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/controlFlow.ts.
//!
//! `ReentrancyBarrier` uses an atomic flag so it can be shared across threads. Panics replace the
//! `BugIndicatingError` thrown by `runExclusivelyOrThrow`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Prevents code from being re-entrant.
#[derive(Debug, Default)]
pub struct ReentrancyBarrier {
    is_occupied: AtomicBool,
}

impl ReentrancyBarrier {
    /// Creates an unoccupied barrier.
    pub fn new() -> Self {
        Self::default()
    }

    /// Calls `runner` when the barrier is not occupied. The barrier stays occupied during the
    /// call.
    pub fn run_exclusively_or_skip(&self, runner: impl FnOnce()) {
        if self.is_occupied.swap(true, Ordering::SeqCst) {
            return;
        }
        struct Reset<'a>(&'a AtomicBool);
        impl Drop for Reset<'_> {
            fn drop(&mut self) {
                self.0.store(false, Ordering::SeqCst);
            }
        }
        let _reset = Reset(&self.is_occupied);
        runner();
    }

    /// Calls `runner`. Panics when the barrier is already occupied.
    pub fn run_exclusively_or_throw(&self, runner: impl FnOnce()) {
        if self.is_occupied.swap(true, Ordering::SeqCst) {
            panic!("ReentrancyBarrier: reentrant call detected!");
        }
        struct Reset<'a>(&'a AtomicBool);
        impl Drop for Reset<'_> {
            fn drop(&mut self) {
                self.0.store(false, Ordering::SeqCst);
            }
        }
        let _reset = Reset(&self.is_occupied);
        runner();
    }

    /// Returns true while a runner occupies the barrier.
    pub fn is_occupied(&self) -> bool {
        self.is_occupied.load(Ordering::SeqCst)
    }

    /// Returns a function that runs exclusively or skips when the barrier is occupied. The
    /// TypeScript version accepts any argument list; use a tuple for several arguments.
    pub fn make_exclusive_or_skip<A, F>(self: &Arc<Self>, function: F) -> impl Fn(A)
    where
        A: 'static,
        F: Fn(A) + 'static,
    {
        let barrier = Arc::clone(self);
        move |argument: A| {
            barrier.run_exclusively_or_skip(|| function(argument));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn skips_reentrant_calls() {
        let barrier = ReentrancyBarrier::new();
        assert!(!barrier.is_occupied());
        let calls = AtomicUsize::new(0);
        barrier.run_exclusively_or_skip(|| {
            assert!(barrier.is_occupied());
            barrier.run_exclusively_or_skip(|| {
                calls.fetch_add(1, Ordering::SeqCst);
            });
            calls.fetch_add(1, Ordering::SeqCst);
        });
        assert!(!barrier.is_occupied());
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        barrier.run_exclusively_or_skip(|| {
            calls.fetch_add(1, Ordering::SeqCst);
        });
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn releases_occupation_after_panic() {
        let barrier = ReentrancyBarrier::new();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            barrier.run_exclusively_or_throw(|| {
                barrier.run_exclusively_or_throw(|| {});
            });
        }));
        assert!(result.is_err());
        assert!(!barrier.is_occupied());
        barrier.run_exclusively_or_throw(|| {
            assert!(barrier.is_occupied());
        });
    }

    #[test]
    fn exclusive_wrapper_runs_once_per_call() {
        let barrier = Arc::new(ReentrancyBarrier::new());
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&calls);
        let exclusive = barrier.make_exclusive_or_skip(move |value: usize| {
            let inside: usize = {
                counter.fetch_add(value, Ordering::SeqCst);
                value
            };
            let _ = inside;
        });
        exclusive(2);
        exclusive(3);
        assert_eq!(calls.load(Ordering::SeqCst), 5);
        assert!(!barrier.is_occupied());
    }
}

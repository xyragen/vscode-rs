// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/lazy.ts.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

use crate::common::errors::panic_message;

const UNINITIALIZED: u8 = 0;
const RUNNING: u8 = 1;
const COMPLETED: u8 = 2;

/// A value that is computed on first access and then cached.
pub struct Lazy<T> {
    executor: Box<dyn Fn() -> T>,
    state: AtomicU8,
    value: OnceLock<T>,
    error: OnceLock<String>,
}

impl<T> Lazy<T> {
    /// Creates a lazy value with the executor that computes it.
    pub fn new(executor: impl Fn() -> T + 'static) -> Self {
        Self {
            executor: Box::new(executor),
            state: AtomicU8::new(UNINITIALIZED),
            value: OnceLock::new(),
            error: OnceLock::new(),
        }
    }

    /// Returns true when the value was already resolved.
    pub fn has_value(&self) -> bool {
        self.state.load(Ordering::SeqCst) == COMPLETED
    }

    /// Returns the wrapped value, computing it on first access. A stored error is re-thrown with
    /// every access.
    ///
    /// Panics when the executor reads this lazy value while it is being initialized, or when the
    /// executor panicked.
    pub fn value(&self) -> &T {
        match self.state.load(Ordering::SeqCst) {
            UNINITIALIZED => {
                self.state.store(RUNNING, Ordering::SeqCst);
                let result = catch_unwind(AssertUnwindSafe(|| (self.executor)()));
                match result {
                    Ok(value) => {
                        let _ = self.value.set(value);
                    }
                    Err(payload) => {
                        let _ = self.error.set(panic_message(payload));
                    }
                }
                self.state.store(COMPLETED, Ordering::SeqCst);
            }
            RUNNING => panic!("Cannot read the value of a lazy that is being initialized"),
            _ => {}
        }

        if let Some(error) = self.error.get() {
            panic!("{}", error);
        }
        self.value.get().expect("lazy value must exist after completion")
    }

    /// Returns the wrapped value when it was resolved and did not fail, without forcing
    /// evaluation.
    pub fn raw_value(&self) -> Option<&T> {
        self.value.get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::sync::Arc;

    #[test]
    fn lazy_computes_once() {
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        let lazy = Lazy::new(move || counter.fetch_add(1, Ordering::SeqCst) + 10);
        assert!(!lazy.has_value());
        assert!(lazy.raw_value().is_none());
        assert_eq!(*lazy.value(), 10);
        assert_eq!(*lazy.value(), 10);
        assert!(lazy.has_value());
        assert_eq!(lazy.raw_value(), Some(&10));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn lazy_remembers_and_rethrows_errors() {
        let lazy: Lazy<i32> = Lazy::new(|| panic!("cannot compute"));
        let result = catch_unwind(AssertUnwindSafe(|| lazy.value()));
        assert!(result.is_err());
        assert!(lazy.has_value());
        assert!(lazy.raw_value().is_none());
        let result = catch_unwind(AssertUnwindSafe(|| lazy.value()));
        assert!(result.is_err());
    }

    #[test]
    fn lazy_detects_recursive_initialization() {
        struct Recursive(OnceLock<Lazy<i32>>);
        let holder = Arc::new(Recursive(OnceLock::new()));
        let inner = holder.clone();
        let lazy = Lazy::new(move || inner.0.get().unwrap().value() + 1);
        let _ = holder.0.set(Lazy::new(move || lazy.value() + 1));
        let result = catch_unwind(AssertUnwindSafe(|| holder.0.get().unwrap().value()));
        assert!(result.is_err());
    }
}

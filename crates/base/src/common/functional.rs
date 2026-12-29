// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/functional.ts.

/// Wraps a function so it runs at most once. Later calls return the cached result.
///
/// Parameters:
/// - `function`: the function to call once.
/// Returns:
/// - a closure that calls `function` on the first call and returns the cached result after that.
pub fn create_single_call_function<F, R>(mut function: F) -> impl FnMut() -> R
where
    F: FnMut() -> R,
    R: Clone,
{
    let mut did_call = false;
    let mut result: Option<R> = None;

    move || {
        if did_call {
            return result.clone().expect("result must be stored after the first call");
        }

        did_call = true;
        let value = function();
        result = Some(value.clone());
        value
    }
}

/// Same as [`create_single_call_function`] but also runs a callback after the first call finishes,
/// even if the wrapped function panics.
pub fn create_single_call_function_with_callback<F, R, C>(
    mut function: F,
    callback: C,
) -> impl FnMut() -> R
where
    F: FnMut() -> R,
    R: Clone,
    C: FnOnce(),
{
    let mut did_call = false;
    let mut result: Option<R> = None;
    let mut callback = Some(callback);

    move || {
        if did_call {
            return result.clone().expect("result must be stored after the first call");
        }

        did_call = true;
        let callback = callback.take();
        let value = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(&mut function)) {
            Ok(value) => value,
            Err(payload) => {
                if let Some(callback) = callback {
                    callback();
                }
                std::panic::resume_unwind(payload);
            }
        };
        if let Some(callback) = callback {
            callback();
        }
        result = Some(value.clone());
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    #[test]
    fn single_call_function_runs_once() {
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        let mut once = create_single_call_function(move || counter.fetch_add(1, Ordering::SeqCst));

        assert_eq!(once(), 0);
        assert_eq!(once(), 0);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn single_call_function_runs_callback_once() {
        let calls = Arc::new(AtomicUsize::new(0));
        let callback_calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        let second_counter = callback_calls.clone();
        let mut once = create_single_call_function_with_callback(
            move || counter.fetch_add(1, Ordering::SeqCst),
            move || {
                second_counter.fetch_add(1, Ordering::SeqCst);
            },
        );

        assert_eq!(once(), 0);
        assert_eq!(once(), 0);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(callback_calls.load(Ordering::SeqCst), 1);
    }
}

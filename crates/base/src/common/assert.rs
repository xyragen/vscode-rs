// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/assert.ts.

use crate::common::errors::{error_object, on_unexpected_error, BugIndicatingError};

/// Error message or error used by [`assert`].
pub enum AssertMessage {
    Message(String),
    Error(BugIndicatingError),
}

impl From<&str> for AssertMessage {
    fn from(message: &str) -> Self {
        AssertMessage::Message(message.to_string())
    }
}

impl From<String> for AssertMessage {
    fn from(message: String) -> Self {
        AssertMessage::Message(message)
    }
}

impl From<BugIndicatingError> for AssertMessage {
    fn from(error: BugIndicatingError) -> Self {
        AssertMessage::Error(error)
    }
}

/// Throws a panic when the value is false.
///
/// Deprecated in TypeScript in favor of [`assert`]; kept for parity.
pub fn ok(value: bool, message: Option<&str>) {
    if !value {
        match message {
            Some(message) => panic!("Assertion failed ({})", message),
            None => panic!("Assertion Failed"),
        }
    }
}

/// Panics with the message. Use it for branches that must be unreachable.
pub fn assert_never<T>(_value: T, message: Option<&str>) -> ! {
    panic!("{}", message.unwrap_or("Unreachable"));
}

/// Does nothing. Same as the TypeScript helper that is only used to document unreachable code.
pub fn soft_assert_never<T>(_value: T) {}

/// Panics with a bug indicating error when the condition is false.
pub fn assert(condition: bool, message_or_error: impl Into<AssertMessage>) {
    if !condition {
        match message_or_error.into() {
            AssertMessage::Message(message) => {
                panic!("{}", BugIndicatingError::new(Some(&format!("Assertion Failed: {}", message))));
            }
            AssertMessage::Error(error) => panic!("{}", error),
        }
    }
}

/// Reports a bug indicating error when the condition is false. Does not panic.
pub fn soft_assert(condition: bool, message: Option<&str>) {
    if !condition {
        let message = message.unwrap_or("Soft Assertion Failed");
        on_unexpected_error(error_object(BugIndicatingError::new(Some(message))));
    }
}

/// Calls the condition. When it returns false, calls it again for debugging and reports a bug
/// indicating error.
pub fn assert_fn(condition: impl Fn() -> bool) {
    if !condition() {
        condition();
        on_unexpected_error(error_object(BugIndicatingError::new(Some("Assertion Failed"))));
    }
}

/// Returns true when the predicate is true for every adjacent pair of items.
pub fn check_adjacent_items<T, F: Fn(&T, &T) -> bool>(items: &[T], predicate: F) -> bool {
    if items.len() < 2 {
        return true;
    }
    for index in 0..items.len() - 1 {
        if !predicate(&items[index], &items[index + 1]) {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ok_and_assert_pass_for_true() {
        ok(true, None);
        ok(true, Some("message"));
        assert(true, "message");
        assert(true, "unexpected state".to_string());
    }

    #[test]
    #[should_panic(expected = "Assertion failed (bad)")]
    fn ok_panics_with_message() {
        ok(false, Some("bad"));
    }

    #[test]
    #[should_panic(expected = "Assertion Failed")]
    fn ok_panics_without_message() {
        ok(false, None);
    }

    #[test]
    #[should_panic(expected = "Assertion Failed: broken")]
    fn assert_panics_with_default_prefix() {
        assert(false, "broken");
    }

    #[test]
    #[should_panic(expected = "custom error")]
    fn assert_uses_provided_error() {
        assert(false, BugIndicatingError::new(Some("custom error")));
    }

    #[test]
    #[should_panic(expected = "Unreachable")]
    fn assert_never_panics() {
        assert_never(1, None);
    }

    #[test]
    fn soft_assert_never_does_nothing() {
        soft_assert_never(1);
    }

    #[test]
    fn soft_checks_do_not_panic() {
        soft_assert(true, None);
        soft_assert_fn_helper();
        soft_assert(false, Some("reported"));
        assert_fn(|| true);
        assert_fn(|| false);
    }

    fn soft_assert_fn_helper() {
        assert_fn(|| true);
    }

    #[test]
    fn adjacent_items_check() {
        assert!(check_adjacent_items(&[1, 2, 3], |a, b| b - a == 1));
        assert!(!check_adjacent_items(&[1, 3], |a, b| b - a == 1));
        assert!(check_adjacent_items::<i32, _>(&[], |_, _| false));
        assert!(check_adjacent_items(&[1], |_, _| false));
    }
}

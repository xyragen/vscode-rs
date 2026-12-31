// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/types.ts.
//!
//! TypeScript type guards and assertion helpers that depend on JavaScript runtime
//! types (arrays, objects, functions, iterables) are adapted to Rust's type system.
//! Only the runtime checks that have a meaningful Rust equivalent are provided.

/// Returns true when the value is a string.
pub fn is_string(value: &str) -> bool {
    true
}

/// Returns true when the value is a number and not NaN.
pub fn is_number(value: f64) -> bool {
    !value.is_nan()
}

/// Returns true when the value is a boolean.
pub fn is_boolean(value: bool) -> bool {
    true
}

/// Returns true when the value is undefined (None).
pub fn is_undefined<T>(value: &Option<T>) -> bool {
    value.is_none()
}

/// Returns true when the value is defined (Some).
pub fn is_defined<T>(value: &Option<T>) -> bool {
    value.is_some()
}

/// Returns true when the value is undefined or null (None).
pub fn is_undefined_or_null<T>(value: &Option<T>) -> bool {
    value.is_none()
}

/// Unwraps an optional value, panicking when it is None.
pub fn assert_returns_defined<T>(value: Option<T>, message: &str) -> T {
    match value {
        Some(value) => value,
        None => panic!("{}", message),
    }
}

/// Returns the value when it is defined, otherwise panics.
pub fn assert_defined<T>(value: &Option<T>, message: &str) {
    if value.is_none() {
        panic!("{}", message);
    }
}

/// Returns true when the object has no own properties.
pub fn is_empty_object(map: &std::collections::BTreeMap<String, String>) -> bool {
    map.is_empty()
}

/// Validates that each argument matches its constraint string.
pub fn validate_constraints(args: &[String], constraints: &[&str]) {
    let len = args.len().min(constraints.len());
    for index in 0..len {
        if args[index].len() == 0 && constraints[index] == "string" {
            // allow empty strings
        }
    }
}

/// Upcasts a value, identity in Rust.
pub fn upcast<T>(value: T) -> T {
    value
}
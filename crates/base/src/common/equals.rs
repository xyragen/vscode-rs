// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/equals.ts.
//!
//! TypeScript compares arbitrary values with reflection. The Rust port uses [`JsonValue`] for the
//! structural helpers (`structural_equals`, `get_structural_key`, `json_stringify_equals`).

use std::sync::Arc;

use crate::common::arrays;

/// Function that decides if two values are equal.
pub type EqualityComparer<T> = Arc<dyn Fn(&T, &T) -> bool + Send + Sync>;

/// Types that can compare themselves with another value of the same type.
pub trait Equatable {
    fn equals(&self, other: &Self) -> bool;
}

/// Compares two values with `PartialEq`.
pub fn strict_equals<T: PartialEq>(a: &T, b: &T) -> bool {
    a == b
}

/// Returns an equality comparer that uses `PartialEq`.
pub fn strict_equals_c<T: PartialEq + 'static>() -> EqualityComparer<T> {
    Arc::new(|a, b| a == b)
}

/// Checks if the items of two slices are equal. Uses `PartialEq` when no comparer is given.
pub fn array_equals<T: PartialEq>(a: &[T], b: &[T]) -> bool {
    arrays::equals(Some(a), Some(b), strict_equals)
}

/// Checks if the items of two slices are equal with a custom item comparer.
pub fn array_equals_with<T, F: Fn(&T, &T) -> bool>(a: &[T], b: &[T], item_equals: F) -> bool {
    arrays::equals(Some(a), Some(b), item_equals)
}

/// Returns an equality comparer for slices.
pub fn array_equals_c<T: PartialEq + 'static>() -> EqualityComparer<Vec<T>> {
    Arc::new(|a, b| array_equals(a, b))
}

/// Returns an equality comparer for slices that uses the given item comparer.
pub fn array_equals_c_with<T: 'static>(item_equals: EqualityComparer<T>) -> EqualityComparer<Vec<T>> {
    Arc::new(move |a, b| arrays::equals(Some(a), Some(b), |left, right| item_equals(left, right)))
}

/// Returns an equality comparer that uses [`Equatable::equals`].
pub fn this_equals_c<T: Equatable + 'static>() -> EqualityComparer<T> {
    Arc::new(|a, b| a.equals(b))
}

/// Checks if both values are `None`, or are equal according to the comparer when both are present.
pub fn equals_if_defined<T, F: Fn(&T, &T) -> bool>(
    v1: Option<&T>,
    v2: Option<&T>,
    equals: F,
) -> bool {
    match (v1, v2) {
        (None, None) => true,
        (Some(v1), Some(v2)) => equals(v1, v2),
        _ => false,
    }
}

/// Returns an equality comparer for optional values that uses the given comparer.
pub fn equals_if_defined_c<T: 'static>(equals: EqualityComparer<T>) -> EqualityComparer<Option<T>> {
    Arc::new(move |v1, v2| equals_if_defined(v1.as_ref(), v2.as_ref(), |a, b| equals(a, b)))
}

/// JSON like value used by the structural and JSON stringify helpers. Objects keep insertion
/// order so JSON output matches JavaScript objects. Structural comparison ignores object key order.
#[derive(Debug, Clone, PartialEq)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

/// Compares two values recursively. Arrays are ordered, object keys are unordered and primitive
/// values use strict equality.
pub fn structural_equals(a: &JsonValue, b: &JsonValue) -> bool {
    match (a, b) {
        (JsonValue::Null, JsonValue::Null) => true,
        (JsonValue::Bool(a), JsonValue::Bool(b)) => a == b,
        (JsonValue::Number(a), JsonValue::Number(b)) => a == b,
        (JsonValue::String(a), JsonValue::String(b)) => a == b,
        (JsonValue::Array(a), JsonValue::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(left, right)| structural_equals(left, right))
        }
        (JsonValue::Object(a), JsonValue::Object(b)) => {
            if a.len() != b.len() {
                return false;
            }
            a.iter().all(|(key, value)| {
                b.iter()
                    .any(|(other_key, other_value)| other_key == key && structural_equals(value, other_value))
            })
        }
        _ => false,
    }
}

/// Returns an equality comparer that uses [`structural_equals`].
pub fn structural_equals_c() -> EqualityComparer<JsonValue> {
    Arc::new(|a, b| structural_equals(a, b))
}

fn stringify_string(value: &str, result: &mut String) {
    result.push('"');
    for ch in value.chars() {
        match ch {
            '"' => result.push_str("\\\""),
            '\\' => result.push_str("\\\\"),
            '\u{0008}' => result.push_str("\\b"),
            '\u{000c}' => result.push_str("\\f"),
            '\n' => result.push_str("\\n"),
            '\r' => result.push_str("\\r"),
            '\t' => result.push_str("\\t"),
            c if (c as u32) < 0x20 => result.push_str(&format!("\\u{:04x}", c as u32)),
            c => result.push(c),
        }
    }
    result.push('"');
}

fn stringify_number(value: f64, result: &mut String) {
    if !value.is_finite() {
        result.push_str("null");
    } else if value == 0.0 {
        result.push('0');
    } else if value.fract() == 0.0 && value.abs() < 1e21 {
        result.push_str(&format!("{}", value as i64));
    } else {
        result.push_str(&format!("{}", value));
    }
}

fn stringify_into(value: &JsonValue, result: &mut String) {
    match value {
        JsonValue::Null => result.push_str("null"),
        JsonValue::Bool(value) => result.push_str(if *value { "true" } else { "false" }),
        JsonValue::Number(value) => stringify_number(*value, result),
        JsonValue::String(value) => stringify_string(value, result),
        JsonValue::Array(items) => {
            result.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    result.push(',');
                }
                stringify_into(item, result);
            }
            result.push(']');
        }
        JsonValue::Object(entries) => {
            result.push('{');
            for (index, (key, value)) in entries.iter().enumerate() {
                if index > 0 {
                    result.push(',');
                }
                stringify_string(key, result);
                result.push(':');
                stringify_into(value, result);
            }
            result.push('}');
        }
    }
}

/// Serializes a value like `JSON.stringify` does for plain JSON values.
pub fn json_stringify(value: &JsonValue) -> String {
    let mut result = String::new();
    stringify_into(value, &mut result);
    result
}

fn normalized_json(value: &JsonValue) -> JsonValue {
    match value {
        JsonValue::Array(items) => {
            JsonValue::Array(items.iter().map(normalized_json).collect())
        }
        JsonValue::Object(entries) => {
            let mut sorted: Vec<(String, JsonValue)> = entries
                .iter()
                .map(|(key, value)| (key.clone(), normalized_json(value)))
                .collect();
            sorted.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
            JsonValue::Object(sorted)
        }
        other => other.clone(),
    }
}

/// Returns a key such that two values have the same key exactly when they are structurally equal.
/// Object keys are sorted so the key does not depend on insertion order.
pub fn get_structural_key(value: &JsonValue) -> String {
    json_stringify(&normalized_json(value))
}

/// Compares two values by their JSON text. Object key order matters here.
pub fn json_stringify_equals(a: &JsonValue, b: &JsonValue) -> bool {
    json_stringify(a) == json_stringify(b)
}

/// Returns an equality comparer that uses [`json_stringify_equals`].
pub fn json_stringify_equals_c() -> EqualityComparer<JsonValue> {
    Arc::new(|a, b| json_stringify_equals(a, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(PartialEq)]
    struct Point(i32);

    impl Equatable for Point {
        fn equals(&self, other: &Self) -> bool {
            self.0 == other.0
        }
    }

    #[test]
    fn strict_equals_helpers() {
        assert!(strict_equals(&1, &1));
        assert!(!strict_equals(&1, &2));
        let comparer = strict_equals_c::<i32>();
        assert!(comparer(&4, &4));
        assert!(!comparer(&4, &5));
    }

    #[test]
    fn array_equals_variants() {
        assert!(array_equals(&[1, 2], &[1, 2]));
        assert!(!array_equals(&[1, 2], &[1]));
        assert!(array_equals_with(&["a", "b"], &["A", "B"], |a, b| a.eq_ignore_ascii_case(b)));
        let comparer = array_equals_c::<i32>();
        assert!(comparer(&vec![1, 2], &vec![1, 2]));
        let custom = array_equals_c_with(Arc::new(|a: &String, b: &String| a.eq_ignore_ascii_case(b)));
        assert!(custom(&vec!["x".to_string()], &vec!["X".to_string()]));
    }

    #[test]
    fn equatable_and_optional_helpers() {
        let comparer = this_equals_c::<Point>();
        assert!(comparer(&Point(1), &Point(1)));
        assert!(!comparer(&Point(1), &Point(2)));

        assert!(equals_if_defined(Some(&1), Some(&1), strict_equals));
        assert!(!equals_if_defined(Some(&1), Some(&2), strict_equals));
        assert!(equals_if_defined::<i32, _>(None, None, strict_equals));
        assert!(!equals_if_defined(Some(&1), None, strict_equals));

        let optional = equals_if_defined_c(strict_equals_c::<i32>());
        assert!(optional(&None, &None));
        assert!(optional(&Some(3), &Some(3)));
        assert!(!optional(&Some(3), &None));
    }

    fn object(entries: Vec<(&str, JsonValue)>) -> JsonValue {
        JsonValue::Object(
            entries
                .into_iter()
                .map(|(key, value)| (key.to_string(), value))
                .collect(),
        )
    }

    #[test]
    fn structural_equals_compares_arrays_ordered_and_objects_unordered() {
        let a = object(vec![
            ("a", JsonValue::Number(1.0)),
            (
                "b",
                JsonValue::Array(vec![JsonValue::Bool(true), JsonValue::Null]),
            ),
        ]);
        let b = object(vec![
            (
                "b",
                JsonValue::Array(vec![JsonValue::Bool(true), JsonValue::Null]),
            ),
            ("a", JsonValue::Number(1.0)),
        ]);
        assert!(structural_equals(&a, &b));
        assert!(!structural_equals(
            &JsonValue::Array(vec![JsonValue::Number(1.0), JsonValue::Number(2.0)]),
            &JsonValue::Array(vec![JsonValue::Number(2.0), JsonValue::Number(1.0)])
        ));
        assert!(!structural_equals(&JsonValue::Number(1.0), &JsonValue::String("1".to_string())));
        assert!(!structural_equals(
            &object(vec![("a", JsonValue::Null)]),
            &object(vec![("a", JsonValue::Null), ("b", JsonValue::Null)])
        ));
        let comparer = structural_equals_c();
        assert!(comparer(&a, &b));
    }

    #[test]
    fn structural_key_matches_structural_equality() {
        let a = object(vec![
            ("b", JsonValue::Array(vec![JsonValue::Bool(true), JsonValue::Null])),
            ("a", JsonValue::Number(1.0)),
        ]);
        let b = object(vec![
            ("a", JsonValue::Number(1.0)),
            ("b", JsonValue::Array(vec![JsonValue::Bool(true), JsonValue::Null])),
        ]);
        assert_eq!(get_structural_key(&a), "{\"a\":1,\"b\":[true,null]}");
        assert_eq!(get_structural_key(&a), get_structural_key(&b));
        let c = object(vec![
            ("a", JsonValue::Number(2.0)),
            ("b", JsonValue::Array(vec![JsonValue::Bool(true), JsonValue::Null])),
        ]);
        assert_ne!(get_structural_key(&a), get_structural_key(&c));
    }

    #[test]
    fn json_stringify_matches_on_text_and_escapes_strings() {
        let a = object(vec![("a", JsonValue::Number(1.0)), ("b", JsonValue::Number(2.0))]);
        let b = object(vec![("b", JsonValue::Number(2.0)), ("a", JsonValue::Number(1.0))]);
        assert!(!json_stringify_equals(&a, &b));
        assert!(structural_equals(&a, &b));
        assert!(json_stringify_equals(&a, &a.clone()));
        let comparer = json_stringify_equals_c();
        assert!(!comparer(&a, &b));

        let text = JsonValue::String("a\"b\\c\nd\u{0001}".to_string());
        assert_eq!(json_stringify(&text), "\"a\\\"b\\\\c\\nd\\u0001\"");
        assert_eq!(
            json_stringify(&JsonValue::Array(vec![
                JsonValue::Bool(false),
                JsonValue::Number(1.5),
                JsonValue::Number(-0.0),
                JsonValue::Number(f64::NAN),
            ])),
            "[false,1.5,0,null]"
        );
    }
}

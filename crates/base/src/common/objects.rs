// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/objects.ts.
//!
//! The TypeScript helpers work on dynamic JavaScript objects. The Rust port uses [`JsonValue`].
//! Values cannot be cyclic, so the circular reference handling of `safeStringify` and the error
//! of `cloneAndChange` are not reachable. Frozen values do not exist in Rust; `deep_freeze`
//! returns a copy.

use crate::common::equals::{
    get_structural_key, json_stringify, structural_equals, JsonValue,
};

fn get_entry<'a>(object: &'a JsonValue, key: &str) -> Option<&'a JsonValue> {
    match object {
        JsonValue::Object(entries) => entries
            .iter()
            .find(|(entry_key, _)| entry_key == key)
            .map(|(_, value)| value),
        _ => None,
    }
}

fn get_entry_mut<'a>(object: &'a mut JsonValue, key: &str) -> Option<&'a mut JsonValue> {
    match object {
        JsonValue::Object(entries) => entries
            .iter_mut()
            .find(|(entry_key, _)| entry_key == key)
            .map(|(_, value)| value),
        _ => None,
    }
}

fn set_entry(object: &mut JsonValue, key: &str, value: JsonValue) {
    if let JsonValue::Object(entries) = object {
        if let Some(entry) = entries.iter_mut().find(|(entry_key, _)| entry_key == key) {
            entry.1 = value;
        } else {
            entries.push((key.to_string(), value));
        }
    }
}

/// Clones a value deeply.
pub fn deep_clone(value: &JsonValue) -> JsonValue {
    value.clone()
}

/// Returns an immutable copy. Rust values are not mutable through shared references, so this
/// returns a clone.
pub fn deep_freeze(value: &JsonValue) -> JsonValue {
    value.clone()
}

/// Clones a value and lets the changer replace values. When the changer returns `None`, the
/// value is copied recursively. Arrays keep their order and objects keep their keys.
pub fn clone_and_change(
    value: &JsonValue,
    changer: &dyn Fn(&JsonValue) -> Option<JsonValue>,
) -> JsonValue {
    if let Some(changed) = changer(value) {
        return changed;
    }
    match value {
        JsonValue::Array(items) => JsonValue::Array(
            items
                .iter()
                .map(|item| clone_and_change(item, changer))
                .collect(),
        ),
        JsonValue::Object(entries) => JsonValue::Object(
            entries
                .iter()
                .map(|(key, entry)| (key.clone(), clone_and_change(entry, changer)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// Copies all properties of `source` into `destination`. With `overwrite` set to true existing
/// properties are replaced; objects are merged recursively.
pub fn mixin(destination: &mut JsonValue, source: &JsonValue, overwrite: bool) {
    if !matches!(destination, JsonValue::Object(_)) {
        return;
    }
    let JsonValue::Object(source_entries) = source else {
        return;
    };
    let source_entries = source_entries.clone();
    for (key, source_value) in source_entries {
        if get_entry(destination, &key).is_some() {
            if !overwrite {
                continue;
            }
            let both_objects = matches!(get_entry(destination, &key), Some(JsonValue::Object(_)))
                && matches!(source_value, JsonValue::Object(_));
            if both_objects {
                if let Some(destination_value) = get_entry_mut(destination, &key) {
                    mixin(destination_value, &source_value, overwrite);
                }
            } else {
                set_entry(destination, &key, source_value);
            }
        } else {
            set_entry(destination, &key, source_value);
        }
    }
}

/// Compares two values recursively. Arrays are ordered, object keys are unordered and primitive
/// values use strict equality.
pub fn equals(one: &JsonValue, other: &JsonValue) -> bool {
    structural_equals(one, other)
}

/// Serializes a value like `JSON.stringify`.
pub fn safe_stringify(value: &JsonValue) -> String {
    json_stringify(value)
}

/// Serializes a value with sorted object keys at every nesting level, so equal inputs produce
/// the same string. A top level `undefined` does not exist in [`JsonValue`].
pub fn stable_stringify(value: &JsonValue) -> String {
    get_structural_key(value)
}

/// Returns an object with the keys whose value differs between `base` and `target`. Keys that
/// exist only in `base` are not included. When either value is not an object the result is an
/// empty object.
pub fn distinct(base: &JsonValue, target: &JsonValue) -> JsonValue {
    let mut result = Vec::new();
    let (JsonValue::Object(_), JsonValue::Object(target_entries)) = (base, target) else {
        return JsonValue::Object(result);
    };
    for (key, target_value) in target_entries {
        let same = match get_entry(base, key) {
            Some(base_value) => equals(base_value, target_value),
            None => false,
        };
        if !same {
            result.push((key.clone(), target_value.clone()));
        }
    }
    JsonValue::Object(result)
}

/// Looks up a key, preferring a key that differs only in casing. Falls back to the exact key.
pub fn get_case_insensitive<'a>(target: &'a JsonValue, key: &str) -> Option<&'a JsonValue> {
    let lowercase_key = key.to_lowercase();
    if let JsonValue::Object(entries) = target {
        if let Some((_, value)) = entries
            .iter()
            .find(|(entry_key, _)| entry_key.to_lowercase() == lowercase_key)
        {
            return Some(value);
        }
    }
    get_entry(target, key)
}

/// Returns an object with the properties that satisfy the predicate.
pub fn filter(
    object: &JsonValue,
    predicate: impl Fn(&str, &JsonValue) -> bool,
) -> JsonValue {
    let mut result = Vec::new();
    if let JsonValue::Object(entries) = object {
        for (key, value) in entries {
            if predicate(key, value) {
                result.push((key.clone(), value.clone()));
            }
        }
    }
    JsonValue::Object(result)
}

/// Returns an object with the same keys and the mapped values.
pub fn map_values(
    object: &JsonValue,
    map_fn: impl Fn(&JsonValue, &str) -> JsonValue,
) -> JsonValue {
    let mut result = Vec::new();
    if let JsonValue::Object(entries) = object {
        for (key, value) in entries {
            result.push((key.clone(), map_fn(value, key)));
        }
    }
    JsonValue::Object(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object(entries: Vec<(&str, JsonValue)>) -> JsonValue {
        JsonValue::Object(
            entries
                .into_iter()
                .map(|(key, value)| (key.to_string(), value))
                .collect(),
        )
    }

    #[test]
    fn deep_clone_and_change() {
        let value = object(vec![("a", JsonValue::Number(1.0))]);
        assert_eq!(deep_clone(&value), value);
        assert_eq!(deep_freeze(&value), value);

        let changed = clone_and_change(&value, &|current| match current {
            JsonValue::Number(number) if *number == 1.0 => Some(JsonValue::Number(2.0)),
            _ => None,
        });
        assert_eq!(changed, object(vec![("a", JsonValue::Number(2.0))]));

        let array = JsonValue::Array(vec![JsonValue::Number(1.0), JsonValue::Number(2.0)]);
        let doubled = clone_and_change(&array, &|current| match current {
            JsonValue::Number(number) => Some(JsonValue::Number(number * 2.0)),
            _ => None,
        });
        assert_eq!(
            doubled,
            JsonValue::Array(vec![JsonValue::Number(2.0), JsonValue::Number(4.0)])
        );
    }

    #[test]
    fn mixin_merges_objects() {
        let mut destination = object(vec![
            ("a", JsonValue::Number(1.0)),
            ("nested", object(vec![("x", JsonValue::Number(1.0))])),
        ]);
        let source = object(vec![
            ("a", JsonValue::Number(2.0)),
            ("b", JsonValue::Number(3.0)),
            ("nested", object(vec![("y", JsonValue::Number(2.0))])),
        ]);
        mixin(&mut destination, &source, true);
        assert_eq!(
            destination,
            object(vec![
                ("a", JsonValue::Number(2.0)),
                (
                    "nested",
                    object(vec![
                        ("x", JsonValue::Number(1.0)),
                        ("y", JsonValue::Number(2.0))
                    ])
                ),
                ("b", JsonValue::Number(3.0)),
            ])
        );

        let mut keep = object(vec![("a", JsonValue::Number(1.0))]);
        mixin(&mut keep, &source, false);
        assert_eq!(
            keep,
            object(vec![
                ("a", JsonValue::Number(1.0)),
                ("b", JsonValue::Number(3.0)),
                ("nested", object(vec![("y", JsonValue::Number(2.0))])),
            ])
        );
    }

    #[test]
    fn equality_and_stringify() {
        let one = object(vec![("a", JsonValue::Number(1.0)), ("b", JsonValue::Bool(true))]);
        let other = object(vec![("b", JsonValue::Bool(true)), ("a", JsonValue::Number(1.0))]);
        assert!(equals(&one, &other));
        assert!(!equals(&one, &JsonValue::Number(1.0)));

        assert_eq!(safe_stringify(&one), "{\"a\":1,\"b\":true}");
        assert_eq!(stable_stringify(&other), "{\"a\":1,\"b\":true}");
        assert_eq!(
            stable_stringify(&JsonValue::Array(vec![
                object(vec![("b", JsonValue::Null), ("a", JsonValue::Null)]),
                JsonValue::Number(2.0),
            ])),
            "[{\"a\":null,\"b\":null},2]"
        );
    }

    #[test]
    fn distinct_case_insensitive_filter_and_map() {
        let base = object(vec![("a", JsonValue::Number(1.0)), ("b", JsonValue::Number(2.0))]);
        let target = object(vec![
            ("a", JsonValue::Number(1.0)),
            ("b", JsonValue::Number(3.0)),
            ("c", JsonValue::Number(4.0)),
        ]);
        assert_eq!(
            distinct(&base, &target),
            object(vec![("b", JsonValue::Number(3.0)), ("c", JsonValue::Number(4.0))])
        );
        assert_eq!(distinct(&JsonValue::Null, &target), JsonValue::Object(vec![]));

        let target = object(vec![("SomeKey", JsonValue::Number(5.0))]);
        assert_eq!(
            get_case_insensitive(&target, "somekey"),
            Some(&JsonValue::Number(5.0))
        );
        assert_eq!(
            get_case_insensitive(&target, "SomeKey"),
            Some(&JsonValue::Number(5.0))
        );
        assert_eq!(get_case_insensitive(&target, "missing"), None);

        let filtered = filter(&base, |key, _| key == "b");
        assert_eq!(filtered, object(vec![("b", JsonValue::Number(2.0))]));

        let mapped = map_values(&base, |value, key| match value {
            JsonValue::Number(number) => JsonValue::Number(number + if key == "a" { 10.0 } else { 0.0 }),
            other => other.clone(),
        });
        assert_eq!(
            mapped,
            object(vec![("a", JsonValue::Number(11.0)), ("b", JsonValue::Number(2.0))])
        );
    }
}

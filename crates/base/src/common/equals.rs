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
//! The JSON and dynamic object based helpers (`structuralEquals`, `getStructuralKey`,
//! `jsonStringifyEquals`) rely on JavaScript object reflection and are not ported. The typed
//! equality helpers are available.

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
}

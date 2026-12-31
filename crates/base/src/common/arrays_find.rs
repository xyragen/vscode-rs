// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/arraysFind.ts.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::common::arrays::Comparator;

static ASSERT_INVARIANTS: AtomicBool = AtomicBool::new(false);

/// Enables or disables the invariant checks of [`MonotonousArray`].
pub fn set_monotonous_array_assert_invariants(enabled: bool) {
    ASSERT_INVARIANTS.store(enabled, Ordering::SeqCst);
}

/// Finds the last item that satisfies the predicate, starting at `from_index` and going towards
/// the start. `from_index` defaults to the last index.
pub fn find_last<T>(
    array: &[T],
    predicate: impl Fn(&T, usize) -> bool,
    from_index: Option<isize>,
) -> Option<&T> {
    let index = find_last_idx(array, predicate, from_index);
    if index == -1 {
        None
    } else {
        array.get(index as usize)
    }
}

/// Finds the index of the last item that satisfies the predicate. Returns `-1` when no item
/// matches.
pub fn find_last_idx<T>(
    array: &[T],
    predicate: impl Fn(&T, usize) -> bool,
    from_index: Option<isize>,
) -> isize {
    if array.is_empty() {
        return -1;
    }
    let start = from_index.unwrap_or(array.len() as isize - 1);
    if start < 0 {
        return -1;
    }
    let mut index = start.min(array.len() as isize - 1);
    while index >= 0 {
        let position = index as usize;
        if predicate(&array[position], position) {
            return index;
        }
        index -= 1;
    }
    -1
}

/// Finds the first item that satisfies the predicate, starting at `from_index`.
pub fn find_first<T>(
    array: &[T],
    predicate: impl Fn(&T, usize) -> bool,
    from_index: Option<usize>,
) -> Option<&T> {
    let index = find_first_idx(array, predicate, from_index);
    if index == -1 {
        None
    } else {
        array.get(index as usize)
    }
}

/// Finds the index of the first item that satisfies the predicate. Returns `-1` when no item
/// matches.
pub fn find_first_idx<T>(
    array: &[T],
    predicate: impl Fn(&T, usize) -> bool,
    from_index: Option<usize>,
) -> isize {
    let start = from_index.unwrap_or(0);
    let mut index = start;
    while index < array.len() {
        if predicate(&array[index], index) {
            return index as isize;
        }
        index += 1;
    }
    -1
}

/// Finds the last item where the monotonous predicate is true using binary search. The predicate
/// must be true for a prefix of the array.
pub fn find_last_monotonous<T>(array: &[T], predicate: impl Fn(&T) -> bool) -> Option<&T> {
    let index = find_last_idx_monotonous(array, predicate, 0, array.len());
    if index == -1 {
        None
    } else {
        array.get(index as usize)
    }
}

/// Returns the index of the last item where the monotonous predicate is true using binary
/// search. Returns `start_idx - 1` when the predicate is false for all items.
pub fn find_last_idx_monotonous<T>(
    array: &[T],
    predicate: impl Fn(&T) -> bool,
    start_idx: usize,
    end_idx_ex: usize,
) -> isize {
    let mut i = start_idx;
    let mut j = end_idx_ex.min(array.len());
    while i < j {
        let k = (i + j) / 2;
        if predicate(&array[k]) {
            i = k + 1;
        } else {
            j = k;
        }
    }
    i as isize - 1
}

/// Finds the first item where the monotonous predicate is true using binary search. The
/// predicate must be false for a prefix and true for the rest.
pub fn find_first_monotonous<T>(array: &[T], predicate: impl Fn(&T) -> bool) -> Option<&T> {
    let index = find_first_idx_monotonous_or_arr_len(array, predicate, 0, array.len());
    if index == array.len() {
        None
    } else {
        array.get(index)
    }
}

/// Returns the index of the first item where the monotonous predicate is true using binary
/// search. Returns `end_idx_ex` when no item matches.
pub fn find_first_idx_monotonous_or_arr_len<T>(
    array: &[T],
    predicate: impl Fn(&T) -> bool,
    start_idx: usize,
    end_idx_ex: usize,
) -> usize {
    let mut i = start_idx;
    let mut j = end_idx_ex.min(array.len());
    while i < j {
        let k = (i + j) / 2;
        if predicate(&array[k]) {
            j = k;
        } else {
            i = k + 1;
        }
    }
    i
}

/// Returns the index of the first item where the monotonous predicate is true, or `-1`.
pub fn find_first_idx_monotonous<T>(
    array: &[T],
    predicate: impl Fn(&T) -> bool,
    start_idx: usize,
    end_idx_ex: usize,
) -> isize {
    let index = find_first_idx_monotonous_or_arr_len(array, predicate, start_idx, end_idx_ex);
    if index == array.len() {
        -1
    } else {
        index as isize
    }
}

/// Array wrapper for repeated monotonous searches where later predicates are weaker than earlier
/// ones.
pub struct MonotonousArray<'a, T> {
    array: &'a [T],
    find_last_monotonous_last_idx: usize,
    prev_results: Option<Vec<bool>>,
}

impl<'a, T> MonotonousArray<'a, T> {
    /// Wraps an array.
    pub fn new(array: &'a [T]) -> Self {
        Self {
            array,
            find_last_monotonous_last_idx: 0,
            prev_results: None,
        }
    }

    /// Finds the last item where the monotonous predicate is true. With invariant checks enabled
    /// every item that matched the previous predicate must also match the current predicate.
    pub fn find_last_monotonous(&mut self, predicate: impl Fn(&T) -> bool) -> Option<&'a T> {
        if ASSERT_INVARIANTS.load(Ordering::SeqCst) {
            if let Some(previous) = &self.prev_results {
                for (index, item) in self.array.iter().enumerate() {
                    if previous.get(index).copied().unwrap_or(false) && !predicate(item) {
                        panic!("MonotonousArray: current predicate must be weaker than (or equal to) the previous predicate.");
                    }
                }
            }
            self.prev_results = Some(self.array.iter().map(&predicate).collect());
        }

        let index = find_last_idx_monotonous(
            self.array,
            predicate,
            self.find_last_monotonous_last_idx,
            self.array.len(),
        );
        self.find_last_monotonous_last_idx = (index + 1).max(0) as usize;
        if index == -1 {
            None
        } else {
            self.array.get(index as usize)
        }
    }
}

/// Returns the first item that is equal to or greater than every other item.
pub fn find_first_max<'a, T>(array: &'a [T], comparator: &Comparator<T>) -> Option<&'a T> {
    if array.is_empty() {
        return None;
    }
    let mut max = &array[0];
    for item in &array[1..] {
        if comparator(item, max) > 0 {
            max = item;
        }
    }
    Some(max)
}

/// Returns the last item that is equal to or greater than every other item.
pub fn find_last_max<'a, T>(array: &'a [T], comparator: &Comparator<T>) -> Option<&'a T> {
    if array.is_empty() {
        return None;
    }
    let mut max = &array[0];
    for item in &array[1..] {
        if comparator(item, max) >= 0 {
            max = item;
        }
    }
    Some(max)
}

/// Returns the first item that is equal to or less than every other item.
pub fn find_first_min<'a, T>(array: &'a [T], comparator: &Comparator<T>) -> Option<&'a T> {
    if array.is_empty() {
        return None;
    }
    let mut min = &array[0];
    for item in &array[1..] {
        if comparator(item, min) < 0 {
            min = item;
        }
    }
    Some(min)
}

/// Returns the index of the first maximum item, or `-1` for an empty array.
pub fn find_max_idx<T>(array: &[T], comparator: &Comparator<T>) -> isize {
    if array.is_empty() {
        return -1;
    }
    let mut max_idx = 0;
    for index in 1..array.len() {
        if comparator(&array[index], &array[max_idx]) > 0 {
            max_idx = index;
        }
    }
    max_idx as isize
}

/// Returns the first mapped value that is not `None`.
pub fn map_find_first<T, R>(
    items: impl IntoIterator<Item = T>,
    map_fn: impl Fn(T) -> Option<R>,
) -> Option<R> {
    for value in items {
        if let Some(mapped) = map_fn(value) {
            return Some(mapped);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn finds_first_and_last() {
        let values = [1, 2, 3, 2];
        assert_eq!(find_last(&values, |value, _| *value == 2, None), Some(&2));
        assert_eq!(find_last_idx(&values, |value, _| *value == 2, None), 3);
        assert_eq!(
            find_last(&values, |value, _| *value == 2, Some(2)),
            Some(&2)
        );
        assert_eq!(find_last(&values, |value, _| *value == 2, Some(0)), None);
        assert_eq!(find_last(&values, |value, _| *value == 9, None), None);
        assert_eq!(find_last_idx(&values, |value, _| *value == 9, None), -1);

        assert_eq!(find_first(&values, |value, _| *value == 2, None), Some(&2));
        assert_eq!(find_first_idx(&values, |value, _| *value == 2, None), 1);
        assert_eq!(
            find_first(&values, |value, _| *value == 2, Some(2)),
            Some(&2)
        );
        assert_eq!(find_first(&values, |value, _| *value == 9, None), None);

        let empty: [i32; 0] = [];
        assert_eq!(find_last(&empty, |_, _| true, None), None);
        assert_eq!(find_first(&empty, |_, _| true, None), None);
        assert_eq!(find_first_idx(&empty, |_, _| true, None), -1);
    }

    #[test]
    fn binary_search_monotonous() {
        let values = [1, 2, 3, 4, 5];
        assert_eq!(
            find_last_monotonous(&values, |value| *value <= 3),
            Some(&3)
        );
        assert_eq!(find_last_idx_monotonous(&values, |value| *value <= 3, 0, 5), 2);
        assert_eq!(find_last_monotonous(&values, |_| false), None);
        assert_eq!(find_last_idx_monotonous(&values, |_| false, 0, 5), -1);
        assert_eq!(find_last_idx_monotonous(&values, |value| *value <= 3, 2, 5), 2);

        assert_eq!(
            find_first_monotonous(&values, |value| *value >= 3),
            Some(&3)
        );
        assert_eq!(find_first_idx_monotonous(&values, |value| *value >= 3, 0, 5), 2);
        assert_eq!(find_first_monotonous(&values, |_| false), None);
        assert_eq!(
            find_first_idx_monotonous_or_arr_len(&values, |_| false, 0, 5),
            5
        );
        assert_eq!(find_first_idx_monotonous(&values, |_| false, 0, 5), -1);
    }

    #[test]
    fn monotonous_array_reuses_last_index() {
        let values = [1, 2, 3, 4, 5, 6];
        let mut array = MonotonousArray::new(&values);
        assert_eq!(array.find_last_monotonous(|value| *value <= 4), Some(&4));
        assert_eq!(array.find_last_monotonous(|value| *value <= 5), Some(&5));
        assert_eq!(array.find_last_monotonous(|value| *value <= 6), Some(&6));
        assert_eq!(array.find_last_monotonous(|_| true), Some(&6));

        let mut none = MonotonousArray::new(&values);
        assert_eq!(none.find_last_monotonous(|_| false), None);

        let sub = [2, 4, 6];
        let mut omitted = MonotonousArray::new(&sub);
        assert_eq!(omitted.find_last_monotonous(|value| *value < 3), Some(&2));
    }

    #[test]
    fn finds_max_min_and_mapped() {
        let values = [3, 7, 7, 2];
        let comparator: Comparator<i32> = Arc::new(|a, b| {
            if a > b {
                1
            } else if a < b {
                -1
            } else {
                0
            }
        });
        assert_eq!(find_first_max(&values, &comparator), Some(&7));
        assert_eq!(find_last_max(&values, &comparator), Some(&7));
        assert_eq!(find_first_min(&values, &comparator), Some(&2));
        assert_eq!(find_max_idx(&values, &comparator), 1);

        let empty: [i32; 0] = [];
        assert_eq!(find_first_max(&empty, &comparator), None);
        assert_eq!(find_last_max(&empty, &comparator), None);
        assert_eq!(find_first_min(&empty, &comparator), None);
        assert_eq!(find_max_idx(&empty, &comparator), -1);

        assert_eq!(
            map_find_first(vec![1, 2, 3], |value| if value > 1 { Some(value * 10) } else { None }),
            Some(20)
        );
        assert_eq!(
            map_find_first(vec![1, 2, 3], |_| None::<i32>),
            None
        );
    }

}

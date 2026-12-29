// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/arrays.ts.
//!
//! The port follows the TypeScript behavior, including the seeded shuffle. JavaScript only helpers
//! that check truthiness of arbitrary objects (`isFalsyOrEmpty`, `asArray`, `mapArrayOrNot`) have
//! no meaning in Rust and are left to the type system. Async helpers are synchronous here.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

/// Compare result. Negative if the first value is smaller, positive if larger, zero if equal.
pub type CompareResult = i32;

/// Compare result value for "greater than".
pub const GREATER_THAN: CompareResult = 1;
/// Compare result value for "less than".
pub const LESS_THAN: CompareResult = -1;
/// Compare result value for "neither less nor greater than".
pub const NEITHER_LESS_OR_GREATER_THAN: CompareResult = 0;

/// Returns true when the result says the first value is smaller.
pub fn is_less_than(result: CompareResult) -> bool {
    result < 0
}

/// Returns true when the result says the first value is smaller or equal.
pub fn is_less_than_or_equal(result: CompareResult) -> bool {
    result <= 0
}

/// Returns true when the result says the first value is greater.
pub fn is_greater_than(result: CompareResult) -> bool {
    result > 0
}

/// Returns true when the result says the values are equal.
pub fn is_neither_less_or_greater_than(result: CompareResult) -> bool {
    result == 0
}

/// Compare function for two values.
pub type Comparator<T> = Arc<dyn Fn(&T, &T) -> CompareResult + Send + Sync>;

/// A re-arrangement of items in an array.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Splice<T> {
    pub start: usize,
    pub delete_count: usize,
    pub to_insert: Vec<T>,
}

struct MutableSplice<T> {
    start: usize,
    delete_count: usize,
    to_insert: Vec<T>,
}

/// Returns all but the last entry and the last entry of the array.
///
/// Panics when the array is empty.
pub fn tail<T: Clone>(arr: &[T]) -> (Vec<T>, T) {
    if arr.is_empty() {
        panic!("Invalid tail call");
    }
    let last = arr.len() - 1;
    (arr[..last].to_vec(), arr[last].clone())
}

/// Compares two arrays item by item.
pub fn equals<T, F>(one: Option<&[T]>, other: Option<&[T]>, item_equals: F) -> bool
where
    F: Fn(&T, &T) -> bool,
{
    match (one, other) {
        (None, None) => true,
        (Some(one), Some(other)) => {
            if one.len() != other.len() {
                return false;
            }
            one.iter()
                .zip(other.iter())
                .all(|(left, right)| item_equals(left, right))
        }
        _ => false,
    }
}

/// Removes the element at the index by replacing it with the last element. Changes the order.
pub fn remove_fast_without_keeping_order<T>(array: &mut Vec<T>, index: usize) {
    let last = array.len() - 1;
    if index < last {
        array.swap(index, last);
    }
    array.pop();
}

/// Performs a binary search over a sorted array. Returns the index if found, or `-(insertion + 1)`
/// if not found.
pub fn binary_search<T, F>(array: &[T], key: &T, comparator: F) -> i32
where
    F: Fn(&T, &T) -> i32,
{
    binary_search2(array.len(), |index| comparator(&array[index], key))
}

/// Performs a binary search over a sorted collection by index. Same return value as
/// [`binary_search`].
pub fn binary_search2<F>(length: usize, compare_to_key: F) -> i32
where
    F: Fn(usize) -> i32,
{
    let mut low: i32 = 0;
    let mut high: i32 = length as i32 - 1;

    while low <= high {
        let mid = (low + high) / 2;
        let comp = compare_to_key(mid as usize);
        if comp < 0 {
            low = mid + 1;
        } else if comp > 0 {
            high = mid - 1;
        } else {
            return mid;
        }
    }
    -(low + 1)
}

fn random_unit() -> f64 {
    static STATE: AtomicU64 = AtomicU64::new(0);
    let mut seed = STATE.load(Ordering::Relaxed);
    if seed == 0 {
        seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos() as u64)
            .unwrap_or(0x9E3779B97F4A7C15)
            | 1;
    }
    seed ^= seed >> 12;
    seed ^= seed << 25;
    seed ^= seed >> 27;
    STATE.store(seed, Ordering::Relaxed);
    let value = seed.wrapping_mul(0x2545F4914F6CDD1D);
    (value >> 11) as f64 / ((1u64 << 53) as f64)
}

/// Finds the nth smallest element in the array using quickselect. The array is not modified.
///
/// Panics when `nth` is out of bounds.
pub fn quick_select<T: Clone, F>(nth: usize, data: &[T], compare: F) -> T
where
    F: Fn(&T, &T) -> i32,
{
    if nth >= data.len() {
        panic!("invalid index");
    }

    let pivot_index = (data.len() as f64 * random_unit()).floor() as usize;
    let pivot_index = pivot_index.min(data.len() - 1);
    let pivot_value = &data[pivot_index];
    let mut lower = Vec::new();
    let mut higher = Vec::new();
    let mut pivots = Vec::new();

    for value in data {
        let result = compare(value, pivot_value);
        if result < 0 {
            lower.push(value.clone());
        } else if result > 0 {
            higher.push(value.clone());
        } else {
            pivots.push(value.clone());
        }
    }

    if nth < lower.len() {
        quick_select(nth, &lower, compare)
    } else if nth < lower.len() + pivots.len() {
        pivots[0].clone()
    } else {
        quick_select(nth - (lower.len() + pivots.len()), &higher, compare)
    }
}

/// Sorts a copy of the data and groups equal elements into sub arrays.
pub fn group_by<T: Clone, F>(data: &[T], compare: F) -> Vec<Vec<T>>
where
    F: Fn(&T, &T) -> i32,
{
    let mut sorted = data.to_vec();
    sorted.sort_by(|a, b| compare(a, b).cmp(&0));
    let mut result: Vec<Vec<T>> = Vec::new();
    for element in sorted {
        match result.last_mut() {
            Some(current_group) if compare(&current_group[0], &element) == 0 => {
                current_group.push(element);
            }
            _ => result.push(vec![element]),
        }
    }
    result
}

/// Splits items into groups of consecutive items where `should_be_grouped` is true for neighbors.
/// Keeps the order of the items.
pub fn group_adjacent_by<T, F>(items: impl IntoIterator<Item = T>, should_be_grouped: F) -> Vec<Vec<T>>
where
    F: Fn(&T, &T) -> bool,
{
    let mut result: Vec<Vec<T>> = Vec::new();

    for item in items {
        let grouped = match result.last().and_then(|group| group.last()) {
            Some(last) => should_be_grouped(last, &item),
            None => false,
        };
        if grouped {
            result.last_mut().unwrap().push(item);
        } else {
            result.push(vec![item]);
        }
    }

    result
}

/// Calls the function for every adjacent pair, including the edges with `None`.
pub fn for_each_adjacent<T, F>(arr: &[T], mut f: F)
where
    F: FnMut(Option<&T>, Option<&T>),
{
    for index in 0..=arr.len() {
        let before = if index == 0 { None } else { Some(&arr[index - 1]) };
        let after = if index == arr.len() { None } else { Some(&arr[index]) };
        f(before, after);
    }
}

/// Calls the function for every element together with its neighbors.
pub fn for_each_with_neighbors<T, F>(arr: &[T], mut f: F)
where
    F: FnMut(Option<&T>, &T, Option<&T>),
{
    for index in 0..arr.len() {
        let before = if index == 0 { None } else { Some(&arr[index - 1]) };
        let after = if index + 1 == arr.len() {
            None
        } else {
            Some(&arr[index + 1])
        };
        f(before, &arr[index], after);
    }
}

/// Concatenates several arrays into one.
pub fn concat_arrays<T: Clone>(arrays: &[&[T]]) -> Vec<T> {
    let mut result = Vec::new();
    for array in arrays {
        result.extend(array.iter().cloned());
    }
    result
}

/// Diffs two sorted arrays and returns the splices that apply the diff.
pub fn sorted_diff<T: Clone, F>(before: &[T], after: &[T], compare: F) -> Vec<Splice<T>>
where
    F: Fn(&T, &T) -> i32,
{
    let mut result: Vec<MutableSplice<T>> = Vec::new();

    fn push_splice<T>(result: &mut Vec<MutableSplice<T>>, start: usize, delete_count: usize, to_insert: Vec<T>) {
        if delete_count == 0 && to_insert.is_empty() {
            return;
        }
        if let Some(latest) = result.last_mut() {
            if latest.start + latest.delete_count == start {
                latest.delete_count += delete_count;
                latest.to_insert.extend(to_insert);
                return;
            }
        }
        result.push(MutableSplice {
            start,
            delete_count,
            to_insert,
        });
    }

    let mut before_idx = 0;
    let mut after_idx = 0;

    loop {
        if before_idx == before.len() {
            push_splice(&mut result, before_idx, 0, after[after_idx..].to_vec());
            break;
        }
        if after_idx == after.len() {
            push_splice(&mut result, before_idx, before.len() - before_idx, Vec::new());
            break;
        }

        let before_element = &before[before_idx];
        let after_element = &after[after_idx];
        let result_compare = compare(before_element, after_element);
        if result_compare == 0 {
            before_idx += 1;
            after_idx += 1;
        } else if result_compare < 0 {
            push_splice(&mut result, before_idx, 1, Vec::new());
            before_idx += 1;
        } else {
            push_splice(&mut result, before_idx, 0, vec![after_element.clone()]);
            after_idx += 1;
        }
    }

    result
        .into_iter()
        .map(|splice| Splice {
            start: splice.start,
            delete_count: splice.delete_count,
            to_insert: splice.to_insert,
        })
        .collect()
}

/// Result of comparing two sorted arrays.
pub struct Delta<T> {
    pub removed: Vec<T>,
    pub added: Vec<T>,
}

/// Computes the removed and added elements between two sorted arrays.
pub fn delta<T: Clone + PartialEq, F>(before: &[T], after: &[T], compare: F) -> Delta<T>
where
    F: Fn(&T, &T) -> i32,
{
    let splices = sorted_diff(before, after, compare);
    let mut removed = Vec::new();
    let mut added = Vec::new();
    for splice in splices {
        let end = splice.start + splice.delete_count;
        for index in splice.start..end {
            removed.push(before[index].clone());
        }
        added.extend(splice.to_insert);
    }
    Delta { removed, added }
}

/// Returns the first n elements of the array when sorted with compare. Faster than a full sort for
/// large arrays when n is small.
pub fn top<T: Clone, F>(array: &[T], compare: F, n: usize) -> Vec<T>
where
    F: Fn(&T, &T) -> i32,
{
    if n == 0 {
        return Vec::new();
    }
    let mut result: Vec<T> = array.iter().take(n).cloned().collect();
    result.sort_by(|a, b| compare(a, b).cmp(&0));
    top_step(array, &compare, &mut result, n, array.len());
    result
}

fn top_step<T: Clone, F>(array: &[T], compare: &F, result: &mut Vec<T>, start: usize, end: usize)
where
    F: Fn(&T, &T) -> i32,
{
    let n = result.len();
    if n == 0 {
        return;
    }
    for index in start..end {
        let element = &array[index];
        if compare(element, &result[n - 1]) < 0 {
            result.pop();
            let position = result
                .iter()
                .position(|candidate| compare(element, candidate) < 0)
                .unwrap_or(result.len());
            result.insert(position, element.clone());
        }
    }
}

/// Removes `None` values from the given slices. The input is not modified.
pub fn coalesce<T: Clone>(array: &[Option<T>]) -> Vec<T> {
    array.iter().filter_map(|value| value.clone()).collect()
}

/// Removes `None` values from the vector in place.
pub fn coalesce_in_place<T>(array: &mut Vec<Option<T>>) {
    array.retain(|value| value.is_some());
}

/// Moves an element inside the array to another index.
pub fn move_item<T>(array: &mut Vec<T>, from: usize, to: usize) {
    let item = array.remove(from);
    array.insert(to, item);
}

/// Removes duplicates. The key function decides which value counts as duplicate.
pub fn distinct<T: Clone, K: Eq + Hash, F>(array: &[T], key_fn: F) -> Vec<T>
where
    F: Fn(&T) -> K,
{
    let mut seen: HashSet<K> = HashSet::new();
    let mut result = Vec::new();
    for element in array {
        if seen.insert(key_fn(element)) {
            result.push(element.clone());
        }
    }
    result
}

/// Returns a stateful filter that accepts every key only once.
pub fn unique_filter<T, K: Eq + Hash, F>(key_fn: F) -> impl FnMut(&T) -> bool
where
    F: Fn(&T) -> K,
{
    let mut seen: HashSet<K> = HashSet::new();
    move |element| seen.insert(key_fn(element))
}

/// Returns the length of the common prefix of two slices.
pub fn common_prefix_length<T, F>(one: &[T], other: &[T], equals: F) -> usize
where
    F: Fn(&T, &T) -> bool,
{
    let mut result = 0;
    let limit = one.len().min(other.len());
    for index in 0..limit {
        if !equals(&one[index], &other[index]) {
            break;
        }
        result += 1;
    }
    result
}

/// Returns numbers from 0 up to but not including `to`.
pub fn range(to: i32) -> Vec<i32> {
    range_from(0, to)
}

/// Returns numbers from `from` towards `to`, excluding `to`. Counts down when `from > to`.
pub fn range_from(from: i32, to: i32) -> Vec<i32> {
    let mut result = Vec::new();
    if from <= to {
        for value in from..to {
            result.push(value);
        }
    } else {
        for value in (to + 1..=from).rev() {
            result.push(value);
        }
    }
    result
}

/// Indexes the array by a key function.
pub fn index<T: Clone, K: Eq + Hash, F>(array: &[T], indexer: F) -> HashMap<K, T>
where
    F: Fn(&T) -> K,
{
    let mut result = HashMap::new();
    for item in array {
        result.insert(indexer(item), item.clone());
    }
    result
}

/// Indexes the array by a key function and maps the values.
pub fn index_map<T, K: Eq + Hash, R, F, M>(array: &[T], indexer: F, mapper: M) -> HashMap<K, R>
where
    F: Fn(&T) -> K,
    M: Fn(&T) -> R,
{
    let mut result = HashMap::new();
    for item in array {
        result.insert(indexer(item), mapper(item));
    }
    result
}

/// Adds an element to the end of the array. Use [`remove`] to remove it again.
pub fn insert<T>(array: &mut Vec<T>, element: T) {
    array.push(element);
}

/// Removes the first occurrence of the element from the array and returns it.
pub fn remove<T: PartialEq>(array: &mut Vec<T>, element: &T) -> Option<T> {
    match array.iter().position(|item| item == element) {
        Some(index) => Some(array.remove(index)),
        None => None,
    }
}

/// Inserts the items into a copy of the target array at the index.
pub fn array_insert<T: Clone>(target: &[T], insert_index: usize, insert_arr: &[T]) -> Vec<T> {
    let mut result = Vec::with_capacity(target.len() + insert_arr.len());
    result.extend(target[..insert_index.min(target.len())].iter().cloned());
    result.extend(insert_arr.iter().cloned());
    result.extend(target[insert_index.min(target.len())..].iter().cloned());
    result
}

/// Fisher and Yates shuffle with an optional seed. The seeded mode matches the TypeScript code.
pub fn shuffle<T>(array: &mut [T], seed: Option<u32>) {
    let mut state = seed;
    let mut next_random = move || -> f64 {
        match state {
            Some(mut current_seed) => {
                let x = (current_seed as f64).sin() * 179426549.0;
                current_seed = current_seed.wrapping_add(1);
                state = Some(current_seed);
                x - x.floor()
            }
            None => random_unit(),
        }
    };

    for index in (1..array.len()).rev() {
        let random = next_random();
        let swap_index = (random * (index + 1) as f64).floor() as usize;
        array.swap(index, swap_index.min(index));
    }
}

/// Moves the value to the start of the array if it exists.
pub fn push_to_start<T: PartialEq>(arr: &mut Vec<T>, value: T) {
    if let Some(index) = arr.iter().position(|item| item == &value) {
        arr.remove(index);
        arr.insert(0, value);
    }
}

/// Moves the value to the end of the array if it exists.
pub fn push_to_end<T: PartialEq>(arr: &mut Vec<T>, value: T) {
    if let Some(index) = arr.iter().position(|item| item == &value) {
        arr.remove(index);
        arr.push(value);
    }
}

/// Appends all items to the array.
pub fn push_many<T: Clone>(arr: &mut Vec<T>, items: &[T]) {
    arr.extend(items.iter().cloned());
}

/// Maps items and skips results that are `None`.
pub fn map_filter<T, U, F>(array: &[T], map_fn: F) -> Vec<U>
where
    F: Fn(&T) -> Option<U>,
{
    let mut result = Vec::new();
    for item in array {
        if let Some(mapped) = map_fn(item) {
            result.push(mapped);
        }
    }
    result
}

/// Removes duplicates while keeping the first occurrence order.
pub fn without_duplicates<T: Eq + Hash + Clone>(array: &[T]) -> Vec<T> {
    let mut seen: HashSet<&T> = HashSet::new();
    let mut result = Vec::new();
    for item in array {
        if seen.insert(item) {
            result.push(item.clone());
        }
    }
    result
}

/// Returns a random element from the array, or `None` when empty.
pub fn get_random_element<T: Clone>(arr: &[T]) -> Option<T> {
    if arr.is_empty() {
        return None;
    }
    let index = (random_unit() * arr.len() as f64).floor() as usize;
    arr.get(index.min(arr.len() - 1)).cloned()
}

fn actual_start_index<T>(array: &[T], start: isize) -> usize {
    if start < 0 {
        (start + array.len() as isize).max(0) as usize
    } else {
        (start as usize).min(array.len())
    }
}

/// Inserts new items at the start index. Supports negative indexes like JavaScript splice.
pub fn insert_into<T: Clone>(array: &mut Vec<T>, start: isize, new_items: &[T]) {
    let start_idx = actual_start_index(array, start);
    let tail: Vec<T> = array.drain(start_idx..).collect();
    array.extend(new_items.iter().cloned());
    array.extend(tail);
}

/// Removes elements at the start index and inserts new items. Supports negative indexes like
/// JavaScript splice. Returns the removed elements.
pub fn splice<T: Clone>(array: &mut Vec<T>, start: isize, delete_count: usize, new_items: &[T]) -> Vec<T> {
    let start_idx = actual_start_index(array, start);
    let end_idx = (start_idx + delete_count).min(array.len());
    let removed: Vec<T> = array.drain(start_idx..end_idx).collect();
    insert_into(array, start_idx as isize, new_items);
    removed
}

/// Builds a comparator that first applies the selector to both items.
pub fn compare_by<TItem: 'static, TCompareBy: 'static>(
    selector: Arc<dyn Fn(&TItem) -> TCompareBy + Send + Sync>,
    comparator: Comparator<TCompareBy>,
) -> Comparator<TItem> {
    Arc::new(move |a, b| comparator(&selector(a), &selector(b)))
}

/// Builds a comparator that uses the next comparator when the previous one returns zero.
pub fn tie_break_comparators<TItem: 'static>(comparators: Vec<Comparator<TItem>>) -> Comparator<TItem> {
    Arc::new(move |item1, item2| {
        for comparator in &comparators {
            let result = comparator(item1, item2);
            if !is_neither_less_or_greater_than(result) {
                return result;
            }
        }
        NEITHER_LESS_OR_GREATER_THAN
    })
}

/// The natural order on numbers.
pub fn number_comparator() -> Comparator<f64> {
    Arc::new(|a, b| {
        if a < b {
            -1
        } else if a > b {
            1
        } else {
            0
        }
    })
}

/// Comparator for booleans where false sorts before true.
pub fn boolean_comparator() -> Comparator<bool> {
    Arc::new(|a, b| match (a, b) {
        (false, true) => -1,
        (true, false) => 1,
        _ => 0,
    })
}

/// Reverses a comparator.
pub fn reverse_order<TItem: 'static>(comparator: Comparator<TItem>) -> Comparator<TItem> {
    Arc::new(move |a, b| -comparator(a, b))
}

/// Returns a comparator that treats `None` as the smallest value.
pub fn compare_undefined_smallest<T: 'static>(comparator: Comparator<T>) -> Comparator<Option<T>> {
    Arc::new(move |a, b| match (a, b) {
        (None, None) => NEITHER_LESS_OR_GREATER_THAN,
        (None, Some(_)) => LESS_THAN,
        (Some(_), None) => GREATER_THAN,
        (Some(a), Some(b)) => comparator(a, b),
    })
}

/// Queue backed by an array. Taking elements from either end is O(1).
#[derive(Debug, Clone)]
pub struct ArrayQueue<T: Clone> {
    items: Vec<T>,
    first_idx: usize,
    last_idx: isize,
}

impl<T: Clone> ArrayQueue<T> {
    /// Creates a queue from the given items.
    pub fn new(items: Vec<T>) -> Self {
        let last_idx = items.len() as isize - 1;
        Self {
            items,
            first_idx: 0,
            last_idx,
        }
    }

    /// Returns the number of items still in the queue.
    pub fn length(&self) -> usize {
        (self.last_idx - self.first_idx as isize + 1).max(0) as usize
    }

    /// Consumes items from the front while the predicate is true. Returns `None` when nothing was
    /// consumed.
    pub fn take_while<F: Fn(&T) -> bool>(&mut self, predicate: F) -> Option<Vec<T>> {
        let mut start_idx = self.first_idx;
        while (start_idx as isize) <= self.last_idx && predicate(&self.items[start_idx]) {
            start_idx += 1;
        }
        if start_idx == self.first_idx {
            return None;
        }
        let result = self.items[self.first_idx..start_idx].to_vec();
        self.first_idx = start_idx;
        Some(result)
    }

    /// Consumes items from the back while the predicate is true. The result keeps array order.
    pub fn take_from_end_while<F: Fn(&T) -> bool>(&mut self, predicate: F) -> Option<Vec<T>> {
        let mut end_idx = self.last_idx;
        while end_idx >= self.first_idx as isize && predicate(&self.items[end_idx as usize]) {
            end_idx -= 1;
        }
        if end_idx == self.last_idx {
            return None;
        }
        let start = (end_idx + 1) as usize;
        let end = (self.last_idx + 1) as usize;
        let result = self.items[start..end].to_vec();
        self.last_idx = end_idx;
        Some(result)
    }

    /// Returns the first item without removing it.
    pub fn peek(&self) -> Option<&T> {
        if self.length() == 0 {
            None
        } else {
            self.items.get(self.first_idx)
        }
    }

    /// Returns the last item without removing it.
    pub fn peek_last(&self) -> Option<&T> {
        if self.length() == 0 {
            None
        } else {
            self.items.get(self.last_idx as usize)
        }
    }

    /// Removes and returns the first item.
    pub fn dequeue(&mut self) -> Option<&T> {
        if self.length() == 0 {
            return None;
        }
        let item = self.items.get(self.first_idx);
        self.first_idx += 1;
        item
    }

    /// Removes and returns the last item.
    pub fn remove_last(&mut self) -> Option<&T> {
        if self.length() == 0 {
            return None;
        }
        let item = self.items.get(self.last_idx as usize);
        self.last_idx -= 1;
        item
    }

    /// Takes the given number of items from the front.
    pub fn take_count(&mut self, count: usize) -> Vec<T> {
        let available = self.length();
        let take = count.min(available);
        let result = self.items[self.first_idx..self.first_idx + take].to_vec();
        self.first_idx += take;
        result
    }
}

/// Lazy computed data that is consumed by a callback. Stops when the callback returns false.
pub struct CallbackIterable<T> {
    pub iterate: Arc<dyn Fn(&mut dyn FnMut(&T) -> bool) + Send + Sync>,
}

impl<T: 'static> CallbackIterable<T> {
    /// Creates an iterable from an iterate function.
    pub fn new<F: Fn(&mut dyn FnMut(&T) -> bool) + Send + Sync + 'static>(iterate: F) -> Self {
        Self {
            iterate: Arc::new(iterate),
        }
    }

    /// Calls the handler for every item.
    pub fn for_each<F: FnMut(&T)>(&self, mut handler: F) {
        (self.iterate)(&mut |item| {
            handler(item);
            true
        });
    }

    /// Collects all items into an array.
    pub fn to_array(&self) -> Vec<T>
    where
        T: Clone,
    {
        let mut result = Vec::new();
        (self.iterate)(&mut |item| {
            result.push(item.clone());
            true
        });
        result
    }

    /// Keeps only items that satisfy the predicate.
    pub fn filter<F: Fn(&T) -> bool + Send + Sync + 'static>(&self, predicate: F) -> CallbackIterable<T> {
        let iterate = self.iterate.clone();
        CallbackIterable::new(move |callback| {
            (iterate)(&mut |item| {
                if predicate(item) {
                    callback(item)
                } else {
                    true
                }
            })
        })
    }

    /// Maps every item.
    pub fn map<TResult: 'static, F: Fn(&T) -> TResult + Send + Sync + 'static>(
        &self,
        map_fn: F,
    ) -> CallbackIterable<TResult> {
        let iterate = self.iterate.clone();
        CallbackIterable::new(move |callback| {
            (iterate)(&mut |item| {
                let result = map_fn(item);
                callback(&result)
            })
        })
    }

    /// Returns true when any item satisfies the predicate.
    pub fn some<F: Fn(&T) -> bool>(&self, predicate: F) -> bool {
        let mut result = false;
        (self.iterate)(&mut |item| {
            result = predicate(item);
            !result
        });
        result
    }

    /// Returns the first item that satisfies the predicate.
    pub fn find_first<F: Fn(&T) -> bool>(&self, predicate: F) -> Option<T>
    where
        T: Clone,
    {
        let mut result: Option<T> = None;
        (self.iterate)(&mut |item| {
            if predicate(item) {
                result = Some(item.clone());
                false
            } else {
                true
            }
        });
        result
    }

    /// Returns the last item that satisfies the predicate.
    pub fn find_last<F: Fn(&T) -> bool>(&self, predicate: F) -> Option<T>
    where
        T: Clone,
    {
        let mut result: Option<T> = None;
        (self.iterate)(&mut |item| {
            if predicate(item) {
                result = Some(item.clone());
            }
            true
        });
        result
    }

    /// Returns the item that compares as greatest.
    pub fn find_last_max_by<F: Fn(&T, &T) -> i32>(&self, comparator: F) -> Option<T>
    where
        T: Clone,
    {
        let mut result: Option<T> = None;
        (self.iterate)(&mut |item| {
            let is_greater = match &result {
                None => true,
                Some(current) => is_greater_than(comparator(item, current)),
            };
            if is_greater {
                result = Some(item.clone());
            }
            true
        });
        result
    }
}

/// A re-arrangement of items in an array.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Permutation {
    index_map: Vec<usize>,
}

impl Permutation {
    /// Creates a permutation from an index map.
    pub fn new(index_map: Vec<usize>) -> Self {
        Self { index_map }
    }

    /// Returns a permutation that sorts the array according to the compare function.
    pub fn create_sort_permutation<T, F>(arr: &[T], compare: F) -> Permutation
    where
        F: Fn(&T, &T) -> i32,
    {
        let mut indices: Vec<usize> = (0..arr.len()).collect();
        indices.sort_by(|left, right| compare(&arr[*left], &arr[*right]).cmp(&0));
        Permutation::new(indices)
    }

    /// Returns a new array with the elements re-arranged according to this permutation.
    pub fn apply<T: Clone>(&self, arr: &[T]) -> Vec<T> {
        let mut result = Vec::with_capacity(self.index_map.len());
        for index in &self.index_map {
            result.push(arr[*index].clone());
        }
        result
    }

    /// Returns a permutation that undoes this permutation.
    pub fn inverse(&self) -> Permutation {
        let mut inverse_index_map = vec![0usize; self.index_map.len()];
        for (index, mapped) in self.index_map.iter().enumerate() {
            inverse_index_map[*mapped] = index;
        }
        Permutation::new(inverse_index_map)
    }
}

/// Sums the numbers.
pub fn sum(array: &[f64]) -> f64 {
    array.iter().copied().sum()
}

/// Sums the selected numbers.
pub fn sum_by<T, F: Fn(&T) -> f64>(array: &[T], selector: F) -> f64 {
    array.iter().map(selector).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tail_and_equals() {
        let (rest, last) = tail(&[1, 2, 3]);
        assert_eq!(rest, vec![1, 2]);
        assert_eq!(last, 3);

        assert!(equals(Some(&[1, 2]), Some(&[1, 2]), |a, b| a == b));
        assert!(!equals(Some(&[1, 2]), Some(&[1]), |a, b| a == b));
        assert!(equals::<i32, _>(None, None, |a, b| a == b));
        assert!(!equals(Some(&[1]), None, |a, b| a == b));
    }

    #[test]
    fn remove_fast_without_keeping_order_swaps_last() {
        let mut items = vec![1, 2, 3, 4];
        remove_fast_without_keeping_order(&mut items, 1);
        assert_eq!(items, vec![1, 4, 3]);
    }

    #[test]
    fn binary_search_finds_and_reports_insertion_point() {
        let items = vec![1, 3, 5, 7];
        let comparator = |a: &i32, b: &i32| (a - b).signum();
        assert_eq!(binary_search(&items, &5, comparator), 2);
        assert_eq!(binary_search(&items, &1, comparator), 0);
        assert_eq!(binary_search(&items, &4, comparator), -3);
        assert_eq!(binary_search(&items, &8, comparator), -5);
        assert_eq!(binary_search2(4, |index| comparator(&items[index], &5)), 2);
    }

    #[test]
    fn quick_select_finds_nth_smallest() {
        let items = vec![5, 1, 4, 2, 3];
        let compare = |a: &i32, b: &i32| (a - b).signum();
        assert_eq!(quick_select(0, &items, compare), 1);
        assert_eq!(quick_select(2, &items, compare), 3);
        assert_eq!(quick_select(4, &items, compare), 5);
    }

    #[test]
    fn group_by_and_group_adjacent_by() {
        let items = vec![3, 1, 2, 4, 6, 5];
        let groups = group_by(&items, |a, b| (a % 2).cmp(&(b % 2)) as i32);
        assert_eq!(groups, vec![vec![2, 4, 6], vec![3, 1, 5]]);

        let adjacent = group_adjacent_by(vec![1, 2, 4, 5, 7], |a, b| b - a == 1);
        assert_eq!(adjacent, vec![vec![1, 2], vec![4, 5], vec![7]]);
    }

    #[test]
    fn neighbors_and_concat() {
        let mut adjacent_result = Vec::new();
        for_each_adjacent(&[1, 2], |before, after| {
            adjacent_result.push((before.copied(), after.copied()));
        });
        assert_eq!(
            adjacent_result,
            vec![(None, Some(1)), (Some(1), Some(2)), (Some(2), None)]
        );

        let mut neighbor_result = Vec::new();
        for_each_with_neighbors(&[1, 2, 3], |before, element, after| {
            neighbor_result.push((before.copied(), *element, after.copied()));
        });
        assert_eq!(
            neighbor_result,
            vec![(None, 1, Some(2)), (Some(1), 2, Some(3)), (Some(2), 3, None)]
        );

        assert_eq!(concat_arrays(&[&[1, 2][..], &[3][..]]), vec![1, 2, 3]);
    }

    #[test]
    fn sorted_diff_and_delta() {
        let compare = |a: &i32, b: &i32| (a - b).signum();
        let splices = sorted_diff(&[1, 2, 4, 5], &[1, 3, 4, 5, 6], compare);
        assert_eq!(splices.len(), 2);
        assert_eq!(splices[0].start, 1);
        assert_eq!(splices[0].delete_count, 1);
        assert_eq!(splices[0].to_insert, vec![3]);
        assert_eq!(splices[1].start, 4);
        assert_eq!(splices[1].delete_count, 0);
        assert_eq!(splices[1].to_insert, vec![6]);

        let result = delta(&[1, 2, 4, 5], &[1, 3, 4, 5, 6], compare);
        assert_eq!(result.removed, vec![2]);
        assert_eq!(result.added, vec![3, 6]);
    }

    #[test]
    fn top_returns_smallest_n() {
        let compare = |a: &i32, b: &i32| (a - b).signum();
        assert_eq!(top(&[5, 1, 4, 2, 3], compare, 3), vec![1, 2, 3]);
        assert!(top(&[5, 1, 4], compare, 0).is_empty());
    }

    #[test]
    fn coalesce_and_move_and_distinct() {
        assert_eq!(coalesce(&[Some(1), None, Some(3)]), vec![1, 3]);
        let mut items = vec![Some(1), None, Some(3)];
        coalesce_in_place(&mut items);
        assert_eq!(items, vec![Some(1), Some(3)]);

        let mut values = vec!["a", "b", "c"];
        move_item(&mut values, 0, 2);
        assert_eq!(values, vec!["b", "c", "a"]);

        assert_eq!(distinct(&[1, 2, 3, 4], |value| value % 2), vec![1, 2]);
        let mut unique = unique_filter(|value: &i32| *value);
        assert!(unique(&1));
        assert!(!unique(&1));
        assert!(unique(&2));
    }

    #[test]
    fn prefix_range_index_and_insert_remove() {
        assert_eq!(common_prefix_length(&[1, 2, 3], &[1, 2, 4], |a, b| a == b), 2);
        assert_eq!(range(4), vec![0, 1, 2, 3]);
        assert_eq!(range_from(3, 1), vec![3, 2]);
        let indexed = index(&["ab", "cd"], |value| value.chars().next().unwrap());
        assert_eq!(indexed.get(&'a'), Some(&"ab"));
        let mapped = index_map(&["ab", "cd"], |value| value.chars().next().unwrap(), |value| value.len());
        assert_eq!(mapped.get(&'c'), Some(&2));

        let mut list = vec![1, 2];
        insert(&mut list, 3);
        assert_eq!(remove(&mut list, &2), Some(2));
        assert_eq!(remove(&mut list, &9), None);
        assert_eq!(array_insert(&[1, 2, 3], 1, &[8, 9]), vec![1, 8, 9, 2, 3]);
    }

    #[test]
    fn shuffle_is_deterministic_with_seed() {
        let mut first = vec![1, 2, 3, 4, 5];
        let mut second = vec![1, 2, 3, 4, 5];
        shuffle(&mut first, Some(42));
        shuffle(&mut second, Some(42));
        assert_eq!(first, second);
        let mut sorted = first.clone();
        sorted.sort();
        assert_eq!(sorted, vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn push_helpers_map_filter_and_duplicates() {
        let mut items = vec![1, 2, 3];
        push_to_start(&mut items, 3);
        assert_eq!(items, vec![3, 1, 2]);
        push_to_end(&mut items, 3);
        assert_eq!(items, vec![1, 2, 3]);
        push_many(&mut items, &[4, 5]);
        assert_eq!(items.len(), 5);

        assert_eq!(map_filter(&[1, 2, 3], |value| if value % 2 == 1 { Some(value * 10) } else { None }), vec![10, 30]);
        assert_eq!(without_duplicates(&[1, 2, 1, 3, 2]), vec![1, 2, 3]);
        assert!(get_random_element::<i32>(&[]).is_none());
        assert!(get_random_element(&[7]).is_some());
    }

    #[test]
    fn insert_into_and_splice_support_negative_indexes() {
        let mut items = vec![1, 2, 3, 4];
        insert_into(&mut items, 1, &[9, 9]);
        assert_eq!(items, vec![1, 9, 9, 2, 3, 4]);

        let mut items = vec![1, 2, 3, 4];
        insert_into(&mut items, -1, &[9]);
        assert_eq!(items, vec![1, 2, 3, 9, 4]);

        let mut items = vec![1, 2, 3, 4];
        let removed = splice(&mut items, 1, 2, &[8]);
        assert_eq!(removed, vec![2, 3]);
        assert_eq!(items, vec![1, 8, 4]);

        let mut items = vec![1, 2, 3];
        let removed = splice(&mut items, -2, 1, &[]);
        assert_eq!(removed, vec![2]);
        assert_eq!(items, vec![1, 3]);
    }

    #[test]
    fn comparators_helpers() {
        let selector = Arc::new(|item: &(String, i32)| item.1);
        let by_second = compare_by(selector, number_comparator_i32());
        assert_eq!(by_second(&("a".to_string(), 2), &("b".to_string(), 1)), 1);

        let tie_break = tie_break_comparators(vec![
            Arc::new(|a: &i32, b: &i32| (a % 3).cmp(&(b % 3)) as i32),
            number_comparator_i32(),
        ]);
        assert_eq!(tie_break(&4, &1), 1);

        let reversed = reverse_order(number_comparator_i32());
        assert_eq!(reversed(&1, &2), 1);

        let with_none = compare_undefined_smallest(number_comparator_i32());
        assert_eq!(with_none(&None, &Some(1)), -1);
        assert_eq!(with_none(&Some(1), &None), 1);
        assert_eq!(boolean_comparator()(&false, &true), -1);
    }

    fn number_comparator_i32() -> Comparator<i32> {
        Arc::new(|a, b| (a - b).signum())
    }

    #[test]
    fn array_queue_operations() {
        let mut queue = ArrayQueue::new(vec![1, 2, 3, 4]);
        assert_eq!(queue.length(), 4);
        assert_eq!(queue.peek(), Some(&1));
        assert_eq!(queue.peek_last(), Some(&4));
        assert_eq!(queue.take_while(|value| *value < 3), Some(vec![1, 2]));
        assert_eq!(queue.take_while(|value| *value < 3), None);
        assert_eq!(queue.dequeue(), Some(&3));
        assert_eq!(queue.remove_last(), Some(&4));
        assert_eq!(queue.length(), 0);
        assert_eq!(queue.dequeue(), None);

        let mut queue = ArrayQueue::new(vec![1, 2, 3, 4]);
        assert_eq!(queue.take_from_end_while(|value| *value > 2), Some(vec![3, 4]));
        assert_eq!(queue.take_count(1), vec![1]);
        assert_eq!(queue.length(), 1);
    }

    #[test]
    fn callback_iterable_lazy_operations() {
        let items = Arc::new(vec![1, 2, 3, 4, 5]);
        let source = CallbackIterable::new({
            let items = items.clone();
            move |callback| {
                for item in items.iter() {
                    if !callback(item) {
                        break;
                    }
                }
            }
        });
        assert_eq!(source.filter(|value| value % 2 == 1).to_array(), vec![1, 3, 5]);
        assert_eq!(source.map(|value| value * 2).to_array(), vec![2, 4, 6, 8, 10]);
        assert!(source.some(|value| *value == 4));
        assert_eq!(source.find_first(|value| *value > 3), Some(4));
        assert_eq!(source.find_last(|value| *value < 3), Some(2));
        let comparator = |a: &i32, b: &i32| (a - b).signum();
        assert_eq!(source.find_last_max_by(comparator), Some(5));
        let mut total = 0;
        source.for_each(|value| total += value);
        assert_eq!(total, 15);
    }

    #[test]
    fn permutation_applies_and_inverts() {
        let items = vec![3, 1, 2];
        let permutation = Permutation::create_sort_permutation(&items, |a: &i32, b: &i32| (a - b).signum());
        let sorted = permutation.apply(&items);
        assert_eq!(sorted, vec![1, 2, 3]);
        let restored = permutation.inverse().apply(&sorted);
        assert_eq!(restored, items);
    }

    #[test]
    fn sum_and_sum_by() {
        assert_eq!(sum(&[1.0, 2.5, 3.5]), 7.0);
        assert_eq!(sum_by(&["a", "bb"], |value| value.len() as f64), 3.0);
    }
}

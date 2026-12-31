// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/iterator.ts.
//!
//! Rust iterators cover the generator helpers of the TypeScript `Iterable` namespace. The
//! runtime `is` check and the async iterable helpers (`asyncToArray`, `asyncToArrayFlat`) need
//! JavaScript reflection or streams and are not ported.

/// Returns a single element iterator.
pub fn single<T>(element: T) -> impl Iterator<Item = T> {
    std::iter::once(element)
}

/// Returns an empty iterator.
pub fn empty<T>() -> impl Iterator<Item = T> {
    std::iter::empty()
}

/// Returns the elements of the slice in reverse order.
pub fn reverse<T>(array: &[T]) -> impl Iterator<Item = &T> {
    array.iter().rev()
}

/// Returns true when the iterator yields no elements.
pub fn is_empty<I: IntoIterator>(iterable: I) -> bool {
    iterable.into_iter().next().is_none()
}

/// Returns the first element of the iterator.
pub fn first<I: IntoIterator>(iterable: I) -> Option<I::Item> {
    iterable.into_iter().next()
}

/// Returns true when the predicate holds for at least one element. The predicate gets the
/// element and its zero based index.
pub fn some<T, I>(iterable: I, mut predicate: impl FnMut(T, usize) -> bool) -> bool
where
    I: IntoIterator<Item = T>,
{
    iterable
        .into_iter()
        .enumerate()
        .any(|(index, element)| predicate(element, index))
}

/// Returns true when the predicate holds for every element. The predicate gets the element and
/// its zero based index.
pub fn every<T, I>(iterable: I, mut predicate: impl FnMut(T, usize) -> bool) -> bool
where
    I: IntoIterator<Item = T>,
{
    iterable
        .into_iter()
        .enumerate()
        .all(|(index, element)| predicate(element, index))
}

/// Returns the first element that satisfies the predicate.
pub fn find<T, I>(iterable: I, mut predicate: impl FnMut(&T) -> bool) -> Option<T>
where
    I: IntoIterator<Item = T>,
{
    iterable.into_iter().find(|element| predicate(element))
}

/// Returns a lazy iterator over the elements that satisfy the predicate.
pub fn filter<T, I>(iterable: I, mut predicate: impl FnMut(&T) -> bool) -> impl Iterator<Item = T>
where
    I: IntoIterator<Item = T>,
{
    iterable.into_iter().filter(move |element| predicate(element))
}

/// Maps every element with the index aware function.
pub fn map<T, R, I>(iterable: I, mut map_fn: impl FnMut(T, usize) -> R) -> impl Iterator<Item = R>
where
    I: IntoIterator<Item = T>,
{
    iterable
        .into_iter()
        .enumerate()
        .map(move |(index, element)| map_fn(element, index))
}

/// Maps every element to a list and flattens the result.
pub fn flat_map<T, R, I>(
    iterable: I,
    mut map_fn: impl FnMut(T, usize) -> Vec<R>,
) -> impl Iterator<Item = R>
where
    I: IntoIterator<Item = T>,
{
    iterable
        .into_iter()
        .enumerate()
        .flat_map(move |(index, element)| map_fn(element, index).into_iter())
}

/// Concatenates several iterables into one vector.
pub fn concat<T>(iterables: Vec<Vec<T>>) -> Vec<T> {
    iterables.into_iter().flatten().collect()
}

/// Folds the iterable with the reducer, starting with `initial_value`.
pub fn reduce<T, R, I>(iterable: I, mut reducer: impl FnMut(R, T) -> R, initial_value: R) -> R
where
    I: IntoIterator<Item = T>,
{
    let mut value = initial_value;
    for element in iterable {
        value = reducer(value, element);
    }
    value
}

/// Returns the number of elements.
pub fn length<I: IntoIterator>(iterable: I) -> usize {
    iterable.into_iter().count()
}

/// Collects the iterable into a vector.
pub fn to_array<I: IntoIterator>(iterable: I) -> Vec<I::Item> {
    iterable.into_iter().collect()
}

/// Returns a slice of the array with the same semantics as `Array.prototype.slice`. Negative
/// indices count from the end.
pub fn slice<T: Clone>(arr: &[T], from: isize, to: Option<isize>) -> Vec<T> {
    let length = arr.len() as isize;
    let mut from = from;
    if from < -length {
        from = 0;
    }
    if from < 0 {
        from += length;
    }

    let mut to = to.unwrap_or(length);
    if to < 0 {
        to += length;
    } else if to > length {
        to = length;
    }

    let mut result = Vec::new();
    let mut index = from;
    while index < to {
        if index >= 0 && index < length {
            result.push(arr[index as usize].clone());
        }
        index += 1;
    }
    result
}

/// Consumes at most `at_most` elements and returns the consumed elements and the rest.
pub fn consume<T>(mut iterable: Vec<T>, at_most: usize) -> (Vec<T>, Vec<T>) {
    if at_most >= iterable.len() {
        return (iterable, Vec::new());
    }
    let rest = iterable.split_off(at_most);
    (iterable, rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_empty_reverse_and_first() {
        assert_eq!(to_array(single(5)), vec![5]);
        assert_eq!(to_array(empty::<i32>()), Vec::<i32>::new());
        let values = [1, 2, 3];
        assert_eq!(reverse(&values).copied().collect::<Vec<_>>(), vec![3, 2, 1]);
        assert!(is_empty(empty::<i32>()));
        assert!(!is_empty(single(1)));
        assert_eq!(first(single(7)), Some(7));
        assert_eq!(first(empty::<i32>()), None);
    }

    #[test]
    fn predicates_find_and_filters() {
        let values = vec![1, 2, 3, 4];
        assert!(some(values.clone(), |value, _| value == 3));
        assert!(!some(values.clone(), |value, _| value == 9));
        assert!(some(values.clone(), |value, index| value == 2 && index == 1));
        assert!(every(values.clone(), |value, _| value > 0));
        assert!(!every(values.clone(), |_value, index| index < 3));
        assert_eq!(find(values.clone(), |value| *value > 2), Some(3));
        assert_eq!(find(values.clone(), |value| *value > 9), None);
        assert_eq!(
            filter(values.clone(), |value| *value % 2 == 0).collect::<Vec<_>>(),
            vec![2, 4]
        );
        assert_eq!(
            map(values.clone(), |value, index| value * 10 + index as i32).collect::<Vec<_>>(),
            vec![10, 21, 32, 43]
        );
        assert_eq!(
            flat_map(values.clone(), |value, index| vec![value, index as i32])
                .collect::<Vec<_>>(),
            vec![1, 0, 2, 1, 3, 2, 4, 3]
        );
    }

    #[test]
    fn concat_reduce_and_length() {
        assert_eq!(concat(vec![vec![1, 2], vec![3]]), vec![1, 2, 3]);
        assert_eq!(
            reduce(vec![1, 2, 3], |total, value| total + value, 10),
            16
        );
        assert_eq!(length(vec![1, 2, 3]), 3);
        assert_eq!(length(empty::<i32>()), 0);
    }

    #[test]
    fn slice_matches_javascript_semantics() {
        let values = vec![0, 1, 2, 3, 4];
        assert_eq!(slice(&values, 1, None), vec![1, 2, 3, 4]);
        assert_eq!(slice(&values, 1, Some(3)), vec![1, 2]);
        assert_eq!(slice(&values, -2, None), vec![3, 4]);
        assert_eq!(slice(&values, -10, Some(2)), vec![0, 1]);
        assert_eq!(slice(&values, 3, Some(1)), Vec::<i32>::new());
        assert_eq!(slice(&values, 0, Some(-1)), vec![0, 1, 2, 3]);
        assert_eq!(slice(&values, 0, Some(10)), vec![0, 1, 2, 3, 4]);
    }

    #[test]
    fn consume_splits_the_iterable() {
        let (consumed, rest) = consume(vec![1, 2, 3, 4], 2);
        assert_eq!(consumed, vec![1, 2]);
        assert_eq!(rest, vec![3, 4]);
        let (consumed, rest) = consume(vec![1], 5);
        assert_eq!(consumed, vec![1]);
        assert!(rest.is_empty());
        let (consumed, rest) = consume(vec![1, 2], 0);
        assert!(consumed.is_empty());
        assert_eq!(rest, vec![1, 2]);
    }
}

// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/collections.ts.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

/// Diff between two sets.
pub struct SetDiff<T> {
    pub removed: Vec<T>,
    pub added: Vec<T>,
}

/// Diff between two maps.
pub struct MapDiff<V> {
    pub removed: Vec<V>,
    pub added: Vec<V>,
}

/// Groups elements into a map of arrays using the group function.
pub fn group_by_map<K: Eq + Hash, V: Clone, F: Fn(&V) -> K>(data: &[V], group_fn: F) -> HashMap<K, Vec<V>> {
    let mut result: HashMap<K, Vec<V>> = HashMap::new();
    for element in data {
        result.entry(group_fn(element)).or_default().push(element.clone());
    }
    result
}

/// Groups elements into an array map using the group function. Same behavior as [`group_by_map`]
/// without a value clone requirement for the key.
pub fn group_by<K: Eq + Hash + Clone, V: Clone, F: Fn(&V) -> K>(data: &[V], group_fn: F) -> HashMap<K, Vec<V>> {
    group_by_map(data, group_fn)
}

/// Computes the removed and added elements between two sets.
pub fn diff_sets<T: Eq + Hash + Clone>(before: &HashSet<T>, after: &HashSet<T>) -> SetDiff<T> {
    let removed = before
        .iter()
        .filter(|element| !after.contains(*element))
        .cloned()
        .collect();
    let added = after
        .iter()
        .filter(|element| !before.contains(*element))
        .cloned()
        .collect();
    SetDiff { removed, added }
}

/// Returns true when both sets contain the same elements.
pub fn equal_sets<T: Eq + Hash>(a: &HashSet<T>, b: &HashSet<T>) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().all(|element| b.contains(element))
}

/// Computes the removed and added values between two maps, compared by key.
pub fn diff_maps<K: Eq + Hash, V: Clone>(
    before: &HashMap<K, V>,
    after: &HashMap<K, V>,
) -> MapDiff<V> {
    let removed = before
        .iter()
        .filter(|(key, _)| !after.contains_key(*key))
        .map(|(_, value)| value.clone())
        .collect();
    let added = after
        .iter()
        .filter(|(key, _)| !before.contains_key(*key))
        .map(|(_, value)| value.clone())
        .collect();
    MapDiff { removed, added }
}

/// Returns a new set with the elements of `set_b` that are also in `set_a`.
pub fn intersection<T: Eq + Hash + Clone>(
    set_a: &HashSet<T>,
    set_b: impl IntoIterator<Item = T>,
) -> HashSet<T> {
    let mut result = HashSet::new();
    for element in set_b {
        if set_a.contains(&element) {
            result.insert(element);
        }
    }
    result
}

/// Set with custom key extraction. Two values with the same key are equal in this set.
pub struct SetWithKey<T, K: Eq + Hash> {
    map: HashMap<K, T>,
    to_key: Box<dyn Fn(&T) -> K>,
}

impl<T, K: Eq + Hash> SetWithKey<T, K> {
    /// Creates a set with the given values and key function.
    pub fn new(values: Vec<T>, to_key: impl Fn(&T) -> K + 'static) -> Self {
        let mut result = Self {
            map: HashMap::new(),
            to_key: Box::new(to_key),
        };
        for value in values {
            result.add(value);
        }
        result
    }

    /// Returns the number of values.
    pub fn size(&self) -> usize {
        self.map.len()
    }

    /// Adds a value. Replaces a previous value with the same key.
    pub fn add(&mut self, value: T) {
        let key = (self.to_key)(&value);
        self.map.insert(key, value);
    }

    /// Removes the value with the same key as the given value.
    pub fn delete(&mut self, value: &T) -> bool {
        let key = (self.to_key)(value);
        self.map.remove(&key).is_some()
    }

    /// Returns true when a value with the same key exists.
    pub fn has(&self, value: &T) -> bool {
        let key = (self.to_key)(value);
        self.map.contains_key(&key)
    }

    /// Returns all values.
    pub fn values(&self) -> Vec<&T> {
        self.map.values().collect()
    }

    /// Removes all values.
    pub fn clear(&mut self) {
        self.map.clear();
    }

    /// Calls the function for every value.
    pub fn for_each<F: FnMut(&T)>(&self, mut callback: F) {
        for value in self.map.values() {
            callback(value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_by_map_groups_values() {
        let grouped = group_by_map(&[1, 2, 3, 4, 5], |value| value % 2);
        assert_eq!(grouped.get(&1).unwrap(), &vec![1, 3, 5]);
        assert_eq!(grouped.get(&0).unwrap(), &vec![2, 4]);
    }

    #[test]
    fn set_diff_and_equality() {
        let before: HashSet<i32> = [1, 2, 3].into_iter().collect();
        let after: HashSet<i32> = [2, 3, 4].into_iter().collect();
        let diff = diff_sets(&before, &after);
        assert_eq!(diff.removed, vec![1]);
        assert_eq!(diff.added, vec![4]);

        assert!(equal_sets(&before, &before.clone()));
        assert!(!equal_sets(&before, &after));

        let common = intersection(&before, after.iter().copied());
        assert_eq!(common, [2, 3].into_iter().collect());
    }

    #[test]
    fn map_diff_reports_values() {
        let before: HashMap<&str, i32> = [("a", 1), ("b", 2)].into_iter().collect();
        let after: HashMap<&str, i32> = [("a", 1), ("c", 3)].into_iter().collect();
        let diff = diff_maps(&before, &after);
        assert_eq!(diff.removed, vec![2]);
        assert_eq!(diff.added, vec![3]);
    }

    #[test]
    fn set_with_key_uses_extracted_key() {
        let mut set = SetWithKey::new(vec!["a".to_string(), "ab".to_string()], |value: &String| value.len());
        assert_eq!(set.size(), 2);
        assert!(set.has(&"q".to_string()));
        assert!(!set.has(&"xyz".to_string()));
        set.add("xy".to_string());
        assert_eq!(set.size(), 2);
        set.add("cdef".to_string());
        assert_eq!(set.size(), 3);
        assert!(set.delete(&"zz".to_string()));
        assert!(!set.delete(&"zz".to_string()));
        set.clear();
        assert_eq!(set.size(), 0);
    }
}

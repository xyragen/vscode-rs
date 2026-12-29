// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/map.ts.
//!
//! The port covers every container that does not depend on the URI type. `ResourceMap`,
//! `ResourceSet`, `DisposableResourceMap` and `NKeyMap` follow with the URI port.

use std::collections::{HashMap, HashSet};
use std::fmt::Display;
use std::hash::Hash;

/// Returns the value stored for the key, or inserts and returns the given value.
pub fn get_or_set<K: Eq + Hash, V: Clone>(map: &mut HashMap<K, V>, key: K, value: V) -> V {
    match map.get(&key) {
        Some(existing) => existing.clone(),
        None => {
            map.insert(key, value.clone());
            value
        }
    }
}

/// Returns a readable representation of a map, for example `Map(1) {a => 1}`.
pub fn map_to_string<K: Display, V: Display>(map: &HashMap<K, V>) -> String {
    let entries: Vec<String> = map
        .iter()
        .map(|(key, value)| format!("{} => {}", key, value))
        .collect();
    format!("Map({}) {{{}}}", map.len(), entries.join(", "))
}

/// Returns a readable representation of a set, for example `Set(1) {a}`.
pub fn set_to_string<K: Display>(set: &HashSet<K>) -> String {
    let entries: Vec<String> = set.iter().map(|value| value.to_string()).collect();
    format!("Set({}) {{{}}}", set.len(), entries.join(", "))
}

/// Touch mode for [`LinkedMap`] lookups.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Touch {
    /// Do not change the order.
    None,
    /// Move the item to the front.
    AsOld,
    /// Move the item to the back.
    AsNew,
}

struct Node<K, V> {
    key: K,
    value: V,
    previous: Option<usize>,
    next: Option<usize>,
}

/// Map that keeps track of the insertion order.
pub struct LinkedMap<K: Eq + Hash + Clone, V> {
    map: HashMap<K, usize>,
    nodes: Vec<Option<Node<K, V>>>,
    free: Vec<usize>,
    head: Option<usize>,
    tail: Option<usize>,
    size: usize,
    state: u64,
}

impl<K: Eq + Hash + Clone, V> Default for LinkedMap<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Eq + Hash + Clone, V> LinkedMap<K, V> {
    /// Creates an empty map.
    pub fn new() -> Self {
        Self {
            map: HashMap::new(),
            nodes: Vec::new(),
            free: Vec::new(),
            head: None,
            tail: None,
            size: 0,
            state: 0,
        }
    }

    /// Removes all entries.
    pub fn clear(&mut self) {
        self.map.clear();
        self.nodes.clear();
        self.free.clear();
        self.head = None;
        self.tail = None;
        self.size = 0;
        self.state += 1;
    }

    /// Returns true when the map is empty.
    pub fn is_empty(&self) -> bool {
        self.head.is_none() && self.tail.is_none()
    }

    /// Returns the number of entries.
    pub fn size(&self) -> usize {
        self.size
    }

    /// Returns the first value.
    pub fn first(&self) -> Option<&V> {
        self.head.and_then(|index| self.nodes[index].as_ref()).map(|node| &node.value)
    }

    /// Returns the last value.
    pub fn last(&self) -> Option<&V> {
        self.tail.and_then(|index| self.nodes[index].as_ref()).map(|node| &node.value)
    }

    /// Returns true when the key exists.
    pub fn has(&self, key: &K) -> bool {
        self.map.contains_key(key)
    }

    fn node(&self, index: usize) -> &Node<K, V> {
        self.nodes[index].as_ref().expect("node must exist")
    }

    fn node_mut(&mut self, index: usize) -> &mut Node<K, V> {
        self.nodes[index].as_mut().expect("node must exist")
    }

    fn alloc(&mut self, node: Node<K, V>) -> usize {
        match self.free.pop() {
            Some(index) => {
                self.nodes[index] = Some(node);
                index
            }
            None => {
                self.nodes.push(Some(node));
                self.nodes.len() - 1
            }
        }
    }

    /// Returns the value for the key and optionally touches the entry order.
    pub fn get(&mut self, key: &K, touch: Touch) -> Option<&V> {
        let index = *self.map.get(key)?;
        if touch != Touch::None {
            self.touch(index, touch);
        }
        self.nodes[index].as_ref().map(|node| &node.value)
    }

    /// Stores a value. With `Touch::AsOld` or `Touch::AsNew` the entry order changes.
    pub fn set(&mut self, key: K, value: V, touch: Touch) {
        if let Some(&index) = self.map.get(&key) {
            self.node_mut(index).value = value;
            if touch != Touch::None {
                self.touch(index, touch);
            }
            return;
        }

        let index = self.alloc(Node {
            key: key.clone(),
            value,
            previous: None,
            next: None,
        });
        match touch {
            Touch::AsOld => self.add_item_first(index),
            Touch::None | Touch::AsNew => self.add_item_last(index),
        }
        self.map.insert(key, index);
        self.size += 1;
    }

    /// Removes the key and returns true when it existed.
    pub fn delete(&mut self, key: &K) -> bool {
        self.remove(key).is_some()
    }

    /// Removes the key and returns its value.
    pub fn remove(&mut self, key: &K) -> Option<V> {
        let index = self.map.remove(key)?;
        let value = self.remove_item(index);
        self.size -= 1;
        Some(value)
    }

    /// Removes and returns the first value.
    pub fn shift(&mut self) -> Option<V> {
        let index = self.head?;
        let key = self.node(index).key.clone();
        self.map.remove(&key);
        let value = self.remove_item(index);
        self.size -= 1;
        Some(value)
    }

    /// Calls the callback for every entry in order.
    pub fn for_each<F: FnMut(&K, &V)>(&self, mut callback: F) {
        let mut current = self.head;
        while let Some(index) = current {
            let node = self.node(index);
            callback(&node.key, &node.value);
            current = node.next;
        }
    }

    /// Returns all keys in order.
    pub fn keys(&self) -> Vec<K>
    where
        K: Clone,
    {
        let mut result = Vec::with_capacity(self.size);
        let mut current = self.head;
        while let Some(index) = current {
            let node = self.node(index);
            result.push(node.key.clone());
            current = node.next;
        }
        result
    }

    /// Returns all values in order.
    pub fn values(&self) -> Vec<V>
    where
        V: Clone,
    {
        let mut result = Vec::with_capacity(self.size);
        let mut current = self.head;
        while let Some(index) = current {
            let node = self.node(index);
            result.push(node.value.clone());
            current = node.next;
        }
        result
    }

    /// Returns all entries in order.
    pub fn entries(&self) -> Vec<(K, V)>
    where
        K: Clone,
        V: Clone,
    {
        let mut result = Vec::with_capacity(self.size);
        let mut current = self.head;
        while let Some(index) = current {
            let node = self.node(index);
            result.push((node.key.clone(), node.value.clone()));
            current = node.next;
        }
        result
    }

    /// Removes the oldest entries until the map has `new_size` entries.
    pub fn trim_old(&mut self, new_size: usize) {
        if new_size >= self.size {
            return;
        }
        if new_size == 0 {
            self.clear();
            return;
        }

        let mut current = self.head;
        let mut current_size = self.size;
        while let Some(index) = current {
            if current_size <= new_size {
                break;
            }
            let key = self.node(index).key.clone();
            let next = self.node(index).next;
            self.map.remove(&key);
            self.nodes[index] = None;
            self.free.push(index);
            current = next;
            current_size -= 1;
        }
        self.head = current;
        self.size = current_size;
        if let Some(index) = current {
            self.node_mut(index).previous = None;
        }
        self.state += 1;
    }

    /// Removes the newest entries until the map has `new_size` entries.
    pub fn trim_new(&mut self, new_size: usize) {
        if new_size >= self.size {
            return;
        }
        if new_size == 0 {
            self.clear();
            return;
        }

        let mut current = self.tail;
        let mut current_size = self.size;
        while let Some(index) = current {
            if current_size <= new_size {
                break;
            }
            let key = self.node(index).key.clone();
            let previous = self.node(index).previous;
            self.map.remove(&key);
            self.nodes[index] = None;
            self.free.push(index);
            current = previous;
            current_size -= 1;
        }
        self.tail = current;
        self.size = current_size;
        if let Some(index) = current {
            self.node_mut(index).next = None;
        }
        self.state += 1;
    }

    fn add_item_first(&mut self, index: usize) {
        match (self.head, self.tail) {
            (None, None) => {
                self.tail = Some(index);
            }
            (None, Some(_)) => panic!("Invalid list"),
            (Some(head), _) => {
                self.node_mut(index).next = Some(head);
                self.node_mut(head).previous = Some(index);
            }
        }
        self.head = Some(index);
        self.state += 1;
    }

    fn add_item_last(&mut self, index: usize) {
        match (self.head, self.tail) {
            (None, None) => {
                self.head = Some(index);
            }
            (Some(_), None) => panic!("Invalid list"),
            (_, Some(tail)) => {
                self.node_mut(index).previous = Some(tail);
                self.node_mut(tail).next = Some(index);
            }
        }
        self.tail = Some(index);
        self.state += 1;
    }

    fn remove_item(&mut self, index: usize) -> V {
        let (previous, next) = {
            let node = self.node(index);
            (node.previous, node.next)
        };

        match (previous, next) {
            (None, None) => {
                self.head = None;
                self.tail = None;
            }
            (None, Some(next)) => {
                self.node_mut(next).previous = None;
                self.head = Some(next);
            }
            (Some(previous), None) => {
                self.node_mut(previous).next = None;
                self.tail = Some(previous);
            }
            (Some(previous), Some(next)) => {
                self.node_mut(next).previous = Some(previous);
                self.node_mut(previous).next = Some(next);
            }
        }

        self.state += 1;
        let node = self.nodes[index].take().expect("node must exist");
        self.free.push(index);
        node.value
    }

    fn touch(&mut self, index: usize, touch: Touch) {
        if self.head.is_none() || self.tail.is_none() {
            panic!("Invalid list");
        }

        match touch {
            Touch::None => return,
            Touch::AsOld => {
                if self.head == Some(index) {
                    return;
                }
                let (previous, next) = {
                    let node = self.node(index);
                    (node.previous, node.next)
                };
                if self.tail == Some(index) {
                    let previous = previous.expect("Invalid list");
                    self.node_mut(previous).next = None;
                    self.tail = Some(previous);
                } else {
                    let previous = previous.expect("Invalid list");
                    let next = next.expect("Invalid list");
                    self.node_mut(next).previous = Some(previous);
                    self.node_mut(previous).next = Some(next);
                }
                let head = self.head.expect("Invalid list");
                {
                    let node = self.node_mut(index);
                    node.previous = None;
                    node.next = Some(head);
                }
                self.node_mut(head).previous = Some(index);
                self.head = Some(index);
                self.state += 1;
            }
            Touch::AsNew => {
                if self.tail == Some(index) {
                    return;
                }
                let (previous, next) = {
                    let node = self.node(index);
                    (node.previous, node.next)
                };
                if self.head == Some(index) {
                    let next = next.expect("Invalid list");
                    self.node_mut(next).previous = None;
                    self.head = Some(next);
                } else {
                    let previous = previous.expect("Invalid list");
                    let next = next.expect("Invalid list");
                    self.node_mut(next).previous = Some(previous);
                    self.node_mut(previous).next = Some(next);
                }
                let tail = self.tail.expect("Invalid list");
                {
                    let node = self.node_mut(index);
                    node.next = None;
                    node.previous = Some(tail);
                }
                self.node_mut(tail).next = Some(index);
                self.tail = Some(index);
                self.state += 1;
            }
        }
    }

    /// Returns a snapshot of all entries.
    pub fn to_json(&self) -> Vec<(K, V)>
    where
        K: Clone,
        V: Clone,
    {
        self.entries()
    }

    /// Replaces the content with the given entries.
    pub fn from_json(&mut self, data: Vec<(K, V)>) {
        self.clear();
        for (key, value) in data {
            self.set(key, value, Touch::None);
        }
    }
}

/// Cache that evicts the least recently used entries.
pub struct LRUCache<K: Eq + Hash + Clone, V> {
    map: LinkedMap<K, V>,
    limit: usize,
    ratio: f64,
}

impl<K: Eq + Hash + Clone, V> LRUCache<K, V> {
    /// Creates a cache with the limit and eviction ratio between 0 and 1.
    pub fn new(limit: usize, ratio: f64) -> Self {
        Self {
            map: LinkedMap::new(),
            limit,
            ratio: ratio.clamp(0.0, 1.0),
        }
    }

    /// Returns the limit.
    pub fn limit(&self) -> usize {
        self.limit
    }

    /// Sets the limit and trims when needed.
    pub fn set_limit(&mut self, limit: usize) {
        self.limit = limit;
        self.check_trim();
    }

    /// Returns the eviction ratio.
    pub fn ratio(&self) -> f64 {
        self.ratio
    }

    /// Sets the eviction ratio and trims when needed.
    pub fn set_ratio(&mut self, ratio: f64) {
        self.ratio = ratio.clamp(0.0, 1.0);
        self.check_trim();
    }

    /// Returns the value and marks the key as most recently used.
    pub fn get(&mut self, key: &K) -> Option<&V> {
        self.map.get(key, Touch::AsNew)
    }

    /// Returns the value without changing the order.
    pub fn peek(&mut self, key: &K) -> Option<&V> {
        self.map.get(key, Touch::None)
    }

    /// Stores the value and marks it as most recently used.
    pub fn set(&mut self, key: K, value: V) {
        self.map.set(key, value, Touch::AsNew);
        self.check_trim();
    }

    /// Returns true when the key exists.
    pub fn has(&self, key: &K) -> bool {
        self.map.has(key)
    }

    /// Returns the number of entries.
    pub fn size(&self) -> usize {
        self.map.size()
    }

    /// Deletes the key.
    pub fn delete(&mut self, key: &K) -> bool {
        self.map.delete(key)
    }

    /// Clears the cache.
    pub fn clear(&mut self) {
        self.map.clear();
    }

    /// Returns all values in order.
    pub fn values(&self) -> Vec<V>
    where
        V: Clone,
    {
        self.map.values()
    }

    fn check_trim(&mut self) {
        if self.map.size() > self.limit {
            let new_size = (self.limit as f64 * self.ratio).round() as usize;
            self.map.trim_old(new_size);
        }
    }
}

/// Cache that evicts the most recently used entries.
pub struct MRUCache<K: Eq + Hash + Clone, V> {
    map: LinkedMap<K, V>,
    limit: usize,
    ratio: f64,
}

impl<K: Eq + Hash + Clone, V> MRUCache<K, V> {
    /// Creates a cache with the limit and eviction ratio between 0 and 1.
    pub fn new(limit: usize, ratio: f64) -> Self {
        Self {
            map: LinkedMap::new(),
            limit,
            ratio: ratio.clamp(0.0, 1.0),
        }
    }

    /// Returns the limit.
    pub fn limit(&self) -> usize {
        self.limit
    }

    /// Returns the eviction ratio.
    pub fn ratio(&self) -> f64 {
        self.ratio
    }

    /// Returns the value and marks the key as most recently used.
    pub fn get(&mut self, key: &K) -> Option<&V> {
        self.map.get(key, Touch::AsNew)
    }

    /// Returns the value without changing the order.
    pub fn peek(&mut self, key: &K) -> Option<&V> {
        self.map.get(key, Touch::None)
    }

    /// Stores the value. Trims the newest entry when the limit is reached.
    pub fn set(&mut self, key: K, value: V) {
        if self.limit <= self.map.size() && !self.map.has(&key) {
            let trimmed = (self.limit as f64 * self.ratio).round() as usize;
            self.map.trim_new(trimmed.saturating_sub(1));
        }
        self.map.set(key, value, Touch::AsNew);
    }

    /// Returns true when the key exists.
    pub fn has(&self, key: &K) -> bool {
        self.map.has(key)
    }

    /// Returns the number of entries.
    pub fn size(&self) -> usize {
        self.map.size()
    }

    /// Deletes the key.
    pub fn delete(&mut self, key: &K) -> bool {
        self.map.delete(key)
    }

    /// Clears the cache.
    pub fn clear(&mut self) {
        self.map.clear();
    }

    /// Returns all values in order.
    pub fn values(&self) -> Vec<V>
    where
        V: Clone,
    {
        self.map.values()
    }
}

/// Set that counts how often each value was added.
pub struct CounterSet<T: Eq + Hash> {
    map: HashMap<T, usize>,
}

impl<T: Eq + Hash> Default for CounterSet<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Eq + Hash> CounterSet<T> {
    /// Creates an empty counter set.
    pub fn new() -> Self {
        Self {
            map: HashMap::new(),
        }
    }

    /// Adds one to the counter of the value.
    pub fn add(&mut self, value: T) {
        let counter = self.map.entry(value).or_insert(0);
        *counter += 1;
    }

    /// Removes one from the counter. Returns false when the value was not present.
    pub fn delete(&mut self, value: &T) -> bool {
        let Some(counter) = self.map.get_mut(value) else {
            return false;
        };
        *counter -= 1;
        if *counter == 0 {
            self.map.remove(value);
        }
        true
    }

    /// Returns true when the value has a counter above zero.
    pub fn has(&self, value: &T) -> bool {
        self.map.contains_key(value)
    }
}

/// Map that allows access by key and by value. Values must be unique.
pub struct BidirectionalMap<K: Eq + Hash + Clone, V: Eq + Hash + Clone> {
    by_key: HashMap<K, V>,
    by_value: HashMap<V, K>,
}

impl<K: Eq + Hash + Clone, V: Eq + Hash + Clone> Default for BidirectionalMap<K, V> {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl<K: Eq + Hash + Clone, V: Eq + Hash + Clone> BidirectionalMap<K, V> {
    /// Creates a map from the given entries.
    pub fn new(entries: Vec<(K, V)>) -> Self {
        let mut result = Self {
            by_key: HashMap::new(),
            by_value: HashMap::new(),
        };
        for (key, value) in entries {
            result.set(key, value);
        }
        result
    }

    /// Removes all entries.
    pub fn clear(&mut self) {
        self.by_key.clear();
        self.by_value.clear();
    }

    /// Stores a key and value. Older keys mapping to the same value are removed.
    pub fn set(&mut self, key: K, value: V) {
        if let Some(previous_value) = self.by_key.get(&key).cloned() {
            self.by_value.remove(&previous_value);
        }
        self.by_key.insert(key.clone(), value.clone());
        self.by_value.insert(value, key);
    }

    /// Returns the value for the key.
    pub fn get(&self, key: &K) -> Option<&V> {
        self.by_key.get(key)
    }

    /// Returns the key for the value.
    pub fn get_key(&self, value: &V) -> Option<&K> {
        self.by_value.get(value)
    }

    /// Removes the entry for the key.
    pub fn delete(&mut self, key: &K) -> bool {
        let Some(value) = self.by_key.remove(key) else {
            return false;
        };
        self.by_value.remove(&value);
        true
    }

    /// Calls the callback for every entry.
    pub fn for_each<F: FnMut(&K, &V)>(&self, mut callback: F) {
        for (key, value) in &self.by_key {
            callback(key, value);
        }
    }

    /// Returns all keys.
    pub fn keys(&self) -> Vec<K> {
        self.by_key.keys().cloned().collect()
    }

    /// Returns all values.
    pub fn values(&self) -> Vec<V> {
        self.by_key.values().cloned().collect()
    }
}

/// Map from a key to a set of values.
pub struct SetMap<K: Eq + Hash, V: Eq + Hash> {
    map: HashMap<K, HashSet<V>>,
}

impl<K: Eq + Hash, V: Eq + Hash> Default for SetMap<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Eq + Hash, V: Eq + Hash> SetMap<K, V> {
    /// Creates an empty map.
    pub fn new() -> Self {
        Self {
            map: HashMap::new(),
        }
    }

    /// Adds a value for the key.
    pub fn add(&mut self, key: K, value: V) {
        self.map.entry(key).or_default().insert(value);
    }

    /// Removes a value for the key. Removes the key when its set becomes empty.
    pub fn delete(&mut self, key: &K, value: &V) {
        let Some(values) = self.map.get_mut(key) else {
            return;
        };
        values.remove(value);
        if values.is_empty() {
            self.map.remove(key);
        }
    }

    /// Calls the callback for every value of the key.
    pub fn for_each<F: FnMut(&V)>(&self, key: &K, mut callback: F) {
        if let Some(values) = self.map.get(key) {
            for value in values {
                callback(value);
            }
        }
    }

    /// Returns the values for the key.
    pub fn get(&self, key: &K) -> Vec<&V> {
        match self.map.get(key) {
            Some(values) => values.iter().collect(),
            None => Vec::new(),
        }
    }
}

/// Returns true when both maps contain the same entries.
pub fn maps_strict_equal_ignore_order<K: Eq + Hash, V: PartialEq>(
    a: &HashMap<K, V>,
    b: &HashMap<K, V>,
) -> bool {
    if a.len() != b.len() {
        return false;
    }
    for (key, value) in a {
        match b.get(key) {
            Some(other) => {
                if value != other {
                    return false;
                }
            }
            None => return false,
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_or_set_inserts_only_when_missing() {
        let mut map: HashMap<&str, i32> = HashMap::new();
        assert_eq!(get_or_set(&mut map, "a", 1), 1);
        assert_eq!(get_or_set(&mut map, "a", 2), 1);
        assert_eq!(map.len(), 1);
    }

    #[test]
    fn string_helpers() {
        let mut map: HashMap<&str, i32> = HashMap::new();
        map.insert("a", 1);
        assert_eq!(map_to_string(&map), "Map(1) {a => 1}");
        let set: HashSet<&str> = ["a"].into_iter().collect();
        assert_eq!(set_to_string(&set), "Set(1) {a}");
    }

    #[test]
    fn linked_map_ordering_and_removal() {
        let mut map = LinkedMap::new();
        map.set("a", 1, Touch::None);
        map.set("b", 2, Touch::None);
        map.set("c", 3, Touch::None);
        assert_eq!(map.keys(), vec!["a", "b", "c"]);
        assert_eq!(map.first(), Some(&1));
        assert_eq!(map.last(), Some(&3));
        assert_eq!(map.size(), 3);

        map.set("a", 10, Touch::None);
        assert_eq!(map.get(&"a", Touch::None), Some(&10));

        assert_eq!(map.get(&"b", Touch::AsOld), Some(&2));
        assert_eq!(map.keys(), vec!["b", "a", "c"]);

        assert_eq!(map.get(&"b", Touch::AsNew), Some(&2));
        assert_eq!(map.keys(), vec!["a", "c", "b"]);

        map.set("d", 4, Touch::AsOld);
        assert_eq!(map.keys(), vec!["d", "a", "c", "b"]);

        assert_eq!(map.shift(), Some(4));
        assert_eq!(map.remove(&"c"), Some(3));
        assert!(!map.delete(&"missing"));
        assert_eq!(map.keys(), vec!["a", "b"]);
        assert_eq!(map.entries(), vec![("a", 10), ("b", 2)]);
    }

    #[test]
    fn linked_map_trim_and_json() {
        let mut map = LinkedMap::new();
        for value in 0..5 {
            map.set(value, value * 10, Touch::None);
        }
        map.trim_old(2);
        assert_eq!(map.keys(), vec![3, 4]);
        map.trim_new(1);
        assert_eq!(map.keys(), vec![3]);

        let snapshot = map.to_json();
        map.clear();
        assert!(map.is_empty());
        map.from_json(snapshot);
        assert_eq!(map.values(), vec![30]);

        let mut map = LinkedMap::new();
        for value in 0..3 {
            map.set(value, value, Touch::None);
        }
        map.trim_old(0);
        assert!(map.is_empty());
        assert_eq!(map.size(), 0);
    }

    #[test]
    fn lru_cache_evicts_least_recently_used() {
        let mut cache: LRUCache<&str, i32> = LRUCache::new(3, 1.0);
        cache.set("a", 1);
        cache.set("b", 2);
        cache.set("c", 3);
        assert_eq!(cache.get(&"a"), Some(&1));
        cache.set("d", 4);
        assert_eq!(cache.size(), 3);
        assert_eq!(cache.get(&"b"), None);
        assert_eq!(cache.peek(&"c"), Some(&3));
        assert_eq!(cache.values(), vec![3, 1, 4]);

        cache.set_limit(2);
        assert_eq!(cache.size(), 2);
        assert!(!cache.has(&"c"));
        assert!(cache.has(&"a"));
        cache.delete(&"a");
        assert_eq!(cache.size(), 1);
        cache.clear();
        assert_eq!(cache.size(), 0);
    }

    #[test]
    fn mru_cache_evicts_most_recently_used() {
        let mut cache: MRUCache<&str, i32> = MRUCache::new(3, 1.0);
        cache.set("a", 1);
        cache.set("b", 2);
        cache.set("c", 3);
        cache.set("d", 4);
        assert_eq!(cache.size(), 3);
        assert_eq!(cache.get(&"c"), None);
        assert_eq!(cache.get(&"a"), Some(&1));
        assert_eq!(cache.size(), 3);
    }

    #[test]
    fn counter_set_counts_and_deletes() {
        let mut counters: CounterSet<&str> = CounterSet::new();
        assert!(!counters.delete(&"a"));
        counters.add("a");
        counters.add("a");
        assert!(counters.has(&"a"));
        assert!(counters.delete(&"a"));
        assert!(counters.has(&"a"));
        assert!(counters.delete(&"a"));
        assert!(!counters.has(&"a"));
    }

    #[test]
    fn bidirectional_map_maps_both_ways() {
        let mut map = BidirectionalMap::new(vec![("a", 1), ("b", 2)]);
        assert_eq!(map.get(&"a"), Some(&1));
        assert_eq!(map.get_key(&2), Some(&"b"));
        map.set("c", 1);
        assert_eq!(map.get(&"a"), Some(&1));
        assert_eq!(map.get_key(&1), Some(&"c"));
        assert!(map.delete(&"c"));
        assert!(map.delete(&"a"));
        assert!(map.delete(&"b"));
        assert!(!map.delete(&"c"));
        assert_eq!(map.keys().len(), 0);
        map.clear();
        assert!(map.values().is_empty());
    }

    #[test]
    fn set_map_groups_and_cleans_up() {
        let mut map: SetMap<&str, i32> = SetMap::new();
        map.add("a", 1);
        map.add("a", 1);
        map.add("a", 2);
        assert_eq!(map.get(&"a").len(), 2);
        map.delete(&"a", &1);
        assert_eq!(map.get(&"a").len(), 1);
        map.delete(&"a", &2);
        assert!(map.get(&"a").is_empty());
        let mut seen = Vec::new();
        map.add("b", 5);
        map.for_each(&"b", |value| seen.push(*value));
        assert_eq!(seen, vec![5]);
    }

    #[test]
    fn maps_strict_equal_ignore_order_compares_entries() {
        let a: HashMap<&str, i32> = [("a", 1), ("b", 2)].into_iter().collect();
        let b: HashMap<&str, i32> = [("b", 2), ("a", 1)].into_iter().collect();
        let c: HashMap<&str, i32> = [("a", 1), ("b", 3)].into_iter().collect();
        assert!(maps_strict_equal_ignore_order(&a, &b));
        assert!(!maps_strict_equal_ignore_order(&a, &c));
    }
}

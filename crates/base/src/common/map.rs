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

use std::collections::{HashMap, HashSet};
use std::fmt::{self, Display};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use crate::common::uri::URI;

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

/// Function that maps a resource to a comparison key.
pub type ResourceMapKeyFn = Arc<dyn Fn(&URI) -> String + Send + Sync>;

fn default_resource_key(resource: &URI) -> String {
    resource.to_string(false)
}

/// Map from resources to values. Resources are compared by their string form unless a custom key
/// function is given.
pub struct ResourceMap<T> {
    map: HashMap<String, (URI, T)>,
    to_key: ResourceMapKeyFn,
}

impl<T> Default for ResourceMap<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> ResourceMap<T> {
    /// Creates an empty map that keys resources by their string form.
    pub fn new() -> Self {
        Self {
            map: HashMap::new(),
            to_key: Arc::new(default_resource_key),
        }
    }

    /// Creates an empty map that keys resources with the given function.
    pub fn with_key(to_key: ResourceMapKeyFn) -> Self {
        Self {
            map: HashMap::new(),
            to_key,
        }
    }

    /// Creates a map from the given entries.
    pub fn from_entries(entries: Vec<(URI, T)>, to_key: Option<ResourceMapKeyFn>) -> Self {
        let mut result = match to_key {
            Some(to_key) => Self::with_key(to_key),
            None => Self::new(),
        };
        for (resource, value) in entries {
            result.set(resource, value);
        }
        result
    }

    fn key(&self, resource: &URI) -> String {
        (self.to_key)(resource)
    }

    /// Stores a value for the resource.
    pub fn set(&mut self, resource: URI, value: T) {
        let key = self.key(&resource);
        self.map.insert(key, (resource, value));
    }

    /// Returns the value for the resource.
    pub fn get(&self, resource: &URI) -> Option<&T> {
        let key = self.key(resource);
        self.map.get(&key).map(|(_, value)| value)
    }

    /// Returns true when the resource exists.
    pub fn has(&self, resource: &URI) -> bool {
        let key = self.key(resource);
        self.map.contains_key(&key)
    }

    /// Returns the number of entries.
    pub fn size(&self) -> usize {
        self.map.len()
    }

    /// Removes all entries.
    pub fn clear(&mut self) {
        self.map.clear();
    }

    /// Removes the resource and returns true when it existed.
    pub fn delete(&mut self, resource: &URI) -> bool {
        let key = self.key(resource);
        self.map.remove(&key).is_some()
    }

    /// Calls the callback for every entry with the value and the original resource.
    pub fn for_each<F: FnMut(&T, &URI)>(&self, mut callback: F) {
        for (_, (resource, value)) in &self.map {
            callback(value, resource);
        }
    }

    /// Returns all values.
    pub fn values(&self) -> Vec<&T> {
        self.map.values().map(|(_, value)| value).collect()
    }

    /// Returns all resources.
    pub fn keys(&self) -> Vec<&URI> {
        self.map.values().map(|(resource, _)| resource).collect()
    }

    /// Returns all resource and value pairs.
    pub fn entries(&self) -> Vec<(&URI, &T)> {
        self.map.values().map(|(resource, value)| (resource, value)).collect()
    }
}

impl<T: Clone> ResourceMap<T> {
    /// Creates a copy of another map, optionally with a new key function.
    pub fn from_map(other: &ResourceMap<T>, to_key: Option<ResourceMapKeyFn>) -> Self {
        match to_key {
            None => Self {
                map: other.map.clone(),
                to_key: other.to_key.clone(),
            },
            Some(to_key) => {
                let mut result = Self::with_key(to_key);
                for (resource, value) in other.map.values() {
                    result.set(resource.clone(), value.clone());
                }
                result
            }
        }
    }
}

/// Set of resources. Resources are compared by their string form unless a custom key function is
/// given.
pub struct ResourceSet {
    map: ResourceMap<URI>,
}

impl Default for ResourceSet {
    fn default() -> Self {
        Self::new()
    }
}

impl ResourceSet {
    /// Creates an empty set that keys resources by their string form.
    pub fn new() -> Self {
        Self {
            map: ResourceMap::new(),
        }
    }

    /// Creates an empty set that keys resources with the given function.
    pub fn with_key(to_key: ResourceMapKeyFn) -> Self {
        Self {
            map: ResourceMap::with_key(to_key),
        }
    }

    /// Creates a set that contains the given resources.
    pub fn from_uris(resources: Vec<URI>, to_key: Option<ResourceMapKeyFn>) -> Self {
        let mut result = match to_key {
            Some(to_key) => Self::with_key(to_key),
            None => Self::new(),
        };
        for resource in resources {
            result.add(resource);
        }
        result
    }

    /// Returns the number of resources.
    pub fn size(&self) -> usize {
        self.map.size()
    }

    /// Adds a resource.
    pub fn add(&mut self, value: URI) {
        self.map.set(value.clone(), value);
    }

    /// Removes all resources.
    pub fn clear(&mut self) {
        self.map.clear();
    }

    /// Removes the resource and returns true when it existed.
    pub fn delete(&mut self, value: &URI) -> bool {
        self.map.delete(value)
    }

    /// Calls the callback for every resource.
    pub fn for_each<F: FnMut(&URI)>(&self, mut callback: F) {
        self.map.for_each(|_, resource| callback(resource));
    }

    /// Returns true when the resource exists.
    pub fn has(&self, value: &URI) -> bool {
        self.map.has(value)
    }

    /// Returns all resources.
    pub fn keys(&self) -> Vec<&URI> {
        self.map.keys()
    }

    /// Returns all resources. Same as [`ResourceSet::keys`].
    pub fn values(&self) -> Vec<&URI> {
        self.map.keys()
    }

    /// Returns all resource pairs. Each entry contains the resource twice.
    pub fn entries(&self) -> Vec<(&URI, &URI)> {
        self.map.entries()
    }
}

/// Key of an [`NKeyMap`]. Mirrors the JavaScript primitive key types string, boolean and number.
#[derive(Debug, Clone)]
pub enum NKey {
    String(String),
    Bool(bool),
    Number(f64),
}

impl PartialEq for NKey {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (NKey::String(a), NKey::String(b)) => a == b,
            (NKey::Bool(a), NKey::Bool(b)) => a == b,
            (NKey::Number(a), NKey::Number(b)) => a.to_bits() == b.to_bits(),
            _ => false,
        }
    }
}

impl Eq for NKey {}

impl Hash for NKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self {
            NKey::String(value) => {
                0u8.hash(state);
                value.hash(state);
            }
            NKey::Bool(value) => {
                1u8.hash(state);
                value.hash(state);
            }
            NKey::Number(value) => {
                2u8.hash(state);
                value.to_bits().hash(state);
            }
        }
    }
}

impl Display for NKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NKey::String(value) => formatter.write_str(value),
            NKey::Bool(value) => write!(formatter, "{}", value),
            NKey::Number(value) => {
                if value.is_finite() && value.fract() == 0.0 {
                    write!(formatter, "{}", *value as i64)
                } else {
                    write!(formatter, "{}", value)
                }
            }
        }
    }
}

impl From<&str> for NKey {
    fn from(value: &str) -> Self {
        NKey::String(value.to_string())
    }
}

impl From<String> for NKey {
    fn from(value: String) -> Self {
        NKey::String(value)
    }
}

impl From<bool> for NKey {
    fn from(value: bool) -> Self {
        NKey::Bool(value)
    }
}

impl From<f64> for NKey {
    fn from(value: f64) -> Self {
        NKey::Number(value)
    }
}

impl From<i32> for NKey {
    fn from(value: i32) -> Self {
        NKey::Number(value as f64)
    }
}

impl From<i64> for NKey {
    fn from(value: i64) -> Self {
        NKey::Number(value as f64)
    }
}

impl From<usize> for NKey {
    fn from(value: usize) -> Self {
        NKey::Number(value as f64)
    }
}

enum NKeyNode<T> {
    Branch(HashMap<NKey, NKeyNode<T>>),
    Leaf(T),
}

fn branch_mut<'a, T>(map: &'a mut HashMap<NKey, NKeyNode<T>>, key: &NKey) -> &'a mut HashMap<NKey, NKeyNode<T>> {
    let node = map
        .entry(key.clone())
        .or_insert_with(|| NKeyNode::Branch(HashMap::new()));
    if matches!(node, NKeyNode::Leaf(_)) {
        *node = NKeyNode::Branch(HashMap::new());
    }
    match node {
        NKeyNode::Branch(inner) => inner,
        NKeyNode::Leaf(_) => unreachable!(),
    }
}

fn delete_in<T>(map: &mut HashMap<NKey, NKeyNode<T>>, keys: &[NKey]) -> bool {
    let Some((first, rest)) = keys.split_first() else {
        return false;
    };
    if rest.is_empty() {
        return map.remove(first).is_some();
    }
    let removed = match map.get_mut(first) {
        Some(NKeyNode::Branch(inner)) => delete_in(inner, rest),
        _ => return false,
    };
    if removed {
        let is_empty = matches!(map.get(first), Some(NKeyNode::Branch(inner)) if inner.is_empty());
        if is_empty {
            map.remove(first);
        }
    }
    removed
}

fn collect_node_values<'a, T>(map: &'a HashMap<NKey, NKeyNode<T>>, result: &mut Vec<&'a T>) {
    for node in map.values() {
        match node {
            NKeyNode::Branch(inner) => collect_node_values(inner, result),
            NKeyNode::Leaf(value) => result.push(value),
        }
    }
}

fn print_nkey_map<T: Display>(map: &HashMap<NKey, NKeyNode<T>>, depth: usize, result: &mut String) {
    let indent = "  ".repeat(depth);
    let mut entries: Vec<(&NKey, &NKeyNode<T>)> = map.iter().collect();
    entries.sort_by_key(|(key, _)| key.to_string());
    for (key, node) in entries {
        result.push_str(&format!("{}{}: ", indent, key));
        match node {
            NKeyNode::Branch(inner) => {
                result.push('\n');
                print_nkey_map(inner, depth + 1, result);
            }
            NKeyNode::Leaf(value) => {
                result.push_str(&format!("{}\n", value));
            }
        }
    }
}

/// Map that is addressable with an arbitrary number of keys. This avoids building a composite key
/// for every lookup.
pub struct NKeyMap<TValue> {
    data: HashMap<NKey, NKeyNode<TValue>>,
}

impl<TValue> Default for NKeyMap<TValue> {
    fn default() -> Self {
        Self::new()
    }
}

impl<TValue> NKeyMap<TValue> {
    /// Creates an empty map.
    pub fn new() -> Self {
        Self {
            data: HashMap::new(),
        }
    }

    /// Stores a value under the given keys. A call without keys does nothing.
    pub fn set(&mut self, value: TValue, keys: &[NKey]) {
        let Some((last, parents)) = keys.split_last() else {
            return;
        };
        let mut current = &mut self.data;
        for key in parents {
            current = branch_mut(current, key);
        }
        current.insert(last.clone(), NKeyNode::Leaf(value));
    }

    /// Returns the value stored under the given keys.
    pub fn get(&self, keys: &[NKey]) -> Option<&TValue> {
        let Some((last, parents)) = keys.split_last() else {
            return None;
        };
        let mut current = &self.data;
        for key in parents {
            match current.get(key) {
                Some(NKeyNode::Branch(inner)) => current = inner,
                _ => return None,
            }
        }
        match current.get(last) {
            Some(NKeyNode::Leaf(value)) => Some(value),
            _ => None,
        }
    }

    /// Removes the value under the given keys and prunes empty branches.
    pub fn delete(&mut self, keys: &[NKey]) -> bool {
        delete_in(&mut self.data, keys)
    }

    /// Removes the values under the given keys. Without keys the whole map is cleared.
    pub fn delete_all(&mut self, keys: &[NKey]) -> bool {
        if keys.is_empty() {
            let had_data = !self.data.is_empty();
            self.data.clear();
            return had_data;
        }
        self.delete(keys)
    }

    /// Removes everything.
    pub fn clear(&mut self) {
        self.data.clear();
    }

    /// Returns all values below the given keys.
    pub fn get_all(&self, keys: &[NKey]) -> Vec<&TValue> {
        let mut current = &self.data;
        for key in keys {
            match current.get(key) {
                Some(NKeyNode::Branch(inner)) => current = inner,
                Some(NKeyNode::Leaf(value)) => return vec![value],
                None => return Vec::new(),
            }
        }
        let mut result = Vec::new();
        collect_node_values(current, &mut result);
        result
    }

    /// Returns all values.
    pub fn values(&self) -> Vec<&TValue> {
        let mut result = Vec::new();
        collect_node_values(&self.data, &mut result);
        result
    }

    /// Returns a textual representation for debugging.
    pub fn to_debug_string(&self) -> String
    where
        TValue: Display,
    {
        let mut result = String::new();
        print_nkey_map(&self.data, 0, &mut result);
        result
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
    fn resource_map_uses_string_keys_by_default() {
        let mut map: ResourceMap<u32> = ResourceMap::new();
        let first = URI::parse("file:///a/b", false).unwrap();
        let second = URI::parse("file:///a/c", false).unwrap();
        map.set(first.clone(), 1);
        map.set(second.clone(), 2);
        assert!(map.has(&first));
        assert_eq!(map.get(&first), Some(&1));
        assert_eq!(map.size(), 2);

        let from_entries = ResourceMap::from_entries(
            vec![(first.clone(), 10), (second.clone(), 20)],
            None,
        );
        assert_eq!(from_entries.get(&second), Some(&20));

        let copy = ResourceMap::from_map(&from_entries, None);
        assert_eq!(copy.size(), 2);
        assert_eq!(copy.get(&first), Some(&10));

        let mut seen = Vec::new();
        map.for_each(|value, resource| seen.push((*value, resource.to_string(false))));
        assert_eq!(seen.len(), 2);
        assert_eq!(map.keys().len(), 2);
        assert_eq!(map.values().len(), 2);
        assert_eq!(map.entries().len(), 2);

        assert!(map.delete(&first));
        assert!(!map.delete(&first));
        map.clear();
        assert_eq!(map.size(), 0);
    }

    #[test]
    fn resource_map_custom_key_and_resource_set() {
        let lower: ResourceMapKeyFn = Arc::new(|uri| uri.to_string(false).to_lowercase());
        let mut map: ResourceMap<&str> = ResourceMap::with_key(lower.clone());
        let upper = URI::parse("file:///A", false).unwrap();
        let lower_uri = URI::parse("file:///a", false).unwrap();
        map.set(upper.clone(), "first");
        assert_eq!(map.get(&lower_uri), Some(&"first"));
        assert!(map.has(&lower_uri));

        let mut set = ResourceSet::from_uris(vec![upper.clone()], Some(lower));
        assert!(set.has(&lower_uri));
        set.add(lower_uri.clone());
        assert_eq!(set.size(), 1);
        assert_eq!(set.keys().len(), 1);
        assert_eq!(set.values().len(), 1);
        assert_eq!(set.entries().len(), 1);
        let mut count = 0;
        set.for_each(|_| count += 1);
        assert_eq!(count, 1);
        assert!(set.delete(&upper));
        assert!(!set.has(&lower_uri));
        set.clear();
        assert_eq!(set.size(), 0);
    }

    #[test]
    fn nkey_map_nested_keys() {
        let mut map: NKeyMap<&str> = NKeyMap::new();
        map.set("one", &[NKey::from("a"), NKey::from(1)]);
        map.set("two", &[NKey::from("a"), NKey::from(2)]);
        map.set("three", &[NKey::from("b"), NKey::from(true), NKey::from("x")]);

        assert_eq!(map.get(&[NKey::from("a"), NKey::from(1)]), Some(&"one"));
        assert_eq!(map.get(&[NKey::from("b"), NKey::from(true), NKey::from("x")]), Some(&"three"));
        assert_eq!(map.get(&[NKey::from("a"), NKey::from(3)]), None);
        assert_eq!(map.values().len(), 3);

        let mut under_a: Vec<&&str> = map.get_all(&[NKey::from("a")]);
        under_a.sort();
        assert_eq!(under_a, vec![&"one", &"two"]);
        assert_eq!(map.get_all(&[]).len(), 3);

        assert!(map.delete(&[NKey::from("a"), NKey::from(1)]));
        assert!(!map.delete(&[NKey::from("a"), NKey::from(1)]));
        assert_eq!(map.get_all(&[NKey::from("a")]).len(), 1);

        assert!(map.delete_all(&[NKey::from("b"), NKey::from(true), NKey::from("x")]));
        assert_eq!(map.values().len(), 1);
        assert!(map.delete_all(&[]));
        assert_eq!(map.values().len(), 0);

        let mut display_map: NKeyMap<i32> = NKeyMap::new();
        display_map.set(5, &[NKey::from("c")]);
        display_map.set(6, &[NKey::from("d")]);
        let text = display_map.to_debug_string();
        assert_eq!(text, "c: 5\nd: 6\n");

        let nested: NKeyMap<i32> = NKeyMap::new();
        assert_eq!(nested.values().len(), 0);
        assert_eq!(nested.get(&[]), None);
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

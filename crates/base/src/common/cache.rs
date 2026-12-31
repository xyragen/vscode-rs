// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/cache.ts.
//!
//! The `Cache` class stores a JavaScript promise that can be awaited many times. Rust futures
//! are single use and need an executor, so that class is not ported. The cached function
//! helpers are present. `WeakCachedFunction` uses a regular map because Rust has no weak keyed
//! map in the standard library; callers must clear keys when objects are dropped.

use std::collections::HashMap;
use std::hash::Hash;

/// Returns the argument unchanged.
pub fn identity<T>(value: T) -> T {
    value
}

/// Caches only the last argument and its computed value.
pub struct LRUCachedFunction<TArg, K, TComputed> {
    last_cache: Option<TComputed>,
    last_arg_key: Option<K>,
    function: Box<dyn Fn(&TArg) -> TComputed>,
    compute_key: Box<dyn Fn(&TArg) -> K>,
}

impl<TArg, TComputed> LRUCachedFunction<TArg, TArg, TComputed>
where
    TArg: Clone + PartialEq + 'static,
    TComputed: 'static,
{
    /// Creates a cache that uses the argument as the key.
    pub fn new(function: impl Fn(&TArg) -> TComputed + 'static) -> Self {
        Self {
            last_cache: None,
            last_arg_key: None,
            function: Box::new(function),
            compute_key: Box::new(|arg| arg.clone()),
        }
    }
}

impl<TArg, K, TComputed> LRUCachedFunction<TArg, K, TComputed>
where
    K: PartialEq,
{
    /// Creates a cache with a custom key function.
    pub fn with_key(
        compute_key: impl Fn(&TArg) -> K + 'static,
        function: impl Fn(&TArg) -> TComputed + 'static,
    ) -> Self {
        Self {
            last_cache: None,
            last_arg_key: None,
            function: Box::new(function),
            compute_key: Box::new(compute_key),
        }
    }

    /// Returns the cached value or computes it when the key changed.
    pub fn get(&mut self, arg: &TArg) -> &TComputed {
        let key = (self.compute_key)(arg);
        let same_key = match &self.last_arg_key {
            Some(existing) => *existing == key,
            None => false,
        };
        if !same_key {
            self.last_arg_key = Some(key);
            self.last_cache = Some((self.function)(arg));
        }
        self.last_cache.as_ref().expect("computed value exists")
    }
}

/// Memoizes every argument and key in an unbounded cache.
pub struct CachedFunction<TArg, K, TComputed> {
    map: HashMap<TArg, TComputed>,
    map2: HashMap<K, TComputed>,
    function: Box<dyn Fn(&TArg) -> TComputed>,
    compute_key: Box<dyn Fn(&TArg) -> K>,
}

impl<TArg, TComputed> CachedFunction<TArg, TArg, TComputed>
where
    TArg: Clone + Eq + Hash + 'static,
    TComputed: Clone + 'static,
{
    /// Creates a cache that uses the argument as the key.
    pub fn new(function: impl Fn(&TArg) -> TComputed + 'static) -> Self {
        Self {
            map: HashMap::new(),
            map2: HashMap::new(),
            function: Box::new(function),
            compute_key: Box::new(|arg| arg.clone()),
        }
    }
}

impl<TArg, K, TComputed> CachedFunction<TArg, K, TComputed>
where
    TArg: Eq + Hash,
    K: Eq + Hash + Clone,
    TComputed: Clone,
{
    /// Creates a cache with a custom key function.
    pub fn with_key(
        compute_key: impl Fn(&TArg) -> K + 'static,
        function: impl Fn(&TArg) -> TComputed + 'static,
    ) -> Self {
        Self {
            map: HashMap::new(),
            map2: HashMap::new(),
            function: Box::new(function),
            compute_key: Box::new(compute_key),
        }
    }

    /// Returns the cached value or computes and stores it.
    pub fn get(&mut self, arg: TArg) -> &TComputed {
        let key = (self.compute_key)(&arg);
        if self.map2.contains_key(&key) {
            return self.map2.get(&key).expect("checked key exists");
        }

        let value = (self.function)(&arg);
        self.map.insert(arg, value.clone());
        self.map2.insert(key.clone(), value);
        self.map2.get(&key).expect("inserted key exists")
    }

    /// Returns the values keyed by the original arguments.
    pub fn cached_values(&self) -> &HashMap<TArg, TComputed> {
        &self.map
    }
}

/// Memoizes every key. Unlike the TypeScript version this uses a regular map and does not free
/// entries when the argument is garbage collected.
pub struct WeakCachedFunction<TArg, K, TComputed> {
    map: HashMap<K, TComputed>,
    function: Box<dyn Fn(&TArg) -> TComputed>,
    compute_key: Box<dyn Fn(&TArg) -> K>,
}

impl<TArg, TComputed> WeakCachedFunction<TArg, TArg, TComputed>
where
    TArg: Clone + Eq + Hash + 'static,
    TComputed: 'static,
{
    /// Creates a cache that uses the argument as the key.
    pub fn new(function: impl Fn(&TArg) -> TComputed + 'static) -> Self {
        Self {
            map: HashMap::new(),
            function: Box::new(function),
            compute_key: Box::new(|arg| arg.clone()),
        }
    }
}

impl<TArg, K, TComputed> WeakCachedFunction<TArg, K, TComputed>
where
    K: Eq + Hash,
{
    /// Creates a cache with a custom key function.
    pub fn with_key(
        compute_key: impl Fn(&TArg) -> K + 'static,
        function: impl Fn(&TArg) -> TComputed + 'static,
    ) -> Self {
        Self {
            map: HashMap::new(),
            function: Box::new(function),
            compute_key: Box::new(compute_key),
        }
    }

    /// Returns the cached value or computes and stores it.
    pub fn get(&mut self, arg: &TArg) -> &TComputed {
        let key = (self.compute_key)(arg);
        if !self.map.contains_key(&key) {
            let value = (self.function)(arg);
            self.map.insert(key, value);
        }
        let key = (self.compute_key)(arg);
        self.map.get(&key).expect("inserted key exists")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    #[test]
    fn identity_returns_the_value() {
        assert_eq!(identity(5), 5);
    }

    #[test]
    fn lru_cached_function_caches_last_call() {
        let calls = Rc::new(Cell::new(0));
        let counter = calls.clone();
        let mut cached = LRUCachedFunction::new(move |value: &i32| {
            counter.set(counter.get() + 1);
            value * 2
        });
        assert_eq!(*cached.get(&2), 4);
        assert_eq!(*cached.get(&2), 4);
        assert_eq!(calls.get(), 1);
        assert_eq!(*cached.get(&3), 6);
        assert_eq!(calls.get(), 2);
        assert_eq!(*cached.get(&2), 4);
        assert_eq!(calls.get(), 3);
    }

    #[test]
    fn lru_cached_function_with_key() {
        let calls = Rc::new(Cell::new(0));
        let counter = calls.clone();
        let mut cached = LRUCachedFunction::with_key(
            |value: &(i32, i32)| value.0,
            move |value: &(i32, i32)| {
                counter.set(counter.get() + 1);
                value.0 + value.1
            },
        );
        assert_eq!(*cached.get(&(1, 2)), 3);
        assert_eq!(*cached.get(&(1, 5)), 3);
        assert_eq!(calls.get(), 1);
        assert_eq!(*cached.get(&(2, 5)), 7);
        assert_eq!(calls.get(), 2);
    }

    #[test]
    fn cached_function_memoizes_all_keys() {
        let calls = Rc::new(Cell::new(0));
        let counter = calls.clone();
        let mut cached = CachedFunction::new(move |value: &i32| {
            counter.set(counter.get() + 1);
            value * 3
        });
        assert_eq!(*cached.get(2), 6);
        assert_eq!(*cached.get(2), 6);
        assert_eq!(*cached.get(4), 12);
        assert_eq!(calls.get(), 2);
        assert_eq!(cached.cached_values().len(), 2);
        assert_eq!(cached.cached_values().get(&2), Some(&6));

        let mut with_key = CachedFunction::with_key(
            |value: &(i32, i32)| value.0,
            |value: &(i32, i32)| value.1,
        );
        assert_eq!(*with_key.get((1, 10)), 10);
        assert_eq!(*with_key.get((1, 20)), 10);
        assert_eq!(*with_key.get((2, 20)), 20);
    }

    #[test]
    fn weak_cached_function_memoizes() {
        let calls = Rc::new(Cell::new(0));
        let counter = calls.clone();
        let mut cached = WeakCachedFunction::new(move |value: &String| {
            counter.set(counter.get() + 1);
            value.len()
        });
        let key = "hello".to_string();
        assert_eq!(*cached.get(&key), 5);
        assert_eq!(*cached.get(&key), 5);
        assert_eq!(calls.get(), 1);
    }
}

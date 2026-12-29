// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/lifecycle.ts.
//!
//! Disposables are shared handles (`Arc<dyn Disposable>`) so they can be stored in stores, maps
//! and event subscriptions. All containers take `&self` and use interior mutability.

use std::collections::HashMap;
use std::hash::Hash;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use crate::common::errors::{on_bug_indicating_error, BugIndicatingError};

/// An object that performs a cleanup operation when dispose is called.
pub trait Disposable: Send + Sync {
    /// Performs the cleanup operation. Must be safe to call more than once.
    fn dispose(&self);
}

/// Shared handle to a disposable object.
pub type DisposableHandle = Arc<dyn Disposable>;

struct NoopDisposable;

impl Disposable for NoopDisposable {
    fn dispose(&self) {}
}

/// Returns a disposable that does nothing. The same shared handle is returned every time.
pub fn disposable_none() -> DisposableHandle {
    static NONE: OnceLock<DisposableHandle> = OnceLock::new();
    NONE.get_or_init(|| Arc::new(NoopDisposable)).clone()
}

struct ToDisposable<F: FnOnce() + Send + 'static> {
    fn_once: Mutex<Option<F>>,
}

impl<F: FnOnce() + Send + 'static> ToDisposable<F> {
    fn new(fn_once: F) -> Self {
        Self {
            fn_once: Mutex::new(Some(fn_once)),
        }
    }
}

impl<F: FnOnce() + Send + 'static> Disposable for ToDisposable<F> {
    fn dispose(&self) {
        let fn_once = self.fn_once.lock().unwrap().take();
        if let Some(fn_once) = fn_once {
            fn_once();
        }
    }
}

/// Turns a cleanup function into a disposable. The function runs at most once.
pub fn to_disposable<F: FnOnce() + Send + 'static>(fn_once: F) -> DisposableHandle {
    Arc::new(ToDisposable::new(fn_once))
}

/// Disposes every handle in the iterator. All handles are disposed even if one panics. If exactly
/// one handle panics, that panic is resumed. If several panic, a combined panic is raised.
pub fn dispose_handles<I>(disposables: I)
where
    I: IntoIterator<Item = DisposableHandle>,
{
    let mut panics: Vec<Box<dyn std::any::Any + Send>> = Vec::new();
    for disposable in disposables {
        if let Err(payload) = catch_unwind(AssertUnwindSafe(|| disposable.dispose())) {
            panics.push(payload);
        }
    }

    if panics.len() == 1 {
        resume_unwind(panics.pop().unwrap());
    } else if panics.len() > 1 {
        panic!("Encountered errors while disposing of store");
    }
}

/// Manages a collection of disposables. Adding a disposable after the store is disposed leaks it
/// and writes a warning to stderr, same as the TypeScript code.
pub struct DisposableStore {
    to_dispose: Mutex<Vec<DisposableHandle>>,
    is_disposed: AtomicBool,
}

impl Default for DisposableStore {
    fn default() -> Self {
        Self::new()
    }
}

impl DisposableStore {
    /// Creates an empty store.
    pub fn new() -> Self {
        Self {
            to_dispose: Mutex::new(Vec::new()),
            is_disposed: AtomicBool::new(false),
        }
    }

    /// Returns true when the store has been disposed.
    pub fn is_disposed(&self) -> bool {
        self.is_disposed.load(Ordering::SeqCst)
    }

    /// Disposes all stored disposables but keeps the store open.
    pub fn clear(&self) {
        let items: Vec<DisposableHandle> = {
            let mut guard = self.to_dispose.lock().unwrap();
            if guard.is_empty() {
                return;
            }
            std::mem::take(&mut *guard)
        };
        dispose_handles(items);
    }

    /// Adds a disposable to the store. The same handle is only stored once.
    pub fn add(&self, disposable: DisposableHandle) -> DisposableHandle {
        if Arc::ptr_eq(&disposable, &disposable_none()) {
            return disposable;
        }

        let mut guard = self.to_dispose.lock().unwrap();
        if self.is_disposed.load(Ordering::SeqCst) {
            drop(guard);
            eprintln!("Trying to add a disposable to a DisposableStore that has already been disposed of. The added object will be leaked!");
            return disposable;
        }

        if !guard.iter().any(|existing| Arc::ptr_eq(existing, &disposable)) {
            guard.push(disposable.clone());
        }
        disposable
    }

    /// Removes the disposable from the store and disposes it.
    pub fn delete(&self, disposable: &DisposableHandle) {
        {
            let mut guard = self.to_dispose.lock().unwrap();
            guard.retain(|existing| !Arc::ptr_eq(existing, disposable));
        }
        disposable.dispose();
    }

    /// Removes the disposable from the store without disposing it.
    pub fn delete_and_leak(&self, disposable: &DisposableHandle) {
        let mut guard = self.to_dispose.lock().unwrap();
        guard.retain(|existing| !Arc::ptr_eq(existing, disposable));
    }

    /// Reports a bug indicating error when the store is already disposed.
    pub fn assert_not_disposed(&self) {
        if self.is_disposed() {
            on_bug_indicating_error(Arc::new(BugIndicatingError::new(Some("Object disposed"))));
        }
    }
}

impl Disposable for DisposableStore {
    fn dispose(&self) {
        if self.is_disposed.swap(true, Ordering::SeqCst) {
            return;
        }
        self.clear();
    }
}

/// Combines several disposables into one handle.
pub fn combined_disposable(disposables: Vec<DisposableHandle>) -> DisposableHandle {
    let shared = Arc::new(Mutex::new(Some(disposables)));
    to_disposable(move || {
        let items = shared.lock().unwrap().take();
        if let Some(items) = items {
            dispose_handles(items);
        }
    })
}

struct MutableState {
    value: Option<DisposableHandle>,
    is_disposed: bool,
}

/// Holds one disposable value that can be swapped. The previous value is disposed on swap.
pub struct MutableDisposable {
    state: Mutex<MutableState>,
}

impl Default for MutableDisposable {
    fn default() -> Self {
        Self::new()
    }
}

impl MutableDisposable {
    /// Creates an empty holder.
    pub fn new() -> Self {
        Self {
            state: Mutex::new(MutableState {
                value: None,
                is_disposed: false,
            }),
        }
    }

    /// Returns the held value, or `None` when empty or disposed.
    pub fn value(&self) -> Option<DisposableHandle> {
        let state = self.state.lock().unwrap();
        if state.is_disposed {
            None
        } else {
            state.value.clone()
        }
    }

    /// Stores a new value. Setting the same handle is a no-op. A disposed holder ignores the set.
    pub fn set(&self, value: Option<DisposableHandle>) {
        let old = {
            let mut state = self.state.lock().unwrap();
            if state.is_disposed {
                return;
            }
            let same = match (&state.value, &value) {
                (Some(old), Some(new)) => Arc::ptr_eq(old, new),
                (None, None) => true,
                _ => false,
            };
            if same {
                return;
            }
            std::mem::replace(&mut state.value, value)
        };
        if let Some(old) = old {
            old.dispose();
        }
    }

    /// Clears the value and disposes it.
    pub fn clear(&self) {
        self.set(None);
    }

    /// Clears the value and returns it without disposing it.
    pub fn clear_and_leak(&self) -> Option<DisposableHandle> {
        let mut state = self.state.lock().unwrap();
        if state.is_disposed {
            return state.value.take();
        }
        state.value.take()
    }
}

impl Disposable for MutableDisposable {
    fn dispose(&self) {
        let old = {
            let mut state = self.state.lock().unwrap();
            state.is_disposed = true;
            state.value.take()
        };
        if let Some(old) = old {
            old.dispose();
        }
    }
}

/// Same as [`MutableDisposable`] but always holds a value and returns it as non optional.
pub struct MandatoryMutableDisposable {
    inner: MutableDisposable,
    is_disposed: AtomicBool,
}

impl MandatoryMutableDisposable {
    /// Creates a holder with an initial value.
    pub fn new(initial_value: DisposableHandle) -> Self {
        let inner = MutableDisposable::new();
        inner.set(Some(initial_value));
        Self {
            inner,
            is_disposed: AtomicBool::new(false),
        }
    }

    /// Returns the current value, or `None` when disposed.
    pub fn value(&self) -> Option<DisposableHandle> {
        self.inner.value()
    }

    /// Sets a new value. Ignored when disposed.
    pub fn set(&self, value: DisposableHandle) {
        if self.is_disposed.load(Ordering::SeqCst) {
            return;
        }
        self.inner.set(Some(value));
    }
}

impl Disposable for MandatoryMutableDisposable {
    fn dispose(&self) {
        self.is_disposed.store(true, Ordering::SeqCst);
        self.inner.dispose();
    }
}

/// Reference counted disposable. The inner disposable is disposed when the counter reaches zero.
pub struct RefCountedDisposable {
    counter: AtomicUsize,
    disposable: DisposableHandle,
}

impl RefCountedDisposable {
    /// Creates a holder with a counter of one.
    pub fn new(disposable: DisposableHandle) -> Self {
        Self {
            counter: AtomicUsize::new(1),
            disposable,
        }
    }

    /// Increases the counter. Returns `self` so calls can be chained.
    pub fn acquire(&self) -> &Self {
        self.counter.fetch_add(1, Ordering::SeqCst);
        self
    }

    /// Decreases the counter and disposes the inner disposable when it reaches zero. Returns `self`.
    pub fn release(&self) -> &Self {
        if self.counter.fetch_sub(1, Ordering::SeqCst) == 1 {
            self.disposable.dispose();
        }
        self
    }
}

/// Map that disposes its values when they are removed, replaced, or when the map is disposed.
pub struct DisposableMap<K: Eq + Hash + Clone + Send> {
    store: Mutex<HashMap<K, DisposableHandle>>,
    is_disposed: AtomicBool,
}

impl<K: Eq + Hash + Clone + Send> Default for DisposableMap<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Eq + Hash + Clone + Send> DisposableMap<K> {
    /// Creates an empty map.
    pub fn new() -> Self {
        Self {
            store: Mutex::new(HashMap::new()),
            is_disposed: AtomicBool::new(false),
        }
    }

    /// Disposes all values and empties the map but keeps the map open.
    pub fn clear_and_dispose_all(&self) {
        let values: Vec<DisposableHandle> = {
            let mut guard = self.store.lock().unwrap();
            guard.drain().map(|(_, value)| value).collect()
        };
        if !values.is_empty() {
            dispose_handles(values);
        }
    }

    /// Returns true if the key exists.
    pub fn has(&self, key: &K) -> bool {
        self.store.lock().unwrap().contains_key(key)
    }

    /// Returns the number of entries.
    pub fn size(&self) -> usize {
        self.store.lock().unwrap().len()
    }

    /// Returns the value stored for the key.
    pub fn get(&self, key: &K) -> Option<DisposableHandle> {
        self.store.lock().unwrap().get(key).cloned()
    }

    /// Stores a value. The previous value is disposed unless `skip_dispose_on_overwrite` is true.
    pub fn set(&self, key: K, value: DisposableHandle, skip_dispose_on_overwrite: bool) {
        if self.is_disposed.load(Ordering::SeqCst) {
            eprintln!("Trying to add a disposable to a DisposableMap that has already been disposed of. The added object will be leaked!");
        }

        let old = {
            let mut guard = self.store.lock().unwrap();
            guard.insert(key, value)
        };
        if !skip_dispose_on_overwrite {
            if let Some(old) = old {
                old.dispose();
            }
        }
    }

    /// Removes the value for the key and disposes it.
    pub fn delete_and_dispose(&self, key: &K) {
        let value = self.store.lock().unwrap().remove(key);
        if let Some(value) = value {
            value.dispose();
        }
    }

    /// Removes the value for the key and returns it without disposing it.
    pub fn delete_and_leak(&self, key: &K) -> Option<DisposableHandle> {
        self.store.lock().unwrap().remove(key)
    }

    /// Returns all keys in unspecified order.
    pub fn keys(&self) -> Vec<K> {
        self.store.lock().unwrap().keys().cloned().collect()
    }

    /// Returns all values in unspecified order.
    pub fn values(&self) -> Vec<DisposableHandle> {
        self.store.lock().unwrap().values().cloned().collect()
    }
}

impl<K: Eq + Hash + Clone + Send> Disposable for DisposableMap<K> {
    fn dispose(&self) {
        self.is_disposed.store(true, Ordering::SeqCst);
        self.clear_and_dispose_all();
    }
}

/// Set that disposes its values when they are removed or when the set is disposed.
pub struct DisposableSet {
    store: Mutex<Vec<DisposableHandle>>,
    is_disposed: AtomicBool,
}

impl Default for DisposableSet {
    fn default() -> Self {
        Self::new()
    }
}

impl DisposableSet {
    /// Creates an empty set.
    pub fn new() -> Self {
        Self {
            store: Mutex::new(Vec::new()),
            is_disposed: AtomicBool::new(false),
        }
    }

    /// Disposes all values and empties the set but keeps the set open.
    pub fn clear_and_dispose_all(&self) {
        let values: Vec<DisposableHandle> = {
            let mut guard = self.store.lock().unwrap();
            std::mem::take(&mut *guard)
        };
        if !values.is_empty() {
            dispose_handles(values);
        }
    }

    /// Returns true if the handle exists in the set.
    pub fn has(&self, value: &DisposableHandle) -> bool {
        self.store
            .lock()
            .unwrap()
            .iter()
            .any(|existing| Arc::ptr_eq(existing, value))
    }

    /// Returns the number of values.
    pub fn size(&self) -> usize {
        self.store.lock().unwrap().len()
    }

    /// Adds a value. The same handle is only stored once.
    pub fn add(&self, value: DisposableHandle) {
        if self.is_disposed.load(Ordering::SeqCst) {
            eprintln!("Trying to add a disposable to a DisposableSet that has already been disposed of. The added object will be leaked!");
        }

        let mut guard = self.store.lock().unwrap();
        if !guard.iter().any(|existing| Arc::ptr_eq(existing, &value)) {
            guard.push(value);
        }
    }

    /// Removes the value from the set and disposes it.
    pub fn delete_and_dispose(&self, value: &DisposableHandle) {
        let removed = {
            let mut guard = self.store.lock().unwrap();
            let index = guard.iter().position(|existing| Arc::ptr_eq(existing, value));
            index.map(|index| guard.remove(index))
        };
        if let Some(removed) = removed {
            removed.dispose();
        }
    }

    /// Removes the value from the set and returns it without disposing it.
    pub fn delete_and_leak(&self, value: &DisposableHandle) -> Option<DisposableHandle> {
        let mut guard = self.store.lock().unwrap();
        let index = guard.iter().position(|existing| Arc::ptr_eq(existing, value));
        index.map(|index| guard.remove(index))
    }

    /// Returns all values.
    pub fn values(&self) -> Vec<DisposableHandle> {
        self.store.lock().unwrap().clone()
    }
}

impl Disposable for DisposableSet {
    fn dispose(&self) {
        self.is_disposed.store(true, Ordering::SeqCst);
        self.clear_and_dispose_all();
    }
}

/// Runs a closure with a fresh store and disposes the store afterwards, even if the closure panics.
pub fn dispose_on_return<F: FnOnce(&DisposableStore)>(function: F) {
    let store = DisposableStore::new();
    let result = catch_unwind(AssertUnwindSafe(|| function(&store)));
    store.dispose();
    if let Err(payload) = result {
        resume_unwind(payload);
    }
}

/// Tracks disposables on a map keyed by a comparable key. Re-exported alias for [`DisposableMap`]
/// used by resource based code (URIs will be the key type once the URI port lands).
pub type DisposableResourceMap<K> = DisposableMap<K>;

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    fn counting_disposable(counter: Arc<AtomicUsize>) -> DisposableHandle {
        to_disposable(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        })
    }

    #[test]
    fn store_disposes_in_order_and_once() {
        let first = Arc::new(AtomicUsize::new(0));
        let store = DisposableStore::new();
        let handle = counting_disposable(first.clone());
        store.add(handle.clone());
        store.add(handle.clone());
        assert_eq!(first.load(Ordering::SeqCst), 0);

        store.dispose();
        store.dispose();
        assert_eq!(first.load(Ordering::SeqCst), 1);
        assert!(store.is_disposed());

        let leaked = Arc::new(AtomicUsize::new(0));
        store.add(counting_disposable(leaked.clone()));
        assert_eq!(leaked.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn store_delete_disposes_and_delete_and_leak_does_not() {
        let counter = Arc::new(AtomicUsize::new(0));
        let store = DisposableStore::new();
        let disposable = counting_disposable(counter.clone());
        store.add(disposable.clone());
        store.delete(&disposable);
        assert_eq!(counter.load(Ordering::SeqCst), 1);

        let leaked = counting_disposable(counter.clone());
        store.add(leaked.clone());
        store.delete_and_leak(&leaked);
        store.dispose();
        assert_eq!(counter.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn clear_keeps_store_open() {
        let counter = Arc::new(AtomicUsize::new(0));
        let store = DisposableStore::new();
        store.add(counting_disposable(counter.clone()));
        store.clear();
        assert_eq!(counter.load(Ordering::SeqCst), 1);
        assert!(!store.is_disposed());

        store.add(counting_disposable(counter.clone()));
        store.dispose();
        assert_eq!(counter.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn mutable_disposable_swaps_and_clears() {
        let first = Arc::new(AtomicUsize::new(0));
        let second = Arc::new(AtomicUsize::new(0));
        let holder = MutableDisposable::new();

        let first_handle = counting_disposable(first.clone());
        holder.set(Some(first_handle.clone()));
        holder.set(Some(first_handle.clone()));
        assert_eq!(first.load(Ordering::SeqCst), 0);

        holder.set(Some(counting_disposable(second.clone())));
        assert_eq!(first.load(Ordering::SeqCst), 1);
        assert_eq!(second.load(Ordering::SeqCst), 0);

        let leaked = holder.clear_and_leak();
        assert!(leaked.is_some());
        assert_eq!(second.load(Ordering::SeqCst), 0);

        holder.set(Some(counting_disposable(second.clone())));
        holder.dispose();
        assert_eq!(second.load(Ordering::SeqCst), 1);
        assert!(holder.value().is_none());
    }

    #[test]
    fn mandatory_mutable_disposable_disposes_once() {
        let counter = Arc::new(AtomicUsize::new(0));
        let holder = MandatoryMutableDisposable::new(counting_disposable(counter.clone()));
        holder.dispose();
        assert_eq!(counter.load(Ordering::SeqCst), 1);

        let replacement = counting_disposable(counter.clone());
        holder.set(replacement);
        assert_eq!(counter.load(Ordering::SeqCst), 1);
        assert!(holder.value().is_none());
    }

    #[test]
    fn disposable_map_handles_replacement_and_removal() {
        let counter = Arc::new(AtomicUsize::new(0));
        let map: DisposableMap<String> = DisposableMap::new();

        map.set("a".to_string(), counting_disposable(counter.clone()), false);
        assert!(map.has(&"a".to_string()));
        assert_eq!(map.size(), 1);

        map.set("a".to_string(), counting_disposable(counter.clone()), false);
        assert_eq!(counter.load(Ordering::SeqCst), 1);

        map.set("b".to_string(), counting_disposable(counter.clone()), true);
        map.set("b".to_string(), counting_disposable(counter.clone()), true);
        assert_eq!(counter.load(Ordering::SeqCst), 1);

        let leaked = map.delete_and_leak(&"b".to_string());
        assert!(leaked.is_some());
        map.delete_and_dispose(&"a".to_string());
        assert_eq!(counter.load(Ordering::SeqCst), 2);

        map.set("c".to_string(), counting_disposable(counter.clone()), false);
        map.set("d".to_string(), counting_disposable(counter.clone()), false);
        map.dispose();
        assert_eq!(counter.load(Ordering::SeqCst), 4);
        assert_eq!(map.size(), 0);
    }

    #[test]
    fn disposable_set_deduplicates_and_disposes() {
        let counter = Arc::new(AtomicUsize::new(0));
        let set = DisposableSet::new();
        let handle = counting_disposable(counter.clone());
        set.add(handle.clone());
        set.add(handle.clone());
        assert_eq!(set.size(), 1);
        assert!(set.has(&handle));

        set.delete_and_dispose(&handle);
        assert_eq!(counter.load(Ordering::SeqCst), 1);

        set.add(counting_disposable(counter.clone()));
        set.clear_and_dispose_all();
        assert_eq!(counter.load(Ordering::SeqCst), 2);
        assert_eq!(set.size(), 0);
    }

    #[test]
    fn combined_disposable_disposes_all() {
        let counter = Arc::new(AtomicUsize::new(0));
        let combined = combined_disposable(vec![
            counting_disposable(counter.clone()),
            counting_disposable(counter.clone()),
        ]);
        combined.dispose();
        combined.dispose();
        assert_eq!(counter.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn ref_counted_disposable_releases_once() {
        let counter = Arc::new(AtomicUsize::new(0));
        let ref_counted = RefCountedDisposable::new(counting_disposable(counter.clone()));
        ref_counted.acquire();
        ref_counted.release();
        assert_eq!(counter.load(Ordering::SeqCst), 0);
        ref_counted.release();
        assert_eq!(counter.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn dispose_on_return_disposes_after_closure() {
        let counter = Arc::new(AtomicUsize::new(0));
        dispose_on_return(|store| {
            store.add(counting_disposable(counter.clone()));
            assert_eq!(counter.load(Ordering::SeqCst), 0);
        });
        assert_eq!(counter.load(Ordering::SeqCst), 1);
    }
}

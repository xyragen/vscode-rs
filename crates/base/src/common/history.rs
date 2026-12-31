// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/history.ts.
//!
//! The TypeScript `HistoryNavigator` takes any `IHistory` implementation and listens for its
//! change event. The Rust port stores the history in an insertion ordered vector and does not
//! expose a change event. `HistoryNavigator2` keeps an ordered vector with an identity function
//! in place of the linked list and `SetWithKey`.

use std::collections::HashSet;
use std::hash::Hash;

/// History navigation with a size limit. Adding an existing value moves it to the end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryNavigator<T> {
    elements: Vec<T>,
    limit: usize,
    index: isize,
}

impl<T: Clone + PartialEq + Eq> HistoryNavigator<T> {
    /// Creates a navigator. `limit` defaults to 10. The navigator starts past the last element,
    /// so `current` returns `None` until a navigation method is called.
    pub fn new(limit: usize) -> Self {
        Self {
            elements: Vec::new(),
            limit,
            index: 0,
        }
    }

    /// Creates a navigator from existing history values.
    pub fn from_history(history: Vec<T>, limit: usize) -> Self {
        let mut navigator = Self {
            elements: history,
            limit,
            index: 0,
        };
        navigator.reduce_to_limit();
        navigator.index = navigator.elements.len() as isize;
        navigator
    }

    /// Returns a copy of the history values.
    pub fn get_history(&self) -> Vec<T> {
        self.elements.clone()
    }

    /// Adds a value. An existing equal value is removed first.
    pub fn add(&mut self, value: T) {
        self.elements.retain(|element| element != &value);
        self.elements.push(value);
        self.on_change();
    }

    /// Moves past the end of the last element, clearing the current element.
    pub fn next(&mut self) -> Option<&T> {
        self.index = (self.index + 1).min(self.elements.len() as isize);
        self.current()
    }

    /// Moves one element back unless already at the first position.
    pub fn previous(&mut self) -> Option<&T> {
        if self.current_position() != 0 {
            self.index = (self.index - 1).max(-1);
            return self.current();
        }
        None
    }

    /// Returns the current element.
    pub fn current(&self) -> Option<&T> {
        if self.index < 0 || self.index >= self.elements.len() as isize {
            return None;
        }
        self.elements.get(self.index as usize)
    }

    /// Moves to the first element.
    pub fn first(&mut self) -> Option<&T> {
        if self.elements.is_empty() {
            self.index = -1;
            return None;
        }
        self.index = 0;
        self.current()
    }

    /// Moves to the last element.
    pub fn last(&mut self) -> Option<&T> {
        self.index = self.elements.len() as isize - 1;
        self.current()
    }

    /// Returns true when the current element is the first element.
    pub fn is_first(&self) -> bool {
        self.current_position() == 0
    }

    /// Returns true when the current element is the last element. With no current element and an
    /// empty history this returns true, matching the TypeScript comparison `-1 >= -1`.
    pub fn is_last(&self) -> bool {
        let length = self.elements.len() as isize;
        self.current_position() >= length - 1
    }

    /// Returns true when there is no current element.
    pub fn is_nowhere(&self) -> bool {
        self.current().is_none()
    }

    /// Returns true when the value is in the history.
    pub fn has(&self, value: &T) -> bool {
        self.elements.contains(value)
    }

    /// Removes all values.
    pub fn clear(&mut self) {
        self.elements.clear();
        self.on_change();
    }

    fn current_position(&self) -> isize {
        let Some(current) = self.current() else {
            return -1;
        };
        self.elements
            .iter()
            .position(|element| element == current)
            .map(|index| index as isize)
            .unwrap_or(-1)
    }

    fn on_change(&mut self) {
        self.reduce_to_limit();
        self.index = self.elements.len() as isize;
    }

    fn reduce_to_limit(&mut self) {
        if self.elements.len() > self.limit {
            let start = self.elements.len() - self.limit;
            self.elements.drain(0..start);
        }
    }

    /// Releases subscriptions. The Rust port has no change event, so this does nothing.
    pub fn dispose(&self) {}
}

/// Ordered history with identity based duplicates. The last item is the current uncommitted
/// value. Use [`Self::replace_last`] to update it.
pub struct HistoryNavigator2<T, K: Eq + Hash> {
    items: Vec<T>,
    value_set: HashSet<K>,
    cursor: usize,
    capacity: usize,
    identity_fn: Box<dyn Fn(&T) -> K>,
}

impl<T: Clone + Eq + Hash> HistoryNavigator2<T, T> {
    /// Creates a history navigator that compares values by equality. Returns an error when the
    /// history is empty, as the TypeScript constructor throws `not supported`.
    pub fn new(history: &[T], capacity: usize) -> Result<Self, String> {
        Self::with_identity(history, capacity, |value| value.clone())
    }
}

impl<T, K: Eq + Hash> HistoryNavigator2<T, K> {
    /// Creates a history navigator with a custom identity function.
    pub fn with_identity(
        history: &[T],
        capacity: usize,
        identity_fn: impl Fn(&T) -> K + 'static,
    ) -> Result<Self, String>
    where
        T: Clone,
    {
        if history.is_empty() {
            return Err("not supported".to_string());
        }
        let mut navigator = Self {
            items: vec![history[0].clone()],
            value_set: HashSet::new(),
            cursor: 0,
            capacity,
            identity_fn: Box::new(identity_fn),
        };
        let first_key = (navigator.identity_fn)(&navigator.items[0]);
        navigator.value_set.insert(first_key);
        for value in &history[1..] {
            navigator.add(value.clone());
        }
        Ok(navigator)
    }

    /// Returns the number of stored values.
    pub fn size(&self) -> usize {
        self.items.len()
    }

    /// Appends a value and makes it the current element. An existing value with the same
    /// identity is removed from its earlier position.
    pub fn add(&mut self, value: T) {
        self.items.push(value);
        let tail_index = self.items.len() - 1;
        self.cursor = tail_index;
        let key = (self.identity_fn)(&self.items[tail_index]);

        if self.value_set.contains(&key) {
            let mut new_items = Vec::with_capacity(self.items.len());
            for (index, item) in self.items.drain(..).enumerate() {
                if index == tail_index || (self.identity_fn)(&item) != key {
                    new_items.push(item);
                }
            }
            self.items = new_items;
            self.cursor = self.items.len() - 1;
        } else {
            self.value_set.insert(key);
        }

        while self.items.len() > self.capacity {
            let head_key = (self.identity_fn)(&self.items[0]);
            self.value_set.remove(&head_key);
            self.items.remove(0);
            self.cursor = self.cursor.saturating_sub(1);
        }
    }

    /// Replaces the last value and returns the old value. When the identity does not change the
    /// new value is returned and nothing is modified.
    pub fn replace_last(&mut self, value: T) -> T {
        let last_index = self.items.len() - 1;
        let new_key = (self.identity_fn)(&value);
        let tail_key = (self.identity_fn)(&self.items[last_index]);
        if tail_key == new_key {
            return value;
        }

        let old_value = std::mem::replace(&mut self.items[last_index], value);
        let old_key = (self.identity_fn)(&old_value);
        self.value_set.remove(&old_key);

        if self.value_set.contains(&new_key) {
            let old_cursor = self.cursor;
            let mut new_cursor = old_cursor;
            let mut new_items = Vec::with_capacity(self.items.len());
            for (index, item) in self.items.drain(..).enumerate() {
                if index == last_index {
                    new_items.push(item);
                } else if (self.identity_fn)(&item) == new_key {
                    if index < old_cursor {
                        new_cursor = new_cursor.saturating_sub(1);
                    }
                } else {
                    new_items.push(item);
                }
            }
            self.items = new_items;
            self.cursor = new_cursor.min(self.items.len() - 1);
        } else {
            self.value_set.insert(new_key);
        }

        old_value
    }

    /// Adds a value at the front. Does nothing when full or when the value already exists.
    pub fn prepend(&mut self, value: T) {
        let key = (self.identity_fn)(&value);
        if self.items.len() == self.capacity || self.value_set.contains(&key) {
            return;
        }
        self.items.insert(0, value);
        self.cursor += 1;
        self.value_set.insert(key);
    }

    /// Returns true when the cursor is at the last value.
    pub fn is_at_end(&self) -> bool {
        self.cursor == self.items.len() - 1
    }

    /// Returns the current value.
    pub fn current(&self) -> &T {
        &self.items[self.cursor]
    }

    /// Moves one value back when possible and returns the current value.
    pub fn previous(&mut self) -> &T {
        if self.cursor > 0 {
            self.cursor -= 1;
        }
        &self.items[self.cursor]
    }

    /// Moves one value forward when possible and returns the current value.
    pub fn next(&mut self) -> &T {
        if self.cursor + 1 < self.items.len() {
            self.cursor += 1;
        }
        &self.items[self.cursor]
    }

    /// Returns true when the identity of the value is in the history.
    pub fn has(&self, value: &T) -> bool {
        self.value_set.contains(&(self.identity_fn)(value))
    }

    /// Moves the cursor to the last value and returns it.
    pub fn reset_cursor(&mut self) -> &T {
        self.cursor = self.items.len() - 1;
        &self.items[self.cursor]
    }

    /// Iterates over the values from the oldest to the newest.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.items.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_navigator_navigation_and_limit() {
        let mut navigator: HistoryNavigator<String> = HistoryNavigator::new(3);
        assert!(navigator.is_nowhere());
        assert!(navigator.is_last());
        assert!(!navigator.is_first());
        assert_eq!(navigator.current(), None);
        assert_eq!(navigator.next(), None);
        assert_eq!(navigator.previous(), None);

        navigator.add("a".to_string());
        navigator.add("b".to_string());
        navigator.add("c".to_string());
        assert_eq!(
            navigator.get_history(),
            vec!["a".to_string(), "b".to_string(), "c".to_string()]
        );
        assert_eq!(navigator.previous(), Some(&"c".to_string()));
        assert!(navigator.is_last());
        assert_eq!(navigator.previous(), Some(&"b".to_string()));
        assert_eq!(navigator.previous(), Some(&"a".to_string()));
        assert!(navigator.is_first());
        assert_eq!(navigator.previous(), None);
        assert_eq!(navigator.current(), Some(&"a".to_string()));
        assert_eq!(navigator.first(), Some(&"a".to_string()));
        assert_eq!(navigator.last(), Some(&"c".to_string()));
        assert_eq!(navigator.next(), None);
        assert!(navigator.is_nowhere());

        navigator.add("b".to_string());
        assert_eq!(
            navigator.get_history(),
            vec!["a".to_string(), "c".to_string(), "b".to_string()]
        );
        navigator.add("d".to_string());
        assert_eq!(
            navigator.get_history(),
            vec!["c".to_string(), "b".to_string(), "d".to_string()]
        );
        assert!(navigator.has(&"b".to_string()));
        assert!(!navigator.has(&"a".to_string()));
        navigator.clear();
        assert!(navigator.get_history().is_empty());
        assert!(navigator.is_nowhere());

        let from_history = HistoryNavigator::from_history(vec![1, 2, 3, 4], 2);
        assert_eq!(from_history.get_history(), vec![3, 4]);
    }

    #[test]
    fn history_navigator2_add_navigate_and_trim() {
        let mut navigator = HistoryNavigator2::new(&[1, 2, 3], 4).expect("valid history");
        assert_eq!(navigator.size(), 3);
        assert!(navigator.is_at_end());
        assert_eq!(*navigator.current(), 3);
        assert_eq!(*navigator.previous(), 2);
        assert!(!navigator.is_at_end());
        assert_eq!(*navigator.next(), 3);
        assert_eq!(*navigator.reset_cursor(), 3);

        navigator.add(2);
        assert_eq!(navigator.iter().copied().collect::<Vec<_>>(), vec![1, 3, 2]);
        assert!(navigator.is_at_end());
        assert!(navigator.has(&2));

        navigator.add(4);
        assert_eq!(navigator.iter().copied().collect::<Vec<_>>(), vec![1, 3, 2, 4]);
        navigator.add(5);
        assert_eq!(navigator.iter().copied().collect::<Vec<_>>(), vec![3, 2, 4, 5]);
        assert_eq!(navigator.size(), 4);

        assert!(HistoryNavigator2::new(&Vec::<i32>::new(), 10).is_err());
    }

    #[test]
    fn history_navigator2_replace_last_and_prepend() {
        let mut navigator = HistoryNavigator2::new(&[1, 2, 3], 5).expect("valid history");
        let old = navigator.replace_last(4);
        assert_eq!(old, 3);
        assert_eq!(navigator.iter().copied().collect::<Vec<_>>(), vec![1, 2, 4]);
        assert!(navigator.has(&4));
        assert!(!navigator.has(&3));

        // Same identity returns the new value without changes.
        let result = navigator.replace_last(4);
        assert_eq!(result, 4);

        // Replacing the tail with an existing earlier value removes the earlier entry.
        let old = navigator.replace_last(2);
        assert_eq!(old, 4);
        assert_eq!(navigator.iter().copied().collect::<Vec<_>>(), vec![1, 2]);
        assert_eq!(navigator.size(), 2);

        navigator.prepend(0);
        assert_eq!(navigator.iter().copied().collect::<Vec<_>>(), vec![0, 1, 2]);
        assert_eq!(*navigator.current(), 2);
        navigator.prepend(9);
        assert_eq!(*navigator.current(), 2);

        let mut full = HistoryNavigator2::new(&[1, 2], 2).expect("valid history");
        full.prepend(0);
        assert_eq!(full.iter().copied().collect::<Vec<_>>(), vec![1, 2]);

        // Duplicates by a custom identity key.
        let mut by_first = HistoryNavigator2::with_identity(
            &[("a".to_string(), 1), ("b".to_string(), 2)],
            5,
            |value: &(String, i32)| value.0.clone(),
        )
        .expect("valid history");
        by_first.add(("a".to_string(), 3));
        assert_eq!(
            by_first.iter().cloned().collect::<Vec<_>>(),
            vec![("b".to_string(), 2), ("a".to_string(), 3)]
        );
        assert!(by_first.has(&("a".to_string(), 99)));
    }
}

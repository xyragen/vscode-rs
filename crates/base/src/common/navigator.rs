// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/navigator.ts.

/// Navigation over a sequence of items.
pub trait INavigator<T> {
    fn current(&self) -> Option<&T>;
    fn previous(&mut self) -> Option<&T>;
    fn first(&mut self) -> Option<&T>;
    fn last(&mut self) -> Option<&T>;
    fn next(&mut self) -> Option<&T>;
}

/// Navigates over a slice between `start` (inclusive) and `end` (exclusive).
pub struct ArrayNavigator<'a, T> {
    items: &'a [T],
    start: usize,
    end: usize,
    index: isize,
}

impl<'a, T> ArrayNavigator<'a, T> {
    /// Creates a navigator over the whole slice.
    pub fn new(items: &'a [T]) -> Self {
        Self::with_bounds(items, 0, items.len(), None)
    }

    /// Creates a navigator over a sub range. When `index` is `None` the navigator starts
    /// before `start`.
    pub fn with_bounds(
        items: &'a [T],
        start: usize,
        end: usize,
        index: Option<usize>,
    ) -> Self {
        let end = end.min(items.len());
        let start = start.min(end);
        let index = match index {
            Some(index) => index as isize,
            None => start as isize - 1,
        };
        Self {
            items,
            start,
            end,
            index,
        }
    }

    fn current_ref(&self) -> Option<&'a T> {
        if self.index == self.start as isize - 1 || self.index == self.end as isize {
            return None;
        }
        if self.index < 0 {
            return None;
        }
        self.items.get(self.index as usize)
    }

    /// Returns the item at the current position.
    pub fn current(&self) -> Option<&'a T> {
        self.current_ref()
    }

    /// Moves to the next item, stopping at the end.
    pub fn next(&mut self) -> Option<&'a T> {
        self.index = (self.index + 1).min(self.end as isize);
        self.current_ref()
    }

    /// Moves to the previous item, stopping before the start.
    pub fn previous(&mut self) -> Option<&'a T> {
        self.index = (self.index - 1).max(self.start as isize - 1);
        self.current_ref()
    }

    /// Moves to the first item.
    pub fn first(&mut self) -> Option<&'a T> {
        self.index = self.start as isize;
        self.current_ref()
    }

    /// Moves to the last item.
    pub fn last(&mut self) -> Option<&'a T> {
        self.index = self.end as isize - 1;
        self.current_ref()
    }
}

impl<'a, T> INavigator<T> for ArrayNavigator<'a, T> {
    fn current(&self) -> Option<&T> {
        self.current_ref()
    }

    fn previous(&mut self) -> Option<&T> {
        ArrayNavigator::previous(self)
    }

    fn first(&mut self) -> Option<&T> {
        ArrayNavigator::first(self)
    }

    fn last(&mut self) -> Option<&T> {
        ArrayNavigator::last(self)
    }

    fn next(&mut self) -> Option<&T> {
        ArrayNavigator::next(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigates_the_whole_slice() {
        let items = [1, 2, 3];
        let mut navigator = ArrayNavigator::new(&items);
        assert_eq!(navigator.current(), None);
        assert_eq!(navigator.previous(), None);
        assert_eq!(navigator.next(), Some(&1));
        assert_eq!(navigator.next(), Some(&2));
        assert_eq!(navigator.next(), Some(&3));
        assert_eq!(navigator.next(), None);
        assert_eq!(navigator.next(), None);
        assert_eq!(navigator.previous(), Some(&3));
        assert_eq!(navigator.first(), Some(&1));
        assert_eq!(navigator.last(), Some(&3));
        assert_eq!(navigator.previous(), Some(&2));
        assert_eq!(navigator.next(), Some(&3));
    }

    #[test]
    fn navigates_a_sub_range() {
        let items = [1, 2, 3, 4];
        let mut navigator = ArrayNavigator::with_bounds(&items, 1, 3, None);
        assert_eq!(navigator.current(), None);
        assert_eq!(navigator.next(), Some(&2));
        assert_eq!(navigator.next(), Some(&3));
        assert_eq!(navigator.next(), None);
        assert_eq!(navigator.first(), Some(&2));
        assert_eq!(navigator.last(), Some(&3));
        assert_eq!(navigator.previous(), Some(&2));
        assert_eq!(navigator.previous(), None);

        let mut started = ArrayNavigator::with_bounds(&items, 1, 3, Some(2));
        assert_eq!(started.current(), Some(&3));
        assert_eq!(started.next(), None);

        let empty: [i32; 0] = [];
        let mut empty_navigator = ArrayNavigator::new(&empty);
        assert_eq!(empty_navigator.first(), None);
        assert_eq!(empty_navigator.last(), None);
        assert_eq!(empty_navigator.next(), None);
    }
}

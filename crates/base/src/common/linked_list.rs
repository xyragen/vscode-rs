// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/linkedList.ts.
//!
//! `unshift` and `push` return a [`LinkedListHandle`] instead of a closure because Rust cannot
//! capture a mutable reference to the list in a returned closure. Pass the handle to
//! [`LinkedList::remove`] to remove the element again. Removing twice is a no-op.

struct Node<E> {
    id: u64,
    element: E,
    next: Option<usize>,
    prev: Option<usize>,
}

/// Handle for an element in a [`LinkedList`]. Use it with [`LinkedList::remove`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkedListHandle {
    index: usize,
    id: u64,
}

/// Doubly linked list.
pub struct LinkedList<E> {
    nodes: Vec<Option<Node<E>>>,
    free: Vec<usize>,
    first: Option<usize>,
    last: Option<usize>,
    next_id: u64,
    size: usize,
}

impl<E> Default for LinkedList<E> {
    fn default() -> Self {
        Self::new()
    }
}

impl<E> LinkedList<E> {
    /// Creates an empty list.
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            free: Vec::new(),
            first: None,
            last: None,
            next_id: 1,
            size: 0,
        }
    }

    /// Returns the number of elements.
    pub fn size(&self) -> usize {
        self.size
    }

    /// Returns true when the list is empty.
    pub fn is_empty(&self) -> bool {
        self.first.is_none()
    }

    /// Removes all elements.
    pub fn clear(&mut self) {
        self.nodes.clear();
        self.free.clear();
        self.first = None;
        self.last = None;
        self.size = 0;
    }

    fn node(&self, index: usize) -> &Node<E> {
        self.nodes[index].as_ref().expect("node must exist")
    }

    fn node_mut(&mut self, index: usize) -> &mut Node<E> {
        self.nodes[index].as_mut().expect("node must exist")
    }

    fn alloc(&mut self, element: E) -> (usize, u64) {
        let id = self.next_id;
        self.next_id += 1;
        let node = Node {
            id,
            element,
            next: None,
            prev: None,
        };
        match self.free.pop() {
            Some(index) => {
                self.nodes[index] = Some(node);
                (index, id)
            }
            None => {
                self.nodes.push(Some(node));
                (self.nodes.len() - 1, id)
            }
        }
    }

    /// Adds an element to the front. Returns a handle that can remove it again.
    pub fn unshift(&mut self, element: E) -> LinkedListHandle {
        self.insert(element, false)
    }

    /// Adds an element to the back. Returns a handle that can remove it again.
    pub fn push(&mut self, element: E) -> LinkedListHandle {
        self.insert(element, true)
    }

    fn insert(&mut self, element: E, at_the_end: bool) -> LinkedListHandle {
        let (index, id) = self.alloc(element);
        match (self.first, self.last) {
            (None, _) => {
                self.first = Some(index);
                self.last = Some(index);
            }
            (Some(_), _) if at_the_end => {
                let old_last = self.last.expect("last must exist");
                self.last = Some(index);
                self.node_mut(index).prev = Some(old_last);
                self.node_mut(old_last).next = Some(index);
            }
            (Some(old_first), _) => {
                self.first = Some(index);
                self.node_mut(index).next = Some(old_first);
                self.node_mut(old_first).prev = Some(index);
            }
        }
        self.size += 1;
        LinkedListHandle { index, id }
    }

    /// Removes the element for the handle. Returns false when it was already removed.
    pub fn remove(&mut self, handle: LinkedListHandle) -> bool {
        match self.nodes.get(handle.index).and_then(|node| node.as_ref()) {
            Some(node) if node.id == handle.id => {
                self.remove_index(handle.index);
                true
            }
            _ => false,
        }
    }

    /// Removes and returns the first element.
    pub fn shift(&mut self) -> Option<E> {
        let index = self.first?;
        Some(self.remove_index(index))
    }

    /// Removes and returns the last element.
    pub fn pop(&mut self) -> Option<E> {
        let index = self.last?;
        Some(self.remove_index(index))
    }

    /// Returns the last element without removing it.
    pub fn peek(&self) -> Option<&E> {
        self.last.map(|index| &self.node(index).element)
    }

    fn remove_index(&mut self, index: usize) -> E {
        let (prev, next) = {
            let node = self.node(index);
            (node.prev, node.next)
        };

        match (prev, next) {
            (Some(prev), Some(next)) => {
                self.node_mut(prev).next = Some(next);
                self.node_mut(next).prev = Some(prev);
            }
            (None, None) => {
                self.first = None;
                self.last = None;
            }
            (Some(prev), None) => {
                self.last = Some(prev);
                self.node_mut(prev).next = None;
            }
            (None, Some(next)) => {
                self.first = Some(next);
                self.node_mut(next).prev = None;
            }
        }

        self.size -= 1;
        let node = self.nodes[index].take().expect("node must exist");
        self.free.push(index);
        node.element
    }

    /// Iterates over the elements from front to back.
    pub fn iter(&self) -> LinkedListIter<'_, E> {
        LinkedListIter {
            list: self,
            current: self.first,
        }
    }
}

/// Iterator over a [`LinkedList`]. Yields elements from front to back.
pub struct LinkedListIter<'a, E> {
    list: &'a LinkedList<E>,
    current: Option<usize>,
}

impl<'a, E> Iterator for LinkedListIter<'a, E> {
    type Item = &'a E;

    fn next(&mut self) -> Option<Self::Item> {
        let index = self.current?;
        let node = self.list.node(index);
        self.current = node.next;
        Some(&node.element)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_unshift_shift_pop_order() {
        let mut list = LinkedList::new();
        assert!(list.is_empty());
        assert_eq!(list.shift(), None);
        assert_eq!(list.pop(), None);
        assert_eq!(list.peek(), None);

        list.push(2);
        list.push(3);
        list.unshift(1);
        assert_eq!(list.size(), 3);
        assert_eq!(list.peek(), Some(&3));
        assert_eq!(list.iter().copied().collect::<Vec<_>>(), vec![1, 2, 3]);

        assert_eq!(list.shift(), Some(1));
        assert_eq!(list.pop(), Some(3));
        assert_eq!(list.size(), 1);
        assert_eq!(list.peek(), Some(&2));
    }

    #[test]
    fn remove_handle_is_idempotent() {
        let mut list = LinkedList::new();
        let first = list.unshift(1);
        let second = list.push(2);
        let third = list.push(3);

        assert!(list.remove(second));
        assert!(!list.remove(second));
        assert_eq!(list.iter().copied().collect::<Vec<_>>(), vec![1, 3]);
        assert_eq!(list.size(), 2);

        assert!(list.remove(first));
        assert!(list.remove(third));
        assert!(list.is_empty());

        let reused = list.push(4);
        assert!(!list.remove(second));
        assert!(list.remove(reused));
    }

    #[test]
    fn clear_empties_the_list() {
        let mut list = LinkedList::new();
        list.push(1);
        list.push(2);
        list.clear();
        assert!(list.is_empty());
        assert_eq!(list.size(), 0);
        assert_eq!(list.iter().count(), 0);
    }
}

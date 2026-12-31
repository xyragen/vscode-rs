// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/prefixTree.ts.

use std::collections::HashMap;

/// Node of a prefix tree.
#[derive(Debug, Clone, PartialEq)]
pub struct PrefixTreeNode<V> {
    /// Children keyed by segment.
    pub children: Option<HashMap<String, PrefixTreeNode<V>>>,
    /// Value stored at this node.
    pub value: Option<V>,
}

impl<V> Default for PrefixTreeNode<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V> PrefixTreeNode<V> {
    /// Creates an empty node.
    pub fn new() -> Self {
        Self {
            children: None,
            value: None,
        }
    }
}

fn parts(key: &[&str]) -> Vec<String> {
    key.iter().map(|part| part.to_string()).collect()
}

/// Prefix tree where values are stored by sequences of segments.
#[derive(Debug, Clone, PartialEq)]
pub struct WellDefinedPrefixTree<V> {
    pub root: PrefixTreeNode<V>,
    size: usize,
}

impl<V> Default for WellDefinedPrefixTree<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V> WellDefinedPrefixTree<V> {
    /// Creates an empty tree.
    pub fn new() -> Self {
        Self {
            root: PrefixTreeNode::new(),
            size: 0,
        }
    }

    /// Returns the number of stored values, not including the root.
    pub fn size(&self) -> usize {
        self.size
    }

    /// Returns the top-level nodes of the tree.
    pub fn nodes(&self) -> Vec<&PrefixTreeNode<V>> {
        match &self.root.children {
            Some(children) => children.values().collect(),
            None => Vec::new(),
        }
    }

    /// Returns the top-level entries of the tree.
    pub fn entries(&self) -> Vec<(&String, &PrefixTreeNode<V>)> {
        match &self.root.children {
            Some(children) => children.iter().collect(),
            None => Vec::new(),
        }
    }

    fn op_node(
        &mut self,
        key: &[&str],
        apply: &mut dyn FnMut(&mut PrefixTreeNode<V>),
        mut on_descend: Option<&mut dyn FnMut(&mut PrefixTreeNode<V>)>,
    ) {
        let mut node = &mut self.root;
        for part in key {
            let part = part.to_string();
            let current = node;
            let children = current.children.get_or_insert_with(HashMap::new);
            node = children
                .entry(part)
                .or_insert_with(PrefixTreeNode::new);
            if let Some(callback) = on_descend.as_deref_mut() {
                callback(node);
            }
        }

        let size_before = usize::from(node.value.is_some());
        apply(node);
        let size_after = usize::from(node.value.is_some());
        self.size = self.size + size_after - size_before;
    }

    /// Inserts a value. `on_node` is called for each node on the path, including the insertion
    /// point.
    pub fn insert(
        &mut self,
        key: &[&str],
        value: V,
        on_node: Option<&mut dyn FnMut(&mut PrefixTreeNode<V>)>,
    ) {
        let mut value = Some(value);
        let mut apply = move |node: &mut PrefixTreeNode<V>| {
            if let Some(value) = value.take() {
                node.value = Some(value);
            }
        };
        self.op_node(key, &mut apply, on_node);
    }

    /// Mutates a value at the key. The function gets the current value, or `None` when the key
    /// had no value.
    pub fn mutate(&mut self, key: &[&str], mutate: impl FnOnce(Option<V>) -> V) {
        let mutate = std::cell::RefCell::new(Some(mutate));
        let mut apply = |node: &mut PrefixTreeNode<V>| {
            let current = node.value.take();
            if let Some(function) = mutate.borrow_mut().take() {
                node.value = Some(function(current));
            }
        };
        self.op_node_mutate(key, &mut apply);
    }

    fn op_node_mutate(
        &mut self,
        key: &[&str],
        apply: &mut dyn FnMut(&mut PrefixTreeNode<V>),
    ) {
        self.op_node(key, apply, None);
    }

    /// Mutates every node on the path to the key, including the node at the key.
    pub fn mutate_path(&mut self, key: &[&str], mut mutate: impl FnMut(&mut PrefixTreeNode<V>)) {
        let mut apply = |_node: &mut PrefixTreeNode<V>| {};
        self.op_node(key, &mut apply, Some(&mut mutate));
    }

    /// Deletes a key and returns its value. Empty nodes along the path are pruned.
    pub fn delete(&mut self, key: &[&str]) -> Option<V> {
        let parts = parts(key);
        let mut cursor = &self.root;
        for part in &parts {
            cursor = cursor.children.as_ref()?.get(part)?;
        }
        if cursor.value.is_none() {
            return None;
        }
        let value = delete_at(&mut self.root, &parts)?;
        self.size -= 1;
        Some(value)
    }

    /// Deletes the subtree at the key and returns all values in it.
    pub fn delete_recursive(&mut self, key: &[&str]) -> Vec<V> {
        let parts = parts(key);
        if parts.is_empty() {
            let values = collect_values_owned(std::mem::replace(
                &mut self.root,
                PrefixTreeNode::new(),
            ));
            self.size -= values.len();
            self.root = PrefixTreeNode::new();
            return values;
        }

        let mut cursor = &self.root;
        for part in &parts {
            match cursor.children.as_ref().and_then(|children| children.get(part)) {
                Some(next) => cursor = next,
                None => return Vec::new(),
            }
        }

        let detached = match detach_child(&mut self.root, &parts) {
            Some(node) => node,
            None => return Vec::new(),
        };
        let values = collect_values_owned(detached);
        self.size -= values.len();
        values
    }

    /// Gets the value at the key.
    pub fn find(&self, key: &[&str]) -> Option<&V> {
        let mut node = &self.root;
        for part in key {
            node = node.children.as_ref()?.get(*part)?;
        }
        node.value.as_ref()
    }

    /// Returns true when the key or one of its parents has a value.
    pub fn has_key_or_parent(&self, key: &[&str]) -> bool {
        let mut node = &self.root;
        for part in key {
            let Some(next) = node.children.as_ref().and_then(|children| children.get(*part))
            else {
                return false;
            };
            if next.value.is_some() {
                return true;
            }
            node = next;
        }
        false
    }

    /// Returns true when the path to the key exists in the tree.
    pub fn has_key_or_children(&self, key: &[&str]) -> bool {
        let mut node = &self.root;
        for part in key {
            let Some(next) = node.children.as_ref().and_then(|children| children.get(*part))
            else {
                return false;
            };
            node = next;
        }
        true
    }

    /// Returns true when the key has a value.
    pub fn has_key(&self, key: &[&str]) -> bool {
        let mut node = &self.root;
        for part in key {
            let Some(next) = node.children.as_ref().and_then(|children| children.get(*part))
            else {
                return false;
            };
            node = next;
        }
        node.value.is_some()
    }

    /// Returns all values in no defined order.
    pub fn values(&self) -> Vec<&V> {
        let mut result = Vec::new();
        let mut stack: Vec<&PrefixTreeNode<V>> = vec![&self.root];
        while let Some(node) = stack.pop() {
            if let Some(value) = &node.value {
                result.push(value);
            }
            if let Some(children) = &node.children {
                for child in children.values() {
                    stack.push(child);
                }
            }
        }
        result
    }
}

fn delete_at<V>(node: &mut PrefixTreeNode<V>, parts: &[String]) -> Option<V> {
    let Some((first, rest)) = parts.split_first() else {
        return node.value.take();
    };
    let child = node.children.as_mut()?.get_mut(first)?;
    let value = delete_at(child, rest)?;
    let prune = child.value.is_none()
        && child
            .children
            .as_ref()
            .map_or(true, |children| children.is_empty());
    if prune {
        if let Some(children) = node.children.as_mut() {
            children.remove(first);
        }
    }
    Some(value)
}

fn detach_child<V>(node: &mut PrefixTreeNode<V>, parts: &[String]) -> Option<PrefixTreeNode<V>> {
    let (first, rest) = parts.split_first()?;
    if rest.is_empty() {
        return node.children.as_mut()?.remove(first);
    }

    let child = node.children.as_mut()?.get_mut(first)?;
    let detached = detach_child(child, rest)?;
    let prune = child.value.is_none()
        && child
            .children
            .as_ref()
            .map_or(true, |children| children.is_empty());
    if prune {
        if let Some(children) = node.children.as_mut() {
            children.remove(first);
        }
    }
    Some(detached)
}

fn collect_values_owned<V>(mut root: PrefixTreeNode<V>) -> Vec<V> {
    let mut result = Vec::new();
    let mut stack = vec![std::mem::replace(&mut root, PrefixTreeNode::new())];
    while let Some(mut node) = stack.pop() {
        if let Some(value) = node.value.take() {
            result.push(value);
        }
        if let Some(children) = node.children.take() {
            for child in children.into_values() {
                stack.push(child);
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_find_and_size() {
        let mut tree: WellDefinedPrefixTree<i32> = WellDefinedPrefixTree::new();
        assert_eq!(tree.size(), 0);
        assert!(tree.nodes().is_empty());
        assert!(tree.entries().is_empty());

        tree.insert(&["a", "b"], 1, None);
        tree.insert(&["a", "c"], 2, None);
        tree.insert(&["a", "b"], 3, None);
        assert_eq!(tree.size(), 2);
        assert_eq!(tree.find(&["a", "b"]), Some(&3));
        assert_eq!(tree.find(&["a", "c"]), Some(&2));
        assert_eq!(tree.find(&["a"]), None);
        assert_eq!(tree.find(&["x"]), None);
        assert_eq!(tree.nodes().len(), 1);
        assert_eq!(tree.entries().len(), 1);
        assert_eq!(tree.entries()[0].0, "a");

        let mut visited = Vec::new();
        tree.insert(&["a", "d"], 4, Some(&mut |node| {
            visited.push(node.value.is_some());
        }));
        assert_eq!(visited, vec![false, false]);
    }

    #[test]
    fn mutate_and_mutate_path() {
        let mut tree: WellDefinedPrefixTree<Vec<String>> = WellDefinedPrefixTree::new();
        tree.mutate(&["a"], |value| {
            let mut value = value.unwrap_or_default();
            value.push("one".to_string());
            value
        });
        tree.mutate(&["a"], |value| {
            let mut value = value.unwrap_or_default();
            value.push("two".to_string());
            value
        });
        assert_eq!(
            tree.find(&["a"]),
            Some(&vec!["one".to_string(), "two".to_string()])
        );
        assert_eq!(tree.size(), 1);

        let mut count = 0;
        tree.mutate_path(&["a", "b"], |node| {
            count += 1;
            node.value = Some(vec![format!("visited-{count}")]);
        });
        assert_eq!(count, 2);
        assert_eq!(
            tree.find(&["a"]),
            Some(&vec!["visited-1".to_string()])
        );
        assert_eq!(
            tree.find(&["a", "b"]),
            Some(&vec!["visited-2".to_string()])
        );
        // The size update only accounts for the insert function, not values set by the path
        // callback, which matches the TypeScript implementation.
        assert_eq!(tree.size(), 1);

        let mut tree2: WellDefinedPrefixTree<i32> = WellDefinedPrefixTree::new();
        tree2.mutate_path(&["a", "b"], |node| {
            node.value = Some(1);
        });
        assert_eq!(tree2.find(&["a", "b"]), Some(&1));
        assert_eq!(tree2.size(), 0);
    }

    #[test]
    fn delete_prunes_empty_nodes() {
        let mut tree: WellDefinedPrefixTree<i32> = WellDefinedPrefixTree::new();
        tree.insert(&["a", "b", "c"], 1, None);
        tree.insert(&["a", "b", "d"], 2, None);
        assert_eq!(tree.delete(&["a", "b", "c"]), Some(1));
        assert_eq!(tree.size(), 1);
        assert!(tree.has_key_or_children(&["a", "b", "d"]));
        assert_eq!(tree.delete(&["a", "b", "c"]), None);
        assert_eq!(tree.delete(&["a", "b", "d"]), Some(2));
        assert_eq!(tree.size(), 0);
        assert!(tree
            .root
            .children
            .as_ref()
            .map_or(true, |children| children.is_empty()));

        tree.insert(&["a"], 10, None);
        tree.insert(&["a", "b"], 20, None);
        assert_eq!(tree.delete(&["a"]), Some(10));
        assert!(tree.has_key(&["a", "b"]));
        assert!(!tree.has_key(&["a"]));
    }

    #[test]
    fn delete_recursive_collects_values() {
        let mut tree: WellDefinedPrefixTree<i32> = WellDefinedPrefixTree::new();
        tree.insert(&["a", "b"], 1, None);
        tree.insert(&["a", "c"], 2, None);
        tree.insert(&["a", "c", "d"], 3, None);
        tree.insert(&["x"], 4, None);
        let mut deleted = tree.delete_recursive(&["a"]);
        deleted.sort();
        assert_eq!(deleted, vec![1, 2, 3]);
        assert_eq!(tree.size(), 1);
        assert!(tree.find(&["a"]).is_none());
        assert_eq!(tree.find(&["x"]), Some(&4));

        assert!(tree.delete_recursive(&["missing"]).is_empty());
        let all = tree.delete_recursive(&[]);
        assert_eq!(all, vec![4]);
        assert_eq!(tree.size(), 0);
        assert!(tree.root.children.is_none());
        assert!(tree.root.value.is_none());
    }

    #[test]
    fn has_key_parent_and_children() {
        let mut tree: WellDefinedPrefixTree<i32> = WellDefinedPrefixTree::new();
        tree.insert(&["a", "b"], 1, None);
        assert!(tree.has_key(&["a", "b"]));
        assert!(!tree.has_key(&["a"]));
        assert!(tree.has_key_or_parent(&["a", "b"]));
        assert!(tree.has_key_or_parent(&["a", "b", "c"]));
        assert!(!tree.has_key_or_parent(&["a"]));
        assert!(!tree.has_key_or_parent(&[]));
        assert!(tree.has_key_or_children(&["a"]));
        assert!(tree.has_key_or_children(&["a", "b"]));
        assert!(tree.has_key_or_children(&[]));
        assert!(!tree.has_key_or_children(&["a", "c"]));

        let values = tree.values();
        assert_eq!(values, vec![&1]);
    }
}

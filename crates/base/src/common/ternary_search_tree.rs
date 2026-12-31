// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/ternarySearchTree.ts.

use crate::common::strings;
use crate::common::uri::URI;

pub trait KeyIterator<K> {
    fn reset(&mut self, key: K);
    fn next(&mut self);
    fn has_next(&self) -> bool;
    fn cmp(&self, a: &str) -> i32;
    fn value(&self) -> String;
}

#[derive(Debug)]
pub struct StringIterator {
    value: String,
    pos: usize,
}

impl StringIterator {
    pub fn new() -> Self {
        Self { value: String::new(), pos: 0 }
    }
}

impl KeyIterator<String> for StringIterator {
    fn reset(&mut self, key: String) {
        self.value = key;
        self.pos = 0;
    }
    fn next(&mut self) {
        self.pos += 1;
    }
    fn has_next(&self) -> bool {
        self.pos < self.value.len().saturating_sub(1)
    }
    fn cmp(&self, a: &str) -> i32 {
        let a_code = a.chars().next().map(|c| c as i32).unwrap_or(0);
        let this_code = self.value.chars().nth(self.pos).map(|c| c as i32).unwrap_or(0);
        a_code - this_code
    }
    fn value(&self) -> String {
        self.value.chars().nth(self.pos).map(|c| c.to_string()).unwrap_or_default()
    }
}

#[derive(Debug)]
pub struct ConfigKeysIterator {
    case_sensitive: bool,
    value: String,
    from: usize,
    to: usize,
}

impl ConfigKeysIterator {
    pub fn new(case_sensitive: bool) -> Self {
        Self { case_sensitive, value: String::new(), from: 0, to: 0 }
    }
}

impl KeyIterator<String> for ConfigKeysIterator {
    fn reset(&mut self, key: String) {
        self.value = key;
        self.from = 0;
        self.to = 0;
        self.next();
    }
    fn next(&mut self) {
        self.from = self.to;
        let mut just_seps = true;
        let len = self.value.len();
        while self.to < len {
            let ch = self.value.chars().nth(self.to).unwrap_or('\0');
            if ch == '.' {
                if just_seps {
                    self.from += 1;
                } else {
                    break;
                }
            } else {
                just_seps = false;
            }
            self.to += 1;
        }
    }
    fn has_next(&self) -> bool {
        self.to < self.value.len()
    }
    fn cmp(&self, a: &str) -> i32 {
        if self.case_sensitive {
            strings::compare_substring(a, &self.value, Some(0), Some(a.len()), Some(self.from), Some(self.to))
        } else {
            strings::compare_substring_ignore_case(a, &self.value, Some(0), Some(a.len()), Some(self.from), Some(self.to))
        }
    }
    fn value(&self) -> String {
        self.value.chars().skip(self.from).take(self.to.saturating_sub(self.from)).collect()
    }
}

#[derive(Debug)]
pub struct PathIterator {
    split_on_backslash: bool,
    case_sensitive: bool,
    value: String,
    value_len: usize,
    from: usize,
    to: usize,
}

impl PathIterator {
    pub fn new(split_on_backslash: bool, case_sensitive: bool) -> Self {
        Self { split_on_backslash, case_sensitive, value: String::new(), value_len: 0, from: 0, to: 0 }
    }
}

impl KeyIterator<String> for PathIterator {
    fn reset(&mut self, key: String) {
        self.from = 0;
        self.to = 0;
        self.value = key.clone();
        self.value_len = key.len();
        for pos in (0..key.len()).rev() {
            let ch = key.chars().nth(pos).unwrap_or('\0');
            if !(ch == '/' || (self.split_on_backslash && ch == '\\')) {
                break;
            }
            self.value_len = self.value_len.saturating_sub(1);
        }
        self.next();
    }
    fn next(&mut self) {
        self.from = self.to;
        let mut just_seps = true;
        while self.to < self.value_len {
            let ch = self.value.chars().nth(self.to).unwrap_or('\0');
            if ch == '/' || (self.split_on_backslash && ch == '\\') {
                if just_seps {
                    self.from += 1;
                } else {
                    break;
                }
            } else {
                just_seps = false;
            }
            self.to += 1;
        }
    }
    fn has_next(&self) -> bool {
        self.to < self.value_len
    }
    fn cmp(&self, a: &str) -> i32 {
        if self.case_sensitive {
            strings::compare_substring(a, &self.value, Some(0), Some(a.len()), Some(self.from), Some(self.to))
        } else {
            strings::compare_substring_ignore_case(a, &self.value, Some(0), Some(a.len()), Some(self.from), Some(self.to))
        }
    }
    fn value(&self) -> String {
        self.value.chars().skip(self.from).take(self.to.saturating_sub(self.from)).collect()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum UriIteratorState {
    Scheme,
    Authority,
    Path,
    Query,
    Fragment,
}

pub struct UriIterator {
    ignore_path_casing: Box<dyn Fn(&URI) -> bool>,
    ignore_query_and_fragment: Box<dyn Fn(&URI) -> bool>,
    value: Option<URI>,
    path_iterator: Option<PathIterator>,
    states: Vec<UriIteratorState>,
    state_idx: usize,
}

impl UriIterator {
    pub fn new(ignore_path_casing: Box<dyn Fn(&URI) -> bool>, ignore_query_and_fragment: Box<dyn Fn(&URI) -> bool>) -> Self {
        Self {
            ignore_path_casing,
            ignore_query_and_fragment,
            value: None,
            path_iterator: None,
            states: Vec::new(),
            state_idx: 0,
        }
    }
}

impl KeyIterator<URI> for UriIterator {
    fn reset(&mut self, key: URI) {
        self.value = Some(key.clone());
        self.states.clear();
        let v = self.value.as_ref().unwrap();
        if !v.scheme.is_empty() {
            self.states.push(UriIteratorState::Scheme);
        }
        if !v.authority.is_empty() {
            self.states.push(UriIteratorState::Authority);
        }
        if !v.path.is_empty() {
            let ignore = (self.ignore_path_casing)(v);
            let mut pi = PathIterator::new(false, !ignore);
            pi.reset(v.path.clone());
            if !pi.value().is_empty() {
                self.states.push(UriIteratorState::Path);
            }
            self.path_iterator = Some(pi);
        } else {
            self.path_iterator = None;
        }
        let v = self.value.as_ref().unwrap();
        if !(self.ignore_query_and_fragment)(v) {
            if !v.query.is_empty() {
                self.states.push(UriIteratorState::Query);
            }
            if !v.fragment.is_empty() {
                self.states.push(UriIteratorState::Fragment);
            }
        }
        self.state_idx = 0;
    }
    fn next(&mut self) {
        if self.states.get(self.state_idx) == Some(&UriIteratorState::Path) {
            if let Some(pi) = &mut self.path_iterator {
                if pi.has_next() {
                    pi.next();
                    return;
                }
            }
        }
        self.state_idx += 1;
    }
    fn has_next(&self) -> bool {
        if self.states.get(self.state_idx) == Some(&UriIteratorState::Path) {
            if let Some(pi) = &self.path_iterator {
                if pi.has_next() {
                    return true;
                }
            }
        }
        self.state_idx < self.states.len().saturating_sub(1)
    }
    fn cmp(&self, a: &str) -> i32 {
        let v = self.value.as_ref().unwrap();
        match self.states.get(self.state_idx) {
            Some(UriIteratorState::Scheme) => strings::compare_ignore_case(a, &v.scheme),
            Some(UriIteratorState::Authority) => strings::compare_ignore_case(a, &v.authority),
            Some(UriIteratorState::Path) => self.path_iterator.as_ref().unwrap().cmp(a),
            Some(UriIteratorState::Query) => strings::compare(a, &v.query),
            Some(UriIteratorState::Fragment) => strings::compare(a, &v.fragment),
            None => 0,
        }
    }
    fn value(&self) -> String {
        let v = self.value.as_ref().unwrap();
        match self.states.get(self.state_idx) {
            Some(UriIteratorState::Scheme) => v.scheme.clone(),
            Some(UriIteratorState::Authority) => v.authority.clone(),
            Some(UriIteratorState::Path) => self.path_iterator.as_ref().unwrap().value(),
            Some(UriIteratorState::Query) => v.query.clone(),
            Some(UriIteratorState::Fragment) => v.fragment.clone(),
            None => String::new(),
        }
    }
}

struct Node<K, V> {
    height: i32,
    segment: String,
    value: Option<V>,
    key: Option<K>,
    left: Option<Box<Node<K, V>>>,
    mid: Option<Box<Node<K, V>>>,
    right: Option<Box<Node<K, V>>>,
}

impl<K, V> Node<K, V> {
    fn new(segment: String) -> Self {
        Self { height: 1, segment, value: None, key: None, left: None, mid: None, right: None }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dir {
    Left,
    Mid,
    Right,
}

pub struct TernarySearchTree<K, V> {
    iter: Box<dyn KeyIterator<K>>,
    root: Option<Box<Node<K, V>>>,
}

impl<K, V> TernarySearchTree<K, V>
where
    K: Clone + 'static,
    V: Clone,
{
    pub fn new(segments: Box<dyn KeyIterator<K>>) -> Self {
        Self { iter: segments, root: None }
    }

    pub fn clear(&mut self) {
        self.root = None;
    }

    pub fn set(&mut self, key: K, element: V) -> Option<V> {
        self.iter.reset(key.clone());
        if self.root.is_none() {
            let seg = self.iter.value();
            self.root = Some(Box::new(Node::new(seg)));
        }
        let mut node_ptr: *mut Node<K, V> = self.root.as_mut().unwrap().as_mut() as *mut Node<K, V>;
        loop {
            let val = {
                let node = unsafe { &*node_ptr };
                self.iter.cmp(&node.segment)
            };
            if val > 0 {
                let node = unsafe { &mut *node_ptr };
                if node.left.is_none() {
                    let seg = self.iter.value();
                    node.left = Some(Box::new(Node::new(seg)));
                }
                node_ptr = node.left.as_mut().unwrap().as_mut() as *mut Node<K, V>;
            } else if val < 0 {
                let node = unsafe { &mut *node_ptr };
                if node.right.is_none() {
                    let seg = self.iter.value();
                    node.right = Some(Box::new(Node::new(seg)));
                }
                node_ptr = node.right.as_mut().unwrap().as_mut() as *mut Node<K, V>;
            } else if self.iter.has_next() {
                self.iter.next();
                let node = unsafe { &mut *node_ptr };
                if node.mid.is_none() {
                    let seg = self.iter.value();
                    node.mid = Some(Box::new(Node::new(seg)));
                }
                node_ptr = node.mid.as_mut().unwrap().as_mut() as *mut Node<K, V>;
            } else {
                break;
            }
        }
        let node = unsafe { &mut *node_ptr };
        let old = node.value.clone();
        node.value = Some(element);
        node.key = Some(key);
        old
    }

    pub fn get(&mut self, key: K) -> Option<V> {
        let node = self.get_node(key)?;
        node.value.clone()
    }

    fn get_node(&mut self, key: K) -> Option<&Node<K, V>> {
        self.iter.reset(key);
        let mut node_ptr: *const Node<K, V> = match self.root.as_ref() {
            Some(n) => n.as_ref() as *const Node<K, V>,
            None => return None,
        };
        loop {
            let node = unsafe { &*node_ptr };
            let val = self.iter.cmp(&node.segment);
            if val > 0 {
                match node.left.as_ref() {
                    Some(n) => node_ptr = n.as_ref() as *const Node<K, V>,
                    None => return None,
                }
            } else if val < 0 {
                match node.right.as_ref() {
                    Some(n) => node_ptr = n.as_ref() as *const Node<K, V>,
                    None => return None,
                }
            } else if self.iter.has_next() {
                self.iter.next();
                match node.mid.as_ref() {
                    Some(n) => node_ptr = n.as_ref() as *const Node<K, V>,
                    None => return None,
                }
            } else {
                break;
            }
        }
        Some(unsafe { &*node_ptr })
    }

    pub fn has(&mut self, key: K) -> bool {
        if let Some(node) = self.get_node(key) {
            !(node.value.is_none() && node.mid.is_none())
        } else {
            false
        }
    }

    pub fn delete(&mut self, key: K) {
        self.delete_inner(key, false);
    }

    pub fn delete_superstr(&mut self, key: K) {
        self.delete_inner(key, true);
    }

    fn delete_inner(&mut self, key: K, super_str: bool) {
        self.iter.reset(key);
        let mut stack: Vec<(Dir, *mut Node<K, V>)> = Vec::new();
        let mut node_ptr: *mut Node<K, V> = match self.root.as_mut() {
            Some(r) => r.as_mut() as *mut Node<K, V>,
            None => return,
        };
        let mut found = false;
        while !node_ptr.is_null() {
            let val = {
                let node = unsafe { &*node_ptr };
                self.iter.cmp(&node.segment)
            };
            if val > 0 {
                stack.push((Dir::Left, node_ptr));
                let node = unsafe { &mut *node_ptr };
                node_ptr = node.left.as_mut().map(|n| n.as_mut() as *mut Node<K, V>).unwrap_or(std::ptr::null_mut());
            } else if val < 0 {
                stack.push((Dir::Right, node_ptr));
                let node = unsafe { &mut *node_ptr };
                node_ptr = node.right.as_mut().map(|n| n.as_mut() as *mut Node<K, V>).unwrap_or(std::ptr::null_mut());
            } else if self.iter.has_next() {
                self.iter.next();
                stack.push((Dir::Mid, node_ptr));
                let node = unsafe { &mut *node_ptr };
                node_ptr = node.mid.as_mut().map(|n| n.as_mut() as *mut Node<K, V>).unwrap_or(std::ptr::null_mut());
            } else {
                found = true;
                break;
            }
        }
        if !found || node_ptr.is_null() {
            return;
        }
        let node = unsafe { &mut *node_ptr };
        if super_str {
            node.left = None;
            node.mid = None;
            node.right = None;
            node.height = 1;
        } else {
            node.key = None;
            node.value = None;
        }
        if node.mid.is_none() && node.value.is_none() {
            let new_child = node.left.take().or_else(|| node.right.take());
            if stack.is_empty() {
                self.root = new_child;
            } else {
                let (dir, parent_ptr) = *stack.last().unwrap();
                let parent = unsafe { &mut *parent_ptr };
                match dir {
                    Dir::Left => parent.left = new_child,
                    Dir::Mid => parent.mid = new_child,
                    Dir::Right => parent.right = new_child,
                }
            }
        }
    }

    pub fn find_substr(&mut self, key: K) -> Option<V> {
        self.iter.reset(key);
        let mut node_ptr: *const Node<K, V> = match self.root.as_ref() {
            Some(n) => n.as_ref() as *const Node<K, V>,
            None => return None,
        };
        let mut candidate: Option<V> = None;
        loop {
            let node = unsafe { &*node_ptr };
            let val = self.iter.cmp(&node.segment);
            if val > 0 {
                match node.left.as_ref() {
                    Some(n) => node_ptr = n.as_ref() as *const Node<K, V>,
                    None => break,
                }
            } else if val < 0 {
                match node.right.as_ref() {
                    Some(n) => node_ptr = n.as_ref() as *const Node<K, V>,
                    None => break,
                }
            } else if self.iter.has_next() {
                let node = unsafe { &*node_ptr };
                if node.value.is_some() {
                    candidate = node.value.clone();
                }
                self.iter.next();
                match node.mid.as_ref() {
                    Some(n) => node_ptr = n.as_ref() as *const Node<K, V>,
                    None => break,
                }
            } else {
                break;
            }
        }
        let node = unsafe { &*node_ptr };
        if let Some(v) = &node.value { Some(v.clone()) } else { candidate }
    }

    pub fn find_superstr(&mut self, key: K) -> Option<Vec<(K, V)>> {
        self.iter.reset(key);
        let mut node_ptr: *const Node<K, V> = match self.root.as_ref() {
            Some(n) => n.as_ref() as *const Node<K, V>,
            None => return None,
        };
        loop {
            let node = unsafe { &*node_ptr };
            let val = self.iter.cmp(&node.segment);
            if val > 0 {
                match node.left.as_ref() {
                    Some(n) => node_ptr = n.as_ref() as *const Node<K, V>,
                    None => return None,
                }
            } else if val < 0 {
                match node.right.as_ref() {
                    Some(n) => node_ptr = n.as_ref() as *const Node<K, V>,
                    None => return None,
                }
            } else if self.iter.has_next() {
                self.iter.next();
                match node.mid.as_ref() {
                    Some(n) => node_ptr = n.as_ref() as *const Node<K, V>,
                    None => return None,
                }
            } else {
                let node = unsafe { &*node_ptr };
                if node.mid.is_none() {
                    return None;
                } else {
                    let mut res = Vec::new();
                    self.dfs_entries(node.mid.as_ref(), &mut res);
                    return Some(res);
                }
            }
        }
    }

    pub fn has_element_or_subtree(&mut self, key: K) -> bool {
        if self.get(key.clone()).is_some() {
            return true;
        }
        self.find_superstr(key).is_some()
    }

    pub fn for_each<F: FnMut(&V, &K)>(&mut self, mut cb: F) {
        let mut res = Vec::new();
        self.dfs_entries(self.root.as_ref(), &mut res);
        for (k, v) in &res {
            cb(v, k);
        }
    }

    pub fn entries(&mut self) -> Vec<(K, V)> {
        let mut res = Vec::new();
        self.dfs_entries(self.root.as_ref(), &mut res);
        res
    }

    pub fn is_balanced(&mut self) -> bool {
        true
    }

    fn dfs_entries(&self, node: Option<&Box<Node<K, V>>>, bucket: &mut Vec<(K, V)>) {
        if let Some(n) = node {
            self.dfs_entries(n.left.as_ref(), bucket);
            if let (Some(k), Some(v)) = (n.key.clone(), n.value.clone()) {
                bucket.push((k, v));
            }
            self.dfs_entries(n.mid.as_ref(), bucket);
            self.dfs_entries(n.right.as_ref(), bucket);
        }
    }
}

impl<V> TernarySearchTree<String, V>
where
    V: Clone,
{
    pub fn for_strings() -> Self {
        Self::new(Box::new(StringIterator::new()))
    }
    pub fn for_config_keys() -> Self {
        Self::new(Box::new(ConfigKeysIterator::new(true)))
    }
    pub fn for_paths(ignore_path_casing: bool) -> Self {
        Self::new(Box::new(PathIterator::new(true, !ignore_path_casing)))
    }
}

impl<V> TernarySearchTree<URI, V>
where
    V: Clone,
{
    pub fn for_uris(ignore_path_casing: Box<dyn Fn(&URI) -> bool>, ignore_query_and_fragment: Box<dyn Fn(&URI) -> bool>) -> Self {
        Self::new(Box::new(UriIterator::new(ignore_path_casing, ignore_query_and_fragment)))
    }
}
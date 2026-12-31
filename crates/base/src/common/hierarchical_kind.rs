// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/hierarchicalKind.ts.

use std::fmt;

/// Dot separated kind, such as `a.b.c`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HierarchicalKind {
    pub value: String,
}

impl HierarchicalKind {
    /// Separator between kind parts.
    pub const SEP: char = '.';

    /// Creates a kind from a value.
    pub fn new(value: impl Into<String>) -> Self {
        Self {
            value: value.into(),
        }
    }

    /// Special kind that matches nothing.
    pub fn none() -> Self {
        Self::new("@@none@@")
    }

    /// Empty kind, which contains every other kind.
    pub fn empty() -> Self {
        Self::new("")
    }

    /// Returns true when both kinds have the same value.
    pub fn equals(&self, other: &HierarchicalKind) -> bool {
        self.value == other.value
    }

    /// Returns true when this kind equals `other`, is empty, or is a parent of `other`.
    pub fn contains(&self, other: &HierarchicalKind) -> bool {
        self.equals(other)
            || self.value.is_empty()
            || other
                .value
                .starts_with(&format!("{}{}", self.value, Self::SEP))
    }

    /// Returns true when one kind contains the other.
    pub fn intersects(&self, other: &HierarchicalKind) -> bool {
        self.contains(other) || other.contains(self)
    }

    /// Appends parts separated by [`Self::SEP`].
    pub fn append(&self, parts: &[&str]) -> HierarchicalKind {
        if self.value.is_empty() {
            HierarchicalKind::new(parts.join("."))
        } else {
            let mut values = Vec::with_capacity(parts.len() + 1);
            values.push(self.value.as_str());
            values.extend_from_slice(parts);
            HierarchicalKind::new(values.join("."))
        }
    }
}

impl fmt::Display for HierarchicalKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equality_contains_and_intersects() {
        let root = HierarchicalKind::new("a");
        let child = HierarchicalKind::new("a.b");
        let grandchild = HierarchicalKind::new("a.b.c");
        let other = HierarchicalKind::new("ab");

        assert!(root.equals(&HierarchicalKind::new("a")));
        assert!(!root.equals(&child));
        assert!(root.contains(&child));
        assert!(root.contains(&grandchild));
        assert!(root.contains(&root));
        assert!(!root.contains(&other));
        assert!(!child.contains(&root));
        assert!(root.intersects(&grandchild));
        assert!(grandchild.intersects(&root));
        assert!(!root.intersects(&other));

        let empty = HierarchicalKind::empty();
        assert!(empty.contains(&root));
        assert!(empty.contains(&empty));
        assert!(root.contains(&empty) == false);
        assert!(empty.equals(&HierarchicalKind::new("")));

        let none = HierarchicalKind::none();
        assert!(!none.contains(&root));
        assert!(!root.contains(&none));
        assert!(none.contains(&none));
        assert_eq!(HierarchicalKind::SEP, '.');
        assert_eq!(root.to_string(), "a");
    }

    #[test]
    fn append_adds_dot_separated_parts() {
        let root = HierarchicalKind::new("a");
        assert_eq!(root.append(&["b", "c"]).value, "a.b.c");
        assert_eq!(root.append(&[]).value, "a");
        assert_eq!(
            HierarchicalKind::empty().append(&["x", "y"]).value,
            "x.y"
        );
        assert_eq!(HierarchicalKind::empty().append(&[]).value, "");
        assert!(root.contains(&root.append(&["b"])));
    }
}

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HierarchicalKind {
    pub value: String,
}

impl HierarchicalKind {
    pub const SEP: &'static str = ".";

    pub fn none() -> Self {
        Self { value: "@@none@@".to_string() }
    }

    pub fn empty() -> Self {
        Self { value: String::new() }
    }

    pub fn new(value: &str) -> Self {
        Self { value: value.to_string() }
    }

    pub fn equals(&self, other: &HierarchicalKind) -> bool {
        self.value == other.value
    }

    pub fn contains(&self, other: &HierarchicalKind) -> bool {
        self.equals(other) || self.value.is_empty() || other.value.starts_with(&format!("{}{}", self.value, Self::SEP))
    }

    pub fn intersects(&self, other: &HierarchicalKind) -> bool {
        self.contains(other) || other.contains(self)
    }

    pub fn append(&self, parts: &[&str]) -> Self {
        let mut all: Vec<String> = Vec::new();
        if !self.value.is_empty() {
            all.push(self.value.clone());
        }
        for p in parts {
            all.push(p.to_string());
        }
        Self { value: all.join(Self::SEP) }
    }
}
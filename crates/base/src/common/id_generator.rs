// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/idGenerator.ts.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

/// Generates identifiers with a prefix and an increasing number, for example `id#1`.
pub struct IdGenerator {
    prefix: String,
    last_id: AtomicUsize,
}

impl IdGenerator {
    /// Creates a generator with the given prefix.
    pub fn new(prefix: &str) -> Self {
        Self {
            prefix: prefix.to_string(),
            last_id: AtomicUsize::new(0),
        }
    }

    /// Returns the next identifier. The first call returns the prefix followed by `1`.
    pub fn next_id(&self) -> String {
        let id = self.last_id.fetch_add(1, Ordering::SeqCst) + 1;
        format!("{}{}", self.prefix, id)
    }
}

/// The shared generator with the prefix `id#`.
pub fn default_generator() -> &'static IdGenerator {
    static DEFAULT_GENERATOR: OnceLock<IdGenerator> = OnceLock::new();
    DEFAULT_GENERATOR.get_or_init(|| IdGenerator::new("id#"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generator_increments_ids() {
        let generator = IdGenerator::new("test#");
        assert_eq!(generator.next_id(), "test#1");
        assert_eq!(generator.next_id(), "test#2");
        assert_eq!(generator.next_id(), "test#3");
    }

    #[test]
    fn default_generator_uses_id_prefix() {
        let first = default_generator().next_id();
        let second = default_generator().next_id();
        assert!(first.starts_with("id#"));
        assert!(second.starts_with("id#"));
        assert_ne!(first, second);
    }
}

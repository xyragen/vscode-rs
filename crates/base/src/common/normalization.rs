// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/normalization.ts.
//!
//! Rust has no built-in Unicode normalization, so NFC/NFD are identity here and
//! `try_normalize_to_base` only lower-cases.

use crate::common::map::LRUCache;

pub fn normalize_nfc(str: &str) -> String {
    normalize(str, true)
}

pub fn normalize_nfd(str: &str) -> String {
    normalize(str, false)
}

fn normalize(str: &str, _nfc: bool) -> String {
    if str.is_empty() {
        return str.to_string();
    }
    str.to_string()
}

pub fn try_normalize_to_base(str: &str) -> String {
    // Approximation: lowercase only.
    str.to_lowercase()
}
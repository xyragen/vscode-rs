// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/codicons.ts.
//!
//! Only the Codicon entries referenced by `themables.rs` are ported. The full Codicon library
//! is generated in the TypeScript source and is not available here yet.

use crate::common::themables::ThemeIcon;

pub struct Codicon;

impl Codicon {
    pub fn error() -> ThemeIcon {
        ThemeIcon {
            id: "error".to_string(),
            color: None,
        }
    }

    pub fn file() -> ThemeIcon {
        ThemeIcon {
            id: "file".to_string(),
            color: None,
        }
    }

    pub fn folder() -> ThemeIcon {
        ThemeIcon {
            id: "folder".to_string(),
            color: None,
        }
    }
}
// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/process.ts.
//!
//! Rust programs always run natively, so the web fallbacks of the TypeScript module are not
//! used. The environment is returned as a map snapshot.

use std::collections::HashMap;

use crate::common::platform;

/// Returns the current working directory. The `VSCODE_CWD` environment variable takes
/// precedence when it is not empty. The fallback is `/` when the directory cannot be read.
pub fn cwd() -> String {
    if let Ok(value) = std::env::var("VSCODE_CWD") {
        if !value.is_empty() {
            return value;
        }
    }
    std::env::current_dir()
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "/".to_string())
}

/// Returns a copy of the process environment.
pub fn env() -> HashMap<String, String> {
    std::env::vars().collect()
}

/// Returns the Node.js style platform name: `win32`, `darwin` or `linux`.
pub fn platform_name() -> &'static str {
    if platform::is_windows() {
        "win32"
    } else if platform::is_macintosh() {
        "darwin"
    } else {
        "linux"
    }
}

/// Returns the architecture in Node.js naming style, for example `x64` or `arm64`.
pub fn arch() -> Option<&'static str> {
    Some(match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        "x86" => "ia32",
        "arm" => "arm",
        other => other,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_process_information() {
        assert!(!cwd().is_empty());
        assert!(env().contains_key("PATH") || cfg!(windows));
        assert!(matches!(platform_name(), "win32" | "darwin" | "linux"));
        assert!(arch().is_some());
    }
}

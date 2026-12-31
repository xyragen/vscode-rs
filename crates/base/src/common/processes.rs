// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/processes.ts.
//!
//! The TypeScript interfaces for command options, executables and process lists are type
//! declarations only. The environment helper functions are ported over
//! `HashMap<String, String>`. Empty environment values are treated as unset where the
//! TypeScript code uses a truthiness check.

use std::collections::{HashMap, HashSet};

/// Restores environment variables that the Snap desktop launcher saved with the
/// `_VSCODE_SNAP_ORIG` suffix.
pub fn restore_snap_exported_variables(env: &mut HashMap<String, String>) {
    const SUFFIX: &str = "_VSCODE_SNAP_ORIG";
    let keys: Vec<String> = env.keys().cloned().collect();
    for key in keys {
        if let Some(original_key) = key.strip_suffix(SUFFIX) {
            let value = env.get(&key).cloned();
            match value {
                Some(value) if !value.is_empty() => {
                    env.insert(original_key.to_string(), value);
                }
                _ => {
                    env.remove(original_key);
                }
            }
            env.remove(&key);
        }
    }
}

fn matches_removal_rule(key: &str) -> bool {
    if key.starts_with("ELECTRON_") && key.len() > "ELECTRON_".len() {
        return true;
    }
    if let Some(rest) = key.strip_prefix("VSCODE_") {
        if !rest.is_empty() {
            const PRESERVED_PREFIXES: [&str; 5] = [
                "PORTABLE",
                "SHELL_LOGIN",
                "ENV_REPLACE",
                "ENV_APPEND",
                "ENV_PREPEND",
            ];
            if !PRESERVED_PREFIXES
                .iter()
                .any(|preserved| rest.starts_with(preserved))
            {
                return true;
            }
        }
    }
    if key == "SNAP" || key.starts_with("SNAP_") {
        return true;
    }
    key.starts_with("GDK_PIXBUF_") && key.len() > "GDK_PIXBUF_".len()
}

/// Removes Electron, VS Code, Snap and GDK pixbuf environment values. Names listed in
/// `preserve` stay. The Snap original values are restored afterwards.
pub fn sanitize_process_environment(env: &mut HashMap<String, String>, preserve: &[&str]) {
    let preserved: HashSet<&str> = preserve.iter().copied().collect();
    let keys: Vec<String> = env.keys().cloned().collect();
    for key in keys {
        if preserved.contains(key.as_str()) || key.ends_with("_VSCODE_SNAP_ORIG") {
            continue;
        }
        if matches_removal_rule(&key) {
            env.remove(&key);
        }
    }

    restore_snap_exported_variables(env);
}

/// Removes environment variables that are dangerous for forked processes.
pub fn remove_dangerous_env_variables(env: Option<&mut HashMap<String, String>>) {
    let Some(env) = env else {
        return;
    };
    const DANGEROUS: [&str; 5] = [
        "DEBUG",
        "NODE_OPTIONS",
        "VSCODE_NODE_OPTIONS",
        "LD_PRELOAD",
        "DYLD_INSERT_LIBRARIES",
    ];
    let keys: Vec<String> = env.keys().cloned().collect();
    for key in keys {
        let upper = key.to_uppercase();
        if DANGEROUS.contains(&upper.as_str()) {
            env.remove(&key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(entries: &[(&str, &str)]) -> HashMap<String, String> {
        entries
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect()
    }

    #[test]
    fn sanitizes_and_restores_snap_variables() {
        let mut environment = env(&[
            ("ELECTRON_RUN_AS_NODE", "1"),
            ("VSCODE_PORTABLE", "portable"),
            ("VSCODE_FOO", "bar"),
            ("VSCODE_", "empty-name"),
            ("SNAP", "snap"),
            ("SNAP_USER_DATA", "data"),
            ("GDK_PIXBUF_MODULE_FILE", "file"),
            ("KEEP_ME", "yes"),
            ("TEST_VAR_VSCODE_SNAP_ORIG", "original"),
            ("EMPTY_VAR_VSCODE_SNAP_ORIG", ""),
            ("EMPTY_VAR", "old"),
            ("PRESERVED_ELECTRON_X", "keep"),
        ]);
        sanitize_process_environment(&mut environment, &["PRESERVED_ELECTRON_X"]);

        assert!(!environment.contains_key("ELECTRON_RUN_AS_NODE"));
        assert_eq!(
            environment.get("PRESERVED_ELECTRON_X").map(String::as_str),
            Some("keep")
        );
        assert_eq!(environment.get("VSCODE_PORTABLE").map(String::as_str), Some("portable"));
        assert!(!environment.contains_key("VSCODE_FOO"));
        assert_eq!(environment.get("VSCODE_").map(String::as_str), Some("empty-name"));
        assert!(!environment.contains_key("SNAP"));
        assert!(!environment.contains_key("SNAP_USER_DATA"));
        assert!(!environment.contains_key("GDK_PIXBUF_MODULE_FILE"));
        assert_eq!(environment.get("KEEP_ME").map(String::as_str), Some("yes"));
        assert_eq!(environment.get("TEST_VAR").map(String::as_str), Some("original"));
        assert!(!environment.contains_key("TEST_VAR_VSCODE_SNAP_ORIG"));
        assert!(!environment.contains_key("EMPTY_VAR"));
        assert!(!environment.contains_key("EMPTY_VAR_VSCODE_SNAP_ORIG"));
    }

    #[test]
    fn preserves_named_variables() {
        let mut environment = env(&[("ELECTRON_X", "1"), ("VSCODE_FOO", "bar")]);
        sanitize_process_environment(&mut environment, &["VSCODE_FOO"]);
        assert!(!environment.contains_key("ELECTRON_X"));
        assert_eq!(environment.get("VSCODE_FOO").map(String::as_str), Some("bar"));
    }

    #[test]
    fn removes_dangerous_variables_case_insensitively() {
        let mut environment = env(&[
            ("DEBUG", "*"),
            ("node_options", "x"),
            ("LD_PRELOAD", "lib"),
            ("DYLD_INSERT_LIBRARIES", "lib"),
            ("VSCODE_NODE_OPTIONS", "x"),
            ("SAFE", "yes"),
        ]);
        remove_dangerous_env_variables(Some(&mut environment));
        let keys: Vec<&str> = environment.keys().map(String::as_str).collect();
        assert_eq!(keys, vec!["SAFE"]);
        remove_dangerous_env_variables(None);
    }
}

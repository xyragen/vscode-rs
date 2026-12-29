// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/platform.ts.
//!
//! Runtime environment detection for a native Rust binary. Browser and Electron specific fields
//! are kept for API parity and report the desktop binary values. The NLS configuration is read
//! from the `VSCODE_NLS_CONFIG` environment variable like the TypeScript code.

use std::env;
use std::sync::OnceLock;

/// Default UI language.
pub const LANGUAGE_DEFAULT: &str = "en";

/// Platform of the runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Web,
    Mac,
    Linux,
    Windows,
}

/// Returns the display name of the platform.
pub fn platform_to_string(platform: Platform) -> &'static str {
    match platform {
        Platform::Web => "Web",
        Platform::Mac => "Mac",
        Platform::Linux => "Linux",
        Platform::Windows => "Windows",
    }
}

/// Operating system family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperatingSystem {
    Windows = 1,
    Macintosh = 2,
    Linux = 3,
}

struct NlsConfig {
    user_locale: String,
    os_locale: String,
    regional_locale: Option<String>,
    resolved_language: Option<String>,
    translations_config_file: Option<String>,
}

struct PlatformState {
    is_windows: bool,
    is_macintosh: bool,
    is_linux: bool,
    is_linux_snap: bool,
    is_chromeos: bool,
    is_native: bool,
    is_electron: bool,
    is_web: bool,
    is_ios: bool,
    is_ci: bool,
    is_mobile: bool,
    locale: String,
    language: String,
    platform_locale: String,
    regional_locale: String,
    translations_config_file: Option<String>,
    platform: Platform,
}

fn extract_json_string(json: &str, key: &str) -> Option<String> {
    let pattern = format!("\"{}\"", key);
    let key_index = json.find(&pattern)?;
    let bytes = json.as_bytes();
    let mut index = key_index + pattern.len();

    while index < bytes.len() && bytes[index].is_ascii_whitespace() {
        index += 1;
    }
    if bytes.get(index) != Some(&b':') {
        return None;
    }
    index += 1;
    while index < bytes.len() && bytes[index].is_ascii_whitespace() {
        index += 1;
    }
    if bytes.get(index) != Some(&b'"') {
        return None;
    }
    index += 1;

    let mut result = String::new();
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'"' {
            return Some(result);
        }
        if byte == b'\\' {
            index += 1;
            let escaped = *bytes.get(index)?;
            match escaped {
                b'"' => result.push('"'),
                b'\\' => result.push('\\'),
                b'/' => result.push('/'),
                b'n' => result.push('\n'),
                b'r' => result.push('\r'),
                b't' => result.push('\t'),
                b'b' => result.push('\u{0008}'),
                b'f' => result.push('\u{000C}'),
                b'u' => {
                    let hex = json.get(index + 1..index + 5)?;
                    let code = u32::from_str_radix(hex, 16).ok()?;
                    if let Some(character) = char::from_u32(code) {
                        result.push(character);
                    } else {
                        result.push('\u{FFFD}');
                    }
                    index += 4;
                }
                _ => result.push(escaped as char),
            }
        } else {
            let character = json[index..].chars().next()?;
            result.push(character);
            index += character.len_utf8();
            continue;
        }
        index += 1;
    }
    None
}

fn parse_nls_config() -> Option<NlsConfig> {
    let raw = env::var("VSCODE_NLS_CONFIG").ok()?;
    let user_locale = extract_json_string(&raw, "userLocale")?;
    let os_locale = extract_json_string(&raw, "osLocale")?;
    let regional_locale = extract_json_string(&raw, "regionalLocale");
    let resolved_language = extract_json_string(&raw, "resolvedLanguage");
    let translations_config_file = extract_json_string(&raw, "translationsConfigFile");
    Some(NlsConfig {
        user_locale,
        os_locale,
        regional_locale,
        resolved_language,
        translations_config_file,
    })
}

fn env_flag(name: &str) -> bool {
    env::var(name).map(|value| !value.is_empty()).unwrap_or(false)
}

fn state() -> &'static PlatformState {
    static STATE: OnceLock<PlatformState> = OnceLock::new();
    STATE.get_or_init(|| {
        let is_windows = cfg!(target_os = "windows");
        let is_macintosh = cfg!(target_os = "macos");
        let is_linux = cfg!(target_os = "linux");
        let is_linux_snap = is_linux && env_flag("SNAP") && env_flag("SNAP_REVISION");
        let is_ci =
            env_flag("CI") || env_flag("BUILD_ARTIFACTSTAGINGDIRECTORY") || env_flag("GITHUB_WORKSPACE");

        let mut locale = LANGUAGE_DEFAULT.to_string();
        let mut language = LANGUAGE_DEFAULT.to_string();
        let mut platform_locale = LANGUAGE_DEFAULT.to_string();
        let mut regional_locale = LANGUAGE_DEFAULT.to_string();
        let mut translations_config_file = None;

        if let Some(config) = parse_nls_config() {
            locale = config.user_locale;
            platform_locale = config.os_locale.clone();
            regional_locale = config.regional_locale.unwrap_or(config.os_locale);
            language = config.resolved_language.unwrap_or_else(|| LANGUAGE_DEFAULT.to_string());
            translations_config_file = config.translations_config_file;
        }

        let platform = if is_macintosh {
            Platform::Mac
        } else if is_windows {
            Platform::Windows
        } else if is_linux {
            Platform::Linux
        } else {
            Platform::Web
        };

        PlatformState {
            is_windows,
            is_macintosh,
            is_linux,
            is_linux_snap,
            is_chromeos: false,
            is_native: true,
            is_electron: false,
            is_web: false,
            is_ios: false,
            is_ci,
            is_mobile: false,
            locale,
            language,
            platform_locale,
            regional_locale,
            translations_config_file,
            platform,
        }
    })
}

/// Returns true on Windows.
pub fn is_windows() -> bool {
    state().is_windows
}

/// Returns true on macOS.
pub fn is_macintosh() -> bool {
    state().is_macintosh
}

/// Returns true on Linux.
pub fn is_linux() -> bool {
    state().is_linux
}

/// Returns true when running inside a Linux snap.
pub fn is_linux_snap() -> bool {
    state().is_linux_snap
}

/// Returns true on ChromeOS. Always false for the native binary.
pub fn is_chromeos() -> bool {
    state().is_chromeos
}

/// Returns true for a native desktop binary.
pub fn is_native() -> bool {
    state().is_native
}

/// Returns true when running inside Electron. Always false for the native binary.
pub fn is_electron() -> bool {
    state().is_electron
}

/// Returns true when running in a browser. Always false for the native binary.
pub fn is_web() -> bool {
    state().is_web
}

/// Returns true on iOS. Always false for the native binary.
pub fn is_ios() -> bool {
    state().is_ios
}

/// Returns true on a mobile device. Always false for the native binary.
pub fn is_mobile() -> bool {
    state().is_mobile
}

/// Returns true when running in a CI environment.
pub fn is_ci() -> bool {
    state().is_ci
}

/// Returns the platform of the runtime.
pub fn platform() -> Platform {
    state().platform
}

/// Returns the operating system family.
pub fn os() -> OperatingSystem {
    if is_macintosh() || is_ios() {
        OperatingSystem::Macintosh
    } else if is_windows() {
        OperatingSystem::Windows
    } else {
        OperatingSystem::Linux
    }
}

/// Returns the UI language in lower case, for example `en` or `zh-tw`.
pub fn language() -> String {
    state().language.clone()
}

/// Language helpers, same as the `Language` namespace in TypeScript.
pub struct Language;

impl Language {
    /// Returns the UI language.
    pub fn value() -> String {
        language()
    }

    /// Returns true for the default English variants `en` and `en-*`.
    pub fn is_default_variant() -> bool {
        is_default_language_variant(&language())
    }

    /// Returns true when the language is exactly `en`.
    pub fn is_default() -> bool {
        language() == LANGUAGE_DEFAULT
    }
}

fn is_default_language_variant(language: &str) -> bool {
    if language.len() == 2 {
        language == LANGUAGE_DEFAULT
    } else if language.len() >= 3 {
        language.starts_with("en-")
    } else {
        false
    }
}

/// Returns the OS locale or the locale specified by `--locale` or `argv.json`.
pub fn locale() -> String {
    state().locale.clone()
}

/// Returns the preferred OS or browser locale in lower case.
pub fn platform_locale() -> String {
    state().platform_locale.clone()
}

/// Returns the locale used for regional formatting.
pub fn regional_locale() -> String {
    state().regional_locale.clone()
}

/// Returns the translations config file from the language pack, if set.
pub fn translations_config_file() -> Option<String> {
    state().translations_config_file.clone()
}

/// Returns true when the target uses little endian byte order.
pub fn is_little_endian() -> bool {
    cfg!(target_endian = "little")
}

/// Returns true on Chrome. Always false for the native binary.
pub fn is_chrome() -> bool {
    false
}

/// Returns true on Firefox. Always false for the native binary.
pub fn is_firefox() -> bool {
    false
}

/// Returns true on Safari. Always false for the native binary.
pub fn is_safari() -> bool {
    false
}

/// Returns true on Edge. Always false for the native binary.
pub fn is_edge() -> bool {
    false
}

/// Returns true on Android. Always false for the native binary.
pub fn is_android() -> bool {
    false
}

/// Returns true when the user agent mentions Electron. Always false for the native binary.
pub fn has_electron_user_agent() -> bool {
    false
}

fn parse_float_prefix(value: &str) -> Option<f64> {
    let trimmed = value.trim_start();
    let mut end = 0;
    let mut seen_dot = false;
    let mut seen_digit = false;

    for (index, character) in trimmed.char_indices() {
        if character.is_ascii_digit() {
            seen_digit = true;
            end = index + character.len_utf8();
        } else if character == '.' && !seen_dot {
            seen_dot = true;
            end = index + 1;
        } else {
            break;
        }
    }

    if !seen_digit {
        return None;
    }
    trimmed.get(..end)?.parse::<f64>().ok()
}

/// Returns true for macOS version 25 (Tahoe) or newer.
pub fn is_tahoe_or_newer(os_version: &str) -> bool {
    parse_float_prefix(os_version).map(|version| version >= 25.0).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_names_and_values() {
        assert_eq!(platform_to_string(Platform::Web), "Web");
        assert_eq!(platform_to_string(Platform::Mac), "Mac");
        assert_eq!(platform_to_string(Platform::Linux), "Linux");
        assert_eq!(platform_to_string(Platform::Windows), "Windows");
        assert_eq!(OperatingSystem::Windows as i32, 1);
        assert_eq!(OperatingSystem::Macintosh as i32, 2);
        assert_eq!(OperatingSystem::Linux as i32, 3);
    }

    #[test]
    fn current_platform_matches_compile_target() {
        assert_eq!(is_windows(), cfg!(target_os = "windows"));
        assert_eq!(is_macintosh(), cfg!(target_os = "macos"));
        assert_eq!(is_linux(), cfg!(target_os = "linux"));
        assert!(is_native());
        assert!(!is_web());
        assert!(!is_electron());
        assert_eq!(is_little_endian(), cfg!(target_endian = "little"));
    }

    #[test]
    fn language_variants() {
        assert_eq!(LANGUAGE_DEFAULT, "en");
        assert!(is_default_language_variant("en"));
        assert!(is_default_language_variant("en-us"));
        assert!(!is_default_language_variant("de"));
        assert!(!is_default_language_variant("english"));
        assert!(!is_default_language_variant("e"));
        assert_eq!(Language::value(), language());
        assert_eq!(Language::is_default(), language() == "en");
    }

    #[test]
    fn json_string_extraction() {
        let json = r#"{"userLocale":"de","osLocale":"de-de","regionalLocale":"de-AT","nested":{"x":"y"},"escaped":"a\"b"}"#;
        assert_eq!(extract_json_string(json, "userLocale"), Some("de".to_string()));
        assert_eq!(extract_json_string(json, "osLocale"), Some("de-de".to_string()));
        assert_eq!(extract_json_string(json, "regionalLocale"), Some("de-AT".to_string()));
        assert_eq!(extract_json_string(json, "missing"), None);
        assert_eq!(extract_json_string(json, "escaped"), Some("a\"b".to_string()));
        assert_eq!(extract_json_string("{\"a\": 1}", "a"), None);
    }

    #[test]
    fn tahoe_version_check() {
        assert!(is_tahoe_or_newer("25.0"));
        assert!(is_tahoe_or_newer("26.1.2"));
        assert!(!is_tahoe_or_newer("24.9"));
        assert!(!is_tahoe_or_newer("unknown"));
        assert!(is_tahoe_or_newer("25"));
    }

    #[test]
    fn parse_float_prefix_values() {
        assert_eq!(parse_float_prefix("25.5abc"), Some(25.5));
        assert_eq!(parse_float_prefix("abc"), None);
        assert_eq!(parse_float_prefix(".5"), Some(0.5));
    }
}

// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/extpath.ts.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::common::char_code;
use crate::common::path;
use crate::common::platform;
use crate::common::strings::{equals_ignore_case, rtrim, starts_with_ignore_case};

/// Returns true for `/` and `\`.
pub fn is_path_separator(code: u32) -> bool {
    code == char_code::SLASH || code == char_code::BACKSLASH
}

/// Replaces backward slashes with forward slashes.
pub fn to_slashes(os_path: &str) -> String {
    os_path
        .chars()
        .map(|character| if character == '\\' { '/' } else { character })
        .collect()
}

/// Turns a Windows path into a POSIX path: replaces backward slashes and prefixes a slash to a
/// drive letter path.
pub fn to_posix_path(os_path: &str) -> String {
    let mut result = os_path.to_string();
    if !result.contains('/') {
        result = to_slashes(&result);
    }
    let bytes = result.as_bytes();
    if bytes.len() >= 2 && is_windows_drive_letter(bytes[0] as u32) && bytes[1] == b':' {
        if bytes.len() == 2 || bytes[2] == b'/' {
            result = format!("/{}", result);
        }
    }
    result
}

fn replace_slashes(value: &str, sep: &str) -> String {
    let mut result = String::new();
    for character in value.chars() {
        if character == '\\' || character == '/' {
            result.push_str(sep);
        } else {
            result.push(character);
        }
    }
    result
}

/// Returns the root of the path, for example `c:\` for `c:\files`, `files:///` for
/// `files:///files/path` or `\\server\shares\` for `\\server\shares\path`.
pub fn get_root(path: &str, sep: &str) -> String {
    if path.is_empty() {
        return String::new();
    }

    let chars: Vec<char> = path.chars().collect();
    let len = chars.len();
    let code_at = |index: usize| -> u32 {
        chars.get(index).map(|character| *character as u32).unwrap_or(u32::MAX)
    };
    let first_letter = code_at(0);
    if is_path_separator(first_letter) {
        if is_path_separator(code_at(1)) && !is_path_separator(code_at(2)) {
            let mut pos = 3usize;
            let start = pos;
            while pos < len {
                if is_path_separator(code_at(pos)) {
                    break;
                }
                pos += 1;
            }
            if start != pos && !is_path_separator(code_at(pos + 1)) {
                pos += 1;
                while pos < len {
                    if is_path_separator(code_at(pos)) {
                        let slice: String = chars[..pos + 1].iter().collect();
                        return replace_slashes(&slice, sep);
                    }
                    pos += 1;
                }
            }
        }
        return sep.to_string();
    } else if is_windows_drive_letter(first_letter) && code_at(1) == char_code::COLON {
        let prefix: String = chars[..2].iter().collect();
        if is_path_separator(code_at(2)) {
            return format!("{}{}", prefix, sep);
        }
        return prefix;
    }

    if let Some(byte_pos) = path.find("://") {
        let mut pos = path[..byte_pos].chars().count() + 3;
        while pos < len {
            if is_path_separator(code_at(pos)) {
                return chars[..=pos].iter().collect();
            }
            pos += 1;
        }
    }

    String::new()
}

/// Returns true when the path looks like a UNC path `\\hostname\sharename`. Always false on
/// non Windows platforms.
pub fn is_unc(path: &str) -> bool {
    if !platform::is_windows() {
        return false;
    }
    let chars: Vec<char> = path.chars().collect();
    if chars.len() < 5 {
        return false;
    }
    if chars[0] != '\\' || chars[1] != '\\' {
        return false;
    }
    let mut pos = 2usize;
    let start = pos;
    while pos < chars.len() {
        if chars[pos] == '\\' {
            break;
        }
        pos += 1;
    }
    if start == pos {
        return false;
    }
    match chars.get(pos + 1) {
        None => false,
        Some(character) if *character == '\\' => false,
        Some(_) => true,
    }
}

fn is_windows_forbidden_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let base = lower.split('.').next().unwrap_or("");
    if matches!(base, "con" | "prn" | "aux" | "clock$" | "nul") {
        return true;
    }
    let bytes = base.as_bytes();
    (base.starts_with("lpt") || base.starts_with("com"))
        && bytes.len() == 4
        && bytes[3].is_ascii_digit()
}

/// Returns true when the name is a valid file or directory name for the given operating system.
pub fn is_valid_basename(name: &str, is_windows_os: bool) -> bool {
    if name.is_empty() || name.trim().is_empty() {
        return false;
    }

    if is_windows_os {
        if name
            .chars()
            .any(|character| "\\/:*?\"<>|".contains(character))
        {
            return false;
        }
        if is_windows_forbidden_name(name) {
            return false;
        }
    } else if name.contains('/') {
        return false;
    }

    if name == "." || name == ".." {
        return false;
    }

    if is_windows_os && name.ends_with('.') {
        return false;
    }

    if is_windows_os && name.len() != name.trim().len() {
        return false;
    }

    if name.chars().count() > 255 {
        return false;
    }

    true
}

/// Compares two paths, optionally ignoring case.
pub fn is_equal(path_a: &str, path_b: &str, ignore_case: bool) -> bool {
    let identity_equals = path_a == path_b;
    if !ignore_case || identity_equals {
        return identity_equals;
    }
    if path_a.is_empty() || path_b.is_empty() {
        return false;
    }
    equals_ignore_case(path_a, path_b)
}

/// Returns true when `parent_candidate` is equal to or a parent of `base`.
pub fn is_equal_or_parent(
    base: &str,
    parent_candidate: &str,
    ignore_case: bool,
    force_posix_semantics: bool,
) -> bool {
    let separator = if force_posix_semantics {
        "/".to_string()
    } else {
        path::sep().to_string()
    };

    if base == parent_candidate {
        return true;
    }
    if base.is_empty() || parent_candidate.is_empty() {
        return false;
    }

    let mut base = base.to_string();
    let mut parent_candidate = parent_candidate.to_string();
    if base.contains("..") || parent_candidate.contains("..") {
        if force_posix_semantics {
            base = path::posix::normalize(&base);
            parent_candidate = path::posix::normalize(&parent_candidate);
        } else {
            base = path::normalize(&base);
            parent_candidate = path::normalize(&parent_candidate);
        }
    }

    if parent_candidate.len() > base.len() {
        return false;
    }

    if ignore_case {
        if !starts_with_ignore_case(&base, &parent_candidate) {
            return false;
        }
        if parent_candidate.len() == base.len() {
            return true;
        }
        let mut sep_offset = parent_candidate.len();
        if parent_candidate.ends_with(&separator) {
            sep_offset -= separator.len();
        }
        return base
            .get(sep_offset..)
            .map(|rest| rest.starts_with(&separator))
            .unwrap_or(false);
    }

    if !parent_candidate.ends_with(&separator) {
        parent_candidate.push_str(&separator);
    }

    base.starts_with(&parent_candidate)
}

/// Returns true for the ASCII letters `A` to `Z` and `a` to `z`.
pub fn is_windows_drive_letter(char0: u32) -> bool {
    (char_code::A..=char_code::Z).contains(&char0) || (char_code::a..=char_code::z).contains(&char0)
}

/// Makes a path absolute, normalized and without a trailing separator.
pub fn sanitize_file_path(candidate: &str, cwd: &str) -> String {
    let mut candidate = candidate.to_string();
    if platform::is_windows() && candidate.ends_with(':') {
        candidate.push(path::sep());
    }
    if !path::is_absolute(&candidate) {
        candidate = path::join([cwd, candidate.as_str()]);
    }
    let candidate = path::normalize(&candidate);
    remove_trailing_path_separator(&candidate)
}

/// Removes a trailing path separator. Keeps the root separator and the Windows drive root.
pub fn remove_trailing_path_separator(candidate: &str) -> String {
    let sep = path::sep().to_string();
    let mut candidate = rtrim(candidate, &sep);
    if platform::is_windows() {
        if candidate.ends_with(':') {
            candidate.push_str(&sep);
        }
    } else if candidate.is_empty() {
        candidate = sep;
    }
    candidate
}

/// Returns true when the path is the file system root or a drive root.
pub fn is_root_or_drive_letter(path: &str) -> bool {
    let normalized = path::normalize(path);
    if platform::is_windows() {
        if path.chars().count() > 3 {
            return false;
        }
        return has_drive_letter(&normalized, true)
            && (path.chars().count() == 2 || normalized.chars().nth(2) == Some('\\'));
    }
    normalized == path::posix::SEP.to_string()
}

/// Returns true when the path starts with a drive letter and a colon.
pub fn has_drive_letter(path: &str, is_windows_os: bool) -> bool {
    if !is_windows_os {
        return false;
    }
    let chars: Vec<char> = path.chars().collect();
    chars.len() >= 2 && is_windows_drive_letter(chars[0] as u32) && chars[1] == ':'
}

/// Returns the drive letter of the path, or `None` when there is none.
pub fn get_drive_letter(path: &str, is_windows_os: bool) -> Option<String> {
    if has_drive_letter(path, is_windows_os) {
        path.chars().next().map(|character| character.to_string())
    } else {
        None
    }
}

/// Returns the index of `candidate` in `path`, or -1 when it is not found.
pub fn index_of_path(path: &str, candidate: &str, ignore_case: bool) -> isize {
    if candidate.len() > path.len() {
        return -1;
    }
    if path == candidate {
        return 0;
    }
    let (path, candidate) = if ignore_case {
        (path.to_lowercase(), candidate.to_lowercase())
    } else {
        (path.to_string(), candidate.to_string())
    };
    match path.find(&candidate) {
        Some(index) => index as isize,
        None => -1,
    }
}

/// Path with optional line and column, mirrors `IPathWithLineAndColumn`.
#[derive(Debug, Clone, PartialEq)]
pub struct PathWithLineAndColumn {
    pub path: String,
    pub line: Option<f64>,
    pub column: Option<f64>,
}

fn js_number(segment: &str) -> Option<f64> {
    let trimmed = segment.trim();
    if trimmed.is_empty() {
        return Some(0.0);
    }
    if trimmed == "Infinity" || trimmed == "+Infinity" {
        return Some(f64::INFINITY);
    }
    if trimmed == "-Infinity" {
        return Some(f64::NEG_INFINITY);
    }
    let lower = trimmed.to_ascii_lowercase();
    for (prefix, radix) in [("0x", 16), ("0b", 2), ("0o", 8)] {
        if let Some(rest) = lower.strip_prefix(prefix) {
            return u64::from_str_radix(rest, radix)
                .ok()
                .map(|value| value as f64);
        }
    }
    let value = trimmed.parse::<f64>().ok()?;
    if value.is_finite() {
        Some(value)
    } else {
        None
    }
}

/// Parses `FILE:LINE(:COLUMN)` paths. Colon characters inside the file name are kept.
///
/// Returns an error with the message `Format for \`--goto\` should be: \`FILE:LINE(:COLUMN)\``
/// when no path is present.
pub fn parse_line_and_column_aware(raw_path: &str) -> Result<PathWithLineAndColumn, String> {
    let mut path: Option<String> = None;
    let mut line: Option<f64> = None;
    let mut column: Option<f64> = None;

    for segment in raw_path.split(':') {
        match js_number(segment) {
            None => {
                path = Some(match path {
                    Some(current) => format!("{}:{}", current, segment),
                    None => segment.to_string(),
                });
            }
            Some(number) => {
                if line.is_none() {
                    line = Some(number);
                } else if column.is_none() {
                    column = Some(number);
                }
            }
        }
    }

    let Some(path) = path.filter(|path| !path.is_empty()) else {
        return Err("Format for `--goto` should be: `FILE:LINE(:COLUMN)`".to_string());
    };

    let column = column.or(if line.is_some() { Some(1.0) } else { None });
    Ok(PathWithLineAndColumn { path, line, column })
}

const PATH_CHARS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
const WINDOWS_SAFE_PATH_FIRST_CHARS: &str =
    "BDEFGHIJKMOQRSTUVWXYZbdefghijkmoqrstuvwxyz0123456789";

/// Returns a pseudo random number in the range [0, 1). Used by helpers that mirror `Math.random`.
pub(crate) fn next_random() -> f64 {
    static STATE: AtomicU64 = AtomicU64::new(0);
    let mut state = STATE.load(Ordering::Relaxed);
    if state == 0 {
        state = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos() as u64)
            .unwrap_or(0x9E3779B97F4A7C15)
            | 1;
    }
    state ^= state >> 12;
    state ^= state << 25;
    state ^= state >> 27;
    STATE.store(state, Ordering::Relaxed);
    let value = state.wrapping_mul(0x2545F4914F6CDD1D);
    ((value >> 11) as f64) / ((1u64 << 53) as f64)
}

/// Creates a random file name with an optional prefix and parent directory. On Windows short
/// names avoid reserved names for the first character.
pub fn random_path(parent: Option<&str>, prefix: Option<&str>, random_length: usize) -> String {
    let mut suffix = String::new();
    for i in 0..random_length {
        let chars = if i == 0
            && platform::is_windows()
            && prefix.is_none()
            && (random_length == 3 || random_length == 4)
        {
            WINDOWS_SAFE_PATH_FIRST_CHARS
        } else {
            PATH_CHARS
        };
        let index = (next_random() * chars.len() as f64).floor() as usize;
        suffix.push(chars.chars().nth(index.min(chars.len() - 1)).unwrap());
    }

    let random_file_name = match prefix {
        Some(prefix) => format!("{}-{}", prefix, suffix),
        None => suffix,
    };

    match parent {
        Some(parent) => path::join([parent, random_file_name.as_str()]),
        None => random_file_name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slashes_and_posix_paths() {
        assert!(is_path_separator('/' as u32));
        assert!(is_path_separator('\\' as u32));
        assert!(!is_path_separator('a' as u32));
        assert_eq!(to_slashes("c:\\a\\b"), "c:/a/b");
        assert_eq!(to_posix_path("c:\\a\\b"), "/c:/a/b");
        assert_eq!(to_posix_path("a/b"), "a/b");
        assert_eq!(to_posix_path("C:"), "/C:");
        assert_eq!(to_posix_path("c:x"), "c:x");
    }

    #[test]
    fn roots() {
        assert_eq!(get_root("/user/far", "/"), "/");
        assert_eq!(get_root("c:\\files", "\\"), "c:\\");
        assert_eq!(get_root("c:", "\\"), "c:");
        assert_eq!(get_root("files:///files/path", "/"), "files:///");
        assert_eq!(get_root("\\\\server\\shares\\path", "\\"), "\\\\server\\shares\\");
        assert_eq!(get_root("", "/"), "");
        assert_eq!(get_root("relative/path", "/"), "");
    }

    #[test]
    fn unc_detection() {
        if platform::is_windows() {
            assert!(is_unc("\\\\host\\share"));
            assert!(is_unc("\\\\localhost\\shares\\ddd"));
            assert!(!is_unc("\\\\"));
            assert!(!is_unc("\\\\\\host\\share"));
            assert!(!is_unc("\\\\host"));
        } else {
            assert!(!is_unc("\\\\host\\share"));
        }
    }

    #[test]
    fn valid_basenames() {
        assert!(is_valid_basename("file.txt", false));
        assert!(!is_valid_basename("", false));
        assert!(!is_valid_basename("   ", false));
        assert!(!is_valid_basename("a/b", false));
        assert!(!is_valid_basename(".", false));
        assert!(!is_valid_basename("..", false));
        assert!(is_valid_basename("a:b", false));
        assert!(!is_valid_basename("a:b", true));
        assert!(!is_valid_basename("a*b", true));
        assert!(!is_valid_basename("CON", true));
        assert!(!is_valid_basename("con.txt", true));
        assert!(!is_valid_basename("lpt1", true));
        assert!(!is_valid_basename("com9.log", true));
        assert!(is_valid_basename("lpt10", true));
        assert!(!is_valid_basename("name.", true));
        assert!(!is_valid_basename("name ", true));
        assert!(is_valid_basename("name ", false));
        assert!(!is_valid_basename(&"a".repeat(256), true));
        assert!(is_valid_basename(&"a".repeat(255), true));
    }

    #[test]
    fn equality_and_parent_checks() {
        assert!(is_equal("a/b", "a/b", false));
        assert!(is_equal("a/b", "A/B", true));
        assert!(!is_equal("a/b", "A/B", false));
        assert!(is_equal("", "", false));

        assert!(is_equal_or_parent("/a/b", "/a", false, true));
        assert!(is_equal_or_parent("/a/b", "/a/", false, true));
        assert!(is_equal_or_parent("/a/b", "/a/b", false, true));
        assert!(!is_equal_or_parent("/a/b", "/a/bc", false, true));
        assert!(!is_equal_or_parent("/a", "/a/b", false, true));
        assert!(is_equal_or_parent("/a/b", "/A", true, true));
        assert!(!is_equal_or_parent("/a/b", "/A", false, true));
        assert!(is_equal_or_parent("/a/./b", "/a", false, true));
        if platform::is_windows() {
            assert!(is_equal_or_parent("C:\\a\\b", "C:\\a", true, false));
            assert!(is_equal_or_parent("C:\\a\\b", "C:\\a", false, false));
        }
    }

    #[test]
    fn drive_letters_and_roots() {
        assert!(is_windows_drive_letter('C' as u32));
        assert!(is_windows_drive_letter('z' as u32));
        assert!(!is_windows_drive_letter('1' as u32));
        assert!(has_drive_letter("c:/x", true));
        assert!(!has_drive_letter("c:/x", false));
        assert_eq!(get_drive_letter("c:/x", true), Some("c".to_string()));
        assert_eq!(get_drive_letter("/x", true), None);
        if platform::is_windows() {
            assert!(is_root_or_drive_letter("c:\\"));
            assert!(is_root_or_drive_letter("C:"));
            assert!(!is_root_or_drive_letter("c:\\a"));
        } else {
            assert!(is_root_or_drive_letter("/"));
            assert!(!is_root_or_drive_letter("/a"));
        }
    }

    #[test]
    fn trailing_separator_and_sanitize() {
        let sep = path::sep().to_string();
        let input = format!("a{0}b{0}", sep);
        assert_eq!(remove_trailing_path_separator(&input), format!("a{}b", sep));
        if platform::is_windows() {
            assert_eq!(remove_trailing_path_separator("C:\\"), "C:\\");
        } else {
            assert_eq!(remove_trailing_path_separator("/"), "/");
            assert_eq!(remove_trailing_path_separator("///"), "/");
        }
        let sanitized = sanitize_file_path("a/../b/", "/base");
        if platform::is_windows() {
            assert_eq!(sanitized, "\\base\\b");
        } else {
            assert_eq!(sanitized, "/base/b");
        }
    }

    #[test]
    fn index_of_path_finds_candidates() {
        assert_eq!(index_of_path("abc/def", "def", false), 4);
        assert_eq!(index_of_path("ABC/def", "def", false), 4);
        assert_eq!(index_of_path("ABC/def", "DEF", false), -1);
        assert_eq!(index_of_path("ABC/def", "DEF", true), 4);
        assert_eq!(index_of_path("abc", "abcdef", false), -1);
        assert_eq!(index_of_path("abc", "abc", false), 0);
    }

    #[test]
    fn line_and_column_parsing() {
        let parsed = parse_line_and_column_aware("C:\\file.txt:12:3").unwrap();
        assert_eq!(parsed.path, "C:\\file.txt");
        assert_eq!(parsed.line, Some(12.0));
        assert_eq!(parsed.column, Some(3.0));

        let parsed = parse_line_and_column_aware("file.txt:12").unwrap();
        assert_eq!(parsed.path, "file.txt");
        assert_eq!(parsed.line, Some(12.0));
        assert_eq!(parsed.column, Some(1.0));

        let parsed = parse_line_and_column_aware("file.txt").unwrap();
        assert_eq!(parsed.path, "file.txt");
        assert_eq!(parsed.line, None);
        assert_eq!(parsed.column, None);

        let parsed = parse_line_and_column_aware("a:b:5:6:7").unwrap();
        assert_eq!(parsed.path, "a:b");
        assert_eq!(parsed.line, Some(5.0));
        assert_eq!(parsed.column, Some(6.0));

        assert_eq!(
            parse_line_and_column_aware(":1:2").unwrap_err(),
            "Format for `--goto` should be: `FILE:LINE(:COLUMN)`"
        );
    }

    #[test]
    fn random_paths_have_the_requested_shape() {
        let name = random_path(None, None, 8);
        assert_eq!(name.len(), 8);
        assert!(name.chars().all(|character| PATH_CHARS.contains(character)));

        let prefixed = random_path(Some("/tmp"), Some("pre"), 4);
        assert!(prefixed.starts_with("/tmp/pre-"));
        assert_eq!(prefixed.len(), "/tmp/pre-".len() + 4);
        assert_ne!(random_path(None, None, 8), random_path(None, None, 8));
    }
}

// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/path.ts.
//!
//! The TypeScript file is VSCode's copy of the Node.js path library. Both flavors are available
//! as the [`win32`] and [`posix`] modules. The free functions at the module root dispatch to the
//! flavor of the current platform, like the exports at the bottom of the TypeScript file.
//!
//! Argument type checks are not ported because Rust types already enforce string and object
//! arguments. Current working directory and drive specific working directories come from the
//! process environment. Indices count Unicode scalar values instead of UTF-16 code units.
//! Separators, dots and colons are ASCII, so path results are the same for valid Unicode input.

use crate::common::platform;

const CHAR_DOT: u32 = 46;
const CHAR_FORWARD_SLASH: u32 = 47;
const CHAR_BACKWARD_SLASH: u32 = 92;
const CHAR_COLON: u32 = 58;
const CHAR_QUESTION_MARK: u32 = 63;

/// Parsed path components, same as `ParsedPath` in TypeScript.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedPath {
    pub root: String,
    pub dir: String,
    pub base: String,
    pub ext: String,
    pub name: String,
}

fn code_at(chars: &[char], index: usize) -> u32 {
    chars.get(index).map(|character| *character as u32).unwrap_or(0)
}

fn to_chars(value: &str) -> Vec<char> {
    value.chars().collect()
}

fn slice_chars(chars: &[char], start: usize, end: usize) -> String {
    let len = chars.len();
    let start = start.min(len);
    let end = end.min(len).max(start);
    chars[start..end].iter().collect()
}

fn split_on(value: &str, separator: char) -> Vec<String> {
    value.split(separator).map(|part| part.to_string()).collect()
}

fn is_path_separator(code: u32) -> bool {
    code == CHAR_FORWARD_SLASH || code == CHAR_BACKWARD_SLASH
}

fn is_posix_path_separator(code: u32) -> bool {
    code == CHAR_FORWARD_SLASH
}

fn is_windows_device_root(code: u32) -> bool {
    (65..=90).contains(&code) || (97..=122).contains(&code)
}

fn cwd() -> String {
    if let Ok(value) = std::env::var("VSCODE_CWD") {
        if !value.is_empty() {
            return value;
        }
    }
    std::env::current_dir()
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "/".to_string())
}

/// Resolves `.` and `..` elements in a path with directory names.
fn normalize_string(
    path: &[char],
    allow_above_root: bool,
    separator: &str,
    is_separator: fn(u32) -> bool,
) -> String {
    let mut res = String::new();
    let mut res_len = 0usize;
    let mut last_segment_length = 0usize;
    let mut last_slash: isize = -1;
    let mut dots: isize = 0;
    let mut code: u32 = 0;
    let separator_len = separator.chars().count();

    for i in 0..=path.len() {
        if i < path.len() {
            code = path[i] as u32;
        } else if is_separator(code) {
            break;
        } else {
            code = CHAR_FORWARD_SLASH;
        }

        if is_separator(code) {
            if last_slash == i as isize - 1 || dots == 1 {
                // skip empty segments and single dot segments
            } else if dots == 2 {
                if res_len < 2 || last_segment_length != 2 || !res.ends_with("..") {
                    if res_len > 2 {
                        match res.rfind(separator) {
                            None => {
                                res.clear();
                                res_len = 0;
                                last_segment_length = 0;
                            }
                            Some(byte_index) => {
                                let rest = &res[..byte_index];
                                let rest_len = rest.chars().count();
                                let previous_separator = rest
                                    .rfind(separator)
                                    .map(|index| rest[..index].chars().count());
                                res = rest.to_string();
                                res_len = rest_len;
                                last_segment_length = (rest_len as isize
                                    - 1
                                    - previous_separator.map(|value| value as isize).unwrap_or(-1))
                                    as usize;
                            }
                        }
                        last_slash = i as isize;
                        dots = 0;
                        continue;
                    } else if res_len != 0 {
                        res.clear();
                        res_len = 0;
                        last_segment_length = 0;
                        last_slash = i as isize;
                        dots = 0;
                        continue;
                    }
                }
                if allow_above_root {
                    if res_len > 0 {
                        res.push_str(separator);
                        res.push_str("..");
                        res_len += separator_len + 2;
                    } else {
                        res.push_str("..");
                        res_len = 2;
                    }
                    last_segment_length = 2;
                }
            } else {
                let segment_start = (last_slash + 1) as usize;
                if res_len > 0 {
                    res.push_str(separator);
                    res.extend(path[segment_start..i].iter().copied());
                    res_len += separator_len + i - segment_start;
                } else {
                    res = path[segment_start..i].iter().collect();
                    res_len = i - segment_start;
                }
                last_segment_length = i - segment_start;
            }
            last_slash = i as isize;
            dots = 0;
        } else if code == CHAR_DOT && dots != -1 {
            dots += 1;
        } else {
            dots = -1;
        }
    }
    res
}

fn format_ext(ext: &str) -> String {
    if ext.is_empty() {
        return String::new();
    }
    if ext.starts_with('.') {
        ext.to_string()
    } else {
        format!(".{}", ext)
    }
}

fn format_path(separator: &str, path_object: &ParsedPath) -> String {
    let dir = if !path_object.dir.is_empty() {
        path_object.dir.as_str()
    } else {
        path_object.root.as_str()
    };
    let base = if !path_object.base.is_empty() {
        path_object.base.clone()
    } else {
        format!("{}{}", path_object.name, format_ext(&path_object.ext))
    };
    if dir.is_empty() {
        return base;
    }
    if dir == path_object.root {
        format!("{}{}", dir, base)
    } else {
        format!("{}{}{}", dir, separator, base)
    }
}

/// Windows path flavor.
pub mod win32 {
    use super::*;

    /// Path separator on Windows.
    pub const SEP: char = '\\';
    /// Path list delimiter on Windows.
    pub const DELIMITER: char = ';';

    /// Resolves path segments into an absolute Windows path.
    pub fn resolve<I, S>(path_segments: I) -> String
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let segments: Vec<String> = path_segments
            .into_iter()
            .map(|segment| segment.as_ref().to_string())
            .collect();
        let mut resolved_device = String::new();
        let mut resolved_tail = String::new();
        let mut resolved_absolute = false;

        let mut i = segments.len() as isize - 1;
        while i >= -1 {
            let path: String;
            if i >= 0 {
                let segment = &segments[i as usize];
                if segment.is_empty() {
                    i -= 1;
                    continue;
                }
                path = segment.clone();
            } else if resolved_device.is_empty() {
                path = cwd();
            } else {
                let drive_cwd = std::env::var(format!("={}", resolved_device)).ok();
                let mut candidate = match drive_cwd {
                    Some(value) if !value.is_empty() => value,
                    _ => cwd(),
                };
                let first_two: String = candidate.chars().take(2).collect::<String>().to_lowercase();
                let third_is_backslash = candidate.chars().nth(2) == Some('\\');
                if first_two != resolved_device.to_lowercase() && third_is_backslash {
                    candidate = format!("{}\\", resolved_device);
                }
                path = candidate;
            }

            let chars = to_chars(&path);
            let len = chars.len();
            let mut root_end = 0usize;
            let mut device = String::new();
            let mut is_absolute = false;
            let code = code_at(&chars, 0);

            if len == 1 {
                if is_path_separator(code) {
                    root_end = 1;
                    is_absolute = true;
                }
            } else if is_path_separator(code) {
                is_absolute = true;
                if is_path_separator(code_at(&chars, 1)) {
                    let mut j = 2usize;
                    let mut last = j;
                    while j < len && !is_path_separator(code_at(&chars, j)) {
                        j += 1;
                    }
                    if j < len && j != last {
                        let first_part = slice_chars(&chars, last, j);
                        last = j;
                        while j < len && is_path_separator(code_at(&chars, j)) {
                            j += 1;
                        }
                        if j < len && j != last {
                            last = j;
                            while j < len && !is_path_separator(code_at(&chars, j)) {
                                j += 1;
                            }
                            if j == len || j != last {
                                device = format!("\\\\{}\\{}", first_part, slice_chars(&chars, last, j));
                                root_end = j;
                            }
                        }
                    }
                } else {
                    root_end = 1;
                }
            } else if is_windows_device_root(code) && code_at(&chars, 1) == CHAR_COLON {
                device = slice_chars(&chars, 0, 2);
                root_end = 2;
                if len > 2 && is_path_separator(code_at(&chars, 2)) {
                    is_absolute = true;
                    root_end = 3;
                }
            }

            if !device.is_empty() {
                if !resolved_device.is_empty() {
                    if device.to_lowercase() != resolved_device.to_lowercase() {
                        i -= 1;
                        continue;
                    }
                } else {
                    resolved_device = device;
                }
            }

            if resolved_absolute {
                if !resolved_device.is_empty() {
                    break;
                }
            } else {
                resolved_tail = format!("{}\\{}", slice_chars(&chars, root_end, len), resolved_tail);
                resolved_absolute = is_absolute;
                if is_absolute && !resolved_device.is_empty() {
                    break;
                }
            }
            i -= 1;
        }

        let tail_chars = to_chars(&resolved_tail);
        resolved_tail = normalize_string(&tail_chars, !resolved_absolute, "\\", is_path_separator);

        let result = if resolved_absolute {
            format!("{}\\{}", resolved_device, resolved_tail)
        } else {
            format!("{}{}", resolved_device, resolved_tail)
        };
        if result.is_empty() {
            ".".to_string()
        } else {
            result
        }
    }

    /// Normalizes a Windows path, resolving `.` and `..` segments.
    pub fn normalize(path: &str) -> String {
        let chars = to_chars(path);
        let len = chars.len();
        if len == 0 {
            return ".".to_string();
        }
        let mut root_end = 0usize;
        let mut device: Option<String> = None;
        let mut is_absolute = false;
        let code = code_at(&chars, 0);

        if len == 1 {
            return if is_posix_path_separator(code) {
                "\\".to_string()
            } else {
                path.to_string()
            };
        }
        if is_path_separator(code) {
            is_absolute = true;
            if is_path_separator(code_at(&chars, 1)) {
                let mut j = 2usize;
                let mut last = j;
                while j < len && !is_path_separator(code_at(&chars, j)) {
                    j += 1;
                }
                if j < len && j != last {
                    let first_part = slice_chars(&chars, last, j);
                    last = j;
                    while j < len && is_path_separator(code_at(&chars, j)) {
                        j += 1;
                    }
                    if j < len && j != last {
                        last = j;
                        while j < len && !is_path_separator(code_at(&chars, j)) {
                            j += 1;
                        }
                        if j == len {
                            return format!("\\\\{}\\{}\\", first_part, slice_chars(&chars, last, len));
                        }
                        if j != last {
                            device = Some(format!("\\\\{}\\{}", first_part, slice_chars(&chars, last, j)));
                            root_end = j;
                        }
                    }
                }
            } else {
                root_end = 1;
            }
        } else if is_windows_device_root(code) && code_at(&chars, 1) == CHAR_COLON {
            device = Some(slice_chars(&chars, 0, 2));
            root_end = 2;
            if len > 2 && is_path_separator(code_at(&chars, 2)) {
                is_absolute = true;
                root_end = 3;
            }
        }

        let mut tail = if root_end < len {
            normalize_string(&chars[root_end..], !is_absolute, "\\", is_path_separator)
        } else {
            String::new()
        };
        if tail.is_empty() && !is_absolute {
            tail = ".".to_string();
        }
        if !tail.is_empty() && is_path_separator(code_at(&chars, len - 1)) {
            tail.push('\\');
        }
        if !is_absolute && device.is_none() && chars.contains(&':') {
            let tail_chars = to_chars(&tail);
            if tail_chars.len() >= 2
                && is_windows_device_root(code_at(&tail_chars, 0))
                && code_at(&tail_chars, 1) == CHAR_COLON
            {
                return format!(".\\{}", tail);
            }
            let mut search_from = 0usize;
            while let Some(index) = (search_from..chars.len()).find(|index| chars[*index] == ':') {
                if index == len - 1 || is_path_separator(code_at(&chars, index + 1)) {
                    return format!(".\\{}", tail);
                }
                search_from = index + 1;
                if search_from >= chars.len() {
                    break;
                }
            }
        }
        match device {
            None => {
                if is_absolute {
                    format!("\\{}", tail)
                } else {
                    tail
                }
            }
            Some(device) => {
                if is_absolute {
                    format!("{}\\{}", device, tail)
                } else {
                    format!("{}{}", device, tail)
                }
            }
        }
    }

    /// Returns true when the Windows path is absolute.
    pub fn is_absolute(path: &str) -> bool {
        let chars = to_chars(path);
        let len = chars.len();
        if len == 0 {
            return false;
        }
        let code = code_at(&chars, 0);
        is_path_separator(code)
            || (len > 2
                && is_windows_device_root(code)
                && code_at(&chars, 1) == CHAR_COLON
                && is_path_separator(code_at(&chars, 2)))
    }

    /// Joins path segments with backslashes and normalizes the result.
    pub fn join<I, S>(paths: I) -> String
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let paths: Vec<String> = paths
            .into_iter()
            .map(|path| path.as_ref().to_string())
            .collect();
        if paths.is_empty() {
            return ".".to_string();
        }
        let mut joined: Option<String> = None;
        let mut first_part: Option<String> = None;
        for arg in &paths {
            if !arg.is_empty() {
                match joined {
                    None => {
                        joined = Some(arg.clone());
                        first_part = Some(arg.clone());
                    }
                    Some(ref mut value) => {
                        value.push('\\');
                        value.push_str(arg);
                    }
                }
            }
        }
        let mut joined = match joined {
            Some(value) => value,
            None => return ".".to_string(),
        };

        let mut needs_replace = true;
        let mut slash_count = 0usize;
        if let Some(ref first) = first_part {
            let first_chars = to_chars(first);
            if is_path_separator(code_at(&first_chars, 0)) {
                slash_count += 1;
                let first_len = first_chars.len();
                if first_len > 1 && is_path_separator(code_at(&first_chars, 1)) {
                    slash_count += 1;
                    if first_len > 2 {
                        if is_path_separator(code_at(&first_chars, 2)) {
                            slash_count += 1;
                        } else {
                            needs_replace = false;
                        }
                    }
                }
            }
        }
        if needs_replace {
            let joined_chars = to_chars(&joined);
            while slash_count < joined_chars.len()
                && is_path_separator(code_at(&joined_chars, slash_count))
            {
                slash_count += 1;
            }
            if slash_count >= 2 {
                joined = format!("\\{}", slice_chars(&joined_chars, slash_count, joined_chars.len()));
            }
        }
        normalize(&joined)
    }

    /// Returns the relative Windows path from `from` to `to`.
    pub fn relative(from: &str, to: &str) -> String {
        if from == to {
            return String::new();
        }
        let from_orig = resolve(&[from]);
        let to_orig = resolve(&[to]);
        if from_orig == to_orig {
            return String::new();
        }
        let from_lower = from_orig.to_lowercase();
        let to_lower = to_orig.to_lowercase();
        if from_lower == to_lower {
            return String::new();
        }

        if from_orig.chars().count() != from_lower.chars().count()
            || to_orig.chars().count() != to_lower.chars().count()
        {
            let mut from_split = split_on(&from_orig, '\\');
            let mut to_split = split_on(&to_orig, '\\');
            if from_split.last().map(|part| part.is_empty()).unwrap_or(false) {
                from_split.pop();
            }
            if to_split.last().map(|part| part.is_empty()).unwrap_or(false) {
                to_split.pop();
            }
            let from_len = from_split.len();
            let to_len = to_split.len();
            let length = from_len.min(to_len);
            let mut i = 0usize;
            while i < length {
                if from_split[i].to_lowercase() != to_split[i].to_lowercase() {
                    break;
                }
                i += 1;
            }
            if i == 0 {
                return to_orig;
            }
            if i == length {
                if to_len > length {
                    return to_split[i..].join("\\");
                }
                if from_len > length {
                    return format!("{}..", "..\\".repeat(from_len - 1 - i));
                }
                return String::new();
            }
            return format!("{}{}", "..\\".repeat(from_len - i), to_split[i..].join("\\"));
        }

        let from_chars = to_chars(&from_lower);
        let to_chars_lower = to_chars(&to_lower);
        let to_orig_chars = to_chars(&to_orig);
        let from_len_chars = from_chars.len();
        let to_len_chars = to_chars_lower.len();

        let mut from_start = 0usize;
        while from_start < from_len_chars && from_chars[from_start] == '\\' {
            from_start += 1;
        }
        let mut from_end = from_len_chars;
        while from_end > from_start + 1 && from_chars[from_end - 1] == '\\' {
            from_end -= 1;
        }
        let from_len = from_end - from_start;

        let mut to_start = 0usize;
        while to_start < to_len_chars && to_chars_lower[to_start] == '\\' {
            to_start += 1;
        }
        let mut to_end = to_len_chars;
        while to_end > to_start + 1 && to_chars_lower[to_end - 1] == '\\' {
            to_end -= 1;
        }
        let to_len = to_end - to_start;

        let length = from_len.min(to_len);
        let mut last_common_sep: isize = -1;
        let mut i = 0usize;
        while i < length {
            let from_code = from_chars[from_start + i];
            if from_code != to_chars_lower[to_start + i] {
                break;
            } else if from_code == '\\' {
                last_common_sep = i as isize;
            }
            i += 1;
        }

        if i != length {
            if last_common_sep == -1 {
                return to_orig;
            }
        } else {
            if to_len > length {
                if to_chars_lower.get(to_start + i) == Some(&'\\') {
                    return slice_chars(&to_orig_chars, to_start + i + 1, to_orig_chars.len());
                }
                if i == 2 {
                    return slice_chars(&to_orig_chars, to_start + i, to_orig_chars.len());
                }
            }
            if from_len > length {
                if from_chars.get(from_start + i) == Some(&'\\') {
                    last_common_sep = i as isize;
                } else if i == 2 {
                    last_common_sep = 3;
                }
            }
            if last_common_sep == -1 {
                last_common_sep = 0;
            }
        }

        let mut out = String::new();
        let mut cursor = from_start as isize + last_common_sep + 1;
        while cursor <= from_end as isize {
            let index = cursor as usize;
            if cursor == from_end as isize || from_chars.get(index) == Some(&'\\') {
                if out.is_empty() {
                    out.push_str("..");
                } else {
                    out.push_str("\\..");
                }
            }
            cursor += 1;
        }

        to_start = (to_start as isize + last_common_sep) as usize;
        if !out.is_empty() {
            return format!("{}{}", out, slice_chars(&to_orig_chars, to_start, to_end));
        }
        if to_orig_chars.get(to_start) == Some(&'\\') {
            to_start += 1;
        }
        slice_chars(&to_orig_chars, to_start, to_end)
    }

    /// Converts a Windows path to a long UNC namespaced path when possible.
    pub fn to_namespaced_path(path: &str) -> String {
        if path.is_empty() {
            return path.to_string();
        }
        let resolved_path = resolve(&[path]);
        let chars = to_chars(&resolved_path);
        if chars.len() <= 2 {
            return path.to_string();
        }
        if code_at(&chars, 0) == CHAR_BACKWARD_SLASH {
            if code_at(&chars, 1) == CHAR_BACKWARD_SLASH {
                let code = code_at(&chars, 2);
                if code != CHAR_QUESTION_MARK && code != CHAR_DOT {
                    return format!("\\\\?\\UNC\\{}", slice_chars(&chars, 2, chars.len()));
                }
            }
        } else if is_windows_device_root(code_at(&chars, 0))
            && code_at(&chars, 1) == CHAR_COLON
            && code_at(&chars, 2) == CHAR_BACKWARD_SLASH
        {
            return format!("\\\\?\\{}", resolved_path);
        }
        resolved_path
    }

    /// Returns the directory name of a Windows path.
    pub fn dirname(path: &str) -> String {
        let chars = to_chars(path);
        let len = chars.len();
        if len == 0 {
            return ".".to_string();
        }
        let mut root_end: isize = -1;
        let mut offset = 0usize;
        let code = code_at(&chars, 0);

        if len == 1 {
            return if is_path_separator(code) {
                path.to_string()
            } else {
                ".".to_string()
            };
        }

        if is_path_separator(code) {
            root_end = 1;
            offset = 1;
            if is_path_separator(code_at(&chars, 1)) {
                let mut j = 2usize;
                let mut last = j;
                while j < len && !is_path_separator(code_at(&chars, j)) {
                    j += 1;
                }
                if j < len && j != last {
                    last = j;
                    while j < len && is_path_separator(code_at(&chars, j)) {
                        j += 1;
                    }
                    if j < len && j != last {
                        last = j;
                        while j < len && !is_path_separator(code_at(&chars, j)) {
                            j += 1;
                        }
                        if j == len {
                            return path.to_string();
                        }
                        if j != last {
                            root_end = j as isize + 1;
                            offset = j + 1;
                        }
                    }
                }
            }
        } else if is_windows_device_root(code) && code_at(&chars, 1) == CHAR_COLON {
            root_end = if len > 2 && is_path_separator(code_at(&chars, 2)) {
                3
            } else {
                2
            };
            offset = root_end as usize;
        }

        let mut end: isize = -1;
        let mut matched_slash = true;
        let mut i = len as isize - 1;
        while i >= offset as isize {
            if is_path_separator(code_at(&chars, i as usize)) {
                if !matched_slash {
                    end = i;
                    break;
                }
            } else {
                matched_slash = false;
            }
            i -= 1;
        }

        if end == -1 {
            if root_end == -1 {
                return ".".to_string();
            }
            end = root_end;
        }
        slice_chars(&chars, 0, end as usize)
    }

    /// Returns the last portion of a Windows path, optionally without a suffix.
    pub fn basename(path: &str, suffix: Option<&str>) -> String {
        let chars = to_chars(path);
        let mut start = 0usize;
        let mut end: isize = -1;
        let mut matched_slash = true;

        if chars.len() >= 2
            && is_windows_device_root(code_at(&chars, 0))
            && code_at(&chars, 1) == CHAR_COLON
        {
            start = 2;
        }

        if let Some(suffix) = suffix {
            let suffix_chars = to_chars(suffix);
            if !suffix_chars.is_empty() && suffix_chars.len() <= chars.len() {
                if suffix_chars == chars {
                    return String::new();
                }
                let mut ext_index: isize = suffix_chars.len() as isize - 1;
                let mut first_non_slash_end: isize = -1;
                let mut i = chars.len() as isize - 1;
                while i >= start as isize {
                    let code = code_at(&chars, i as usize);
                    if is_path_separator(code) {
                        if !matched_slash {
                            start = i as usize + 1;
                            break;
                        }
                    } else {
                        if first_non_slash_end == -1 {
                            matched_slash = false;
                            first_non_slash_end = i + 1;
                        }
                        if ext_index >= 0 {
                            if code == code_at(&suffix_chars, ext_index as usize) {
                                ext_index -= 1;
                                if ext_index == -1 {
                                    end = i;
                                }
                            } else {
                                ext_index = -1;
                                end = first_non_slash_end;
                            }
                        }
                    }
                    i -= 1;
                }
                if start as isize == end {
                    end = first_non_slash_end;
                } else if end == -1 {
                    end = chars.len() as isize;
                }
                return slice_chars(&chars, start, end.max(0) as usize);
            }
        }

        let mut i = chars.len() as isize - 1;
        while i >= start as isize {
            if is_path_separator(code_at(&chars, i as usize)) {
                if !matched_slash {
                    start = i as usize + 1;
                    break;
                }
            } else if end == -1 {
                matched_slash = false;
                end = i + 1;
            }
            i -= 1;
        }

        if end == -1 {
            return String::new();
        }
        slice_chars(&chars, start, end as usize)
    }

    /// Returns the extension of a Windows path, including the leading dot.
    pub fn extname(path: &str) -> String {
        let chars = to_chars(path);
        let mut start = 0usize;
        let mut start_dot: isize = -1;
        let mut start_part = 0usize;
        let mut end: isize = -1;
        let mut matched_slash = true;
        let mut pre_dot_state: i32 = 0;

        if chars.len() >= 2
            && code_at(&chars, 1) == CHAR_COLON
            && is_windows_device_root(code_at(&chars, 0))
        {
            start = 2;
            start_part = 2;
        }

        let mut i = chars.len() as isize - 1;
        while i >= start as isize {
            let code = code_at(&chars, i as usize);
            if is_path_separator(code) {
                if !matched_slash {
                    start_part = i as usize + 1;
                    break;
                }
                i -= 1;
                continue;
            }
            if end == -1 {
                matched_slash = false;
                end = i + 1;
            }
            if code == CHAR_DOT {
                if start_dot == -1 {
                    start_dot = i;
                } else if pre_dot_state != 1 {
                    pre_dot_state = 1;
                }
            } else if start_dot != -1 {
                pre_dot_state = -1;
            }
            i -= 1;
        }

        if start_dot == -1
            || end == -1
            || pre_dot_state == 0
            || (pre_dot_state == 1
                && start_dot == end - 1
                && start_dot == start_part as isize + 1)
        {
            return String::new();
        }
        slice_chars(&chars, start_dot as usize, end as usize)
    }

    /// Formats a parsed Windows path back into a string.
    pub fn format(path_object: &ParsedPath) -> String {
        format_path("\\", path_object)
    }

    /// Splits a Windows path into root, directory, base, extension and name.
    pub fn parse(path: &str) -> ParsedPath {
        let mut ret = ParsedPath::default();
        let chars = to_chars(path);
        if chars.is_empty() {
            return ret;
        }
        let len = chars.len();
        let mut root_end = 0usize;
        let code = code_at(&chars, 0);

        if len == 1 {
            if is_path_separator(code) {
                ret.root = path.to_string();
                ret.dir = path.to_string();
                return ret;
            }
            ret.base = path.to_string();
            ret.name = path.to_string();
            return ret;
        }

        if is_path_separator(code) {
            root_end = 1;
            if is_path_separator(code_at(&chars, 1)) {
                let mut j = 2usize;
                let mut last = j;
                while j < len && !is_path_separator(code_at(&chars, j)) {
                    j += 1;
                }
                if j < len && j != last {
                    last = j;
                    while j < len && is_path_separator(code_at(&chars, j)) {
                        j += 1;
                    }
                    if j < len && j != last {
                        last = j;
                        while j < len && !is_path_separator(code_at(&chars, j)) {
                            j += 1;
                        }
                        if j == len {
                            root_end = j;
                        } else if j != last {
                            root_end = j + 1;
                        }
                    }
                }
            }
        } else if is_windows_device_root(code) && code_at(&chars, 1) == CHAR_COLON {
            if len <= 2 {
                ret.root = path.to_string();
                ret.dir = path.to_string();
                return ret;
            }
            root_end = 2;
            if is_path_separator(code_at(&chars, 2)) {
                if len == 3 {
                    ret.root = path.to_string();
                    ret.dir = path.to_string();
                    return ret;
                }
                root_end = 3;
            }
        }
        if root_end > 0 {
            ret.root = slice_chars(&chars, 0, root_end);
        }

        let mut start_dot: isize = -1;
        let mut start_part = root_end;
        let mut end: isize = -1;
        let mut matched_slash = true;
        let mut pre_dot_state: i32 = 0;
        let mut i = len as isize - 1;
        while i >= root_end as isize {
            let code = code_at(&chars, i as usize);
            if is_path_separator(code) {
                if !matched_slash {
                    start_part = i as usize + 1;
                    break;
                }
                i -= 1;
                continue;
            }
            if end == -1 {
                matched_slash = false;
                end = i + 1;
            }
            if code == CHAR_DOT {
                if start_dot == -1 {
                    start_dot = i;
                } else if pre_dot_state != 1 {
                    pre_dot_state = 1;
                }
            } else if start_dot != -1 {
                pre_dot_state = -1;
            }
            i -= 1;
        }

        if end != -1 {
            if start_dot == -1
                || pre_dot_state == 0
                || (pre_dot_state == 1
                    && start_dot == end - 1
                    && start_dot == start_part as isize + 1)
            {
                let base = slice_chars(&chars, start_part, end as usize);
                ret.base = base.clone();
                ret.name = base;
            } else {
                ret.name = slice_chars(&chars, start_part, start_dot as usize);
                ret.base = slice_chars(&chars, start_part, end as usize);
                ret.ext = slice_chars(&chars, start_dot as usize, end as usize);
            }
        }

        if start_part > 0 && start_part != root_end {
            ret.dir = slice_chars(&chars, 0, start_part - 1);
        } else {
            ret.dir = ret.root.clone();
        }
        ret
    }
}

/// POSIX path flavor.
pub mod posix {
    use super::*;

    /// Path separator on POSIX systems.
    pub const SEP: char = '/';
    /// Path list delimiter on POSIX systems.
    pub const DELIMITER: char = ':';

    fn posix_cwd() -> String {
        if platform::is_windows() {
            let current = cwd().replace('\\', "/");
            match current.find('/') {
                Some(index) => current[index..].to_string(),
                None => current.chars().last().map(|c| c.to_string()).unwrap_or_default(),
            }
        } else {
            cwd()
        }
    }

    /// Resolves path segments into an absolute POSIX path.
    pub fn resolve<I, S>(path_segments: I) -> String
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let segments: Vec<String> = path_segments
            .into_iter()
            .map(|segment| segment.as_ref().to_string())
            .collect();
        let mut resolved_path = String::new();
        let mut resolved_absolute = false;

        let mut i = segments.len() as isize - 1;
        while i >= 0 && !resolved_absolute {
            let path = &segments[i as usize];
            if path.is_empty() {
                i -= 1;
                continue;
            }
            resolved_path = format!("{}/{}", path, resolved_path);
            resolved_absolute = path.chars().next() == Some('/');
            i -= 1;
        }

        if !resolved_absolute {
            let current = posix_cwd();
            resolved_path = format!("{}/{}", current, resolved_path);
            resolved_absolute = current.chars().next() == Some('/');
        }

        let chars = to_chars(&resolved_path);
        resolved_path = normalize_string(&chars, !resolved_absolute, "/", is_posix_path_separator);
        if resolved_absolute {
            format!("/{}", resolved_path)
        } else if resolved_path.is_empty() {
            ".".to_string()
        } else {
            resolved_path
        }
    }

    /// Normalizes a POSIX path, resolving `.` and `..` segments.
    pub fn normalize(path: &str) -> String {
        if path.is_empty() {
            return ".".to_string();
        }
        let chars = to_chars(path);
        let is_absolute = code_at(&chars, 0) == CHAR_FORWARD_SLASH;
        let trailing_separator = code_at(&chars, chars.len() - 1) == CHAR_FORWARD_SLASH;

        let normalized = normalize_string(&chars, !is_absolute, "/", is_posix_path_separator);
        if normalized.is_empty() {
            if is_absolute {
                return "/".to_string();
            }
            return if trailing_separator { "./" } else { "." }.to_string();
        }
        let mut result = normalized;
        if trailing_separator {
            result.push('/');
        }
        if is_absolute {
            format!("/{}", result)
        } else {
            result
        }
    }

    /// Returns true when the POSIX path starts with a slash.
    pub fn is_absolute(path: &str) -> bool {
        path.starts_with('/')
    }

    /// Joins path segments with slashes and normalizes the result.
    pub fn join<I, S>(paths: I) -> String
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let paths: Vec<String> = paths
            .into_iter()
            .map(|path| path.as_ref().to_string())
            .collect();
        if paths.is_empty() {
            return ".".to_string();
        }
        let joined: Vec<&str> = paths
            .iter()
            .filter(|path| !path.is_empty())
            .map(|path| path.as_str())
            .collect();
        if joined.is_empty() {
            return ".".to_string();
        }
        normalize(&joined.join("/"))
    }

    /// Returns the relative POSIX path from `from` to `to`.
    pub fn relative(from: &str, to: &str) -> String {
        if from == to {
            return String::new();
        }
        let from = resolve(&[from]);
        let to = resolve(&[to]);
        if from == to {
            return String::new();
        }

        let from_chars = to_chars(&from);
        let to_chars_owned = to_chars(&to);
        let from_start = 1usize;
        let from_end = from_chars.len();
        let from_len = from_end.saturating_sub(from_start);
        let to_start = 1usize;
        let to_end = to_chars_owned.len();
        let to_len = to_end.saturating_sub(to_start);

        let length = from_len.min(to_len);
        let mut last_common_sep: isize = -1;
        let mut i = 0usize;
        while i < length {
            let from_code = from_chars[from_start + i];
            if from_code != to_chars_owned[to_start + i] {
                break;
            } else if from_code == '/' {
                last_common_sep = i as isize;
            }
            i += 1;
        }
        if i == length {
            if to_len > length {
                if to_chars_owned.get(to_start + i) == Some(&'/') {
                    return slice_chars(&to_chars_owned, to_start + i + 1, to_end);
                }
                if i == 0 {
                    return slice_chars(&to_chars_owned, to_start + i, to_end);
                }
            } else if from_len > length {
                if from_chars.get(from_start + i) == Some(&'/') {
                    last_common_sep = i as isize;
                } else if i == 0 {
                    last_common_sep = 0;
                }
            }
        }

        let mut out = String::new();
        let mut cursor = from_start as isize + last_common_sep + 1;
        while cursor <= from_end as isize {
            let index = cursor as usize;
            if cursor == from_end as isize || from_chars.get(index) == Some(&'/') {
                if out.is_empty() {
                    out.push_str("..");
                } else {
                    out.push_str("/..");
                }
            }
            cursor += 1;
        }

        let tail_start = (to_start as isize + last_common_sep) as usize;
        format!("{}{}", out, slice_chars(&to_chars_owned, tail_start, to_end))
    }

    /// No-op on POSIX systems.
    pub fn to_namespaced_path(path: &str) -> String {
        path.to_string()
    }

    /// Returns the directory name of a POSIX path.
    pub fn dirname(path: &str) -> String {
        if path.is_empty() {
            return ".".to_string();
        }
        let chars = to_chars(path);
        let has_root = code_at(&chars, 0) == CHAR_FORWARD_SLASH;
        let mut end: isize = -1;
        let mut matched_slash = true;
        let mut i = chars.len() as isize - 1;
        while i >= 1 {
            if chars[i as usize] == '/' {
                if !matched_slash {
                    end = i;
                    break;
                }
            } else {
                matched_slash = false;
            }
            i -= 1;
        }

        if end == -1 {
            return if has_root { "/" } else { "." }.to_string();
        }
        if has_root && end == 1 {
            return "//".to_string();
        }
        slice_chars(&chars, 0, end as usize)
    }

    /// Returns the last portion of a POSIX path, optionally without a suffix.
    pub fn basename(path: &str, suffix: Option<&str>) -> String {
        let chars = to_chars(path);
        let mut start = 0usize;
        let mut end: isize = -1;
        let mut matched_slash = true;

        if let Some(suffix) = suffix {
            let suffix_chars = to_chars(suffix);
            if !suffix_chars.is_empty() && suffix_chars.len() <= chars.len() {
                if suffix_chars == chars {
                    return String::new();
                }
                let mut ext_index: isize = suffix_chars.len() as isize - 1;
                let mut first_non_slash_end: isize = -1;
                let mut i = chars.len() as isize - 1;
                while i >= 0 {
                    let code = code_at(&chars, i as usize);
                    if code == CHAR_FORWARD_SLASH {
                        if !matched_slash {
                            start = i as usize + 1;
                            break;
                        }
                    } else {
                        if first_non_slash_end == -1 {
                            matched_slash = false;
                            first_non_slash_end = i + 1;
                        }
                        if ext_index >= 0 {
                            if code == code_at(&suffix_chars, ext_index as usize) {
                                ext_index -= 1;
                                if ext_index == -1 {
                                    end = i;
                                }
                            } else {
                                ext_index = -1;
                                end = first_non_slash_end;
                            }
                        }
                    }
                    i -= 1;
                }
                if start as isize == end {
                    end = first_non_slash_end;
                } else if end == -1 {
                    end = chars.len() as isize;
                }
                return slice_chars(&chars, start, end.max(0) as usize);
            }
        }

        let mut i = chars.len() as isize - 1;
        while i >= 0 {
            if code_at(&chars, i as usize) == CHAR_FORWARD_SLASH {
                if !matched_slash {
                    start = i as usize + 1;
                    break;
                }
            } else if end == -1 {
                matched_slash = false;
                end = i + 1;
            }
            i -= 1;
        }

        if end == -1 {
            return String::new();
        }
        slice_chars(&chars, start, end as usize)
    }

    /// Returns the extension of a POSIX path, including the leading dot.
    pub fn extname(path: &str) -> String {
        let chars = to_chars(path);
        let mut start_dot: isize = -1;
        let mut start_part = 0usize;
        let mut end: isize = -1;
        let mut matched_slash = true;
        let mut pre_dot_state: i32 = 0;

        let mut i = chars.len() as isize - 1;
        while i >= 0 {
            let code = code_at(&chars, i as usize);
            if code == CHAR_FORWARD_SLASH {
                if !matched_slash {
                    start_part = i as usize + 1;
                    break;
                }
                i -= 1;
                continue;
            }
            if end == -1 {
                matched_slash = false;
                end = i + 1;
            }
            if code == CHAR_DOT {
                if start_dot == -1 {
                    start_dot = i;
                } else if pre_dot_state != 1 {
                    pre_dot_state = 1;
                }
            } else if start_dot != -1 {
                pre_dot_state = -1;
            }
            i -= 1;
        }

        if start_dot == -1
            || end == -1
            || pre_dot_state == 0
            || (pre_dot_state == 1
                && start_dot == end - 1
                && start_dot == start_part as isize + 1)
        {
            return String::new();
        }
        slice_chars(&chars, start_dot as usize, end as usize)
    }

    /// Formats a parsed POSIX path back into a string.
    pub fn format(path_object: &ParsedPath) -> String {
        format_path("/", path_object)
    }

    /// Splits a POSIX path into root, directory, base, extension and name.
    pub fn parse(path: &str) -> ParsedPath {
        let mut ret = ParsedPath::default();
        if path.is_empty() {
            return ret;
        }
        let chars = to_chars(path);
        let len = chars.len();
        let is_absolute = code_at(&chars, 0) == CHAR_FORWARD_SLASH;
        let start = if is_absolute {
            ret.root = "/".to_string();
            1usize
        } else {
            0usize
        };

        let mut start_dot: isize = -1;
        let mut start_part = 0usize;
        let mut end: isize = -1;
        let mut matched_slash = true;
        let mut pre_dot_state: i32 = 0;
        let mut i = len as isize - 1;
        while i >= start as isize {
            let code = code_at(&chars, i as usize);
            if code == CHAR_FORWARD_SLASH {
                if !matched_slash {
                    start_part = i as usize + 1;
                    break;
                }
                i -= 1;
                continue;
            }
            if end == -1 {
                matched_slash = false;
                end = i + 1;
            }
            if code == CHAR_DOT {
                if start_dot == -1 {
                    start_dot = i;
                } else if pre_dot_state != 1 {
                    pre_dot_state = 1;
                }
            } else if start_dot != -1 {
                pre_dot_state = -1;
            }
            i -= 1;
        }

        if end != -1 {
            let base_start = if start_part == 0 && is_absolute {
                1
            } else {
                start_part
            };
            if start_dot == -1
                || pre_dot_state == 0
                || (pre_dot_state == 1
                    && start_dot == end - 1
                    && start_dot == start_part as isize + 1)
            {
                let base = slice_chars(&chars, base_start, end as usize);
                ret.base = base.clone();
                ret.name = base;
            } else {
                ret.name = slice_chars(&chars, base_start, start_dot as usize);
                ret.base = slice_chars(&chars, base_start, end as usize);
                ret.ext = slice_chars(&chars, start_dot as usize, end as usize);
            }
        }

        if start_part > 0 {
            ret.dir = slice_chars(&chars, 0, start_part - 1);
        } else if is_absolute {
            ret.dir = "/".to_string();
        }
        ret
    }
}

/// Returns true when the target platform uses Windows path rules.
pub fn is_windows() -> bool {
    platform::is_windows()
}

/// Normalizes a path with the rules of the current platform.
pub fn normalize(path: &str) -> String {
    if is_windows() {
        win32::normalize(path)
    } else {
        posix::normalize(path)
    }
}

/// Returns true when the path is absolute on the current platform.
pub fn is_absolute(path: &str) -> bool {
    if is_windows() {
        win32::is_absolute(path)
    } else {
        posix::is_absolute(path)
    }
}

/// Joins path segments with the current platform rules.
pub fn join<I, S>(paths: I) -> String
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let paths: Vec<String> = paths
        .into_iter()
        .map(|path| path.as_ref().to_string())
        .collect();
    if is_windows() {
        win32::join(paths)
    } else {
        posix::join(paths)
    }
}

/// Resolves path segments into an absolute path for the current platform.
pub fn resolve<I, S>(path_segments: I) -> String
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let segments: Vec<String> = path_segments
        .into_iter()
        .map(|segment| segment.as_ref().to_string())
        .collect();
    if is_windows() {
        win32::resolve(segments)
    } else {
        posix::resolve(segments)
    }
}

/// Returns the relative path from `from` to `to` with the current platform rules.
pub fn relative(from: &str, to: &str) -> String {
    if is_windows() {
        win32::relative(from, to)
    } else {
        posix::relative(from, to)
    }
}

/// Returns the directory name with the current platform rules.
pub fn dirname(path: &str) -> String {
    if is_windows() {
        win32::dirname(path)
    } else {
        posix::dirname(path)
    }
}

/// Returns the base name with the current platform rules.
pub fn basename(path: &str, suffix: Option<&str>) -> String {
    if is_windows() {
        win32::basename(path, suffix)
    } else {
        posix::basename(path, suffix)
    }
}

/// Returns the extension with the current platform rules.
pub fn extname(path: &str) -> String {
    if is_windows() {
        win32::extname(path)
    } else {
        posix::extname(path)
    }
}

/// Formats a parsed path with the current platform separator.
pub fn format(path_object: &ParsedPath) -> String {
    if is_windows() {
        win32::format(path_object)
    } else {
        posix::format(path_object)
    }
}

/// Splits a path with the current platform rules.
pub fn parse(path: &str) -> ParsedPath {
    if is_windows() {
        win32::parse(path)
    } else {
        posix::parse(path)
    }
}

/// Converts a path to a namespaced path with the current platform rules.
pub fn to_namespaced_path(path: &str) -> String {
    if is_windows() {
        win32::to_namespaced_path(path)
    } else {
        posix::to_namespaced_path(path)
    }
}

/// Returns the path separator of the current platform.
pub fn sep() -> char {
    if is_windows() {
        win32::SEP
    } else {
        posix::SEP
    }
}

/// Returns the path list delimiter of the current platform.
pub fn delimiter() -> char {
    if is_windows() {
        win32::DELIMITER
    } else {
        posix::DELIMITER
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn win32_resolve_and_normalize() {
        assert_eq!(win32::normalize(""), ".");
        assert_eq!(win32::normalize("/"), "\\");
        assert_eq!(win32::normalize("C:\\temp\\\\foo\\bar\\..\\"), "C:\\temp\\foo\\");
        assert_eq!(win32::normalize("C:\\"), "C:\\");
        assert_eq!(win32::normalize("C:foo\\..\\bar"), "C:bar");
        assert_eq!(win32::normalize("//server/share"), "\\\\server\\share\\");
        assert_eq!(win32::normalize("C:\\foo\\..\\..\\bar"), "C:\\bar");
        assert!(win32::is_absolute("C:\\foo"));
        assert!(win32::is_absolute("/foo"));
        assert!(!win32::is_absolute("C:foo"));
        assert!(!win32::is_absolute(""));

        assert_eq!(win32::resolve(&["C:\\foo", "bar"]), "C:\\foo\\bar");
        assert_eq!(win32::resolve(&["C:\\foo\\bar", "..\\baz"]), "C:\\foo\\baz");
        assert_eq!(win32::resolve(&["C:\\foo", "D:\\bar"]), "D:\\bar");
        assert_eq!(win32::resolve(&["C:\\foo\\bar\\", "..\\..\\.."]), "C:\\");
    }

    #[test]
    fn win32_join_and_relative() {
        assert_eq!(win32::join(&["C:\\foo", "bar"]), "C:\\foo\\bar");
        assert_eq!(win32::join(&["//server", "share"]), "\\\\server\\share\\");
        assert_eq!(win32::join(&["a", "b"]), "a\\b");
        assert_eq!(win32::join(Vec::<&str>::new()), ".");
        assert_eq!(win32::join(&["", ""]), ".");

        assert_eq!(
            win32::relative("C:\\orandea\\test\\aaa", "C:\\orandea\\impl\\bbb"),
            "..\\..\\impl\\bbb"
        );
        assert_eq!(win32::relative("C:\\foo\\bar", "C:\\foo\\bar\\baz"), "baz");
        assert_eq!(win32::relative("C:\\foo\\bar", "C:\\foo\\bar"), "");
        assert_eq!(win32::relative("C:\\foo\\bar\\baz", "C:\\foo\\bar"), "..");
        assert_eq!(win32::relative("C:\\Foo\\Bar", "c:\\foo\\baz"), "..\\baz");
    }

    #[test]
    fn win32_dirname_basename_extname() {
        assert_eq!(win32::dirname("C:\\foo\\bar\\baz.txt"), "C:\\foo\\bar");
        assert_eq!(win32::dirname("C:\\foo"), "C:\\");
        assert_eq!(win32::dirname("C:\\"), "C:\\");
        assert_eq!(win32::dirname("C:foo"), "C:");
        assert_eq!(win32::dirname(""), ".");

        assert_eq!(win32::basename("C:\\foo\\bar.txt", None), "bar.txt");
        assert_eq!(win32::basename("C:\\foo\\bar.txt", Some(".txt")), "bar");
        assert_eq!(win32::basename("C:\\foo\\bar.txt", Some("txt")), "bar.");
        assert_eq!(win32::basename("C:\\", None), "");
        assert_eq!(win32::basename("C:\\foo\\bar\\", None), "bar");

        assert_eq!(win32::extname("C:\\foo\\bar.txt"), ".txt");
        assert_eq!(win32::extname("C:\\foo\\bar."), ".");
        assert_eq!(win32::extname("C:\\foo\\.bashrc"), "");
        assert_eq!(win32::extname("C:\\foo\\.."), "");
        assert_eq!(win32::extname("C:\\foo\\bar"), "");
    }

    #[test]
    fn win32_format_parse_and_namespaced_path() {
        let parsed = win32::parse("C:\\foo\\bar.txt");
        assert_eq!(
            parsed,
            ParsedPath {
                root: "C:\\".to_string(),
                dir: "C:\\foo".to_string(),
                base: "bar.txt".to_string(),
                ext: ".txt".to_string(),
                name: "bar".to_string(),
            }
        );
        assert_eq!(win32::format(&parsed), "C:\\foo\\bar.txt");
        assert_eq!(win32::parse(""), ParsedPath::default());

        let unc = win32::parse("\\\\server\\share\\file.txt");
        assert_eq!(unc.root, "\\\\server\\share\\");
        assert_eq!(unc.dir, "\\\\server\\share\\");
        assert_eq!(unc.base, "file.txt");
        assert_eq!(unc.ext, ".txt");
        assert_eq!(unc.name, "file");

        let root_only = win32::parse("C:\\");
        assert_eq!(root_only.root, "C:\\");
        assert_eq!(root_only.dir, "C:\\");
        assert_eq!(root_only.base, "");

        let formatted = win32::format(&ParsedPath {
            root: "C:\\".to_string(),
            dir: "".to_string(),
            base: "".to_string(),
            ext: "txt".to_string(),
            name: "bar".to_string(),
        });
        assert_eq!(formatted, "C:\\bar.txt");
        assert_eq!(win32::format(&ParsedPath::default()), "");

        assert_eq!(win32::to_namespaced_path("C:\\foo\\bar"), "\\\\?\\C:\\foo\\bar");
        assert_eq!(
            win32::to_namespaced_path("\\\\server\\share\\file"),
            "\\\\?\\UNC\\server\\share\\file"
        );
        assert_eq!(win32::to_namespaced_path(""), "");
    }

    #[test]
    fn posix_normalize_resolve_join_relative() {
        assert_eq!(posix::normalize("/foo/bar/../baz"), "/foo/baz");
        assert_eq!(posix::normalize("foo//bar/"), "foo/bar/");
        assert_eq!(posix::normalize(""), ".");
        assert_eq!(posix::normalize("/../"), "/");
        assert_eq!(posix::normalize("a/.."), ".");
        assert_eq!(posix::normalize("./"), "./");
        assert!(posix::is_absolute("/foo"));
        assert!(!posix::is_absolute("foo"));
        assert!(!posix::is_absolute(""));

        assert_eq!(
            posix::join(&["/foo", "bar", "baz/asdf", "quux", ".."]),
            "/foo/bar/baz/asdf"
        );
        assert_eq!(posix::join(Vec::<&str>::new()), ".");
        assert_eq!(posix::resolve(&["/foo/bar", "..", "baz"]), "/foo/baz");
        assert_eq!(posix::resolve(&["/foo", "bar"]), "/foo/bar");

        assert_eq!(
            posix::relative("/data/orandea/test/aaa", "/data/orandea/impl/bbb"),
            "../../impl/bbb"
        );
        assert_eq!(posix::relative("/foo/bar", "/foo/bar/baz"), "baz");
        assert_eq!(posix::relative("/foo/bar/baz", "/foo/bar"), "..");
        assert_eq!(posix::relative("/foo/bar", "/foo/bar"), "");
    }

    #[test]
    fn posix_dirname_basename_extname() {
        assert_eq!(posix::dirname("/foo/bar/baz.txt"), "/foo/bar");
        assert_eq!(posix::dirname("/foo"), "/");
        assert_eq!(posix::dirname("/"), "/");
        assert_eq!(posix::dirname(""), ".");
        assert_eq!(posix::dirname("foo"), ".");
        assert_eq!(posix::dirname("//foo"), "//");

        assert_eq!(posix::basename("/foo/bar.txt", None), "bar.txt");
        assert_eq!(posix::basename("/foo/bar.txt", Some(".txt")), "bar");
        assert_eq!(posix::basename("/foo/bar.txt", Some("txt")), "bar.");
        assert_eq!(posix::basename("/", None), "");
        assert_eq!(posix::basename("/foo/bar/", None), "bar");

        assert_eq!(posix::extname("/foo/bar.txt"), ".txt");
        assert_eq!(posix::extname("/foo/bar."), ".");
        assert_eq!(posix::extname("/foo/.bashrc"), "");
        assert_eq!(posix::extname("foo"), "");
    }

    #[test]
    fn posix_format_and_parse() {
        let parsed = posix::parse("/home/user/file.txt");
        assert_eq!(
            parsed,
            ParsedPath {
                root: "/".to_string(),
                dir: "/home/user".to_string(),
                base: "file.txt".to_string(),
                ext: ".txt".to_string(),
                name: "file".to_string(),
            }
        );
        assert_eq!(posix::format(&parsed), "/home/user/file.txt");

        assert_eq!(
            posix::parse("file.txt"),
            ParsedPath {
                root: "".to_string(),
                dir: "".to_string(),
                base: "file.txt".to_string(),
                ext: ".txt".to_string(),
                name: "file".to_string(),
            }
        );
        let root = posix::parse("/");
        assert_eq!(root.root, "/");
        assert_eq!(root.dir, "/");
        assert_eq!(root.base, "");
        assert_eq!(posix::parse(""), ParsedPath::default());

        assert_eq!(
            posix::format(&ParsedPath {
                root: "/".to_string(),
                dir: "".to_string(),
                base: "".to_string(),
                ext: "txt".to_string(),
                name: "file".to_string(),
            }),
            "/file.txt"
        );
        assert_eq!(posix::to_namespaced_path("/foo/bar"), "/foo/bar");
    }

    #[test]
    fn platform_dispatch_matches_target() {
        assert_eq!(is_windows(), platform::is_windows());
        if is_windows() {
            assert_eq!(sep(), '\\');
            assert_eq!(delimiter(), ';');
            assert_eq!(normalize("C:\\foo\\..\\bar"), "C:\\bar");
        } else {
            assert_eq!(sep(), '/');
            assert_eq!(delimiter(), ':');
            assert_eq!(normalize("/foo/../bar"), "/bar");
        }
    }
}

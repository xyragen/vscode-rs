// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/comparers.ts.
//!
//! The TypeScript code uses `Intl.Collator` with the `numeric` option. Rust has no locale
//! collator in the standard library, so the collation is done with a deterministic natural
//! comparison: case is folded for the base and accent insensitive variants, common Latin accents
//! are stripped, and digit runs are compared by numeric value. Equal numeric values are
//! disambiguated by length or by code unit order, same as the original code.

use std::cmp::Ordering;
use std::path::MAIN_SEPARATOR;

/// Compares filenames without distinguishing the name from the extension. Disambiguates by code
/// unit comparison when only the numeric formatting differs. The `case_sensitive` argument is kept
/// for API parity; the base collator ignores case in the TypeScript code too.
pub fn compare_file_names(one: Option<&str>, other: Option<&str>, case_sensitive: bool) -> i32 {
    let _ = case_sensitive;
    let a = one.unwrap_or("");
    let b = other.unwrap_or("");
    let result = base_numeric_compare(a, b);

    // A numeric comparison treats `foo1` and `foo01` as equal. Disambiguate.
    if result == 0 && a != b {
        return if a < b { -1 } else { 1 };
    }

    result
}

/// Compares full filenames without grouping by case.
pub fn compare_file_names_default(one: Option<&str>, other: Option<&str>) -> i32 {
    let one = one.unwrap_or("");
    let other = other.unwrap_or("");
    compare_and_disambiguate_by_length(one, other, false)
}

/// Compares full filenames grouping uppercase names before lowercase.
pub fn compare_file_names_upper(one: Option<&str>, other: Option<&str>) -> i32 {
    let one = one.unwrap_or("");
    let other = other.unwrap_or("");
    let result = compare_case_upper_first(one, other);
    if result != 0 {
        return result;
    }
    compare_and_disambiguate_by_length(one, other, false)
}

/// Compares full filenames grouping lowercase names before uppercase.
pub fn compare_file_names_lower(one: Option<&str>, other: Option<&str>) -> i32 {
    let one = one.unwrap_or("");
    let other = other.unwrap_or("");
    let result = compare_case_lower_first(one, other);
    if result != 0 {
        return result;
    }
    compare_and_disambiguate_by_length(one, other, false)
}

/// Compares full filenames by code unit value.
pub fn compare_file_names_unicode(one: Option<&str>, other: Option<&str>) -> i32 {
    let one = one.unwrap_or("");
    let other = other.unwrap_or("");
    if one == other {
        return 0;
    }
    if one < other {
        -1
    } else {
        1
    }
}

/// Compares filenames by extension, then by name. Disambiguates by code unit comparison.
pub fn compare_file_extensions(one: Option<&str>, other: Option<&str>) -> i32 {
    let (one_name, one_extension) = extract_name_and_extension(one, false);
    let (other_name, other_extension) = extract_name_and_extension(other, false);

    let mut result = base_numeric_compare(&one_extension, &other_extension);
    if result == 0 {
        if one_extension != other_extension {
            return if one_extension < other_extension { -1 } else { 1 };
        }

        result = base_numeric_compare(&one_name, &other_name);
        if result == 0 && one_name != other_name {
            return if one_name < other_name { -1 } else { 1 };
        }
    }
    result
}

/// Compares filenames by extension, then by full filename. Mixes case.
pub fn compare_file_extensions_default(one: Option<&str>, other: Option<&str>) -> i32 {
    let one = one.unwrap_or("");
    let other = other.unwrap_or("");
    let one_extension = extract_extension(one);
    let other_extension = extract_extension(other);

    let result = compare_and_disambiguate_by_length(&one_extension, &other_extension, true);
    if result != 0 {
        return result;
    }
    compare_and_disambiguate_by_length(one, other, false)
}

/// Compares filenames by extension, then case, then full filename. Uppercase names come first.
pub fn compare_file_extensions_upper(one: Option<&str>, other: Option<&str>) -> i32 {
    let one = one.unwrap_or("");
    let other = other.unwrap_or("");
    let one_extension = extract_extension(one);
    let other_extension = extract_extension(other);

    let result = compare_and_disambiguate_by_length(&one_extension, &other_extension, true);
    if result != 0 {
        return result;
    }
    let result = compare_case_upper_first(one, other);
    if result != 0 {
        return result;
    }
    compare_and_disambiguate_by_length(one, other, false)
}

/// Compares filenames by extension, then case, then full filename. Lowercase names come first.
pub fn compare_file_extensions_lower(one: Option<&str>, other: Option<&str>) -> i32 {
    let one = one.unwrap_or("");
    let other = other.unwrap_or("");
    let one_extension = extract_extension(one);
    let other_extension = extract_extension(other);

    let result = compare_and_disambiguate_by_length(&one_extension, &other_extension, true);
    if result != 0 {
        return result;
    }
    let result = compare_case_lower_first(one, other);
    if result != 0 {
        return result;
    }
    compare_and_disambiguate_by_length(one, other, false)
}

/// Compares filenames by case-insensitive extension code units, then by full filename code units.
pub fn compare_file_extensions_unicode(one: Option<&str>, other: Option<&str>) -> i32 {
    let one = one.unwrap_or("");
    let other = other.unwrap_or("");
    let one_extension = extract_extension(one).to_lowercase();
    let other_extension = extract_extension(other).to_lowercase();

    if one_extension != other_extension {
        return if one_extension < other_extension { -1 } else { 1 };
    }

    if one != other {
        return if one < other { -1 } else { 1 };
    }

    0
}

/// Extracts the name and extension from a full filename. With `dotfiles_as_names` a dotfile is
/// treated as a name without extension.
pub fn extract_name_and_extension(value: Option<&str>, dotfiles_as_names: bool) -> (String, String) {
    let value = value.unwrap_or("");
    let (name, extension) = match value.rfind('.') {
        Some(index) => (value[..index].to_string(), value[index + 1..].to_string()),
        None => (value.to_string(), String::new()),
    };

    if dotfiles_as_names && ((name.is_empty() && !extension.is_empty()) || name.starts_with('.')) {
        return (format!("{}.{}", name, extension), String::new());
    }

    (name, extension)
}

/// Extracts the extension from a full filename. Dotfiles have no extension.
pub fn extract_extension(value: &str) -> String {
    let (name, extension) = extract_name_and_extension(Some(value), false);
    if !name.is_empty() && !name.starts_with('.') && !extension.is_empty() {
        extension
    } else {
        String::new()
    }
}

fn compare_and_disambiguate_by_length(one: &str, other: &str, accent_insensitive: bool) -> i32 {
    let result = numeric_compare(one, other, false, accent_insensitive);
    if result != 0 {
        return result;
    }

    // In a numeric comparison, `foo1` and `foo01` compare as equal. Shorter first.
    if one.len() != other.len() {
        return if one.len() < other.len() { -1 } else { 1 };
    }

    0
}

fn base_numeric_compare(one: &str, other: &str) -> i32 {
    numeric_compare(one, other, true, true)
}

fn starts_with_lower(string: &str) -> bool {
    match string.chars().next() {
        Some(character) => character.to_uppercase().to_string() != character.to_string(),
        None => false,
    }
}

fn starts_with_upper(string: &str) -> bool {
    match string.chars().next() {
        Some(character) => character.to_lowercase().to_string() != character.to_string(),
        None => false,
    }
}

/// Compares the case of the strings: lowercase before uppercase.
fn compare_case_lower_first(one: &str, other: &str) -> i32 {
    if starts_with_lower(one) && starts_with_upper(other) {
        return -1;
    }
    if starts_with_upper(one) && starts_with_lower(other) {
        return 1;
    }
    0
}

/// Compares the case of the strings: uppercase before lowercase.
fn compare_case_upper_first(one: &str, other: &str) -> i32 {
    if starts_with_upper(one) && starts_with_lower(other) {
        return -1;
    }
    if starts_with_lower(one) && starts_with_upper(other) {
        return 1;
    }
    0
}

fn compare_path_components(one: &str, other: &str, case_sensitive: bool) -> i32 {
    let (one, other) = if case_sensitive {
        (one.to_string(), other.to_string())
    } else {
        (one.to_lowercase(), other.to_lowercase())
    };

    if one == other {
        return 0;
    }
    if one < other {
        -1
    } else {
        1
    }
}

/// Compares two paths component by component. The last component is compared as a filename.
pub fn compare_paths(one: &str, other: &str, case_sensitive: bool) -> i32 {
    let one_parts: Vec<&str> = one.split(MAIN_SEPARATOR).collect();
    let other_parts: Vec<&str> = other.split(MAIN_SEPARATOR).collect();

    let last_one = one_parts.len() - 1;
    let last_other = other_parts.len() - 1;

    let mut index = 0;
    loop {
        let end_one = index == last_one;
        let end_other = index == last_other;
        if end_one && end_other {
            return compare_file_names(
                Some(one_parts[index]),
                Some(other_parts[index]),
                case_sensitive,
            );
        }
        if end_one {
            return -1;
        }
        if end_other {
            return 1;
        }

        let result = compare_path_components(one_parts[index], other_parts[index], case_sensitive);
        if result != 0 {
            return result;
        }
        index += 1;
    }
}

/// Compares two values for a search with the given query. Prefix matches come first, then suffix
/// matches, then filename comparison, then plain code unit order.
pub fn compare_anything(one: &str, other: &str, look_for: &str) -> i32 {
    let element_a_name = one.to_lowercase();
    let element_b_name = other.to_lowercase();

    let prefix_compare = compare_by_prefix(one, other, look_for);
    if prefix_compare != 0 {
        return prefix_compare;
    }

    let element_a_suffix = element_a_name.ends_with(look_for);
    let element_b_suffix = element_b_name.ends_with(look_for);
    if element_a_suffix != element_b_suffix {
        return if element_a_suffix { -1 } else { 1 };
    }

    let result = compare_file_names(
        Some(&element_a_name),
        Some(&element_b_name),
        false,
    );
    if result != 0 {
        return result;
    }

    match element_a_name.cmp(&element_b_name) {
        Ordering::Less => -1,
        Ordering::Greater => 1,
        Ordering::Equal => 0,
    }
}

/// Compares prefix matches: matching values first, shorter matches before longer ones.
pub fn compare_by_prefix(one: &str, other: &str, look_for: &str) -> i32 {
    let element_a_name = one.to_lowercase();
    let element_b_name = other.to_lowercase();

    let element_a_prefix = element_a_name.starts_with(look_for);
    let element_b_prefix = element_b_name.starts_with(look_for);
    if element_a_prefix != element_b_prefix {
        return if element_a_prefix { -1 } else { 1 };
    } else if element_a_prefix && element_b_prefix {
        if element_a_name.len() < element_b_name.len() {
            return -1;
        }
        if element_a_name.len() > element_b_name.len() {
            return 1;
        }
    }

    0
}

fn fold_base_character(character: char) -> char {
    if !character.is_ascii() {
        if let Some(mapped) = fold_latin_accent(character) {
            return mapped.to_lowercase().next().unwrap_or(mapped);
        }
    }
    character.to_lowercase().next().unwrap_or(character)
}

fn fold_latin_accent(character: char) -> Option<char> {
    let lower = character.to_lowercase().next()?;
    let mapped = match lower {
        '\u{00E0}' | '\u{00E1}' | '\u{00E2}' | '\u{00E3}' | '\u{00E4}' | '\u{00E5}' | '\u{0101}'
        | '\u{0103}' | '\u{0105}' => 'a',
        '\u{00E7}' | '\u{0107}' | '\u{0109}' | '\u{010B}' | '\u{010D}' => 'c',
        '\u{00E8}' | '\u{00E9}' | '\u{00EA}' | '\u{00EB}' | '\u{0113}' | '\u{0115}' | '\u{0117}'
        | '\u{0119}' | '\u{011B}' => 'e',
        '\u{00EC}' | '\u{00ED}' | '\u{00EE}' | '\u{00EF}' | '\u{0129}' | '\u{012B}' | '\u{012D}'
        | '\u{012F}' | '\u{0131}' => 'i',
        '\u{00F1}' | '\u{0144}' | '\u{0146}' | '\u{0148}' => 'n',
        '\u{00F2}' | '\u{00F3}' | '\u{00F4}' | '\u{00F5}' | '\u{00F6}' | '\u{00F8}' | '\u{014D}'
        | '\u{014F}' | '\u{0151}' => 'o',
        '\u{0159}' | '\u{015B}' | '\u{015D}' | '\u{015F}' | '\u{0161}' => 's',
        '\u{00F9}' | '\u{00FA}' | '\u{00FB}' | '\u{00FC}' | '\u{0169}' | '\u{016B}' | '\u{016D}'
        | '\u{016F}' | '\u{0171}' | '\u{0173}' => 'u',
        '\u{00FD}' | '\u{00FF}' | '\u{0177}' | '\u{0178}' => 'y',
        '\u{0155}' | '\u{0157}' => 'r',
        '\u{0165}' | '\u{0167}' => 't',
        '\u{017A}' | '\u{017C}' | '\u{017E}' => 'z',
        '\u{0140}' | '\u{013A}' | '\u{013C}' | '\u{013E}' => 'l',
        '\u{00DF}' => 's',
        _ => return None,
    };
    Some(mapped)
}

fn numeric_compare(one: &str, other: &str, case_insensitive: bool, accent_insensitive: bool) -> i32 {
    let normalize = |value: &str| -> Vec<char> {
        value
            .chars()
            .map(|character| {
                if accent_insensitive {
                    fold_base_character(character)
                } else if case_insensitive {
                    character.to_lowercase().next().unwrap_or(character)
                } else {
                    character
                }
            })
            .collect()
    };

    let one_chars = normalize(one);
    let other_chars = normalize(other);

    let mut one_index = 0;
    let mut other_index = 0;

    loop {
        match (one_chars.get(one_index), other_chars.get(other_index)) {
            (None, None) => return 0,
            (None, Some(_)) => return -1,
            (Some(_), None) => return 1,
            (Some(&one_char), Some(&other_char)) => {
                if one_char.is_ascii_digit() && other_char.is_ascii_digit() {
                    let one_start = one_index;
                    while one_index < one_chars.len() && one_chars[one_index].is_ascii_digit() {
                        one_index += 1;
                    }
                    let other_start = other_index;
                    while other_index < other_chars.len() && other_chars[other_index].is_ascii_digit() {
                        other_index += 1;
                    }

                    let one_digits: String = one_chars[one_start..one_index].iter().collect();
                    let other_digits: String = other_chars[other_start..other_index].iter().collect();
                    let one_trimmed = one_digits.trim_start_matches('0');
                    let other_trimmed = other_digits.trim_start_matches('0');

                    if one_trimmed.len() != other_trimmed.len() {
                        return if one_trimmed.len() < other_trimmed.len() {
                            -1
                        } else {
                            1
                        };
                    }
                    match one_trimmed.cmp(other_trimmed) {
                        Ordering::Less => return -1,
                        Ordering::Greater => return 1,
                        Ordering::Equal => {}
                    }
                } else {
                    if one_char != other_char {
                        return if one_char < other_char { -1 } else { 1 };
                    }
                    one_index += 1;
                    other_index += 1;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_base_compare_disambiguates_numbers() {
        assert_eq!(compare_file_names(Some("a"), Some("b"), false), -1);
        assert_eq!(compare_file_names(Some("b"), Some("a"), false), 1);
        assert_eq!(compare_file_names(Some("same"), Some("same"), false), 0);
        assert_eq!(compare_file_names(Some("foo1"), Some("foo2"), false), -1);
        assert_eq!(compare_file_names(Some("foo1"), Some("foo01"), false), 1);
        assert_eq!(compare_file_names(None, None, false), 0);
    }

    #[test]
    fn case_grouping_variants() {
        assert_eq!(compare_file_names_upper(Some("a.txt"), Some("B.txt")), 1);
        assert_eq!(compare_file_names_lower(Some("a.txt"), Some("B.txt")), -1);
        assert_eq!(compare_file_names_default(Some("a.txt"), Some("B.txt")), 1);
        assert_eq!(compare_file_names_unicode(Some("A"), Some("a")), -1);
        assert_eq!(compare_file_names_unicode(Some("a"), Some("a")), 0);
    }

    #[test]
    fn extension_extraction() {
        assert_eq!(extract_name_and_extension(Some("a.ts"), false), ("a".to_string(), "ts".to_string()));
        assert_eq!(extract_name_and_extension(Some("a.b.ts"), false), ("a.b".to_string(), "ts".to_string()));
        assert_eq!(extract_name_and_extension(Some("Makefile"), false), ("Makefile".to_string(), String::new()));
        assert_eq!(extract_name_and_extension(Some(".gitignore"), false), (String::new(), "gitignore".to_string()));
        assert_eq!(
            extract_name_and_extension(Some(".gitignore"), true),
            (".gitignore".to_string(), String::new())
        );
        assert_eq!(extract_name_and_extension(Some(".config.json"), true), (".config.json".to_string(), String::new()));

        assert_eq!(extract_extension("a.ts"), "ts");
        assert_eq!(extract_extension("Makefile"), "");
        assert_eq!(extract_extension(".gitignore"), "");
        assert_eq!(extract_extension("a."), "");
    }

    #[test]
    fn extension_comparison() {
        assert_eq!(compare_file_extensions(Some("a.ts"), Some("b.js")), 1);
        assert_eq!(compare_file_extensions(Some("a.js"), Some("a.ts")), -1);
        assert_eq!(compare_file_extensions(Some("b.ts"), Some("a.ts")), 1);
        assert_eq!(compare_file_extensions_default(Some("a.TS"), Some("b.js")), 1);
        assert_eq!(compare_file_extensions_lower(Some("a.ts"), Some("B.ts")), -1);
        assert_eq!(compare_file_extensions_upper(Some("a.ts"), Some("B.ts")), 1);
        assert_eq!(compare_file_extensions_unicode(Some("a.TS"), Some("b.ts")), -1);
        assert_eq!(compare_file_extensions_unicode(Some("a.ts"), Some("a.ts")), 0);
    }

    #[test]
    fn path_comparison() {
        assert_eq!(compare_paths("/a/b", "/a/c", false), -1);
        assert_eq!(compare_paths("/a/c", "/a/b", false), 1);
        assert_eq!(compare_paths("/a/b", "/a/b", false), 0);
        assert_eq!(compare_paths("/a", "/a/b", false), -1);
        assert_eq!(compare_paths("/B/x", "/a/x", true), -1);
        assert_eq!(compare_paths("/B/x", "/a/x", false), 1);
        assert_eq!(compare_paths("/B", "/a", true), 1);
    }

    #[test]
    fn anything_and_prefix_comparison() {
        assert_eq!(compare_by_prefix("abc", "abcd", "abc"), -1);
        assert_eq!(compare_by_prefix("abcd", "abc", "abc"), 1);
        assert_eq!(compare_by_prefix("abc", "xyz", "a"), -1);

        assert_eq!(compare_anything("abc", "xabc", "ab"), -1);
        assert_eq!(compare_anything("xab", "cabx", "ab"), -1);
        assert_eq!(compare_anything("abc", "abc", "abc"), 0);
    }
}

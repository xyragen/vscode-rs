// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/search.ts.

use crate::common::strings;

fn validate_specific_special_character(first_match: &str, pattern: &str, special_character: char) -> bool {
    let does_contain_special_character =
        first_match.contains(special_character) && pattern.contains(special_character);
    does_contain_special_character
        && first_match.split(special_character).count() == pattern.split(special_character).count()
}

fn replace_first_character(pattern: &str, uppercase: bool) -> String {
    let mut chars = pattern.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let rest = chars.as_str();
    let converted = if uppercase {
        first.to_uppercase().to_string()
    } else {
        first.to_lowercase().to_string()
    };
    format!("{converted}{rest}")
}

fn build_replace_string_for_specific_special_character(
    first_match: &str,
    pattern: &str,
    special_character: char,
) -> String {
    let split_pattern: Vec<&str> = pattern.split(special_character).collect();
    let split_match: Vec<&str> = first_match.split(special_character).collect();
    let mut replace_string = String::new();
    for (index, split_value) in split_pattern.iter().enumerate() {
        let matched = split_match.get(index).copied().unwrap_or("");
        let matches = [matched.to_string()];
        replace_string.push_str(&build_replace_string_with_case_preserved(
            Some(&matches),
            split_value,
        ));
        replace_string.push(special_character);
    }
    replace_string.pop();
    replace_string
}

/// Builds the replacement string using the casing of the matched text.
pub fn build_replace_string_with_case_preserved(
    matches: Option<&[String]>,
    pattern: &str,
) -> String {
    let Some(matches) = matches else {
        return pattern.to_string();
    };
    if matches.is_empty() || matches[0].is_empty() {
        return pattern.to_string();
    }

    let first_match = &matches[0];
    let contains_hyphens = validate_specific_special_character(first_match, pattern, '-');
    let contains_underscores = validate_specific_special_character(first_match, pattern, '_');
    if contains_hyphens && !contains_underscores {
        return build_replace_string_for_specific_special_character(first_match, pattern, '-');
    } else if !contains_hyphens && contains_underscores {
        return build_replace_string_for_specific_special_character(first_match, pattern, '_');
    }

    if first_match.to_uppercase() == *first_match {
        return pattern.to_uppercase();
    } else if first_match.to_lowercase() == *first_match {
        return pattern.to_lowercase();
    }

    let Some(first_character) = first_match.chars().next() else {
        return pattern.to_string();
    };
    let first_character_string = first_character.to_string();
    if strings::contains_uppercase_character(&first_character_string, false) && !pattern.is_empty()
    {
        return replace_first_character(pattern, true);
    }
    if first_character.to_uppercase().to_string() != first_character_string && !pattern.is_empty() {
        return replace_first_character(pattern, false);
    }

    pattern.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matches(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn preserves_upper_lower_and_capitalized_case() {
        assert_eq!(
            build_replace_string_with_case_preserved(Some(&matches(&["HELLO"])), "world"),
            "WORLD"
        );
        assert_eq!(
            build_replace_string_with_case_preserved(Some(&matches(&["hello"])), "World"),
            "world"
        );
        assert_eq!(
            build_replace_string_with_case_preserved(Some(&matches(&["Hello"])), "world"),
            "World"
        );
        assert_eq!(
            build_replace_string_with_case_preserved(Some(&matches(&["hello"])), "World"),
            "world"
        );
        assert_eq!(
            build_replace_string_with_case_preserved(Some(&matches(&["hELLO"])), "World"),
            "world"
        );
        assert_eq!(
            build_replace_string_with_case_preserved(Some(&matches(&["Hello"])), "World"),
            "World"
        );
    }

    #[test]
    fn falls_back_to_pattern() {
        assert_eq!(
            build_replace_string_with_case_preserved(None, "pattern"),
            "pattern"
        );
        assert_eq!(
            build_replace_string_with_case_preserved(Some(&[]), "pattern"),
            "pattern"
        );
        assert_eq!(
            build_replace_string_with_case_preserved(Some(&matches(&[""])), "pattern"),
            "pattern"
        );
    }

    #[test]
    fn preserves_hyphen_and_underscore_segments() {
        assert_eq!(
            build_replace_string_with_case_preserved(
                Some(&matches(&["foo-bar"])),
                "baz-qux"
            ),
            "baz-qux"
        );
        assert_eq!(
            build_replace_string_with_case_preserved(
                Some(&matches(&["FOO-bar"])),
                "baz-qux"
            ),
            "BAZ-qux"
        );
        assert_eq!(
            build_replace_string_with_case_preserved(
                Some(&matches(&["foo_bar"])),
                "baz_qux"
            ),
            "baz_qux"
        );
        assert_eq!(
            build_replace_string_with_case_preserved(
                Some(&matches(&["Foo_Bar"])),
                "baz_qux"
            ),
            "Baz_Qux"
        );
        assert_eq!(
            build_replace_string_with_case_preserved(
                Some(&matches(&["foo-bar_baz"])),
                "a-b-c"
            ),
            "a-b-c"
        );
    }
}

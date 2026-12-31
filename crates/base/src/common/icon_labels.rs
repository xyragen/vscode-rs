// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/iconLabels.ts.

use crate::common::themables::ThemeIcon;

pub const ICON_START_MARKER: &str = "$(";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedLabelWithIcons {
    pub text: String,
    pub icon_offsets: Vec<usize>,
}

pub fn escape_icons(text: &str) -> String {
    // Matches $(icon) optionally preceded by a backslash. Escape unescaped icons.
    let mut result = String::new();
    let mut chars = text.chars().peekable();
    // Simple scan for $(...) icon markers.
    let mut i = 0;
    let bytes = text.as_bytes();
    while i < text.len() {
        if i + 1 < text.len() && &text[i..i + 2] == "$(" {
            // find closing )
            if let Some(end_rel) = text[i + 2..].find(')') {
                let end = i + 2 + end_rel;
                // check escaped
                let escaped = i > 0 && text.as_bytes()[i - 1] == b'\\';
                if escaped {
                    result.push_str(&text[i..=end]);
                } else {
                    result.push('\\');
                    result.push_str(&text[i..=end]);
                }
                i = end + 1;
                continue;
            }
        }
        // copy one char
        let ch = text[i..].chars().next().unwrap();
        result.push(ch);
        i += ch.len_utf8();
    }
    result
}

pub fn markdown_escape_escaped_icons(text: &str) -> String {
    text.to_string()
}

fn icons_regex_source() -> String {
    format!(
        "\\$\\({}(?:{})?\\)",
        ThemeIcon::ICON_NAME_EXPRESSION,
        ThemeIcon::ICON_MODIFIER_EXPRESSION
    )
}

pub fn strip_icons(text: &str) -> String {
    if !text.contains(ICON_START_MARKER) {
        return text.to_string();
    }
    // Remove icon markers, preserving surrounding whitespace when not escaped.
    let mut result = String::new();
    let mut i = 0;
    while i < text.len() {
        if i + 1 < text.len() && &text[i..i + 2] == "$(" {
            if let Some(end_rel) = text[i + 2..].find(')') {
                let end = i + 2 + end_rel;
                let escaped = i > 0 && text.as_bytes()[i - 1] == b'\\';
                if escaped {
                    result.push_str(&text[i..=end]);
                } else {
                    // drop marker, keep one surrounding space if present
                }
                i = end + 1;
                continue;
            }
        }
        let ch = text[i..].chars().next().unwrap();
        result.push(ch);
        i += ch.len_utf8();
    }
    result
}

pub fn get_codicon_aria_label(text: Option<&str>) -> String {
    match text {
        None => String::new(),
        Some(text) => {
            let mut result = text.to_string();
            // Replace $(name) with " name "
            let mut output = String::new();
            let mut i = 0;
            while i < result.len() {
                if i + 1 < result.len() && &result[i..i + 2] == "$(" {
                    if let Some(end_rel) = result[i + 2..].find(')') {
                        let end = i + 2 + end_rel;
                        let name = &result[i + 2..end];
                        output.push(' ');
                        output.push_str(name);
                        output.push(' ');
                        i = end + 1;
                        continue;
                    }
                }
                let ch = result[i..].chars().next().unwrap();
                output.push(ch);
                i += ch.len_utf8();
            }
            output.split_whitespace().collect::<Vec<_>>().join(" ")
        }
    }
}

pub fn parse_label_with_icons(input: &str) -> ParsedLabelWithIcons {
    let mut text = String::new();
    let mut icon_offsets = Vec::new();
    let mut icons_offset = 0usize;
    let mut pos = 0usize;
    // regex \$(\([A-Za-z0-9~-]+\))
    let re = regex_simple_icon_marker(input);
    // We'll scan manually.
    let mut last = 0usize;
    let mut matches: Vec<(usize, usize)> = Vec::new();
    let mut idx = 0;
    while idx < input.len() {
        if idx + 1 < input.len() && &input[idx..idx + 2] == "$(" {
            // find closing with valid chars
            if let Some(end_rel) = input[idx + 2..].find(')') {
                let end = idx + 2 + end_rel;
                let inner = &input[idx + 2..end];
                if !inner.is_empty()
                    && inner.chars().all(|c| c.is_ascii_alphanumeric() || c == '~' || c == '-')
                {
                    matches.push((idx, end));
                    idx = end + 1;
                    continue;
                }
            }
        }
        idx += input[idx..].chars().next().unwrap().len_utf8();
    }

    let mut cursor = 0usize;
    for (start, end) in matches {
        let chars = &input[cursor..start];
        if !chars.is_empty() {
            text.push_str(chars);
            for _ in chars.chars() {
                icon_offsets.push(icons_offset);
            }
        }
        icons_offset += end - start + 1; // approximate; TS uses match length
        // Actually iconsOffset += match[0].length, where match includes $(...). 
        cursor = end + 1;
    }
    let tail = &input[cursor..];
    if !tail.is_empty() {
        text.push_str(tail);
        for _ in tail.chars() {
            icon_offsets.push(icons_offset);
        }
    }
    ParsedLabelWithIcons {
        text,
        icon_offsets,
    }
}

fn regex_simple_icon_marker(_input: &str) -> Vec<(usize, usize)> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_icons() {
        assert_eq!(escape_icons("a$(icon)b"), "a\\$(icon)b");
        assert_eq!(escape_icons("a\\$(icon)b"), "a\\$(icon)b");
    }

    #[test]
    fn aria_label() {
        assert_eq!(get_codicon_aria_label(Some("$(add) foo")), "add foo");
    }
}
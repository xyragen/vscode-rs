// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/envfile.ts.

use std::collections::HashMap;

fn find_index_outside_quotes(text: &[char], predicate: impl Fn(char) -> bool) -> Option<usize> {
    let mut in_quote = false;
    let mut quote_char = '\0';
    let mut previous: Option<char> = None;

    for (index, character) in text.iter().copied().enumerate() {
        if in_quote {
            if character == quote_char && previous != Some('\\') {
                in_quote = false;
            }
        } else if character == '"' || character == '\'' || character == '`' {
            in_quote = true;
            quote_char = character;
        } else if predicate(character) {
            return Some(index);
        }
        previous = Some(character);
    }

    None
}

fn parse_line(line: &str) -> Option<(String, String)> {
    let mut line = line;
    if let Some(rest) = line.strip_prefix("export ") {
        line = rest.trim();
    }

    let chars: Vec<char> = line.chars().collect();
    let separator_index = find_index_outside_quotes(&chars, |character| {
        character == '=' || character == ':'
    })?;

    let key: String = chars[..separator_index].iter().collect();
    let key = key.trim().to_string();
    let value: String = chars[separator_index + 1..].iter().collect();
    let mut value = value.trim().to_string();

    let value_chars: Vec<char> = value.chars().collect();
    if let Some(comment_index) =
        find_index_outside_quotes(&value_chars, |character| character == '#')
    {
        value = value_chars[..comment_index]
            .iter()
            .collect::<String>()
            .trim()
            .to_string();
    }

    let value_chars: Vec<char> = value.chars().collect();
    if value_chars.len() >= 2 {
        let first = value_chars[0];
        let last = value_chars[value_chars.len() - 1];
        if (first == '"' && last == '"')
            || (first == '\'' && last == '\'')
            || (first == '`' && last == '`')
        {
            value = value_chars[1..value_chars.len() - 1].iter().collect();
            if first == '"' {
                value = value.replace("\\n", "\n").replace("\\r", "\r");
            }
        }
    }

    Some((key, value))
}

fn normalize_line_breaks(source: &str) -> String {
    let mut result = String::with_capacity(source.len());
    let mut chars = source.chars().peekable();
    while let Some(character) = chars.next() {
        if character == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            result.push('\n');
        } else {
            result.push(character);
        }
    }
    result
}

/// Parses a `.env` or `.envrc` file into a map of environment variables.
///
/// Lines with an empty key are ignored, matching the truthiness check in the TypeScript code.
pub fn parse_env_file(source: &str) -> HashMap<String, String> {
    let mut result = HashMap::new();
    let normalized = normalize_line_breaks(source);

    for line in normalized.split('\n') {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        if let Some((key, value)) = parse_line(line) {
            if !key.is_empty() {
                result.insert(key, value);
            }
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_simple_and_exported_entries() {
        let parsed = parse_env_file(
            "# comment\nFOO=bar\n\nexport BAZ = qux\nCOLON:value\nNO_SEPARATOR\n=emptykey\n",
        );
        assert_eq!(parsed.get("FOO").map(String::as_str), Some("bar"));
        assert_eq!(parsed.get("BAZ").map(String::as_str), Some("qux"));
        assert_eq!(parsed.get("COLON").map(String::as_str), Some("value"));
        assert_eq!(parsed.len(), 3);
        assert!(!parsed.contains_key(""));
        assert!(!parsed.contains_key("NO_SEPARATOR"));
    }

    #[test]
    fn parses_quotes_comments_and_line_breaks() {
        let parsed = parse_env_file(
            "A=\"hello world\" # trailing comment\r\nB='single quoted'\rC=`backtick`\nD=\"line1\\nline2\\r\"\nE=value#notcomment \"still\"#comment\n",
        );
        assert_eq!(parsed.get("A").map(String::as_str), Some("hello world"));
        assert_eq!(parsed.get("B").map(String::as_str), Some("single quoted"));
        assert_eq!(parsed.get("C").map(String::as_str), Some("backtick"));
        assert_eq!(parsed.get("D").map(String::as_str), Some("line1\nline2\r"));
        assert_eq!(parsed.get("E").map(String::as_str), Some("value"));
    }

    #[test]
    fn ignores_quoted_separators() {
        let parsed = parse_env_file("KEY=\"a:b=c#d\"\n");
        assert_eq!(parsed.get("KEY").map(String::as_str), Some("a:b=c#d"));
        assert_eq!(parsed.len(), 1);
    }
}

// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/console.ts.

use crate::common::equals::JsonValue;
use crate::common::json;
use crate::common::uri::URI;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IRemoteConsoleLog {
    pub type_: String,
    pub severity: String,
    pub arguments: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IStackArgument {
    pub stack: String,
}

#[derive(Debug, Clone)]
pub struct IStackFrame {
    pub uri: URI,
    pub line: u32,
    pub column: u32,
}

pub fn is_remote_console_log(value: &JsonValue) -> bool {
    if let JsonValue::Object(entries) = value {
        let has_type = entries
            .iter()
            .any(|(key, value)| key == "type" && matches!(value, JsonValue::String(_)));
        let has_severity = entries
            .iter()
            .any(|(key, value)| key == "severity" && matches!(value, JsonValue::String(_)));
        return has_type && has_severity;
    }
    false
}

/// Parses a remote console entry. The returned arguments are JSON values and the stack is extracted
/// when the last argument is a stack marker.
pub fn parse(entry: &IRemoteConsoleLog) -> (Vec<JsonValue>, Option<String>) {
    let mut args = Vec::new();
    let mut stack = None;

    match json::parse(&entry.arguments) {
        Ok(JsonValue::Array(items)) => {
            let mut items = items;
            if let Some(JsonValue::Object(last)) = items.last() {
                if let Some((_, JsonValue::String(value))) =
                    last.iter().find(|(key, _)| key == "__$stack")
                {
                    stack = Some(value.clone());
                    items.pop();
                }
            }
            args = items;
        }
        _ => {
            args.push(JsonValue::String(
                "Unable to log remote console arguments".to_string(),
            ));
            args.push(JsonValue::String(entry.arguments.clone()));
        }
    }

    (args, stack)
}

pub fn get_first_frame_from_log(entry: &IRemoteConsoleLog) -> Option<IStackFrame> {
    let (_, stack) = parse(entry);
    get_first_frame_from_stack(stack.as_deref())
}

pub fn get_first_frame_from_stack(stack: Option<&str>) -> Option<IStackFrame> {
    let stack = stack?;
    let top_frame = stack.lines().next().unwrap_or(stack).trim();
    if top_frame.is_empty() {
        return None;
    }

    let at_index = top_frame.find("at ")?;
    let after_at = &top_frame[at_index + 3..];

    let path_start = after_at.char_indices().find_map(|(index, ch)| {
        if ch == '/' || ch == '\\' {
            Some(index)
        } else if ch.is_ascii_alphabetic()
            && after_at[index + ch.len_utf8()..].starts_with(':')
        {
            Some(index)
        } else {
            None
        }
    })?;

    let path_and_rest = after_at[path_start..].trim();
    let last_colon = path_and_rest.rfind(':')?;
    let column_text: String = path_and_rest[last_colon + 1..]
        .chars()
        .take_while(|ch| ch.is_ascii_digit())
        .collect();
    if column_text.is_empty() {
        return None;
    }

    let before_column = &path_and_rest[..last_colon];
    let second_colon = before_column.rfind(':')?;
    let line_text: String = before_column[second_colon + 1..]
        .chars()
        .take_while(|ch| ch.is_ascii_digit())
        .collect();
    if line_text.is_empty() {
        return None;
    }

    let path = &before_column[..second_colon];
    if path.is_empty() {
        return None;
    }

    let uri = URI::file(path).ok()?;
    Some(IStackFrame {
        uri,
        line: line_text.parse().ok()?,
        column: column_text.parse().ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_remote_console_logs() {
        let value = JsonValue::Object(vec![
            ("type".to_string(), JsonValue::String("log".to_string())),
            ("severity".to_string(), JsonValue::String("info".to_string())),
        ]);
        assert!(is_remote_console_log(&value));

        let invalid = JsonValue::Object(vec![("type".to_string(), JsonValue::Number(1.0))]);
        assert!(!is_remote_console_log(&invalid));
    }

    #[test]
    fn parses_arguments_and_stack() {
        let entry = IRemoteConsoleLog {
            type_: "log".to_string(),
            severity: "info".to_string(),
            arguments: r#"[1, {"__$stack":"at foo (/tmp/a.js:10:20)"}]"#.to_string(),
        };
        let (args, stack) = parse(&entry);
        assert_eq!(args.len(), 1);
        assert_eq!(stack.as_deref(), Some("at foo (/tmp/a.js:10:20)"));
    }

    #[test]
    fn extracts_first_frame() {
        let frame = get_first_frame_from_stack(Some("at foo (/tmp/a.js:10:20)")).unwrap();
        assert_eq!(frame.line, 10);
        assert_eq!(frame.column, 20);
        assert!(frame.uri.to_string(false).contains("/tmp/a.js"));
    }
}
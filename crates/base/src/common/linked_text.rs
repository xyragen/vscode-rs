// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/linkedText.ts.

use std::fmt;

/// A link with a label, target and optional title.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ILink {
    pub label: String,
    pub href: String,
    pub title: Option<String>,
}

/// Text or a link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkedTextNode {
    Text(String),
    Link(ILink),
}

impl LinkedTextNode {
    fn label(&self) -> &str {
        match self {
            LinkedTextNode::Text(text) => text,
            LinkedTextNode::Link(link) => &link.label,
        }
    }
}

/// Parsed text with links. `to_string` concatenates the labels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedText {
    pub nodes: Vec<LinkedTextNode>,
}

impl LinkedText {
    /// Creates linked text from already parsed nodes.
    pub fn new(nodes: Vec<LinkedTextNode>) -> Self {
        Self { nodes }
    }

    /// Returns the concatenated labels of all nodes.
    pub fn to_string_value(&self) -> String {
        self.nodes
            .iter()
            .map(|node| node.label())
            .collect::<Vec<_>>()
            .concat()
    }
}

impl fmt::Display for LinkedText {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.to_string_value())
    }
}

const SCHEMES: [&str; 4] = ["http://", "https://", "command:", "file:"];

fn scheme_length(chars: &[char], position: usize) -> Option<usize> {
    for scheme in SCHEMES {
        let scheme_chars: Vec<char> = scheme.chars().collect();
        if position + scheme_chars.len() <= chars.len()
            && scheme_chars
                .iter()
                .enumerate()
                .all(|(offset, scheme_char)| {
                    chars[position + offset].to_ascii_lowercase() == *scheme_char
                })
        {
            return Some(scheme_chars.len());
        }
    }
    None
}

fn try_match(chars: &[char], start: usize) -> Option<(usize, ILink)> {
    if chars.get(start) != Some(&'[') {
        return None;
    }

    let label_start = start + 1;
    let mut label_end = label_start;
    while label_end < chars.len() && chars[label_end] != ']' {
        label_end += 1;
    }
    if label_end >= chars.len() || label_end == label_start {
        return None;
    }
    if chars.get(label_end + 1) != Some(&'(') {
        return None;
    }

    let href_start = label_end + 2;
    let scheme = scheme_length(chars, href_start)?;
    let mut position = href_start + scheme;
    while position < chars.len()
        && chars[position] != ')'
        && !chars[position].is_whitespace()
    {
        position += 1;
    }
    if position == href_start + scheme {
        return None;
    }

    let href: String = chars[href_start..position].iter().collect();
    let label: String = chars[label_start..label_end].iter().collect();

    if chars.get(position) == Some(&')') {
        return Some((
            position + 1,
            ILink {
                label,
                href,
                title: None,
            },
        ));
    }

    if chars.get(position) == Some(&' ') {
        let quote = *chars.get(position + 1)?;
        if quote != '"' && quote != '\'' {
            return None;
        }
        let title_start = position + 2;
        let mut closing = title_start;
        while closing < chars.len() {
            if chars[closing] == quote && chars.get(closing + 1) == Some(&')') && closing > title_start {
                let title: String = chars[title_start..closing].iter().collect();
                return Some((
                    closing + 2,
                    ILink {
                        label,
                        href,
                        title: Some(title),
                    },
                ));
            }
            closing += 1;
        }
    }

    None
}

/// Parses text for links of the form `[label](href)` and `[label](href "title")`.
///
/// The href must start with `http://`, `https://`, `command:` or `file:` (case insensitive) and
/// must not contain whitespace or `)`.
pub fn parse_linked_text(text: &str) -> LinkedText {
    let chars: Vec<char> = text.chars().collect();
    let mut result = Vec::new();
    let mut text_start = 0;
    let mut index = 0;

    while index < chars.len() {
        if let Some((end, link)) = try_match(&chars, index) {
            if index > text_start {
                result.push(LinkedTextNode::Text(
                    chars[text_start..index].iter().collect(),
                ));
            }
            result.push(LinkedTextNode::Link(link));
            text_start = end;
            index = end;
        } else {
            index += 1;
        }
    }

    if text_start < chars.len() {
        result.push(LinkedTextNode::Text(
            chars[text_start..].iter().collect(),
        ));
    }

    LinkedText::new(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_links_and_text() {
        let parsed = parse_linked_text("Hello [link](https://example.com) world");
        assert_eq!(
            parsed.nodes,
            vec![
                LinkedTextNode::Text("Hello ".to_string()),
                LinkedTextNode::Link(ILink {
                    label: "link".to_string(),
                    href: "https://example.com".to_string(),
                    title: None,
                }),
                LinkedTextNode::Text(" world".to_string()),
            ]
        );
        assert_eq!(parsed.to_string(), "Hello link world");
    }

    #[test]
    fn parses_titles_and_all_schemes() {
        let parsed = parse_linked_text("[a](http://a.b \"title\") [b](command:foo 't') [c](FILE://x)");
        assert_eq!(parsed.nodes.len(), 5);
        match &parsed.nodes[0] {
            LinkedTextNode::Link(link) => {
                assert_eq!(link.label, "a");
                assert_eq!(link.href, "http://a.b");
                assert_eq!(link.title, Some("title".to_string()));
            }
            other => panic!("unexpected node {other:?}"),
        }
        match &parsed.nodes[1] {
            LinkedTextNode::Text(text) => assert_eq!(text, " "),
            other => panic!("unexpected node {other:?}"),
        }
        match &parsed.nodes[2] {
            LinkedTextNode::Link(link) => {
                assert_eq!(link.label, "b");
                assert_eq!(link.href, "command:foo");
                assert_eq!(link.title, Some("t".to_string()));
            }
            other => panic!("unexpected node {other:?}"),
        }
        match &parsed.nodes[4] {
            LinkedTextNode::Link(link) => {
                assert_eq!(link.label, "c");
                assert_eq!(link.href, "FILE://x");
                assert_eq!(link.title, None);
            }
            other => panic!("unexpected node {other:?}"),
        }
    }

    #[test]
    fn rejects_invalid_links() {
        let text = "[a](ftp://example.com) [b](https://example.com [c](https://example.com bad) tail";
        let parsed = parse_linked_text(text);
        assert_eq!(parsed.nodes.len(), 1);
        match &parsed.nodes[0] {
            LinkedTextNode::Text(value) => {
                assert_eq!(value, "[a](ftp://example.com) [b](https://example.com [c](https://example.com bad) tail");
            }
            other => panic!("unexpected node {other:?}"),
        }
        assert_eq!(parsed.to_string(), text);

        let empty = parse_linked_text("");
        assert!(empty.nodes.is_empty());
        assert_eq!(empty.to_string(), "");
    }
}

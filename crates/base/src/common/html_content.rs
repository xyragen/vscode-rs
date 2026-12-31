// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/htmlContent.ts.

use std::collections::HashMap;

use crate::common::equals::JsonValue;
use crate::common::icon_labels::escape_icons;
use crate::common::network::{matches_some_scheme, schemas};
use crate::common::resources::{dirname, is_equal, resolve_path};
use crate::common::uri::{encode_uri_component, URI, UriComponents, UriState};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkdownStringTrustedOptions {
    pub enabled_commands: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkdownStringIsTrusted {
    Bool(bool),
    Trusted(MarkdownStringTrustedOptions),
}

#[derive(Debug, Clone)]
pub struct MarkdownStringOptions {
    pub is_trusted: Option<MarkdownStringIsTrusted>,
    pub support_theme_icons: bool,
    pub support_html: bool,
    pub support_alert_syntax: bool,
}

impl Default for MarkdownStringOptions {
    fn default() -> Self {
        Self {
            is_trusted: Some(MarkdownStringIsTrusted::Bool(false)),
            support_theme_icons: false,
            support_html: false,
            support_alert_syntax: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IMarkdownString {
    pub value: String,
    pub is_trusted: Option<MarkdownStringIsTrusted>,
    pub support_theme_icons: Option<bool>,
    pub support_html: Option<bool>,
    pub support_alert_syntax: Option<bool>,
    pub base_uri: Option<UriComponents>,
    pub uris: Option<HashMap<String, UriComponents>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkdownStringTextNewlineStyle {
    Paragraph = 0,
    Break = 1,
}

#[derive(Debug, Clone)]
pub struct MarkdownString {
    pub value: String,
    pub is_trusted: Option<MarkdownStringIsTrusted>,
    pub support_theme_icons: Option<bool>,
    pub support_html: Option<bool>,
    pub support_alert_syntax: Option<bool>,
    pub base_uri: Option<URI>,
    pub uris: Option<HashMap<String, UriComponents>>,
}

impl MarkdownString {
    pub fn new(
        value: impl Into<String>,
        is_trusted_or_options: MarkdownStringInit,
    ) -> Self {
        let value = value.into();
        // Throw on non-string handled by type system; nothing to do.
        let mut result = Self {
            value,
            is_trusted: None,
            support_theme_icons: Some(false),
            support_html: Some(false),
            support_alert_syntax: Some(false),
            base_uri: None,
            uris: None,
        };
        match is_trusted_or_options {
            MarkdownStringInit::Bool(is_trusted) => {
                result.is_trusted = Some(MarkdownStringIsTrusted::Bool(is_trusted));
                result.support_theme_icons = Some(false);
                result.support_html = Some(false);
                result.support_alert_syntax = Some(false);
            }
            MarkdownStringInit::Options(options) => {
                result.is_trusted = options.is_trusted;
                result.support_theme_icons = Some(options.support_theme_icons);
                result.support_html = Some(options.support_html);
                result.support_alert_syntax = Some(options.support_alert_syntax);
            }
        }
        result
    }

    pub fn lift(dto: &IMarkdownString) -> Self {
        let mut markdown_string = Self::new(
            dto.value.clone(),
            MarkdownStringInit::Options(MarkdownStringOptions {
                is_trusted: dto.is_trusted.clone(),
                support_theme_icons: dto.support_theme_icons.unwrap_or(false),
                support_html: dto.support_html.unwrap_or(false),
                support_alert_syntax: dto.support_alert_syntax.unwrap_or(false),
            }),
        );
        markdown_string.uris = dto.uris.clone();
        markdown_string.base_uri = dto.base_uri.as_ref().map(URI::revive_from_components);
        markdown_string
    }

    pub fn append_text(
        &mut self,
        value: &str,
        newline_style: MarkdownStringTextNewlineStyle,
    ) -> &mut Self {
        let escaped_value = if self.support_theme_icons.unwrap_or(false) {
            escape_icons(value)
        } else {
            value.to_string()
        };
        let mut text = escape_markdown_syntax_tokens(&escaped_value);
        // replace runs of spaces/tabs with &nbsp;
        text = replace_whitespace_runs_with_nbsp(&text);
        text = text.replace('>', "\\>");
        let newline_replacement = if newline_style == MarkdownStringTextNewlineStyle::Break {
            "\\\n"
        } else {
            "\n\n"
        };
        text = text.replace('\n', newline_replacement);
        self.value.push_str(&text);
        self
    }

    pub fn append_markdown(&mut self, value: &str) -> &mut Self {
        self.value.push_str(value);
        self
    }

    pub fn append_codeblock(&mut self, lang_id: &str, code: &str) -> &mut Self {
        self.value.push_str(&format!(
            "\n{}\n",
            append_escaped_markdown_code_block_fence(code, lang_id)
        ));
        self
    }

    pub fn append_link(&mut self, target: &str, label: &str, title: Option<&str>) -> &mut Self {
        self.value.push('[');
        self.value.push_str(&self._escape(label, ']'));
        self.value.push_str("](");
        self.value.push_str(&escape_markdown_link_destination(target));
        if let Some(title) = title {
            self.value.push_str(&format!(
                " \"{}\"",
                escape_markdown_link_title(title)
            ));
        }
        self.value.push(')');
        self
    }

    fn _escape(&self, value: &str, ch: char) -> String {
        let mut result = String::new();
        let mut backslashes = 0usize;
        for c in value.chars() {
            if c == ch && backslashes % 2 == 0 {
                result.push('\\');
            }
            backslashes = if c == '\\' { backslashes + 1 } else { 0 };
            result.push(c);
        }
        if backslashes % 2 == 1 {
            result.push('\\');
        }
        result
    }
}

#[derive(Debug, Clone)]
pub enum MarkdownStringInit {
    Bool(bool),
    Options(MarkdownStringOptions),
}

impl Default for MarkdownStringInit {
    fn default() -> Self {
        MarkdownStringInit::Bool(false)
    }
}

// Helper to revive URI from components.
trait UriReviveExt {
    fn revive_from_components(components: &UriComponents) -> URI;
}

impl UriReviveExt for URI {
    fn revive_from_components(components: &UriComponents) -> URI {
        // URI::revive expects UriState; build from components via URI::from.
        URI::from(components, false).unwrap_or_else(|_| URI::default())
    }
}

pub fn is_empty_markdown_string(
    one_or_many: Option<&MarkdownString>,
) -> bool {
    match one_or_many {
        Some(ms) => ms.value.is_empty(),
        None => true,
    }
}

pub fn markdown_string_equal(a: &MarkdownString, b: &MarkdownString) -> bool {
    if std::ptr::eq(a, b) {
        return true;
    }
    if a.value != b.value {
        return false;
    }
    // Compare is_trusted by debug string for simplicity.
    if format!("{:?}", a.is_trusted) != format!("{:?}", b.is_trusted) {
        return false;
    }
    if a.support_theme_icons != b.support_theme_icons {
        return false;
    }
    if a.support_html != b.support_html {
        return false;
    }
    if a.support_alert_syntax != b.support_alert_syntax {
        return false;
    }
    let base_equal = match (&a.base_uri, &b.base_uri) {
        (None, None) => true,
        (Some(x), Some(y)) => {
            x.to_string(false) == y.to_string(false)
        }
        _ => false,
    };
    base_equal
}

pub fn escape_markdown_syntax_tokens(text: &str) -> String {
    let mut result = String::new();
    for c in text.chars() {
        if "\\\n`*_{}[]()#+!~".contains(c) {
            result.push('\\');
        }
        result.push(c);
    }
    // escape lines starting with - after leading spaces/tabs
    // Apply per line.
    let mut lines: Vec<String> = result.split('\n').map(|line| {
        // find leading spaces/tabs
        let mut i = 0;
        while i < line.len() && (line.as_bytes()[i] == b' ' || line.as_bytes()[i] == b'\t') {
            i += 1;
        }
        if i < line.len() && line.as_bytes()[i] == b'-' {
            format!("{}\\{}", &line[..i], &line[i..])
        } else {
            line.to_string()
        }
    }).collect();
    lines.join("\n")
}

fn replace_whitespace_runs_with_nbsp(text: &str) -> String {
    let mut result = String::new();
    let mut run = String::new();
    for c in text.chars() {
        if c == ' ' || c == '\t' {
            run.push(c);
        } else {
            if !run.is_empty() {
                result.push_str(&"&nbsp;".repeat(run.len()));
                run.clear();
            }
            result.push(c);
        }
    }
    if !run.is_empty() {
        result.push_str(&"&nbsp;".repeat(run.len()));
    }
    result
}

pub fn escape_markdown_link_destination(target: &str) -> String {
    let mut result = String::new();
    for c in target.chars() {
        if c.is_whitespace() || (c as u32) < 0x20 || c == '\u{007f}' {
            // percent encode via encode_uri_component? Use simple %XX for bytes.
            for byte in c.to_string().as_bytes() {
                result.push_str(&format!("%{:02X}", byte));
            }
        } else if c == '\\' || c == '(' || c == ')' || c == '<' || c == '>' {
            result.push('\\');
            result.push(c);
        } else {
            result.push(c);
        }
    }
    result
}

pub fn escape_markdown_link_title(title: &str) -> String {
    let mut result = String::new();
    for c in title.chars() {
        match c {
            '\r' | '\n' => result.push(' '),
            '\u{0000}' => result.push('\u{fffd}'),
            '&' | '\\' | '"' | '(' | ')' | '\t' => {
                result.push_str(&format!("&#{};", c as u32));
            }
            _ => result.push(c),
        }
    }
    // Handle CRLF properly: already replaced individually.
    result
}

pub fn escape_untrusted_markdown(text: &str) -> String {
    let collapsed = collapse_whitespace(text);
    let escaped_icons = escape_icons(&collapsed);
    let escaped_syntax = escape_markdown_syntax_tokens(&escaped_icons);
    // escape < > : . @
    let mut result = String::new();
    for c in escaped_syntax.chars() {
        if c == '<' || c == '>' || c == ':' || c == '.' || c == '@' {
            result.push('\\');
        }
        result.push(c);
    }
    result
}

fn collapse_whitespace(text: &str) -> String {
    let mut result = String::new();
    let mut prev_space = false;
    for c in text.chars() {
        if c.is_whitespace() {
            if !prev_space {
                result.push(' ');
            }
            prev_space = true;
        } else {
            prev_space = false;
            result.push(c);
        }
    }
    result
}

pub fn escape_markdown_link_label(text: &str) -> String {
    let mut result = String::new();
    for c in text.chars() {
        if c == '\\' || c == ']' {
            result.push('\\');
        }
        result.push(c);
    }
    result
}

pub fn escape_markdown_link_text(text: &str) -> String {
    let mut result = String::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\r' && i + 1 < chars.len() && chars[i + 1] == '\n' {
            result.push(' ');
            i += 2;
            continue;
        }
        if chars[i] == '\r' || chars[i] == '\n' {
            result.push(' ');
            i += 1;
            continue;
        }
        let c = chars[i];
        let code = c as u32;
        // range !-/ (33-47), :-@ (58-64), [-` (91-96), {-~ (123-126)
        if (33..=47).contains(&code)
            || (58..=64).contains(&code)
            || (91..=96).contains(&code)
            || (123..=126).contains(&code)
        {
            result.push('\\');
        }
        result.push(c);
        i += 1;
    }
    result
}

pub fn remove_markdown_escapes(text: &str) -> String {
    if text.is_empty() {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut result = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\\' && i + 1 < chars.len() {
            let next = chars[i + 1];
            if "\\\n`*_{}[]()#+-.!~".contains(next) {
                result.push(next);
                i += 2;
                continue;
            }
        }
        result.push(chars[i]);
        i += 1;
    }
    result
}

#[derive(Debug, Clone)]
pub struct ParsedHrefAndDimensions {
    pub href: String,
    pub dimensions: Vec<String>,
}

pub fn parse_href_and_dimensions(href: &str) -> ParsedHrefAndDimensions {
    let mut dimensions = Vec::new();
    let splitted: Vec<&str> = href.split('|').map(str::trim).collect();
    let mut href = splitted.first().copied().unwrap_or("").to_string();
    let parameters = splitted.get(1).copied();
    if let Some(parameters) = parameters {
        // extract height/width
        let height = extract_param(parameters, "height");
        let width = extract_param(parameters, "width");
        if let Some(width) = width {
            if width.parse::<f64>().is_ok() {
                dimensions.push(format!("width=\"{}\"", width));
            }
        }
        if let Some(height) = height {
            if height.parse::<f64>().is_ok() {
                dimensions.push(format!("height=\"{}\"", height));
            }
        }
    }
    ParsedHrefAndDimensions { href, dimensions }
}

fn extract_param(params: &str, key: &str) -> Option<String> {
    let re = format!("{}=(\\d+)", key);
    // simple scan
    let pattern = format!("{}=", key);
    if let Some(idx) = params.find(&pattern) {
        let start = idx + pattern.len();
        let mut end = start;
        while end < params.len() && params.as_bytes()[end].is_ascii_digit() {
            end += 1;
        }
        if end > start {
            return Some(params[start..end].to_string());
        }
    }
    None
}

pub fn resolve_with_base_uri(base_uri: &URI, href: &str) -> String {
    let has_scheme = {
        let mut chars = href.chars();
        let first_ok = chars.next().map(|c| c.is_ascii_alphanumeric() || c == '_').unwrap_or(false);
        // regex ^\w[\w\d+.-]*:
        first_ok
    };
    // Better: use regex-like check.
    let has_scheme = has_scheme_regex(href);
    if has_scheme {
        return href.to_string();
    }
    if base_uri.path.ends_with('/') {
        resolve_path(base_uri, href).map(|u| u.to_string(false)).unwrap_or_else(|_| href.to_string())
    } else {
        match dirname(base_uri) {
            Ok(dir) => resolve_path(&dir, href).map(|u| u.to_string(false)).unwrap_or_else(|_| href.to_string()),
            Err(_) => href.to_string(),
        }
    }
}

fn has_scheme_regex(href: &str) -> bool {
    let chars: Vec<char> = href.chars().collect();
    if chars.is_empty() {
        return false;
    }
    let first = chars[0];
    if !(first.is_ascii_alphanumeric() || first == '_') {
        return false;
    }
    let mut i = 1;
    while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_' || chars[i].is_ascii_digit() || chars[i] == '+' || chars[i] == '.' || chars[i] == '-') {
        i += 1;
    }
    i < chars.len() && chars[i] == ':'
}

pub fn create_markdown_link(text: &str, href: &str, title: Option<&str>, escape_tokens: bool) -> String {
    format!(
        "[{}]({}{})",
        if escape_tokens { escape_markdown_syntax_tokens(text) } else { text.to_string() },
        href,
        title.map(|t| format!(" \"{}\"", escape_markdown_syntax_tokens(t))).unwrap_or_default()
    )
}

pub fn create_markdown_command_link(
    command_text: &str,
    command_id: &str,
    command_arguments: &[JsonValue],
    tooltip: &str,
    escape_tokens: bool,
) -> String {
    let uri = create_command_uri(command_id, command_arguments).to_string(false);
    create_markdown_link(command_text, &uri, Some(tooltip), escape_tokens)
}

pub fn create_command_uri(command_id: &str, command_args: &[JsonValue]) -> URI {
    let query = if command_args.is_empty() {
        None
    } else {
        let json = json_stringify_array(command_args);
        Some(encode_uri_component(&json))
    };
    URI::from(
        &UriComponents {
            scheme: schemas::COMMAND.to_string(),
            authority: None,
            path: Some(command_id.to_string()),
            query,
            fragment: None,
        },
        false,
    )
    .unwrap_or_default()
}

fn json_stringify_array(args: &[JsonValue]) -> String {
    // Use equals module's stringify by constructing JsonValue::Array.
    crate::common::equals::json_stringify(&JsonValue::Array(args.to_vec()))
}

pub fn is_portable_link_target(target: &str) -> bool {
    let trimmed = target.trim();
    if matches_some_scheme(trimmed, &[schemas::HTTP, schemas::HTTPS, schemas::MAILTO]) {
        // check placeholder authority
        if placeholder_authority(trimmed) {
            return false;
        }
        return true;
    }
    false
}

fn placeholder_authority(target: &str) -> bool {
    // regex ^https?:\/\/_[^/?#]*_(?:[/?#]|$) case insensitive
    let lower = target.to_lowercase();
    if !lower.starts_with("http://") && !lower.starts_with("https://") {
        return false;
    }
    // find after scheme
    let after_scheme = if lower.starts_with("https://") { &target[8..] } else { &target[7..] };
    if !after_scheme.starts_with('_') {
        return false;
    }
    // find end of authority
    let end = after_scheme.find(['/', '?', '#']).unwrap_or(after_scheme.len());
    let authority = &after_scheme[..end];
    authority.ends_with('_') && authority.len() > 1
}

pub fn is_portable_markdown_target(target: &str) -> bool {
    let trimmed = target.trim();
    if is_portable_link_target(trimmed) {
        return true;
    }
    if trimmed.is_empty() {
        return false;
    }
    // not scheme-like and not absolute path
    let has_scheme = has_scheme_regex(trimmed);
    let absolute = absolute_path(trimmed);
    !has_scheme && !absolute
}

fn absolute_path(target: &str) -> bool {
    // regex ^(?:[/\\]|[a-z]:[/\\]) case insensitive
    if target.starts_with('/') || target.starts_with('\\') {
        return true;
    }
    let bytes = target.as_bytes();
    if bytes.len() >= 3 {
        let c0 = bytes[0] as char;
        let c1 = bytes[1] as char;
        let c2 = bytes[2] as char;
        if c0.is_ascii_alphabetic() && c1 == ':' && (c2 == '/' || c2 == '\\') {
            return true;
        }
    }
    false
}

pub fn append_escaped_markdown_code_block_fence(code: &str, lang_id: &str) -> String {
    let mut longest = 0usize;
    for line in code.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with('`') {
            let count = trimmed.chars().take_while(|c| *c == '`').count();
            if count > longest {
                longest = count;
            }
        }
    }
    let desired = if longest >= 3 { longest + 1 } else { 3 };
    let fence = "`".repeat(desired);
    format!("{}{}\n{}\n{}", fence, lang_id, code, fence)
}

pub fn append_escaped_markdown_inline_code(text: &str) -> String {
    let mut longest = 0usize;
    let mut current = 0usize;
    for c in text.chars() {
        if c == '`' {
            current += 1;
            if current > longest {
                longest = current;
            }
        } else {
            current = 0;
        }
    }
    let fence = "`".repeat(longest + 1);
    let needs_space = text.starts_with('`') || text.ends_with('`');
    let content = if needs_space {
        format!(" {} ", text)
    } else {
        text.to_string()
    };
    format!("{}{}{}", fence, content, fence)
}

pub fn escape_double_quotes(input: &str) -> String {
    input.replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_command_uri() {
        let uri = create_command_uri("cmd", &[]);
        assert_eq!(uri.scheme, schemas::COMMAND);
        assert_eq!(uri.path, "cmd");
    }

    #[test]
    fn portable_targets() {
        assert!(is_portable_markdown_target("#section"));
        assert!(!is_portable_link_target("http://_vscodecontentref_/0"));
    }
}
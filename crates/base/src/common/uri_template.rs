// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/uriTemplate.ts.
//!
//! Variables are passed as a [`JsonValue`] object. A missing key is `undefined`; a `Null` value
//! is `null`. JavaScript `undefined` and `null` both take the missing value branches, except for
//! path parameters where a defined `null` still emits the parameter name. A present key with
//! value `undefined` cannot be expressed separately from a missing key.

use crate::common::equals::JsonValue;
use crate::common::uri::encode_uri_component;

/// Variable part of a URI template expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IUriTemplateVariable {
    pub explodable: bool,
    pub name: String,
    pub optional: bool,
    pub prefix_length: Option<usize>,
    pub repeatable: bool,
}

/// Parsed expression, such as `{?x,y}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UriTemplateExpression {
    pub expression: String,
    pub operator: String,
    pub variables: Vec<IUriTemplateVariable>,
}

/// Part of a template: literal text or an expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UriTemplatePart {
    Literal(String),
    Expression(UriTemplateExpression),
}

/// RFC 6570 URI Template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UriTemplate {
    pub template: String,
    pub components: Vec<UriTemplatePart>,
}

const OPERATORS: [char; 7] = ['+', '#', '.', '/', ';', '?', '&'];

fn is_operator(character: char) -> bool {
    OPERATORS.contains(&character)
}

fn parse_variable(specification: &str) -> IUriTemplateVariable {
    let mut name = specification.to_string();
    let mut explodable = false;
    let mut repeatable = false;
    let mut prefix_length = None;
    let mut optional = false;

    if name.ends_with('*') {
        explodable = true;
        repeatable = true;
        name.pop();
    }

    // Match `^(.*?):(\d+)$`: the first colon whose suffix is one or more digits.
    let prefix_match = name.char_indices().find_map(|(index, character)| {
        if character != ':' {
            return None;
        }
        let digits = &name[index + 1..];
        if !digits.is_empty() && digits.chars().all(|digit| digit.is_ascii_digit()) {
            Some((index, digits.parse::<usize>().unwrap_or(usize::MAX)))
        } else {
            None
        }
    });
    if let Some((index, length)) = prefix_match {
        name = name[..index].to_string();
        prefix_length = Some(length);
    }

    if name.ends_with('?') {
        optional = true;
        name.pop();
    }

    IUriTemplateVariable {
        explodable,
        name,
        optional,
        prefix_length,
        repeatable,
    }
}

impl UriTemplate {
    fn new(template: String, components: Vec<UriTemplatePart>) -> Self {
        Self {
            template,
            components,
        }
    }

    /// Parses a URI template string.
    pub fn parse(template: &str) -> UriTemplate {
        let chars: Vec<char> = template.chars().collect();
        let mut components = Vec::new();
        let mut last_position = 0;
        let mut search_from = 0;

        while search_from < chars.len() {
            // Find the next `{...}` expression without nested braces.
            let mut open = search_from;
            while open < chars.len() && chars[open] != '{' {
                open += 1;
            }
            if open >= chars.len() {
                break;
            }

            let mut close = open + 1;
            let mut valid = true;
            while close < chars.len() && chars[close] != '}' {
                if chars[close] == '{' {
                    valid = false;
                    break;
                }
                close += 1;
            }
            if !valid || close >= chars.len() || close == open + 1 {
                search_from = open + 1;
                continue;
            }

            let inner: String = chars[open + 1..close].iter().collect();
            let expression: String = chars[open..=close].iter().collect();
            let text: String = chars[last_position..open].iter().collect();
            components.push(UriTemplatePart::Literal(text));
            last_position = close + 1;

            // Handle escaped braces: treat `{{` and `}}` as literals.
            if (open > 0 && chars[open - 1] == '{')
                || (last_position < chars.len() && chars[last_position] == '}')
            {
                components.push(UriTemplatePart::Literal(inner));
                search_from = last_position;
                continue;
            }

            let mut operator = String::new();
            let mut rest = inner.as_str();
            if let Some(first) = rest.chars().next() {
                if is_operator(first) {
                    operator = first.to_string();
                    rest = &rest[first.len_utf8()..];
                }
            }

            let variables: Vec<IUriTemplateVariable> = rest
                .split(',')
                .map(parse_variable)
                .collect();
            components.push(UriTemplatePart::Expression(UriTemplateExpression {
                expression,
                operator,
                variables,
            }));
            search_from = last_position;
        }

        let tail: String = chars[last_position..].iter().collect();
        components.push(UriTemplatePart::Literal(tail));

        UriTemplate::new(template.to_string(), components)
    }

    /// Resolves the template with the given variables.
    pub fn resolve(&self, variables: &JsonValue) -> String {
        let mut result = String::new();
        for component in &self.components {
            match component {
                UriTemplatePart::Literal(text) => result.push_str(text),
                UriTemplatePart::Expression(expression) => {
                    result.push_str(&self.expand(expression, variables))
                }
            }
        }
        result
    }

    fn expand(&self, component: &UriTemplateExpression, variables: &JsonValue) -> String {
        let operator = component.operator.as_str();
        let variable_specs = &component.variables;
        if variable_specs.is_empty() {
            return component.expression.clone();
        }

        let entries: &[(String, JsonValue)] = match variables {
            JsonValue::Object(entries) => entries,
            _ => &[],
        };

        let is_named = matches!(operator, ";" | "?" | "&");
        let is_reserved = matches!(operator, "+" | "#");
        let is_fragment = operator == "#";
        let is_label = operator == ".";
        let is_path = operator == "/";
        let is_form = operator == "?";
        let is_form_cont = operator == "&";
        let is_param = operator == ";";

        let prefix = match operator {
            "#" => "#",
            "." => ".",
            ";" => ";",
            "?" => "?",
            "&" => "&",
            _ => "",
        };

        let mut vals: Vec<String> = Vec::new();

        for variable in variable_specs {
            let entry = entries
                .iter()
                .find(|(key, _)| key == &variable.name)
                .map(|(_, value)| value);
            let defined = entry.is_some();
            let is_null_or_missing = matches!(entry, None | Some(JsonValue::Null));
            let is_empty_array =
                matches!(entry, Some(JsonValue::Array(items)) if items.is_empty());

            if is_null_or_missing || is_empty_array {
                if is_param {
                    if matches!(entry, Some(JsonValue::Null)) {
                        vals.push(variable.name.clone());
                    }
                    continue;
                }
                if is_form || is_form_cont {
                    if defined {
                        vals.push(form_pair(&variable.name, "", is_named));
                    }
                    continue;
                }
                continue;
            }

            let value = entry.expect("checked value exists");
            match value {
                JsonValue::Object(object_entries) => {
                    if variable.explodable {
                        let mut pairs: Vec<String> = Vec::new();
                        for (key, object_value) in object_entries {
                            let this_value = js_string(object_value);
                            if is_param || is_form || is_form_cont || is_label {
                                pairs.push(format!("{key}={this_value}"));
                            } else if is_path {
                                pairs.push(format!(
                                    "/{key}={}",
                                    encode(&this_value, is_reserved)
                                ));
                            } else {
                                pairs.push(format!(
                                    "{key}={}",
                                    encode(&this_value, is_reserved)
                                ));
                            }
                        }
                        if is_label {
                            vals.push(pairs.join("."));
                        } else if is_path {
                            vals.push(pairs.join(""));
                        } else if is_param {
                            vals.push(pairs.join(";"));
                        } else if is_form || is_form_cont {
                            vals.push(pairs.join("&"));
                        } else {
                            vals.push(pairs.join(","));
                        }
                    } else {
                        let mut pairs: Vec<String> = Vec::new();
                        for (key, object_value) in object_entries {
                            pairs.push(key.clone());
                            pairs.push(js_string(object_value));
                        }
                        let joined = pairs.join(",");
                        if is_label {
                            vals.push(joined);
                        } else if is_param || is_form || is_form_cont {
                            vals.push(format!("{}={}", variable.name, joined));
                        } else if is_path {
                            if !joined.is_empty() {
                                vals.push(format!("/{joined}"));
                            }
                        } else {
                            vals.push(joined);
                        }
                    }
                }
                JsonValue::Array(items) => {
                    let strings: Vec<String> = items.iter().map(js_string).collect();
                    if variable.explodable {
                        if is_label {
                            vals.push(strings.join("."));
                        } else if is_path {
                            vals.push(
                                strings
                                    .iter()
                                    .map(|value| format!("/{}", encode(value, is_reserved)))
                                    .collect::<Vec<_>>()
                                    .join(""),
                            );
                        } else if is_param {
                            vals.push(
                                strings
                                    .iter()
                                    .map(|value| format!("{}={}", variable.name, value))
                                    .collect::<Vec<_>>()
                                    .join(";"),
                            );
                        } else if is_form || is_form_cont {
                            vals.push(
                                strings
                                    .iter()
                                    .map(|value| format!("{}={}", variable.name, value))
                                    .collect::<Vec<_>>()
                                    .join("&"),
                            );
                        } else {
                            vals.push(
                                strings
                                    .iter()
                                    .map(|value| encode(value, is_reserved))
                                    .collect::<Vec<_>>()
                                    .join(","),
                            );
                        }
                    } else if is_label {
                        vals.push(strings.join(","));
                    } else if is_param || is_form || is_form_cont {
                        vals.push(format!("{}={}", variable.name, strings.join(",")));
                    } else if is_path {
                        vals.push(format!(
                            "/{}",
                            strings
                                .iter()
                                .map(|value| encode(value, is_reserved))
                                .collect::<Vec<_>>()
                                .join(",")
                        ));
                    } else {
                        vals.push(
                            strings
                                .iter()
                                .map(|value| encode(value, is_reserved))
                                .collect::<Vec<_>>()
                                .join(","),
                        );
                    }
                }
                scalar => {
                    let mut text = js_string(scalar);
                    if let Some(length) = variable.prefix_length {
                        text = text.chars().take(length).collect();
                    }
                    let encoded = encode(&text, is_reserved);
                    if is_param || is_form || is_form_cont {
                        vals.push(format!("{}={}", variable.name, encoded));
                    } else if is_label {
                        vals.push(encoded);
                    } else if is_path {
                        vals.push(format!("/{encoded}"));
                    } else {
                        vals.push(encoded);
                    }
                }
            }
        }

        if is_label {
            let filtered: Vec<String> = vals.into_iter().filter(|value| !value.is_empty()).collect();
            if filtered.is_empty() {
                String::new()
            } else {
                format!("{prefix}{}", filtered.join("."))
            }
        } else if is_path {
            let filtered: Vec<String> = vals.into_iter().filter(|value| !value.is_empty()).collect();
            let mut joined = filtered.join("");
            if !joined.is_empty() && !joined.starts_with('/') {
                joined = format!("/{joined}");
            }
            joined
        } else if is_param {
            if vals.is_empty() {
                String::new()
            } else {
                let cleaned: Vec<String> = vals
                    .iter()
                    .map(|value| strip_trailing_param_value(value))
                    .collect();
                format!("{prefix}{}", cleaned.join(";"))
            }
        } else if is_form || is_form_cont {
            if vals.is_empty() {
                String::new()
            } else {
                format!("{prefix}{}", vals.join("&"))
            }
        } else if is_fragment {
            if vals.is_empty() {
                String::new()
            } else {
                format!("{prefix}{}", vals.join(","))
            }
        } else {
            vals.join(",")
        }
    }
}

fn strip_trailing_param_value(value: &str) -> String {
    let trimmed = value.trim_end_matches(|character: char| character.is_whitespace());
    if let Some(stripped) = trimmed.strip_suffix('=') {
        stripped.to_string()
    } else {
        value.to_string()
    }
}

fn form_pair(key: &str, value: &str, named: bool) -> String {
    if named {
        format!("{key}={}", encode_uri_component(value))
    } else {
        encode_uri_component(value)
    }
}

fn encode(value: &str, reserved: bool) -> String {
    if reserved {
        encode_uri(value)
    } else {
        pct_encode(value)
    }
}

fn encode_uri(value: &str) -> String {
    const UNESCAPED: &[u8] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789;,/?:@&=+$-_.!~*'()#";
    let mut result = String::with_capacity(value.len());
    for byte in value.bytes() {
        if UNESCAPED.contains(&byte) {
            result.push(byte as char);
        } else {
            result.push_str(&format!("%{:02X}", byte));
        }
    }
    result
}

fn pct_encode(value: &str) -> String {
    let encoded = encode_uri_component(value);
    let mut result = String::with_capacity(encoded.len());
    for character in encoded.chars() {
        match character {
            '!' => result.push_str("%21"),
            '\'' => result.push_str("%27"),
            '(' => result.push_str("%28"),
            ')' => result.push_str("%29"),
            '*' => result.push_str("%2A"),
            other => result.push(other),
        }
    }
    result
}

fn js_number_to_string(number: f64) -> String {
    if number.is_nan() {
        return "NaN".to_string();
    }
    if number == 0.0 {
        return "0".to_string();
    }
    if number.is_infinite() {
        return if number > 0.0 {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        };
    }
    if number.fract() == 0.0 && number.abs() < 1e21 {
        return format!("{number:.0}");
    }
    format!("{number}")
}

fn js_string(value: &JsonValue) -> String {
    match value {
        JsonValue::Null => "null".to_string(),
        JsonValue::Bool(value) => value.to_string(),
        JsonValue::Number(value) => js_number_to_string(*value),
        JsonValue::String(value) => value.clone(),
        JsonValue::Array(items) => items.iter().map(js_string).collect::<Vec<_>>().join(","),
        JsonValue::Object(_) => "[object Object]".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object(entries: Vec<(&str, JsonValue)>) -> JsonValue {
        JsonValue::Object(
            entries
                .into_iter()
                .map(|(key, value)| (key.to_string(), value))
                .collect(),
        )
    }

    fn string(value: &str) -> JsonValue {
        JsonValue::String(value.to_string())
    }

    #[test]
    fn parses_literals_expressions_and_escaped_braces() {
        let template = UriTemplate::parse("https://example.com/{id}/plain");
        assert_eq!(template.template, "https://example.com/{id}/plain");
        assert_eq!(template.components.len(), 3);
        match &template.components[1] {
            UriTemplatePart::Expression(expression) => {
                assert_eq!(expression.expression, "{id}");
                assert_eq!(expression.operator, "");
                assert_eq!(expression.variables.len(), 1);
                assert_eq!(expression.variables[0].name, "id");
                assert!(!expression.variables[0].explodable);
            }
            other => panic!("unexpected part {other:?}"),
        }
        assert_eq!(
            template.resolve(&object(vec![("id", string("abc"))])),
            "https://example.com/abc/plain"
        );

        let escaped = UriTemplate::parse("{{foo}}");
        assert_eq!(
            escaped.resolve(&JsonValue::Object(Vec::new())),
            "{foo}"
        );

        let operators = UriTemplate::parse("{+path}{#frag}{.ext}{/seg}{;x,y}{?a,b}{&c}");
        let count = operators
            .components
            .iter()
            .filter(|part| matches!(part, UriTemplatePart::Expression(_)))
            .count();
        assert_eq!(count, 7);

        let variables = UriTemplate::parse("{list*,opt?,limited:3}");
        match &variables.components[1] {
            UriTemplatePart::Expression(expression) => {
                assert_eq!(expression.variables[0].name, "list");
                assert!(expression.variables[0].explodable);
                assert!(expression.variables[0].repeatable);
                assert_eq!(expression.variables[0].prefix_length, None);
                assert_eq!(expression.expression, "{list*,opt?,limited:3}");
                assert_eq!(expression.variables[1].name, "opt");
                assert!(expression.variables[1].optional);
                assert_eq!(expression.variables[2].name, "limited");
                assert_eq!(expression.variables[2].prefix_length, Some(3));
            }
            other => panic!("unexpected part {other:?}"),
        }
    }

    #[test]
    fn resolves_rfc_examples() {
        let variables = object(vec![
            ("var", string("value")),
            ("hello", string("Hello World!")),
            ("path", string("/foo/bar")),
            ("frag", string("frag")),
            ("list", JsonValue::Array(vec![string("red"), string("green"), string("blue")])),
            ("x", JsonValue::Number(1024.0)),
            ("y", JsonValue::Number(768.0)),
            ("empty", string("")),
            ("undef", JsonValue::Null),
        ]);

        let resolve = |template: &str| UriTemplate::parse(template).resolve(&variables);
        assert_eq!(resolve("{var}"), "value");
        assert_eq!(resolve("{hello}"), "Hello%20World%21");
        assert_eq!(resolve("{+path}/here"), "/foo/bar/here");
        assert_eq!(resolve("{#frag}"), "#frag");
        assert_eq!(resolve("{.list}"), ".red,green,blue");
        assert_eq!(resolve("{.list*}"), ".red.green.blue");
        assert_eq!(resolve("{/list}"), "/red,green,blue");
        assert_eq!(resolve("{/list*}"), "/red/green/blue");
        assert_eq!(resolve("{;x,y}"), ";x=1024;y=768");
        assert_eq!(resolve("{?x,y}"), "?x=1024&y=768");
        assert_eq!(resolve("{&x}"), "&x=1024");
        assert_eq!(resolve("{x,undef}"), "1024");
        assert_eq!(resolve("{var:3}"), "val");
        assert_eq!(resolve("{undef}"), "");
        assert_eq!(resolve("{?empty}"), "?empty=");
        assert_eq!(resolve("{;empty}"), ";empty");
        assert_eq!(resolve("{;x,empty}"), ";x=1024;empty");
        assert_eq!(resolve("{?undef}"), "?undef=");
        assert_eq!(resolve("{;undef}"), ";undef");
        assert_eq!(resolve("{+hello}"), "Hello%20World!");
        assert_eq!(resolve("images{.ext}"), "images");
        assert_eq!(resolve("{missing}"), "");
    }

    #[test]
    fn resolves_objects_and_arrays() {
        let variables = object(vec![
            (
                "keys",
                object(vec![("semi", string(";")), ("dot", string("."))]),
            ),
            ("list", JsonValue::Array(vec![string("a b"), string("c")])),
            ("arr", JsonValue::Array(vec![string("x"), string("y")])),
        ]);
        let resolve = |template: &str| UriTemplate::parse(template).resolve(&variables);
        assert_eq!(resolve("{keys}"), "semi,;,dot,.");
        assert_eq!(resolve("{keys*}"), "semi=%3B,dot=.");
        assert_eq!(resolve("{+keys}"), "semi,;,dot,.");
        assert_eq!(resolve("{+keys*}"), "semi=;,dot=.");
        assert_eq!(resolve("{;keys}"), ";keys=semi,;,dot,.");
        assert_eq!(resolve("{;keys*}"), ";semi=;;dot=.");
        assert_eq!(resolve("{?keys*}"), "?semi=;&dot=.");
        assert_eq!(resolve("{/keys*}"), "/semi=%3B/dot=.");
        assert_eq!(resolve("{list}"), "a%20b,c");
        assert_eq!(resolve("{+list}"), "a%20b,c");
        assert_eq!(resolve("{#list}"), "#a%20b,c");
        assert_eq!(resolve("{;list}"), ";list=a b,c");
        assert_eq!(resolve("{?arr}"), "?arr=x,y");
        assert_eq!(resolve("{?arr*}"), "?arr=x&arr=y");
        assert_eq!(resolve("{;arr*}"), ";arr=x;arr=y");
        assert_eq!(resolve("{/arr}"), "/x,y");
        assert_eq!(resolve("{.arr}"), ".x,y");
        assert_eq!(resolve("{.arr*}"), ".x.y");
    }
}

// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/json.ts.
//!
//! This port provides `parse`, which turns JSON text into [`JsonValue`]. The TypeScript scanner,
//! visitor, location and DOM helpers are not ported yet.

use crate::common::equals::JsonValue;

#[derive(Debug)]
struct Parser<'a> {
    input: &'a str,
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Self { input, pos: 0 }
    }

    fn parse(&mut self) -> Result<JsonValue, String> {
        self.skip_whitespace();
        let value = self.parse_value()?;
        self.skip_whitespace();
        if self.pos != self.input.len() {
            return Err(format!("Unexpected trailing input at position {}", self.pos));
        }
        Ok(value)
    }

    fn parse_value(&mut self) -> Result<JsonValue, String> {
        self.skip_whitespace();
        match self.peek() {
            Some('{') => self.parse_object(),
            Some('[') => self.parse_array(),
            Some('"') => self.parse_string().map(JsonValue::String),
            Some('t') => self.parse_literal("true", JsonValue::Bool(true)),
            Some('f') => self.parse_literal("false", JsonValue::Bool(false)),
            Some('n') => self.parse_literal("null", JsonValue::Null),
            Some(ch) if ch == '-' || ch == '+' || ch.is_ascii_digit() => self.parse_number(),
            Some(ch) => Err(format!("Unexpected character {:?} at position {}", ch, self.pos)),
            None => Err("Unexpected end of input".to_string()),
        }
    }

    fn parse_object(&mut self) -> Result<JsonValue, String> {
        self.expect('{')?;
        self.skip_whitespace();
        let mut entries = Vec::new();
        if self.peek() == Some('}') {
            self.pos += 1;
            return Ok(JsonValue::Object(entries));
        }
        loop {
            self.skip_whitespace();
            let key = self.parse_string()?;
            self.skip_whitespace();
            self.expect(':')?;
            let value = self.parse_value()?;
            entries.push((key, value));
            self.skip_whitespace();
            match self.peek() {
                Some(',') => {
                    self.pos += 1;
                    continue;
                }
                Some('}') => {
                    self.pos += 1;
                    break;
                }
                Some(ch) => return Err(format!("Expected ',' or '}}' but found {:?} at position {}", ch, self.pos)),
                None => return Err("Unexpected end of input in object".to_string()),
            }
        }
        Ok(JsonValue::Object(entries))
    }

    fn parse_array(&mut self) -> Result<JsonValue, String> {
        self.expect('[')?;
        self.skip_whitespace();
        let mut items = Vec::new();
        if self.peek() == Some(']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            let value = self.parse_value()?;
            items.push(value);
            self.skip_whitespace();
            match self.peek() {
                Some(',') => {
                    self.pos += 1;
                    continue;
                }
                Some(']') => {
                    self.pos += 1;
                    break;
                }
                Some(ch) => return Err(format!("Expected ',' or ']' but found {:?} at position {}", ch, self.pos)),
                None => return Err("Unexpected end of input in array".to_string()),
            }
        }
        Ok(JsonValue::Array(items))
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.expect('"')?;
        let mut result = String::new();
        loop {
            match self.next_char() {
                Some('"') => return Ok(result),
                Some('\\') => {
                    match self.next_char() {
                        Some('"') => result.push('"'),
                        Some('\\') => result.push('\\'),
                        Some('/') => result.push('/'),
                        Some('b') => result.push('\u{0008}'),
                        Some('f') => result.push('\u{000c}'),
                        Some('n') => result.push('\n'),
                        Some('r') => result.push('\r'),
                        Some('t') => result.push('\t'),
                        Some('u') => {
                            let code = self.parse_hex4()?;
                            result.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
                        }
                        Some(ch) => return Err(format!("Invalid escape character {:?} at position {}", ch, self.pos)),
                        None => return Err("Unexpected end of input in string".to_string()),
                    }
                }
                Some(ch) if ch < '\u{0020}' => {
                    return Err(format!("Invalid control character in string at position {}", self.pos));
                }
                Some(ch) => result.push(ch),
                None => return Err("Unterminated string".to_string()),
            }
        }
    }

    fn parse_hex4(&mut self) -> Result<u32, String> {
        let start = self.pos;
        let mut value = 0u32;
        for _ in 0..4 {
            let ch = self.next_char().ok_or_else(|| "Unexpected end of input in unicode escape".to_string())?;
            value = value * 16
                + match ch {
                    '0'..='9' => ch as u32 - '0' as u32,
                    'a'..='f' => ch as u32 - 'a' as u32 + 10,
                    'A'..='F' => ch as u32 - 'A' as u32 + 10,
                    _ => return Err(format!("Invalid unicode escape at position {}", start)),
                };
        }
        Ok(value)
    }

    fn parse_number(&mut self) -> Result<JsonValue, String> {
        let start = self.pos;
        while let Some(ch) = self.peek() {
            if ch == '-' || ch == '+' || ch == '.' || ch == 'e' || ch == 'E' || ch.is_ascii_digit() {
                self.pos += 1;
            } else {
                break;
            }
        }
        let text = &self.input[start..self.pos];
        let value: f64 = text
            .parse()
            .map_err(|_| format!("Invalid number {:?} at position {}", text, start))?;
        Ok(JsonValue::Number(value))
    }

    fn parse_literal(&mut self, expected: &str, value: JsonValue) -> Result<JsonValue, String> {
        if self.input[self.pos..].starts_with(expected) {
            self.pos += expected.len();
            Ok(value)
        } else {
            Err(format!("Expected {} at position {}", expected, self.pos))
        }
    }

    fn skip_whitespace(&mut self) {
        while let Some(ch) = self.peek() {
            if ch.is_whitespace() {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn expect(&mut self, expected: char) -> Result<(), String> {
        match self.peek() {
            Some(ch) if ch == expected => {
                self.pos += 1;
                Ok(())
            }
            Some(ch) => Err(format!("Expected {:?} but found {:?} at position {}", expected, ch, self.pos)),
            None => Err(format!("Expected {:?} but found end of input", expected)),
        }
    }

    fn peek(&self) -> Option<char> {
        self.input[self.pos..].chars().next()
    }

    fn next_char(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }
}

/// Parses JSON text into a [`JsonValue`].
pub fn parse(text: &str) -> Result<JsonValue, String> {
    Parser::new(text).parse()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_json_values() {
        assert_eq!(parse("null").unwrap(), JsonValue::Null);
        assert_eq!(parse("true").unwrap(), JsonValue::Bool(true));
        assert_eq!(parse("42").unwrap(), JsonValue::Number(42.0));
        assert_eq!(parse("\"a\\nb\"").unwrap(), JsonValue::String("a\nb".to_string()));
        assert_eq!(
            parse("[1, 2]").unwrap(),
            JsonValue::Array(vec![JsonValue::Number(1.0), JsonValue::Number(2.0)])
        );
        assert_eq!(
            parse("{\"a\": 1}").unwrap(),
            JsonValue::Object(vec![("a".to_string(), JsonValue::Number(1.0))])
        );
    }

    #[test]
    fn rejects_trailing_input() {
        assert!(parse("1 2").is_err());
    }
}
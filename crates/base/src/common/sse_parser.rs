// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/sseParser.ts.
//!
//! The TypeScript parser uses a streaming `TextDecoder`. UTF-8 line terminators never appear
//! inside multi byte sequences, so the Rust parser collects complete lines as bytes and decodes
//! each line with replacement characters for invalid sequences. A leading UTF-8 byte order mark
//! is stripped from the first line. The event type field is named `event_type` because `type` is
//! a Rust keyword.

/// An event dispatched from an SSE stream.
#[derive(Debug, Clone, PartialEq)]
pub struct ISSEEvent {
    /// The event type. Defaults to `message`.
    pub event_type: String,
    /// The event data.
    pub data: String,
    /// The last event ID, used for reconnection.
    pub id: Option<String>,
    /// Reconnection time in milliseconds.
    pub retry: Option<f64>,
}

const CR: u8 = 13;
const LF: u8 = 10;

/// Parser for Server-Sent Events streams.
pub struct SSEParser {
    data_buffer: String,
    event_type_buffer: String,
    current_event_id: Option<String>,
    last_event_id_buffer: Option<String>,
    reconnection_time: Option<f64>,
    buffer: Vec<u8>,
    ended_on_cr: bool,
    first_line: bool,
    on_event: Box<dyn FnMut(ISSEEvent)>,
}

impl SSEParser {
    /// Creates a parser with a callback that is called for every dispatched event.
    pub fn new(on_event: impl FnMut(ISSEEvent) + 'static) -> Self {
        Self {
            data_buffer: String::new(),
            event_type_buffer: String::new(),
            current_event_id: None,
            last_event_id_buffer: None,
            reconnection_time: None,
            buffer: Vec::new(),
            ended_on_cr: false,
            first_line: true,
            on_event: Box::new(on_event),
        }
    }

    /// Returns the last event ID received by this parser.
    pub fn get_last_event_id(&self) -> Option<&str> {
        self.last_event_id_buffer.as_deref()
    }

    /// Returns the reconnection time in milliseconds when the server specified one.
    pub fn get_reconnection_time(&self) -> Option<f64> {
        self.reconnection_time
    }

    /// Feeds a chunk of the SSE stream to the parser.
    pub fn feed(&mut self, chunk: &[u8]) {
        if chunk.is_empty() {
            return;
        }

        let mut offset = 0;
        if self.ended_on_cr && chunk[0] == LF {
            offset += 1;
        }
        self.ended_on_cr = false;

        let mut combined = std::mem::take(&mut self.buffer);
        combined.extend_from_slice(&chunk[offset..]);

        let mut line_start = 0;
        let mut position = 0;
        while position < combined.len() {
            let byte = combined[position];
            if byte == CR || byte == LF {
                let line_bytes = combined[line_start..position].to_vec();
                let line = self.decode_line(&line_bytes);
                self.process_line(&line);

                let mut consumed = 1;
                if byte == CR && position + 1 < combined.len() && combined[position + 1] == LF {
                    consumed = 2;
                }
                position += consumed;
                line_start = position;
            } else {
                position += 1;
            }
        }

        if line_start < combined.len() {
            self.buffer = combined[line_start..].to_vec();
        } else if combined.last() == Some(&CR) {
            self.ended_on_cr = true;
        }
    }

    fn decode_line(&mut self, bytes: &[u8]) -> String {
        let mut slice = bytes;
        if self.first_line {
            self.first_line = false;
            if slice.starts_with(&[0xEF, 0xBB, 0xBF]) {
                slice = &slice[3..];
            }
        }
        String::from_utf8_lossy(slice).into_owned()
    }

    fn process_line(&mut self, line: &str) {
        if line.is_empty() {
            self.dispatch_event();
            return;
        }

        if line.starts_with(':') {
            return;
        }

        let (field, value) = match line.find(':') {
            None => (line, ""),
            Some(colon_index) => {
                let field = &line[..colon_index];
                let raw_value = &line[colon_index + 1..];
                let value = match raw_value.strip_prefix(' ') {
                    Some(stripped) => stripped,
                    None => raw_value,
                };
                (field, value)
            }
        };

        self.process_field(field, value);
    }

    fn process_field(&mut self, field: &str, value: &str) {
        match field {
            "event" => self.event_type_buffer = value.to_string(),
            "data" => {
                self.data_buffer.push_str(value);
                self.data_buffer.push('\n');
            }
            "id" => {
                if !value.contains('\0') {
                    self.current_event_id = Some(value.to_string());
                    self.last_event_id_buffer = Some(value.to_string());
                } else {
                    self.current_event_id = None;
                }
            }
            "retry" => {
                if !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()) {
                    self.reconnection_time = value.parse::<f64>().ok();
                }
            }
            _ => {}
        }
    }

    fn dispatch_event(&mut self) {
        if self.data_buffer.is_empty() {
            self.data_buffer.clear();
            self.event_type_buffer.clear();
            return;
        }

        if self.data_buffer.ends_with('\n') {
            self.data_buffer.pop();
        }

        let event = ISSEEvent {
            event_type: if self.event_type_buffer.is_empty() {
                "message".to_string()
            } else {
                self.event_type_buffer.clone()
            },
            data: self.data_buffer.clone(),
            id: self.current_event_id.clone(),
            retry: self.reconnection_time,
        };
        (self.on_event)(event);

        self.reset();
    }

    /// Resets the data and event type buffers and the current event id. The last event id is
    /// kept for reconnection.
    pub fn reset(&mut self) {
        self.data_buffer.clear();
        self.event_type_buffer.clear();
        self.current_event_id = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn parses_events_and_fields() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        let mut parser = SSEParser::new(move |event| {
            sink.lock().unwrap().push(event);
        });

        parser.feed(b": comment\nretry: 2500\nid: 7\nevent: custom\ndata: hello\ndata: world\n\n");
        assert_eq!(parser.get_last_event_id(), Some("7"));
        assert_eq!(parser.get_reconnection_time(), Some(2500.0));
        let captured = events.lock().unwrap().clone();
        assert_eq!(
            captured,
            vec![ISSEEvent {
                event_type: "custom".to_string(),
                data: "hello\nworld".to_string(),
                id: Some("7".to_string()),
                retry: Some(2500.0),
            }]
        );
        assert_eq!(parser.get_last_event_id(), Some("7"));

        parser.feed(b"data: second\n\n");
        let captured = events.lock().unwrap().clone();
        assert_eq!(captured.len(), 2);
        assert_eq!(captured[1].event_type, "message");
        assert_eq!(captured[1].data, "second");
        assert_eq!(captured[1].id, None);
    }

    #[test]
    fn handles_line_endings_split_chunks_and_utf8() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        let mut parser = SSEParser::new(move |event| {
            sink.lock().unwrap().push(event);
        });

        // BOM followed by a line ending split between CR and LF.
        parser.feed(&[0xEF, 0xBB, 0xBF, b'd', b'a', b't', b'a', b':', b' ', b'a', CR]);
        parser.feed(&[LF, LF]);
        assert_eq!(events.lock().unwrap().len(), 1);
        assert_eq!(events.lock().unwrap()[0].data, "a");

        // Multi byte character split across fed chunks.
        let text = "data: héllo\r\n\r\n".as_bytes();
        let split = 8;
        parser.feed(&text[..split]);
        assert_eq!(events.lock().unwrap().len(), 1);
        parser.feed(&text[split..]);
        let captured = events.lock().unwrap().clone();
        assert_eq!(captured.len(), 2);
        assert_eq!(captured[1].data, "héllo");

        // CR-only line endings and id with a NUL byte is ignored.
        parser.feed(b"id: bad\0id\rdata: x\r\r");
        let captured = events.lock().unwrap().clone();
        assert_eq!(captured.len(), 3);
        assert_eq!(captured[2].data, "x");
        assert_eq!(captured[2].id, None);

        // Empty chunks are ignored.
        parser.feed(b"");
    }

    #[test]
    fn dispatches_only_when_data_exists_and_resets() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        let mut parser = SSEParser::new(move |event| {
            sink.lock().unwrap().push(event);
        });
        parser.feed(b"event: ping\n\n");
        assert!(events.lock().unwrap().is_empty());

        parser.feed(b"data: one\n");
        parser.feed(b"data: two\n\n");
        let captured = events.lock().unwrap().clone();
        assert_eq!(captured.len(), 1);
        assert_eq!(captured[0].data, "one\ntwo");

        parser.feed(b"data:three\n\n");
        assert_eq!(events.lock().unwrap().len(), 2);
        assert_eq!(events.lock().unwrap()[1].data, "three");
    }
}

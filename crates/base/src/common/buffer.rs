// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/buffer.ts.
//!
//! The TypeScript file has optional Node.js Buffer fast paths. The Rust port always uses the
//! portable `Uint8Array` behaviour on a `Vec<u8>`. `slice` returns a copy instead of a view over
//! the same backing store. The stream helper functions (`readableToBuffer` and friends) are
//! ported together with the stream module.

use std::fmt;

/// Growable byte buffer with the same operations as the TypeScript `VSBuffer`.
#[derive(Clone, PartialEq, Eq)]
pub struct VSBuffer {
    buffer: Vec<u8>,
}

impl fmt::Debug for VSBuffer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "VSBuffer({} bytes)", self.buffer.len())
    }
}

impl fmt::Display for VSBuffer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&String::from_utf8_lossy(&self.buffer))
    }
}

impl VSBuffer {
    /// Creates a zero filled buffer of the given length.
    pub fn alloc(byte_length: usize) -> Self {
        Self {
            buffer: vec![0; byte_length],
        }
    }

    /// Wraps existing bytes without encoding them.
    pub fn wrap(actual: Vec<u8>) -> Self {
        Self { buffer: actual }
    }

    /// UTF-8 encodes a string into a buffer.
    pub fn from_string(source: &str) -> Self {
        Self {
            buffer: source.as_bytes().to_vec(),
        }
    }

    /// Creates a buffer from byte values.
    pub fn from_byte_array(source: &[u8]) -> Self {
        Self {
            buffer: source.to_vec(),
        }
    }

    /// Concatenates buffers. When `total_length` is given the result has that size.
    pub fn concat(buffers: &[VSBuffer], total_length: Option<usize>) -> Self {
        let total = total_length
            .unwrap_or_else(|| buffers.iter().map(|buffer| buffer.buffer.len()).sum());
        let mut result = Self::alloc(total);
        let mut offset = 0usize;
        for element in buffers {
            result.set(element, offset);
            offset += element.byte_length();
        }
        result
    }

    /// Returns true when the value is a native Node.js buffer. The Rust port has no such buffers.
    pub fn is_native_buffer(_buffer: &[u8]) -> bool {
        false
    }

    /// Returns the UTF-8 byte length of the string without allocating a buffer. Named
    /// `byte_length_of` because Rust cannot overload it with the instance method `byte_length`.
    pub fn byte_length_of(source: &str) -> usize {
        source.len()
    }

    /// Returns the raw bytes.
    pub fn buffer(&self) -> &[u8] {
        &self.buffer
    }

    /// Returns the number of bytes.
    pub fn byte_length(&self) -> usize {
        self.buffer.len()
    }

    /// Returns a copy of the bytes.
    pub fn to_vec(&self) -> Vec<u8> {
        self.buffer.clone()
    }

    /// Returns a copy of the buffer.
    pub fn clone_buffer(&self) -> VSBuffer {
        self.clone()
    }

    /// Returns a copy of the bytes in the given range. Bounds are clamped to the buffer length.
    pub fn slice(&self, start: usize, end: Option<usize>) -> VSBuffer {
        let length = self.buffer.len();
        let start = start.min(length);
        let end = end.unwrap_or(length).min(length);
        if start >= end {
            return VSBuffer::wrap(Vec::new());
        }
        VSBuffer::wrap(self.buffer[start..end].to_vec())
    }

    /// Copies another buffer into this buffer at the given offset.
    ///
    /// Panics when the destination range is out of bounds.
    pub fn set(&mut self, source: &VSBuffer, offset: usize) {
        self.set_bytes(source.buffer(), offset);
    }

    /// Copies bytes into this buffer at the given offset.
    ///
    /// Panics when the destination range is out of bounds.
    pub fn set_bytes(&mut self, source: &[u8], offset: usize) {
        let end = offset + source.len();
        assert!(
            end <= self.buffer.len(),
            "offset out of bounds: {}..{} for buffer of length {}",
            offset,
            end,
            self.buffer.len()
        );
        self.buffer[offset..end].copy_from_slice(source);
    }

    /// Reads a big endian 32 bit integer.
    pub fn read_u32_be(&self, offset: usize) -> u32 {
        read_u32_be(&self.buffer, offset)
    }

    /// Writes a big endian 32 bit integer.
    pub fn write_u32_be(&mut self, value: u32, offset: usize) {
        write_u32_be(&mut self.buffer, value, offset);
    }

    /// Reads a little endian 16 bit integer.
    pub fn read_u16_le(&self, offset: usize) -> u16 {
        read_u16_le(&self.buffer, offset)
    }

    /// Reads a little endian 32 bit integer.
    pub fn read_u32_le(&self, offset: usize) -> u32 {
        read_u32_le(&self.buffer, offset)
    }

    /// Writes a little endian 32 bit integer.
    pub fn write_u32_le(&mut self, value: u32, offset: usize) {
        write_u32_le(&mut self.buffer, value, offset);
    }

    /// Writes a little endian 16 bit integer.
    pub fn write_u16_le(&mut self, value: u16, offset: usize) {
        write_u16_le(&mut self.buffer, value, offset);
    }

    /// Reads one byte.
    pub fn read_u8(&self, offset: usize) -> u8 {
        read_u8(&self.buffer, offset)
    }

    /// Writes one byte.
    pub fn write_u8(&mut self, value: u8, offset: usize) {
        write_u8(&mut self.buffer, value, offset);
    }

    /// Returns the index of the first occurrence of the subarray, starting at `offset`.
    pub fn index_of(&self, subarray: &[u8], offset: usize) -> Option<usize> {
        binary_index_of(&self.buffer, subarray, offset)
    }

    /// Returns true when both buffers contain the same bytes.
    pub fn equals(&self, other: &VSBuffer) -> bool {
        self.buffer == other.buffer
    }
}

/// Like `String::find`, but for byte slices. Uses the Boyer-Moore-Horspool algorithm.
pub fn binary_index_of(haystack: &[u8], needle: &[u8], offset: usize) -> Option<usize> {
    let needle_len = needle.len();
    let haystack_len = haystack.len();

    if needle_len == 0 {
        return Some(0);
    }

    if needle_len == 1 {
        if offset >= haystack_len {
            return None;
        }
        return haystack[offset..]
            .iter()
            .position(|value| *value == needle[0])
            .map(|index| index + offset);
    }

    if offset > haystack_len || needle_len > haystack_len - offset {
        return None;
    }

    let mut table = [needle_len; 256];
    for i in 0..needle_len {
        table[needle[i] as usize] = needle_len - i - 1;
    }

    let mut i = offset + needle_len - 1;
    let mut j = needle_len - 1;
    while i < haystack_len {
        if haystack[i] == needle[j] {
            if j == 0 {
                return Some(i);
            }
            i -= 1;
            j -= 1;
        } else {
            let shift = needle_len - j;
            let table_shift = table[haystack[i] as usize];
            i += shift.max(table_shift);
            j = needle_len - 1;
        }
    }

    None
}

/// Reads a little endian 16 bit integer.
///
/// Panics when the range is out of bounds.
pub fn read_u16_le(source: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([source[offset], source[offset + 1]])
}

/// Writes a little endian 16 bit integer.
///
/// Panics when the range is out of bounds.
pub fn write_u16_le(destination: &mut [u8], value: u16, offset: usize) {
    let bytes = value.to_le_bytes();
    destination[offset] = bytes[0];
    destination[offset + 1] = bytes[1];
}

/// Reads a big endian 32 bit integer.
///
/// Panics when the range is out of bounds.
pub fn read_u32_be(source: &[u8], offset: usize) -> u32 {
    u32::from_be_bytes([
        source[offset],
        source[offset + 1],
        source[offset + 2],
        source[offset + 3],
    ])
}

/// Writes a big endian 32 bit integer.
///
/// Panics when the range is out of bounds.
pub fn write_u32_be(destination: &mut [u8], value: u32, offset: usize) {
    let bytes = value.to_be_bytes();
    destination[offset] = bytes[0];
    destination[offset + 1] = bytes[1];
    destination[offset + 2] = bytes[2];
    destination[offset + 3] = bytes[3];
}

/// Reads a little endian 32 bit integer.
///
/// Panics when the range is out of bounds.
pub fn read_u32_le(source: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        source[offset],
        source[offset + 1],
        source[offset + 2],
        source[offset + 3],
    ])
}

/// Writes a little endian 32 bit integer.
///
/// Panics when the range is out of bounds.
pub fn write_u32_le(destination: &mut [u8], value: u32, offset: usize) {
    let bytes = value.to_le_bytes();
    destination[offset] = bytes[0];
    destination[offset + 1] = bytes[1];
    destination[offset + 2] = bytes[2];
    destination[offset + 3] = bytes[3];
}

/// Reads one byte.
///
/// Panics when the offset is out of bounds.
pub fn read_u8(source: &[u8], offset: usize) -> u8 {
    source[offset]
}

/// Writes one byte.
///
/// Panics when the offset is out of bounds.
pub fn write_u8(destination: &mut [u8], value: u8, offset: usize) {
    destination[offset] = value;
}

const BASE64_ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const BASE64_URL_SAFE_ALPHABET: &[u8] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Decodes base64 to a buffer. URL-safe and unpadded base64 are allowed.
///
/// Returns an error for characters outside the base64 alphabets. The error text matches the
/// `SyntaxError` message of the TypeScript code.
pub fn decode_base64(encoded: &str) -> Result<VSBuffer, String> {
    let mut building: u32 = 0;
    let mut remainder = 0u8;
    let mut buffer = vec![0u8; encoded.len() + 4];
    let mut bufi = 0usize;

    for ch in encoded.chars() {
        let code = ch as u32;
        if (65..=90).contains(&code) {
            append_base64(code - 65, &mut building, &mut remainder, &mut buffer, &mut bufi);
        } else if (97..=122).contains(&code) {
            append_base64(code - 97 + 26, &mut building, &mut remainder, &mut buffer, &mut bufi);
        } else if (48..=57).contains(&code) {
            append_base64(code - 48 + 52, &mut building, &mut remainder, &mut buffer, &mut bufi);
        } else if code == 43 || code == 45 {
            append_base64(62, &mut building, &mut remainder, &mut buffer, &mut bufi);
        } else if code == 47 || code == 95 {
            append_base64(63, &mut building, &mut remainder, &mut buffer, &mut bufi);
        } else if code == 61 {
            break;
        } else {
            return Err(format!("Unexpected base64 character {}", ch));
        }
    }

    let unpadded = bufi;
    while remainder > 0 {
        append_base64(0, &mut building, &mut remainder, &mut buffer, &mut bufi);
    }

    Ok(VSBuffer::wrap(buffer[..unpadded].to_vec()))
}

fn append_base64(
    value: u32,
    building: &mut u32,
    remainder: &mut u8,
    buffer: &mut [u8],
    bufi: &mut usize,
) {
    match *remainder {
        3 => {
            buffer[*bufi] = (*building | value) as u8;
            *bufi += 1;
            *remainder = 0;
        }
        2 => {
            buffer[*bufi] = (*building | (value >> 2)) as u8;
            *bufi += 1;
            *building = value << 6;
            *remainder = 3;
        }
        1 => {
            buffer[*bufi] = (*building | (value >> 4)) as u8;
            *bufi += 1;
            *building = value << 4;
            *remainder = 2;
        }
        _ => {
            *building = value << 2;
            *remainder = 1;
        }
    }
}

/// Encodes a buffer to a base64 string. With `url_safe` the URL safe alphabet is used, and with
/// `padded` set to false no trailing `=` characters are added.
pub fn encode_base64(buffer: &VSBuffer, padded: bool, url_safe: bool) -> String {
    let dictionary = if url_safe {
        BASE64_URL_SAFE_ALPHABET
    } else {
        BASE64_ALPHABET
    };
    let bytes = buffer.buffer();
    let mut output = String::new();

    let remainder = bytes.len() % 3;
    let main_len = bytes.len() - remainder;
    let mut i = 0;
    while i < main_len {
        let a = bytes[i] as u32;
        let b = bytes[i + 1] as u32;
        let c = bytes[i + 2] as u32;

        output.push(dictionary[(a >> 2) as usize] as char);
        output.push(dictionary[((a << 4 | b >> 4) & 0b111111) as usize] as char);
        output.push(dictionary[((b << 2 | c >> 6) & 0b111111) as usize] as char);
        output.push(dictionary[(c & 0b111111) as usize] as char);
        i += 3;
    }

    if remainder == 1 {
        let a = bytes[i] as u32;
        output.push(dictionary[(a >> 2) as usize] as char);
        output.push(dictionary[((a << 4) & 0b111111) as usize] as char);
        if padded {
            output.push_str("==");
        }
    } else if remainder == 2 {
        let a = bytes[i] as u32;
        let b = bytes[i + 1] as u32;
        output.push(dictionary[(a >> 2) as usize] as char);
        output.push(dictionary[((a << 4 | b >> 4) & 0b111111) as usize] as char);
        output.push(dictionary[((b << 2) & 0b111111) as usize] as char);
        if padded {
            output.push('=');
        }
    }

    output
}

const HEX_CHARS: &[u8] = b"0123456789abcdef";

/// Encodes a buffer to a lower case hex string.
pub fn encode_hex(buffer: &VSBuffer) -> String {
    let mut result = String::with_capacity(buffer.byte_length() * 2);
    for byte in buffer.buffer() {
        result.push(HEX_CHARS[(byte >> 4) as usize] as char);
        result.push(HEX_CHARS[(byte & 0x0f) as usize] as char);
    }
    result
}

fn decode_hex_char(text: &str, position: usize) -> Result<u8, String> {
    let value = text.as_bytes()[position];
    if (48..=57).contains(&value) {
        Ok(value - 48)
    } else if (97..=102).contains(&value) {
        Ok(value - 87)
    } else if (65..=70).contains(&value) {
        Ok(value - 55)
    } else {
        Err(format!("Invalid hex character at position {}", position))
    }
}

/// Decodes a hex string to a buffer.
///
/// Returns an error for an odd length or for characters outside `0-9`, `a-f` and `A-F`.
pub fn decode_hex(hex: &str) -> Result<VSBuffer, String> {
    if hex.len() % 2 != 0 {
        return Err("Hex string must have an even length".to_string());
    }
    let mut out = vec![0u8; hex.len() >> 1];
    let mut i = 0usize;
    let mut out_index = 0usize;
    while i < hex.len() {
        let high = decode_hex_char(hex, i)?;
        i += 1;
        let low = decode_hex_char(hex, i)?;
        i += 1;
        out[out_index] = (high << 4) | low;
        out_index += 1;
    }
    Ok(VSBuffer::wrap(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allocation_and_construction() {
        let empty = VSBuffer::alloc(4);
        assert_eq!(empty.byte_length(), 4);
        assert_eq!(empty.buffer(), &[0, 0, 0, 0]);

        let text = VSBuffer::from_string("héllo");
        assert_eq!(text.byte_length(), 6);
        assert_eq!(text.to_string(), "héllo");
        assert_eq!(VSBuffer::byte_length_of("héllo"), 6);

        let bytes = VSBuffer::from_byte_array(&[1, 2, 3]);
        assert_eq!(bytes.buffer(), &[1, 2, 3]);
        assert_eq!(VSBuffer::wrap(vec![4]).to_vec(), vec![4]);

        let joined = VSBuffer::concat(&[bytes.clone(), VSBuffer::wrap(vec![4, 5])], None);
        assert_eq!(joined.to_vec(), vec![1, 2, 3, 4, 5]);
        let fixed = VSBuffer::concat(&[bytes.clone()], Some(5));
        assert_eq!(fixed.to_vec(), vec![1, 2, 3, 0, 0]);
        assert!(!VSBuffer::is_native_buffer(bytes.buffer()));
    }

    #[test]
    fn slice_set_and_equality() {
        let mut target = VSBuffer::alloc(5);
        target.set(&VSBuffer::from_byte_array(&[9, 8]), 1);
        assert_eq!(target.to_vec(), vec![0, 9, 8, 0, 0]);
        target.set_bytes(&[7], 4);
        assert_eq!(target.to_vec(), vec![0, 9, 8, 0, 7]);

        let sliced = target.slice(1, Some(4));
        assert_eq!(sliced.to_vec(), vec![9, 8, 0]);
        assert_eq!(target.slice(3, None).to_vec(), vec![0, 7]);
        assert_eq!(target.slice(10, None).to_vec(), Vec::<u8>::new());
        assert_eq!(target.slice(3, Some(1)).to_vec(), Vec::<u8>::new());

        assert!(target.equals(&target.clone()));
        assert!(!target.equals(&sliced));
        assert_eq!(target.clone_buffer().to_vec(), target.to_vec());
    }

    #[test]
    fn integer_read_write_helpers() {
        let mut buffer = VSBuffer::alloc(4);
        buffer.write_u32_be(0x01020304, 0);
        assert_eq!(buffer.to_vec(), vec![1, 2, 3, 4]);
        assert_eq!(buffer.read_u32_be(0), 0x01020304);
        assert_eq!(read_u32_be(buffer.buffer(), 0), 0x01020304);

        buffer.write_u32_le(0x01020304, 0);
        assert_eq!(buffer.to_vec(), vec![4, 3, 2, 1]);
        assert_eq!(buffer.read_u32_le(0), 0x01020304);

        buffer.write_u8(7, 1);
        assert_eq!(buffer.read_u8(1), 7);

        let mut two = [0u8; 2];
        write_u16_le(&mut two, 0x0201, 0);
        assert_eq!(two, [1, 2]);
        assert_eq!(read_u16_le(&two, 0), 0x0201);
        assert_eq!(write_u8(&mut two, 9, 0), ());
        assert_eq!(read_u8(&two, 0), 9);
    }

    #[test]
    fn binary_index_of_finds_subarrays() {
        let haystack = b"hello world hello";
        assert_eq!(binary_index_of(haystack, b"hello", 0), Some(0));
        assert_eq!(binary_index_of(haystack, b"hello", 1), Some(12));
        assert_eq!(binary_index_of(haystack, b"world", 0), Some(6));
        assert_eq!(binary_index_of(haystack, b"xyz", 0), None);
        assert_eq!(binary_index_of(haystack, b"o", 5), Some(7));
        assert_eq!(binary_index_of(haystack, b"", 0), Some(0));
        assert_eq!(binary_index_of(haystack, b"hello world hello!", 0), None);
        let buffer = VSBuffer::from_string("abcabc");
        assert_eq!(buffer.index_of(b"bc", 2), Some(4));
    }

    #[test]
    fn base64_round_trips() {
        let data = VSBuffer::from_byte_array(&[77, 97, 110]);
        assert_eq!(encode_base64(&data, true, false), "TWFu");
        let decoded = decode_base64("TWFu").unwrap();
        assert_eq!(decoded, data);

        let one = VSBuffer::from_byte_array(&[102]);
        assert_eq!(encode_base64(&one, true, false), "Zg==");
        assert_eq!(encode_base64(&one, false, false), "Zg");
        assert_eq!(decode_base64("Zg").unwrap(), one);
        assert_eq!(decode_base64("Zg==").unwrap(), one);

        let two = VSBuffer::from_byte_array(&[102, 111]);
        assert_eq!(encode_base64(&two, true, false), "Zm8=");
        assert_eq!(encode_base64(&two, false, false), "Zm8");

        let url = VSBuffer::from_byte_array(&[0xfb, 0xff]);
        assert_eq!(encode_base64(&url, true, true), "-_8=");
        assert_eq!(decode_base64("-_8=").unwrap(), url);

        assert_eq!(decode_base64("T W F u").unwrap_err(), "Unexpected base64 character  ");
        assert_eq!(decode_base64("TQ").unwrap().to_vec(), vec![77]);
        assert_eq!(decode_base64("").unwrap().to_vec(), Vec::<u8>::new());
    }

    #[test]
    fn hex_round_trips() {
        let data = VSBuffer::from_byte_array(&[0x0a, 0xff, 0x10]);
        assert_eq!(encode_hex(&data), "0aff10");
        assert_eq!(decode_hex("0aff10").unwrap(), data);
        assert_eq!(decode_hex("0AFF10").unwrap(), data);
        assert_eq!(
            decode_hex("abc").unwrap_err(),
            "Hex string must have an even length"
        );
        assert_eq!(
            decode_hex("zz").unwrap_err(),
            "Invalid hex character at position 0"
        );
    }
}

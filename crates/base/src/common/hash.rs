// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/hash.ts.
//!
//! Strings are hashed over UTF-16 code units, exactly like `String.prototype.charCodeAt` in the
//! TypeScript code, so hashes stay compatible with existing stored values.

/// Seed mixed in by array hashing before the elements are hashed.
pub const ARRAY_HASH_SEED: i32 = 104579;

/// Seed mixed in by object hashing before the entries are hashed.
pub const OBJECT_HASH_SEED: i32 = 181387;

/// Mixes a number into a hash value. Keeps the result as a 32 bit integer.
pub fn number_hash(value: i32, initial_hash_val: i32) -> i32 {
    initial_hash_val.wrapping_mul(31).wrapping_add(value)
}

/// Hashes a boolean.
pub fn boolean_hash(value: bool, initial_hash_val: i32) -> i32 {
    number_hash(if value { 433 } else { 863 }, initial_hash_val)
}

/// Hashes a string over its UTF-16 code units.
pub fn string_hash(string: &str, hash_val: i32) -> i32 {
    let mut hash_val = number_hash(149417, hash_val);
    for unit in string.encode_utf16() {
        hash_val = number_hash(unit as i32, hash_val);
    }
    hash_val
}

/// Returns whether the string belongs to a stable percentage sample.
///
/// Panics when `sample_percentage` is not between 0 and 100.
pub fn is_string_in_sample(value: &str, sample_percentage: u32) -> bool {
    assert!(sample_percentage <= 100, "samplePercentage must be an integer between 0 and 100");
    ((string_hash(value, 0) as u32) % 100) < sample_percentage
}

/// Precomputes the affine transform of [`string_hash`] for a fixed string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstantStringHash {
    multiplier: i32,
    addend: i32,
}

impl ConstantStringHash {
    /// Creates the precomputed hash for the fixed value.
    pub fn new(value: &str) -> Self {
        let mut multiplier: i32 = 31;
        for _ in value.encode_utf16() {
            multiplier = multiplier.wrapping_mul(31);
        }
        Self {
            multiplier,
            addend: string_hash(value, 0),
        }
    }

    /// Equivalent to `string_hash(value, hash_val)` for the fixed value.
    pub fn apply(&self, hash_val: i32) -> i32 {
        hash_val.wrapping_mul(self.multiplier).wrapping_add(self.addend)
    }
}

/// Types that can be hashed with [`hash`]. Arrays and strings follow the TypeScript mixing rules.
pub trait Hashable {
    /// Extends the given hash value with this value.
    fn extend_hash(&self, hash_val: i32) -> i32;
}

impl Hashable for bool {
    fn extend_hash(&self, hash_val: i32) -> i32 {
        boolean_hash(*self, hash_val)
    }
}

impl Hashable for i32 {
    fn extend_hash(&self, hash_val: i32) -> i32 {
        number_hash(*self, hash_val)
    }
}

impl Hashable for f64 {
    fn extend_hash(&self, hash_val: i32) -> i32 {
        number_hash(*self as i32, hash_val)
    }
}

impl Hashable for String {
    fn extend_hash(&self, hash_val: i32) -> i32 {
        string_hash(self, hash_val)
    }
}

impl Hashable for str {
    fn extend_hash(&self, hash_val: i32) -> i32 {
        string_hash(self, hash_val)
    }
}

impl<T: Hashable> Hashable for Vec<T> {
    fn extend_hash(&self, hash_val: i32) -> i32 {
        let mut hash_val = number_hash(ARRAY_HASH_SEED, hash_val);
        for item in self {
            hash_val = item.extend_hash(hash_val);
        }
        hash_val
    }
}

impl<T: Hashable + ?Sized> Hashable for &T {
    fn extend_hash(&self, hash_val: i32) -> i32 {
        (**self).extend_hash(hash_val)
    }
}

impl<T: Hashable> Hashable for Option<T> {
    fn extend_hash(&self, hash_val: i32) -> i32 {
        match self {
            Some(value) => value.extend_hash(hash_val),
            None => number_hash(937, hash_val),
        }
    }
}

/// Returns a hash value for a supported value.
pub fn hash<T: Hashable>(value: &T) -> i32 {
    value.extend_hash(0)
}

/// Hashes the input as SHA-1 and returns a lower case hex string. Same result as the async function
/// in the TypeScript code.
pub fn hash_async_string(input: &str) -> String {
    let mut sha = StringSHA1::new();
    sha.update(input);
    sha.digest()
}

const BLOCK_SIZE: usize = 64;
const UNICODE_REPLACEMENT: u32 = 0xFFFD;

fn is_high_surrogate(code: u16) -> bool {
    (0xD800..=0xDBFF).contains(&code)
}

fn is_low_surrogate(code: u16) -> bool {
    (0xDC00..=0xDFFF).contains(&code)
}

fn compute_code_point(high: u16, low: u16) -> u32 {
    ((high as u32 - 0xD800) << 10) + (low as u32 - 0xDC00) + 0x10000
}

/// SHA1 implementation that works on strings and matches the TypeScript implementation.
pub struct StringSHA1 {
    h0: u32,
    h1: u32,
    h2: u32,
    h3: u32,
    h4: u32,
    buff: [u8; BLOCK_SIZE + 3],
    buff_len: usize,
    total_len: usize,
    leftover_high_surrogate: u16,
    finished: bool,
}

impl Default for StringSHA1 {
    fn default() -> Self {
        Self::new()
    }
}

impl StringSHA1 {
    /// Creates a fresh SHA1 state.
    pub fn new() -> Self {
        Self {
            h0: 0x67452301,
            h1: 0xEFCDAB89,
            h2: 0x98BADCFE,
            h3: 0x10325476,
            h4: 0xC3D2E1F0,
            buff: [0u8; BLOCK_SIZE + 3],
            buff_len: 0,
            total_len: 0,
            leftover_high_surrogate: 0,
            finished: false,
        }
    }

    /// Adds a string to the hash. Can be called several times.
    pub fn update(&mut self, string: &str) {
        if string.is_empty() {
            return;
        }

        let units: Vec<u16> = string.encode_utf16().collect();
        let string_len = units.len();
        let mut buff_len = self.buff_len;
        let mut leftover = self.leftover_high_surrogate;
        let mut char_code: u16;
        let mut offset: isize;

        if leftover != 0 {
            char_code = leftover;
            offset = -1;
            leftover = 0;
        } else {
            char_code = units[0];
            offset = 0;
        }

        loop {
            let mut code_point = char_code as u32;
            if is_high_surrogate(char_code) {
                let next_index = offset + 1;
                if next_index < string_len as isize {
                    let next_char_code = units[next_index as usize];
                    if is_low_surrogate(next_char_code) {
                        offset += 1;
                        code_point = compute_code_point(char_code, next_char_code);
                    } else {
                        code_point = UNICODE_REPLACEMENT;
                    }
                } else {
                    leftover = char_code;
                    break;
                }
            } else if is_low_surrogate(char_code) {
                code_point = UNICODE_REPLACEMENT;
            }

            buff_len = self.push(buff_len, code_point);
            offset += 1;
            if offset < string_len as isize {
                char_code = units[offset as usize];
            } else {
                break;
            }
        }

        self.buff_len = buff_len;
        self.leftover_high_surrogate = leftover;
    }

    fn push(&mut self, mut buff_len: usize, code_point: u32) -> usize {
        if code_point < 0x0080 {
            self.buff[buff_len] = code_point as u8;
            buff_len += 1;
        } else if code_point < 0x0800 {
            self.buff[buff_len] = 0b11000000 | ((code_point & 0b0000_0011_1110_0000) >> 6) as u8;
            self.buff[buff_len + 1] = 0b10000000 | (code_point & 0b0011_1111) as u8;
            buff_len += 2;
        } else if code_point < 0x10000 {
            self.buff[buff_len] = 0b11100000 | ((code_point & 0b1111_0000_0000_0000) >> 12) as u8;
            self.buff[buff_len + 1] = 0b10000000 | ((code_point & 0b0000_1111_1100_0000) >> 6) as u8;
            self.buff[buff_len + 2] = 0b10000000 | (code_point & 0b0011_1111) as u8;
            buff_len += 3;
        } else {
            self.buff[buff_len] = 0b11110000 | ((code_point & 0b0001_1100_0000_0000_0000_0000) >> 18) as u8;
            self.buff[buff_len + 1] = 0b10000000 | ((code_point & 0b0000_0011_1111_0000_0000_0000) >> 12) as u8;
            self.buff[buff_len + 2] = 0b10000000 | ((code_point & 0b0000_0000_0000_1111_1100_0000) >> 6) as u8;
            self.buff[buff_len + 3] = 0b10000000 | (code_point & 0b0011_1111) as u8;
            buff_len += 4;
        }

        if buff_len >= BLOCK_SIZE {
            self.step();
            buff_len -= BLOCK_SIZE;
            self.total_len += BLOCK_SIZE;
            self.buff[0] = self.buff[BLOCK_SIZE];
            self.buff[1] = self.buff[BLOCK_SIZE + 1];
            self.buff[2] = self.buff[BLOCK_SIZE + 2];
        }

        buff_len
    }

    /// Finishes the hash and returns the lower case hex digest. Further updates are ignored after
    /// the first digest call, same as in TypeScript.
    pub fn digest(&mut self) -> String {
        if !self.finished {
            self.finished = true;
            if self.leftover_high_surrogate != 0 {
                self.leftover_high_surrogate = 0;
                let buff_len = self.push(self.buff_len, UNICODE_REPLACEMENT);
                self.buff_len = buff_len;
            }
            self.total_len += self.buff_len;
            self.wrap_up();
        }

        format!(
            "{:08x}{:08x}{:08x}{:08x}{:08x}",
            self.h0, self.h1, self.h2, self.h3, self.h4
        )
    }

    fn wrap_up(&mut self) {
        self.buff[self.buff_len] = 0x80;
        self.buff_len += 1;
        for byte in self.buff[self.buff_len..].iter_mut() {
            *byte = 0;
        }

        if self.buff_len > 56 {
            self.step();
            self.buff = [0u8; BLOCK_SIZE + 3];
        }

        let length_bits = 8u64 * self.total_len as u64;
        let high = (length_bits / 4_294_967_296) as u32;
        let low = (length_bits % 4_294_967_296) as u32;
        self.buff[56..60].copy_from_slice(&high.to_be_bytes());
        self.buff[60..64].copy_from_slice(&low.to_be_bytes());

        self.step();
    }

    fn step(&mut self) {
        let mut words = [0u32; 80];
        for index in 0..16 {
            let offset = index * 4;
            words[index] = u32::from_be_bytes([
                self.buff[offset],
                self.buff[offset + 1],
                self.buff[offset + 2],
                self.buff[offset + 3],
            ]);
        }
        for index in 16..80 {
            words[index] = (words[index - 3]
                ^ words[index - 8]
                ^ words[index - 14]
                ^ words[index - 16])
                .rotate_left(1);
        }

        let mut a = self.h0;
        let mut b = self.h1;
        let mut c = self.h2;
        let mut d = self.h3;
        let mut e = self.h4;

        for (index, word) in words.iter().enumerate() {
            let (f, k) = if index < 20 {
                ((b & c) | ((!b) & d), 0x5A827999u32)
            } else if index < 40 {
                (b ^ c ^ d, 0x6ED9EBA1u32)
            } else if index < 60 {
                ((b & c) | (b & d) | (c & d), 0x8F1BBCDCu32)
            } else {
                (b ^ c ^ d, 0xCA62C1D6u32)
            };

            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(*word);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }

        self.h0 = self.h0.wrapping_add(a);
        self.h1 = self.h1.wrapping_add(b);
        self.h2 = self.h2.wrapping_add(c);
        self.h3 = self.h3.wrapping_add(d);
        self.h4 = self.h4.wrapping_add(e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_and_string_hash_match_reference() {
        assert_eq!(number_hash(5, 2), 67);
        assert_eq!(string_hash("", 0), 149417);
        let first = string_hash("abc", 0);
        assert_eq!(first, string_hash("abc", 0));
        assert_ne!(first, string_hash("abd", 0));
    }

    #[test]
    fn constant_string_hash_matches_string_hash() {
        for value in ["", "abc", "hello world", "a\u{1F600}b"] {
            let constant = ConstantStringHash::new(value);
            for seed in [0, 1, -5, 12345] {
                assert_eq!(constant.apply(seed), string_hash(value, seed));
            }
        }
    }

    #[test]
    fn sample_percentage_bounds() {
        assert!(!is_string_in_sample("value", 0));
        assert!(is_string_in_sample("value", 100));
    }

    #[test]
    #[should_panic]
    fn sample_percentage_out_of_range() {
        is_string_in_sample("value", 101);
    }

    #[test]
    fn hashable_values() {
        assert_eq!(hash(&true), boolean_hash(true, 0));
        assert_eq!(hash(&42), number_hash(42, 0));
        assert_eq!(hash(&"abc"), string_hash("abc", 0));
        assert_eq!(hash(&vec![1, 2, 3]), vec![1, 2, 3].extend_hash(0));
        assert_eq!(hash(&None::<i32>), number_hash(937, 0));
        assert_eq!(hash(&Some(7)), number_hash(7, 0));
    }

    #[test]
    fn sha1_known_vectors() {
        assert_eq!(hash_async_string(""), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(hash_async_string("abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(
            hash_async_string("The quick brown fox jumps over the lazy dog"),
            "2fd4e1c67a2d28fced849ee1bb76e7391b93eb12"
        );
    }

    #[test]
    fn sha1_long_input_and_chunks() {
        let input = "a".repeat(1000);
        let expected = hash_async_string(&input);
        let mut sha = StringSHA1::new();
        for chunk in input.as_bytes().chunks(37) {
            sha.update(std::str::from_utf8(chunk).unwrap());
        }
        assert_eq!(sha.digest(), expected);
        assert_eq!(sha.digest(), expected);
        assert_eq!(expected.len(), 40);
    }

    #[test]
    fn sha1_handles_unicode_including_surrogates() {
        assert_eq!(hash_async_string("\u{1F600}"), "9c533688a979a858cbd6a43c9f91aba624651f18");
        assert_eq!(hash_async_string("\u{00E9}"), "bf15be717ac1b080b4f1c456692825891ff5073d");
        assert_eq!(hash_async_string("hello world"), "2aae6c35c94fcfb415dbe95f408b9ce91ee846ed");
    }
}

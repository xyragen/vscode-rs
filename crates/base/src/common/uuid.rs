// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/uuid.ts.

use std::io::Read;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Returns true when the value has the UUID format `8-4-4-4-12` hex digits.
pub fn is_uuid(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    for (index, byte) in bytes.iter().enumerate() {
        match index {
            8 | 13 | 18 | 23 => {
                if *byte != b'-' {
                    return false;
                }
            }
            _ => {
                if !byte.is_ascii_hexdigit() {
                    return false;
                }
            }
        }
    }
    true
}

fn fill_random(bytes: &mut [u8]) {
    #[cfg(unix)]
    {
        if let Ok(mut file) = std::fs::File::open("/dev/urandom") {
            if file.read_exact(bytes).is_ok() {
                return;
            }
        }
    }

    static STATE: AtomicU64 = AtomicU64::new(0);
    let mut seed = STATE.load(Ordering::Relaxed);
    if seed == 0 {
        seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos() as u64)
            .unwrap_or(0x9E3779B97F4A7C15)
            ^ (std::process::id() as u64).wrapping_shl(32);
    }
    for chunk in bytes.chunks_mut(8) {
        seed ^= seed >> 12;
        seed ^= seed << 25;
        seed ^= seed >> 27;
        let value = seed.wrapping_mul(0x2545F4914F6CDD1D);
        let value_bytes = value.to_le_bytes();
        chunk.copy_from_slice(&value_bytes[..chunk.len()]);
    }
    STATE.store(seed, Ordering::Relaxed);
}

/// Generates a version 4 UUID in lower case hex with dashes.
pub fn generate_uuid() -> String {
    let mut data = [0u8; 16];
    fill_random(&mut data);

    // Set the version and variant bits.
    data[6] = (data[6] & 0x0f) | 0x40;
    data[8] = (data[8] & 0x3f) | 0x80;

    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        data[0], data[1], data[2], data[3], data[4], data[5], data[6], data[7], data[8], data[9],
        data[10], data[11], data[12], data[13], data[14], data[15]
    )
}

/// Returns a UUID with a namespace prefix, for example `abc-<uuid>`.
pub fn prefixed_uuid(namespace: &str) -> String {
    format!("{}-{}", namespace, generate_uuid())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuid_format_check() {
        assert!(is_uuid("123e4567-e89b-12d3-a456-426614174000"));
        assert!(is_uuid("123E4567-E89B-12D3-A456-426614174000"));
        assert!(!is_uuid("123e4567-e89b-12d3-a456-42661417400"));
        assert!(!is_uuid("123e4567-e89b-12d3-a456-42661417400g"));
        assert!(!is_uuid("123e4567e89b12d3a456426614174000"));
        assert!(!is_uuid("123e4567-e89b-12d3-a456_426614174000"));
    }

    #[test]
    fn generated_uuid_is_valid_version_four() {
        let first = generate_uuid();
        let second = generate_uuid();
        assert!(is_uuid(&first));
        assert!(is_uuid(&second));
        assert_ne!(first, second);
        assert_eq!(first.as_bytes()[14], b'4');
        assert!(matches!(first.as_bytes()[19], b'8' | b'9' | b'a' | b'b'));
    }

    #[test]
    fn prefixed_uuid_starts_with_namespace() {
        let value = prefixed_uuid("abc");
        assert!(value.starts_with("abc-"));
        assert!(is_uuid(&value[4..]));
    }
}

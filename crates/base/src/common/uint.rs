// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/uint.ts.
//!
//! The TypeScript code returns signed 32 bit values from `v | 0`. The Rust helpers return
//! unsigned values after clamping; values in range never wrap.

/// Integer limits, mirrors the `Constants` enum.
pub const MAX_SAFE_SMALL_INTEGER: i64 = 1 << 30;
pub const MIN_SAFE_SMALL_INTEGER: i64 = -(1 << 30);
/// Max unsigned integer that fits on 8 bits.
pub const MAX_UINT_8: u8 = 255;
/// Max unsigned integer that fits on 16 bits.
pub const MAX_UINT_16: u16 = 65535;
/// Max unsigned integer that fits on 32 bits.
pub const MAX_UINT_32: u32 = 4294967295;
pub const UNICODE_SUPPLEMENTARY_PLANE_BEGIN: u32 = 0x010000;

/// Clamps a number to the range 0 to 255 and truncates the fraction.
pub fn to_uint8(v: f64) -> u8 {
    if v < 0.0 {
        return 0;
    }
    if v > MAX_UINT_8 as f64 {
        return MAX_UINT_8;
    }
    v.trunc() as u8
}

/// Clamps a number to the range 0 to 4294967295 and truncates the fraction.
pub fn to_uint32(v: f64) -> u32 {
    if v < 0.0 {
        return 0;
    }
    if v > MAX_UINT_32 as f64 {
        return MAX_UINT_32;
    }
    v.trunc() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_mirror_v8_limits() {
        assert_eq!(MAX_SAFE_SMALL_INTEGER, 1073741824);
        assert_eq!(MIN_SAFE_SMALL_INTEGER, -1073741824);
        assert_eq!(MAX_UINT_8, 255);
        assert_eq!(MAX_UINT_16, 65535);
        assert_eq!(MAX_UINT_32, 4294967295);
        assert_eq!(UNICODE_SUPPLEMENTARY_PLANE_BEGIN, 0x010000);
    }

    #[test]
    fn to_uint8_and_to_uint32_clamp() {
        assert_eq!(to_uint8(-5.0), 0);
        assert_eq!(to_uint8(12.9), 12);
        assert_eq!(to_uint8(300.0), 255);
        assert_eq!(to_uint8(255.0), 255);
        assert_eq!(to_uint32(-1.0), 0);
        assert_eq!(to_uint32(1234.5), 1234);
        assert_eq!(to_uint32(5_000_000_000.0), MAX_UINT_32);
        assert_eq!(to_uint32(MAX_UINT_32 as f64), MAX_UINT_32);
    }
}

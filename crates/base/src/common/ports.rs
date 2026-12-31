// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/ports.ts.

use crate::common::extpath::next_random;

/// Returns a random port between 1025 and 65535.
pub fn random_port() -> u16 {
    let min = 1025u32;
    let max = 65535u32;
    (min + ((max - min) as f64 * next_random()).floor() as u32) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_ports_are_in_range() {
        for _ in 0..100 {
            let port = random_port();
            assert!((1025..=65535).contains(&port));
        }
    }
}

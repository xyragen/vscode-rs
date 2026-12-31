// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/numbers.ts.

use crate::common::extpath::next_random;

/// Clamps a value to the closed range [min, max].
pub fn clamp(value: f64, min: f64, max: f64) -> f64 {
    value.max(min).min(max)
}

/// Formats a token count for compact display, for example `128K`, `1M` or `1.5M`.
pub fn format_token_count(count: f64) -> String {
    if count >= 1_000_000.0 {
        let value = count / 1_000_000.0;
        let floored = (value * 10.0).floor() / 10.0;
        if floored % 1.0 == 0.0 {
            format!("{:.0}M", floored)
        } else {
            format!("{:.1}M", floored)
        }
    } else if count > 900_000.0 {
        "1M".to_string()
    } else if count >= 1000.0 {
        format!("{}K", (count / 1000.0).round())
    } else {
        format!("{}", count)
    }
}

/// Rotates an index into the range [0, modulo).
///
/// Panics when `modulo` is zero.
pub fn rot(index: i64, modulo: i64) -> i64 {
    assert!(modulo != 0, "modulo must not be zero");
    (modulo + (index % modulo)) % modulo
}

/// Counter that hands out increasing numbers starting at zero.
#[derive(Debug, Default)]
pub struct Counter {
    next: i64,
}

impl Counter {
    /// Creates a counter at zero.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the current number and increments the counter.
    pub fn get_next(&mut self) -> i64 {
        let value = self.next;
        self.next += 1;
        value
    }
}

/// Exponential moving average, mirrors the `MovingAverage` class.
#[derive(Debug, Clone)]
pub struct MovingAverage {
    n: f64,
    val: f64,
}

impl Default for MovingAverage {
    fn default() -> Self {
        Self::new()
    }
}

impl MovingAverage {
    /// Creates an average with no samples.
    pub fn new() -> Self {
        Self { n: 1.0, val: 0.0 }
    }

    /// Adds a value and returns the new average.
    pub fn update(&mut self, value: f64) -> f64 {
        self.val += (value - self.val) / self.n;
        self.n += 1.0;
        self.val
    }

    /// Returns the current average.
    pub fn value(&self) -> f64 {
        self.val
    }
}

/// Average over the last `size` values.
#[derive(Debug, Clone)]
pub struct SlidingWindowAverage {
    n: f64,
    val: f64,
    values: Vec<f64>,
    index: usize,
    sum: f64,
}

impl SlidingWindowAverage {
    /// Creates an average that keeps `size` values.
    ///
    /// Panics when `size` is zero.
    pub fn new(size: usize) -> Self {
        assert!(size > 0, "window size must be greater than zero");
        Self {
            n: 0.0,
            val: 0.0,
            values: vec![0.0; size],
            index: 0,
            sum: 0.0,
        }
    }

    /// Adds a value and returns the new average.
    pub fn update(&mut self, value: f64) -> f64 {
        let old_value = self.values[self.index];
        self.values[self.index] = value;
        self.index = (self.index + 1) % self.values.len();

        self.sum -= old_value;
        self.sum += value;

        if self.n < self.values.len() as f64 {
            self.n += 1.0;
        }

        self.val = self.sum / self.n;
        self.val
    }

    /// Returns the current average.
    pub fn value(&self) -> f64 {
        self.val
    }
}

/// Returns true when the point `(x, y)` is inside the triangle `(ax, ay)`, `(bx, by)`, `(cx, cy)`.
pub fn is_point_within_triangle(
    x: f64,
    y: f64,
    ax: f64,
    ay: f64,
    bx: f64,
    by: f64,
    cx: f64,
    cy: f64,
) -> bool {
    let v0x = cx - ax;
    let v0y = cy - ay;
    let v1x = bx - ax;
    let v1y = by - ay;
    let v2x = x - ax;
    let v2y = y - ay;

    let dot00 = v0x * v0x + v0y * v0y;
    let dot01 = v0x * v1x + v0y * v1y;
    let dot02 = v0x * v2x + v0y * v2y;
    let dot11 = v1x * v1x + v1y * v1y;
    let dot12 = v1x * v2x + v1y * v2y;

    let inv_denom = 1.0 / (dot00 * dot11 - dot01 * dot01);
    let u = (dot11 * dot02 - dot01 * dot12) * inv_denom;
    let v = (dot00 * dot12 - dot01 * dot02) * inv_denom;

    u >= 0.0 && v >= 0.0 && u + v < 1.0
}

/// Returns true with probability `p`.
///
/// Panics when `p` is outside [0, 1].
pub fn random_chance(p: f64) -> bool {
    assert!(p >= 0.0 && p <= 1.0, "p must be between 0 and 1");
    next_random() < p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp_and_rotation() {
        assert_eq!(clamp(5.0, 0.0, 3.0), 3.0);
        assert_eq!(clamp(-1.0, 0.0, 3.0), 0.0);
        assert_eq!(clamp(2.0, 0.0, 3.0), 2.0);
        assert_eq!(rot(0, 5), 0);
        assert_eq!(rot(6, 5), 1);
        assert_eq!(rot(-1, 5), 4);
        assert_eq!(rot(-6, 5), 4);
    }

    #[test]
    fn token_counts() {
        assert_eq!(format_token_count(0.0), "0");
        assert_eq!(format_token_count(999.0), "999");
        assert_eq!(format_token_count(1000.0), "1K");
        assert_eq!(format_token_count(128_400.0), "128K");
        assert_eq!(format_token_count(900_000.0), "900K");
        assert_eq!(format_token_count(950_000.0), "1M");
        assert_eq!(format_token_count(1_000_000.0), "1M");
        assert_eq!(format_token_count(1_234_567.0), "1.2M");
        assert_eq!(format_token_count(1_500_000.0), "1.5M");
    }

    #[test]
    fn counter_and_averages() {
        let mut counter = Counter::new();
        assert_eq!(counter.get_next(), 0);
        assert_eq!(counter.get_next(), 1);
        assert_eq!(counter.get_next(), 2);

        let mut average = MovingAverage::new();
        assert_eq!(average.value(), 0.0);
        assert_eq!(average.update(10.0), 10.0);
        assert_eq!(average.update(20.0), 15.0);
        assert_eq!(average.value(), 15.0);

        let mut window = SlidingWindowAverage::new(3);
        assert_eq!(window.update(3.0), 3.0);
        assert_eq!(window.update(6.0), 4.5);
        assert_eq!(window.update(9.0), 6.0);
        assert_eq!(window.update(12.0), 9.0);
        assert_eq!(window.value(), 9.0);
    }

    #[test]
    fn triangle_and_chance() {
        assert!(is_point_within_triangle(1.0, 1.0, 0.0, 0.0, 4.0, 0.0, 0.0, 4.0));
        assert!(!is_point_within_triangle(3.0, 3.0, 0.0, 0.0, 4.0, 0.0, 0.0, 4.0));
        assert!(!random_chance(0.0));
        assert!(random_chance(1.0));
        assert!(std::panic::catch_unwind(|| random_chance(f64::NAN)).is_err());
    }
}

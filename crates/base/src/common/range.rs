// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/range.ts.

/// Half open range `[start, end)`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct IRange {
    pub start: f64,
    pub end: f64,
}

impl IRange {
    /// Creates a range with the given start and end.
    pub fn new(start: f64, end: f64) -> Self {
        Self { start, end }
    }
}

/// Range with a size value.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct IRangedGroup {
    pub range: IRange,
    pub size: f64,
}

fn empty_range() -> IRange {
    IRange { start: 0.0, end: 0.0 }
}

/// Returns the intersection of two ranges, or `{ start: 0, end: 0 }` when it is empty.
pub fn intersect(one: IRange, other: IRange) -> IRange {
    if one.start >= other.end || other.start >= one.end {
        return empty_range();
    }

    let start = one.start.max(other.start);
    let end = one.end.min(other.end);

    if end - start <= 0.0 {
        return empty_range();
    }

    IRange { start, end }
}

/// Returns true when the range has no length.
pub fn is_empty(range: IRange) -> bool {
    range.end - range.start <= 0.0
}

/// Returns true when two ranges overlap.
pub fn intersects(one: IRange, other: IRange) -> bool {
    !is_empty(intersect(one, other))
}

/// Returns the parts of `one` that are not covered by `other`.
pub fn relative_complement(one: IRange, other: IRange) -> Vec<IRange> {
    let mut result = Vec::new();
    let first = IRange {
        start: one.start,
        end: other.start.min(one.end),
    };
    let second = IRange {
        start: other.end.max(one.start),
        end: one.end,
    };

    if !is_empty(first) {
        result.push(first);
    }
    if !is_empty(second) {
        result.push(second);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intersection_and_overlap() {
        let one = IRange::new(0.0, 10.0);
        let other = IRange::new(5.0, 15.0);
        assert_eq!(intersect(one, other), IRange::new(5.0, 10.0));
        assert_eq!(intersect(one, IRange::new(10.0, 20.0)), empty_range());
        assert_eq!(intersect(one, IRange::new(0.0, 0.0)), empty_range());

        assert!(is_empty(IRange::new(2.0, 2.0)));
        assert!(is_empty(IRange::new(3.0, 1.0)));
        assert!(!is_empty(one));
        assert!(intersects(one, other));
        assert!(!intersects(one, IRange::new(20.0, 30.0)));
    }

    #[test]
    fn relative_complement_splits_ranges() {
        let base = IRange::new(0.0, 10.0);
        assert_eq!(
            relative_complement(base, IRange::new(3.0, 7.0)),
            vec![IRange::new(0.0, 3.0), IRange::new(7.0, 10.0)]
        );
        assert_eq!(
            relative_complement(base, IRange::new(-5.0, 20.0)),
            Vec::<IRange>::new()
        );
        assert_eq!(
            relative_complement(base, IRange::new(10.0, 20.0)),
            vec![base]
        );
    }
}

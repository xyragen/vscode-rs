// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/layout.ts.

use crate::common::range::{self, IRange};

/// Anchor point with an optional size.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct IAnchor {
    pub x: f64,
    pub y: f64,
    pub width: Option<f64>,
    pub height: Option<f64>,
}

/// Horizontal alignment of the view relative to the anchor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnchorAlignment {
    Left,
    Right,
}

/// Vertical position of the view relative to the anchor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnchorPosition {
    Below,
    Above,
}

/// Axis along which the primary layout runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnchorAxisAlignment {
    Vertical,
    Horizontal,
}

/// Position relative to the anchor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IPosition {
    pub top: f64,
    pub left: f64,
}

/// Width and height.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ISize {
    pub width: f64,
    pub height: f64,
}

/// Rectangle described by the top left corner and its size.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct IRect {
    pub top: f64,
    pub left: f64,
    pub width: f64,
    pub height: f64,
}

/// Side of the anchor the view is placed on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutAnchorPosition {
    Before,
    After,
}

/// How the anchor boundary is computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutAnchorMode {
    Avoid,
    Align,
}

/// One dimensional anchor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ILayoutAnchor {
    pub offset: f64,
    pub size: f64,
    /// Defaults to [`LayoutAnchorMode::Avoid`].
    pub mode: Option<LayoutAnchorMode>,
    pub position: LayoutAnchorPosition,
}

/// Outcome of a one dimensional layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutResult {
    Ok,
    Flipped,
    Overlap,
}

/// Position and outcome of a one dimensional layout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ILayoutResult {
    pub position: f64,
    pub result: LayoutResult,
}

/// Lays out a one dimensional view next to an anchor in a viewport.
pub fn layout(viewport_size: f64, view_size: f64, anchor: ILayoutAnchor) -> ILayoutResult {
    let align = anchor.mode == Some(LayoutAnchorMode::Align);
    let layout_after_anchor_boundary = if align {
        anchor.offset
    } else {
        anchor.offset + anchor.size
    };
    let layout_before_anchor_boundary = if align {
        anchor.offset + anchor.size
    } else {
        anchor.offset
    };

    match anchor.position {
        LayoutAnchorPosition::Before => {
            if view_size <= viewport_size - layout_after_anchor_boundary {
                ILayoutResult {
                    position: layout_after_anchor_boundary,
                    result: LayoutResult::Ok,
                }
            } else if view_size <= layout_before_anchor_boundary {
                ILayoutResult {
                    position: layout_before_anchor_boundary - view_size,
                    result: LayoutResult::Flipped,
                }
            } else {
                ILayoutResult {
                    position: (viewport_size - view_size).max(0.0),
                    result: LayoutResult::Overlap,
                }
            }
        }
        LayoutAnchorPosition::After => {
            if view_size <= layout_before_anchor_boundary {
                ILayoutResult {
                    position: layout_before_anchor_boundary - view_size,
                    result: LayoutResult::Ok,
                }
            } else if view_size <= viewport_size - layout_after_anchor_boundary
                && layout_before_anchor_boundary < view_size / 2.0
            {
                ILayoutResult {
                    position: layout_after_anchor_boundary,
                    result: LayoutResult::Flipped,
                }
            } else {
                ILayoutResult {
                    position: 0.0,
                    result: LayoutResult::Overlap,
                }
            }
        }
    }
}

/// Options for two dimensional layout.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ILayout2DOptions {
    /// Defaults to [`AnchorAlignment::Left`].
    pub anchor_alignment: Option<AnchorAlignment>,
    /// Defaults to [`AnchorPosition::Below`].
    pub anchor_position: Option<AnchorPosition>,
    /// Defaults to [`AnchorAxisAlignment::Vertical`].
    pub anchor_axis_alignment: Option<AnchorAxisAlignment>,
}

/// Result of two dimensional layout. The edges are distances to the viewport edges.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ILayout2DResult {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
    pub anchor_alignment: AnchorAlignment,
    pub anchor_position: AnchorPosition,
}

/// Lays out a view relative to an anchor inside a viewport.
pub fn layout2d(
    viewport: IRect,
    view: ISize,
    anchor: IRect,
    options: Option<ILayout2DOptions>,
) -> ILayout2DResult {
    let options = options.unwrap_or_default();
    let mut anchor_alignment = options.anchor_alignment.unwrap_or(AnchorAlignment::Left);
    let mut anchor_position = options.anchor_position.unwrap_or(AnchorPosition::Below);
    let anchor_axis_alignment = options
        .anchor_axis_alignment
        .unwrap_or(AnchorAxisAlignment::Vertical);

    let top;
    let left;

    if anchor_axis_alignment == AnchorAxisAlignment::Vertical {
        let vertical_anchor = ILayoutAnchor {
            offset: anchor.top - viewport.top,
            size: anchor.height,
            position: if anchor_position == AnchorPosition::Below {
                LayoutAnchorPosition::Before
            } else {
                LayoutAnchorPosition::After
            },
            mode: None,
        };
        let mut horizontal_anchor = ILayoutAnchor {
            offset: anchor.left,
            size: anchor.width,
            position: if anchor_alignment == AnchorAlignment::Left {
                LayoutAnchorPosition::Before
            } else {
                LayoutAnchorPosition::After
            },
            mode: Some(LayoutAnchorMode::Align),
        };

        let vertical_layout_result = layout(viewport.height, view.height, vertical_anchor);
        top = vertical_layout_result.position + viewport.top;

        if vertical_layout_result.result == LayoutResult::Flipped {
            anchor_position = if anchor_position == AnchorPosition::Below {
                AnchorPosition::Above
            } else {
                AnchorPosition::Below
            };
        }

        if range::intersects(
            IRange::new(top, top + view.height),
            IRange::new(
                vertical_anchor.offset,
                vertical_anchor.offset + vertical_anchor.size,
            ),
        ) {
            horizontal_anchor.mode = Some(LayoutAnchorMode::Avoid);
        }

        let horizontal_layout_result = layout(viewport.width, view.width, horizontal_anchor);
        left = horizontal_layout_result.position;

        if horizontal_layout_result.result == LayoutResult::Flipped {
            anchor_alignment = if anchor_alignment == AnchorAlignment::Left {
                AnchorAlignment::Right
            } else {
                AnchorAlignment::Left
            };
        }
    } else {
        let horizontal_anchor = ILayoutAnchor {
            offset: anchor.left,
            size: anchor.width,
            position: if anchor_alignment == AnchorAlignment::Left {
                LayoutAnchorPosition::Before
            } else {
                LayoutAnchorPosition::After
            },
            mode: None,
        };
        let mut vertical_anchor = ILayoutAnchor {
            offset: anchor.top,
            size: anchor.height,
            position: if anchor_position == AnchorPosition::Below {
                LayoutAnchorPosition::Before
            } else {
                LayoutAnchorPosition::After
            },
            mode: Some(LayoutAnchorMode::Align),
        };

        let horizontal_layout_result = layout(viewport.width, view.width, horizontal_anchor);
        left = horizontal_layout_result.position;

        if horizontal_layout_result.result == LayoutResult::Flipped {
            anchor_alignment = if anchor_alignment == AnchorAlignment::Left {
                AnchorAlignment::Right
            } else {
                AnchorAlignment::Left
            };
        }

        if range::intersects(
            IRange::new(left, left + view.width),
            IRange::new(
                horizontal_anchor.offset,
                horizontal_anchor.offset + horizontal_anchor.size,
            ),
        ) {
            vertical_anchor.mode = Some(LayoutAnchorMode::Avoid);
        }

        let vertical_layout_result = layout(viewport.height, view.height, vertical_anchor);
        top = vertical_layout_result.position + viewport.top;

        if vertical_layout_result.result == LayoutResult::Flipped {
            anchor_position = if anchor_position == AnchorPosition::Below {
                AnchorPosition::Above
            } else {
                AnchorPosition::Below
            };
        }
    }

    let right = viewport.width - (left + view.width);
    let bottom = viewport.height - (top + view.height);

    ILayout2DResult {
        top,
        left,
        bottom,
        right,
        anchor_alignment,
        anchor_position,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anchor(offset: f64, size: f64, position: LayoutAnchorPosition) -> ILayoutAnchor {
        ILayoutAnchor {
            offset,
            size,
            mode: None,
            position,
        }
    }

    #[test]
    fn one_dimensional_layout_places_and_flips() {
        let after = layout(100.0, 20.0, anchor(10.0, 10.0, LayoutAnchorPosition::Before));
        assert_eq!(after.position, 20.0);
        assert_eq!(after.result, LayoutResult::Ok);

        let flipped = layout(100.0, 20.0, anchor(85.0, 10.0, LayoutAnchorPosition::Before));
        assert_eq!(flipped.position, 65.0);
        assert_eq!(flipped.result, LayoutResult::Flipped);

        let overlap = layout(100.0, 90.0, anchor(50.0, 10.0, LayoutAnchorPosition::Before));
        assert_eq!(overlap.position, 10.0);
        assert_eq!(overlap.result, LayoutResult::Overlap);

        let before = layout(100.0, 20.0, anchor(50.0, 10.0, LayoutAnchorPosition::After));
        assert_eq!(before.position, 30.0);
        assert_eq!(before.result, LayoutResult::Ok);

        let flipped_after = layout(100.0, 20.0, anchor(5.0, 10.0, LayoutAnchorPosition::After));
        assert_eq!(flipped_after.position, 15.0);
        assert_eq!(flipped_after.result, LayoutResult::Flipped);

        let overlap_after = layout(100.0, 90.0, anchor(5.0, 10.0, LayoutAnchorPosition::After));
        assert_eq!(overlap_after.position, 0.0);
        assert_eq!(overlap_after.result, LayoutResult::Overlap);

        let aligned = layout(
            100.0,
            20.0,
            ILayoutAnchor {
                offset: 50.0,
                size: 10.0,
                mode: Some(LayoutAnchorMode::Align),
                position: LayoutAnchorPosition::Before,
            },
        );
        assert_eq!(aligned.position, 50.0);
        assert_eq!(aligned.result, LayoutResult::Ok);
    }

    #[test]
    fn two_dimensional_layout_places_below_anchor() {
        let viewport = IRect {
            top: 0.0,
            left: 0.0,
            width: 200.0,
            height: 200.0,
        };
        let view = ISize {
            width: 50.0,
            height: 20.0,
        };
        let anchor_rect = IRect {
            top: 10.0,
            left: 20.0,
            width: 30.0,
            height: 10.0,
        };
        let result = layout2d(viewport, view, anchor_rect, None);
        assert_eq!(result.top, 20.0);
        assert_eq!(result.left, 20.0);
        assert_eq!(result.bottom, 160.0);
        assert_eq!(result.right, 130.0);
        assert_eq!(result.anchor_alignment, AnchorAlignment::Left);
        assert_eq!(result.anchor_position, AnchorPosition::Below);
    }

    #[test]
    fn two_dimensional_layout_flips_near_bottom_and_right() {
        let viewport = IRect {
            top: 0.0,
            left: 0.0,
            width: 100.0,
            height: 100.0,
        };
        let view = ISize {
            width: 20.0,
            height: 20.0,
        };
        let anchor_rect = IRect {
            top: 85.0,
            left: 85.0,
            width: 10.0,
            height: 10.0,
        };
        let result = layout2d(viewport, view, anchor_rect, None);
        assert_eq!(result.anchor_position, AnchorPosition::Above);
        assert_eq!(result.top, 65.0);
        assert_eq!(result.anchor_alignment, AnchorAlignment::Right);
        assert_eq!(result.left, 75.0);
        assert_eq!(result.bottom, 15.0);
        assert_eq!(result.right, 5.0);

        let horizontal = layout2d(
            viewport,
            view,
            anchor_rect,
            Some(ILayout2DOptions {
                anchor_axis_alignment: Some(AnchorAxisAlignment::Horizontal),
                ..Default::default()
            }),
        );
        assert_eq!(horizontal.anchor_alignment, AnchorAlignment::Right);
        assert_eq!(horizontal.left, 65.0);
        assert_eq!(horizontal.anchor_position, AnchorPosition::Above);
        assert_eq!(horizontal.top, 75.0);
        assert_eq!(horizontal.bottom, 5.0);
        assert_eq!(horizontal.right, 15.0);
    }
}

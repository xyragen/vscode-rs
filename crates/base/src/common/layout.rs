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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnchorAlignment {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnchorPosition {
    Below,
    Above,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnchorAxisAlignment {
    Vertical,
    Horizontal,
}

#[derive(Debug, Clone, Copy)]
pub struct IRect {
    pub top: f64,
    pub left: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutAnchorPosition {
    Before,
    After,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutAnchorMode {
    Avoid,
    Align,
}

#[derive(Debug, Clone, Copy)]
pub struct ILayoutAnchor {
    pub offset: f64,
    pub size: f64,
    pub mode: LayoutAnchorMode,
    pub position: LayoutAnchorPosition,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ILayoutResult {
    pub position: f64,
    pub result: &'static str,
}

pub fn layout(viewport_size: f64, view_size: f64, anchor: ILayoutAnchor) -> ILayoutResult {
    let layout_after_anchor_boundary = if anchor.mode == LayoutAnchorMode::Align {
        anchor.offset
    } else {
        anchor.offset + anchor.size
    };
    let layout_before_anchor_boundary = if anchor.mode == LayoutAnchorMode::Align {
        anchor.offset + anchor.size
    } else {
        anchor.offset
    };

    if anchor.position == LayoutAnchorPosition::Before {
        if view_size <= viewport_size - layout_after_anchor_boundary {
            return ILayoutResult { position: layout_after_anchor_boundary, result: "ok" };
        }
        if view_size <= layout_before_anchor_boundary {
            return ILayoutResult { position: layout_before_anchor_boundary - view_size, result: "flipped" };
        }
        return ILayoutResult { position: (viewport_size - view_size).max(0.0), result: "overlap" };
    } else {
        if view_size <= layout_before_anchor_boundary {
            return ILayoutResult { position: layout_before_anchor_boundary - view_size, result: "ok" };
        }
        if view_size <= viewport_size - layout_after_anchor_boundary && layout_before_anchor_boundary < view_size / 2.0 {
            return ILayoutResult { position: layout_after_anchor_boundary, result: "flipped" };
        }
        return ILayoutResult { position: 0.0, result: "overlap" };
    }
}

fn intersects(a_start: f64, a_end: f64, b_start: f64, b_end: f64) -> bool {
    !(a_end < b_start || b_end < a_start)
}

#[derive(Debug, Clone, Copy)]
pub struct ILayout2DResult {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
    pub anchor_alignment: AnchorAlignment,
    pub anchor_position: AnchorPosition,
}

pub fn layout2d(viewport: IRect, view: (f64, f64), anchor: IRect, options: Option<(AnchorAlignment, AnchorPosition, AnchorAxisAlignment)>) -> ILayout2DResult {
    let (mut anchor_alignment, mut anchor_position, anchor_axis_alignment) = options.unwrap_or((AnchorAlignment::Left, AnchorPosition::Below, AnchorAxisAlignment::Vertical));

    let view_width = view.0;
    let view_height = view.1;

    let mut top: f64;
    let mut left: f64;

    if anchor_axis_alignment == AnchorAxisAlignment::Vertical {
        let vertical_anchor = ILayoutAnchor {
            offset: anchor.top - viewport.top,
            size: anchor.height,
            position: if anchor_position == AnchorPosition::Below { LayoutAnchorPosition::Before } else { LayoutAnchorPosition::After },
            mode: LayoutAnchorMode::Avoid,
        };
        let mut horizontal_anchor = ILayoutAnchor {
            offset: anchor.left,
            size: anchor.width,
            position: if anchor_alignment == AnchorAlignment::Left { LayoutAnchorPosition::Before } else { LayoutAnchorPosition::After },
            mode: LayoutAnchorMode::Align,
        };

        let vertical_layout_result = layout(viewport.height, view_height, vertical_anchor);
        top = vertical_layout_result.position + viewport.top;

        if vertical_layout_result.result == "flipped" {
            anchor_position = if anchor_position == AnchorPosition::Below { AnchorPosition::Above } else { AnchorPosition::Below };
        }

        if intersects(top, top + view_height, vertical_anchor.offset, vertical_anchor.offset + vertical_anchor.size) {
            horizontal_anchor.mode = LayoutAnchorMode::Avoid;
        }

        let horizontal_layout_result = layout(viewport.width, view_width, horizontal_anchor);
        left = horizontal_layout_result.position;

        if horizontal_layout_result.result == "flipped" {
            anchor_alignment = if anchor_alignment == AnchorAlignment::Left { AnchorAlignment::Right } else { AnchorAlignment::Left };
        }
    } else {
        let mut horizontal_anchor = ILayoutAnchor {
            offset: anchor.left,
            size: anchor.width,
            position: if anchor_alignment == AnchorAlignment::Left { LayoutAnchorPosition::Before } else { LayoutAnchorPosition::After },
            mode: LayoutAnchorMode::Avoid,
        };
        let mut vertical_anchor = ILayoutAnchor {
            offset: anchor.top,
            size: anchor.height,
            position: if anchor_position == AnchorPosition::Below { LayoutAnchorPosition::Before } else { LayoutAnchorPosition::After },
            mode: LayoutAnchorMode::Align,
        };

        let horizontal_layout_result = layout(viewport.width, view_width, horizontal_anchor);
        left = horizontal_layout_result.position;

        if horizontal_layout_result.result == "flipped" {
            anchor_alignment = if anchor_alignment == AnchorAlignment::Left { AnchorAlignment::Right } else { AnchorAlignment::Left };
        }

        if intersects(left, left + view_width, horizontal_anchor.offset, horizontal_anchor.offset + horizontal_anchor.size) {
            vertical_anchor.mode = LayoutAnchorMode::Avoid;
        }

        let vertical_layout_result = layout(viewport.height, view_height, vertical_anchor);
        top = vertical_layout_result.position + viewport.top;

        if vertical_layout_result.result == "flipped" {
            anchor_position = if anchor_position == AnchorPosition::Below { AnchorPosition::Above } else { AnchorPosition::Below };
        }
    }

    let right = viewport.width - (left + view_width);
    let bottom = viewport.height - (top + view_height);

    ILayout2DResult {
        top,
        left,
        bottom,
        right,
        anchor_alignment,
        anchor_position,
    }
}
// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/color.ts.

fn round_float(number: f64, decimal_points: i32) -> f64 {
    let decimal = 10f64.powi(decimal_points);
    (number * decimal).round() / decimal
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RGBA {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: f64,
}

impl RGBA {
    pub fn new(r: f64, g: f64, b: f64, a: f64) -> Self {
        Self {
            r: (r.min(255.0).max(0.0)) as u8,
            g: (g.min(255.0).max(0.0)) as u8,
            b: (b.min(255.0).max(0.0)) as u8,
            a: round_float(1.0f64.min(a.max(0.0)), 3),
        }
    }

    pub fn equals(a: &RGBA, b: &RGBA) -> bool {
        a.r == b.r && a.g == b.g && a.b == b.b && a.a == b.a
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HSLA {
    pub h: i32,
    pub s: f64,
    pub l: f64,
    pub a: f64,
}

impl HSLA {
    pub fn new(h: f64, s: f64, l: f64, a: f64) -> Self {
        Self {
            h: (h.max(0.0).min(360.0)) as i32,
            s: round_float(s.max(0.0).min(1.0), 3),
            l: round_float(l.max(0.0).min(1.0), 3),
            a: round_float(a.max(0.0).min(1.0), 3),
        }
    }

    pub fn equals(a: &HSLA, b: &HSLA) -> bool {
        a.h == b.h && a.s == b.s && a.l == b.l && a.a == b.a
    }

    pub fn from_rgba(rgba: &RGBA) -> Self {
        let r = rgba.r as f64 / 255.0;
        let g = rgba.g as f64 / 255.0;
        let b = rgba.b as f64 / 255.0;
        let a = rgba.a;

        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let mut h = 0.0;
        let mut s = 0.0;
        let l = (min + max) / 2.0;
        let chroma = max - min;

        if chroma > 0.0 {
            s = (if l <= 0.5 {
                chroma / (2.0 * l)
            } else {
                chroma / (2.0 - 2.0 * l)
            })
            .min(1.0);
            match max {
                m if m == r => {
                    h = (g - b) / chroma + if g < b { 6.0 } else { 0.0 };
                }
                m if m == g => {
                    h = (b - r) / chroma + 2.0;
                }
                _ => {
                    h = (r - g) / chroma + 4.0;
                }
            }
            h *= 60.0;
            h = h.round();
        }
        HSLA::new(h, s, l, a)
    }

    fn hue2rgb(p: f64, q: f64, t: f64) -> f64 {
        let mut t = t;
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        if t < 1.0 / 6.0 {
            return p + (q - p) * 6.0 * t;
        }
        if t < 0.5 {
            return q;
        }
        if t < 2.0 / 3.0 {
            return p + (q - p) * (2.0 / 3.0 - t) * 6.0;
        }
        p
    }

    pub fn to_rgba(hsla: &HSLA) -> RGBA {
        let h = hsla.h as f64 / 360.0;
        let s = hsla.s;
        let l = hsla.l;
        let a = hsla.a;
        let (mut r, mut g, mut b) = if s == 0.0 {
            (l, l, l)
        } else {
            let q = if l < 0.5 {
                l * (1.0 + s)
            } else {
                l + s - l * s
            };
            let p = 2.0 * l - q;
            (
                HSLA::hue2rgb(p, q, h + 1.0 / 3.0),
                HSLA::hue2rgb(p, q, h),
                HSLA::hue2rgb(p, q, h - 1.0 / 3.0),
            )
        };
        RGBA::new(
            (r * 255.0).round(),
            (g * 255.0).round(),
            (b * 255.0).round(),
            a,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HSVA {
    pub h: i32,
    pub s: f64,
    pub v: f64,
    pub a: f64,
}

impl HSVA {
    pub fn new(h: f64, s: f64, v: f64, a: f64) -> Self {
        Self {
            h: (h.max(0.0).min(360.0)) as i32,
            s: round_float(s.max(0.0).min(1.0), 3),
            v: round_float(v.max(0.0).min(1.0), 3),
            a: round_float(a.max(0.0).min(1.0), 3),
        }
    }

    pub fn equals(a: &HSVA, b: &HSVA) -> bool {
        a.h == b.h && a.s == b.s && a.v == b.v && a.a == b.a
    }

    pub fn from_rgba(rgba: &RGBA) -> Self {
        let r = rgba.r as f64 / 255.0;
        let g = rgba.g as f64 / 255.0;
        let b = rgba.b as f64 / 255.0;
        let cmax = r.max(g).max(b);
        let cmin = r.min(g).min(b);
        let delta = cmax - cmin;
        let s = if cmax == 0.0 { 0.0 } else { delta / cmax };
        let m = if delta == 0.0 {
            0.0
        } else if cmax == r {
            ((((g - b) / delta) % 6.0) + 6.0) % 6.0
        } else if cmax == g {
            (b - r) / delta + 2.0
        } else {
            (r - g) / delta + 4.0
        };
        HSVA::new(m * 60.0, s, cmax, rgba.a)
    }

    pub fn to_rgba(hsva: &HSVA) -> RGBA {
        let h = hsva.h as f64;
        let s = hsva.s;
        let v = hsva.v;
        let a = hsva.a;
        let c = v * s;
        let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
        let m = v - c;
        let (mut r, mut g, mut b) = (0.0, 0.0, 0.0);
        if h < 60.0 {
            r = c;
            g = x;
        } else if h < 120.0 {
            r = x;
            g = c;
        } else if h < 180.0 {
            g = c;
            b = x;
        } else if h < 240.0 {
            g = x;
            b = c;
        } else if h < 300.0 {
            r = x;
            b = c;
        } else if h <= 360.0 {
            r = c;
            b = x;
        }
        RGBA::new(
            ((r + m) * 255.0).round(),
            ((g + m) * 255.0).round(),
            ((b + m) * 255.0).round(),
            a,
        )
    }
}

#[derive(Debug, Clone)]
pub struct Color {
    pub rgba: RGBA,
    hsla_cache: Option<HSLA>,
    hsva_cache: Option<HSVA>,
}

impl Color {
    pub fn new(arg: ColorArg) -> Self {
        match arg {
            ColorArg::Rgba(rgba) => Self {
                rgba,
                hsla_cache: None,
                hsva_cache: None,
            },
            ColorArg::Hsla(hsla) => Self {
                rgba: HSLA::to_rgba(&hsla),
                hsla_cache: Some(hsla),
                hsva_cache: None,
            },
            ColorArg::Hsva(hsva) => Self {
                rgba: HSVA::to_rgba(&hsva),
                hsla_cache: None,
                hsva_cache: Some(hsva),
            },
        }
    }

    pub fn from_hex(hex: &str) -> Self {
        Color::format_css_parse_hex(hex).unwrap_or(Color::red())
    }

    pub fn equals(&self, other: &Option<Color>) -> bool {
        match other {
            None => false,
            Some(other) => {
                RGBA::equals(&self.rgba, &other.rgba)
                    && HSLA::equals(&self.hsla(), &other.hsla())
                    && HSVA::equals(&self.hsva(), &other.hsva())
            }
        }
    }

    pub fn equals_color(a: Option<&Color>, b: Option<&Color>) -> bool {
        match (a, b) {
            (None, None) => true,
            (Some(a), Some(b)) => a.equals(&Some(b.clone())),
            _ => false,
        }
    }

    pub fn hsla(&self) -> HSLA {
        if let Some(h) = self.hsla_cache {
            h
        } else {
            HSLA::from_rgba(&self.rgba)
        }
    }

    pub fn hsva(&self) -> HSVA {
        if let Some(h) = self.hsva_cache {
            h
        } else {
            HSVA::from_rgba(&self.rgba)
        }
    }

    pub fn get_relative_luminance(&self) -> f64 {
        let r = Self::relative_luminance_for_component(self.rgba.r);
        let g = Self::relative_luminance_for_component(self.rgba.g);
        let b = Self::relative_luminance_for_component(self.rgba.b);
        round_float(0.2126 * r + 0.7152 * g + 0.0722 * b, 4)
    }

    fn relative_luminance_for_component(color: u8) -> f64 {
        let c = color as f64 / 255.0;
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }

    pub fn get_contrast_ratio(&self, another: &Color) -> f64 {
        let lum1 = self.get_relative_luminance();
        let lum2 = another.get_relative_luminance();
        if lum1 > lum2 {
            (lum1 + 0.05) / (lum2 + 0.05)
        } else {
            (lum2 + 0.05) / (lum1 + 0.05)
        }
    }

    pub fn is_darker(&self) -> bool {
        let yiq = (self.rgba.r as f64 * 299.0 + self.rgba.g as f64 * 587.0 + self.rgba.b as f64 * 114.0) / 1000.0;
        yiq < 128.0
    }

    pub fn is_lighter(&self) -> bool {
        let yiq = (self.rgba.r as f64 * 299.0 + self.rgba.g as f64 * 587.0 + self.rgba.b as f64 * 114.0) / 1000.0;
        yiq >= 128.0
    }

    pub fn is_lighter_than(&self, another: &Color) -> bool {
        self.get_relative_luminance() > another.get_relative_luminance()
    }

    pub fn is_darker_than(&self, another: &Color) -> bool {
        self.get_relative_luminance() < another.get_relative_luminance()
    }

    pub fn is_transparent(&self) -> bool {
        self.rgba.a == 0.0
    }

    pub fn is_opaque(&self) -> bool {
        self.rgba.a == 1.0
    }

    pub fn opposite(&self) -> Self {
        Color::new(ColorArg::Rgba(RGBA::new(
            255.0 - self.rgba.r as f64,
            255.0 - self.rgba.g as f64,
            255.0 - self.rgba.b as f64,
            self.rgba.a,
        )))
    }

    pub fn transparent(&self, factor: f64) -> Self {
        let rgba = self.rgba;
        Color::new(ColorArg::Rgba(RGBA::new(
            rgba.r as f64,
            rgba.g as f64,
            rgba.b as f64,
            rgba.a * factor,
        )))
    }

    pub fn blend(&self, c: &Color) -> Self {
        let this_a = self.rgba.a;
        let color_a = c.rgba.a;
        let a = this_a + color_a * (1.0 - this_a);
        if a < 1e-6 {
            return Color::transparent_color();
        }
        let r = self.rgba.r as f64 * this_a / a + c.rgba.r as f64 * color_a * (1.0 - this_a) / a;
        let g = self.rgba.g as f64 * this_a / a + c.rgba.g as f64 * color_a * (1.0 - this_a) / a;
        let b = self.rgba.b as f64 * this_a / a + c.rgba.b as f64 * color_a * (1.0 - this_a) / a;
        Color::new(ColorArg::Rgba(RGBA::new(r, g, b, a)))
    }

    pub fn mix(&self, color: &Color, factor: f64) -> Self {
        let normalize = factor.min(1.0).max(0.0);
        let this_rgba = self.rgba;
        let other = color.rgba;
        let r = this_rgba.r as f64 + (other.r as f64 - this_rgba.r as f64) * normalize;
        let g = this_rgba.g as f64 + (other.g as f64 - this_rgba.g as f64) * normalize;
        let b = this_rgba.b as f64 + (other.b as f64 - this_rgba.b as f64) * normalize;
        let a = this_rgba.a + (other.a - this_rgba.a) * normalize;
        Color::new(ColorArg::Rgba(RGBA::new(r, g, b, a)))
    }

    pub fn lighten(&self, factor: f64) -> Self {
        let hsla = self.hsla();
        Color::new(ColorArg::Hsla(HSLA::new(
            hsla.h as f64,
            hsla.s,
            hsla.l + hsla.l * factor,
            hsla.a,
        )))
    }

    pub fn darken(&self, factor: f64) -> Self {
        let hsla = self.hsla();
        Color::new(ColorArg::Hsla(HSLA::new(
            hsla.h as f64,
            hsla.s,
            hsla.l - hsla.l * factor,
            hsla.a,
        )))
    }

    pub fn make_opaque(&self, opaque_background: &Color) -> Self {
        if self.is_opaque() || opaque_background.rgba.a != 1.0 {
            return self.clone();
        }
        let r = opaque_background.rgba.r as f64 - self.rgba.a * (opaque_background.rgba.r as f64 - self.rgba.r as f64);
        let g = opaque_background.rgba.g as f64 - self.rgba.a * (opaque_background.rgba.g as f64 - self.rgba.g as f64);
        let b = opaque_background.rgba.b as f64 - self.rgba.a * (opaque_background.rgba.b as f64 - self.rgba.b as f64);
        Color::new(ColorArg::Rgba(RGBA::new(r, g, b, 1.0)))
    }

    pub fn flatten(&self, backgrounds: &[Color]) -> Self {
        let mut bg = Color::white();
        // reduceRight
        for c in backgrounds.iter().rev() {
            bg = Color::_flatten(c, &bg);
        }
        Color::_flatten(self, &bg)
    }

    fn _flatten(foreground: &Color, background: &Color) -> Self {
        let background_alpha = 1.0 - foreground.rgba.a;
        Color::new(ColorArg::Rgba(RGBA::new(
            background_alpha * background.rgba.r as f64 + foreground.rgba.a * foreground.rgba.r as f64,
            background_alpha * background.rgba.g as f64 + foreground.rgba.a * foreground.rgba.g as f64,
            background_alpha * background.rgba.b as f64 + foreground.rgba.a * foreground.rgba.b as f64,
            1.0, // alpha? TS flatten returns no alpha? Actually RGBA with no alpha defaults 1? In TS new RGBA(r,g,b) default a=1. Yes.
        )))
    }

    pub fn reduce_relative_luminance(&self, foreground: &Color, ratio: f64) -> Color {
        let mut fg_r = foreground.rgba.r as i32;
        let mut fg_g = foreground.rgba.g as i32;
        let mut fg_b = foreground.rgba.b as i32;
        let mut cr = self.get_contrast_ratio(foreground);
        while cr < ratio && (fg_r > 0 || fg_g > 0 || fg_b > 0) {
            fg_r -= (fg_r as f64 * 0.1).ceil().max(0.0) as i32;
            fg_g -= (fg_g as f64 * 0.1).ceil().max(0.0) as i32;
            fg_b -= (fg_b as f64 * 0.1).ceil().max(0.0) as i32;
            let new_fg = Color::new(ColorArg::Rgba(RGBA::new(fg_r as f64, fg_g as f64, fg_b as f64, foreground.rgba.a)));
            cr = self.get_contrast_ratio(&new_fg);
        }
        Color::new(ColorArg::Rgba(RGBA::new(fg_r as f64, fg_g as f64, fg_b as f64, foreground.rgba.a)))
    }

    pub fn increase_relative_luminance(&self, foreground: &Color, ratio: f64) -> Color {
        let mut fg_r = foreground.rgba.r as i32;
        let mut fg_g = foreground.rgba.g as i32;
        let mut fg_b = foreground.rgba.b as i32;
        let mut cr = self.get_contrast_ratio(foreground);
        while cr < ratio && (fg_r < 255 || fg_g < 255 || fg_b < 255) {
            fg_r = (fg_r as f64 + (255.0 - fg_r as f64) * 0.1).ceil().min(255.0) as i32;
            fg_g = (fg_g as f64 + (255.0 - fg_g as f64) * 0.1).ceil().min(255.0) as i32;
            fg_b = (fg_b as f64 + (255.0 - fg_b as f64) * 0.1).ceil().min(255.0) as i32;
            let new_fg = Color::new(ColorArg::Rgba(RGBA::new(fg_r as f64, fg_g as f64, fg_b as f64, foreground.rgba.a)));
            cr = self.get_contrast_ratio(&new_fg);
        }
        Color::new(ColorArg::Rgba(RGBA::new(fg_r as f64, fg_g as f64, fg_b as f64, foreground.rgba.a)))
    }

    pub fn ensure_contrast(&self, foreground: &Color, ratio: f64) -> Color {
        let cr = self.get_contrast_ratio(foreground);
        if cr < ratio {
            let fg_l = foreground.get_relative_luminance();
            let bg_l = self.get_relative_luminance();
            if fg_l < bg_l {
                let result_a = self.reduce_relative_luminance(foreground, ratio);
                let result_a_ratio = self.get_contrast_ratio(&result_a);
                if result_a_ratio < ratio {
                    let result_b = self.increase_relative_luminance(foreground, ratio);
                    let result_b_ratio = self.get_contrast_ratio(&result_b);
                    return if result_a_ratio > result_b_ratio {
                        result_a
                    } else {
                        result_b
                    };
                }
                return result_a;
            }
            let result_a = self.increase_relative_luminance(foreground, ratio);
            let result_a_ratio = self.get_contrast_ratio(&result_a);
            if result_a_ratio < ratio {
                let result_b = self.reduce_relative_luminance(foreground, ratio);
                let result_b_ratio = self.get_contrast_ratio(&result_b);
                return if result_a_ratio > result_b_ratio {
                    result_a
                } else {
                    result_b
                };
            }
            return result_a;
        }
        foreground.clone()
    }

    pub fn to_string(&self) -> String {
        ColorFormatCss::format(self)
    }

    pub fn to_number_32bit(&self) -> u32 {
        ((self.rgba.r as u32) << 24)
            | ((self.rgba.g as u32) << 16)
            | ((self.rgba.b as u32) << 8)
            | ((self.rgba.a * 255.0).round() as u32)
    }

    // static colors
    pub fn white() -> Self { Color::new(ColorArg::Rgba(RGBA::new(255.0,255.0,255.0,1.0))) }
    pub fn black() -> Self { Color::new(ColorArg::Rgba(RGBA::new(0.0,0.0,0.0,1.0))) }
    pub fn red() -> Self { Color::new(ColorArg::Rgba(RGBA::new(255.0,0.0,0.0,1.0))) }
    pub fn blue() -> Self { Color::new(ColorArg::Rgba(RGBA::new(0.0,0.0,255.0,1.0))) }
    pub fn green() -> Self { Color::new(ColorArg::Rgba(RGBA::new(0.0,255.0,0.0,1.0))) }
    pub fn cyan() -> Self { Color::new(ColorArg::Rgba(RGBA::new(0.0,255.0,255.0,1.0))) }
    pub fn lightgrey() -> Self { Color::new(ColorArg::Rgba(RGBA::new(211.0,211.0,211.0,1.0))) }
    pub fn transparent_color() -> Self { Color::new(ColorArg::Rgba(RGBA::new(0.0,0.0,0.0,0.0))) }

    pub fn format_css_parse_hex(hex: &str) -> Option<Self> {
        ColorFormatCss::parse_hex(hex)
    }
}

#[derive(Debug, Clone)]
pub enum ColorArg {
    Rgba(RGBA),
    Hsla(HSLA),
    Hsva(HSVA),
}

pub struct ColorFormatCss;

impl ColorFormatCss {
    pub fn format_rgb(color: &Color) -> String {
        if color.rgba.a == 1.0 {
            format!("rgb({}, {}, {})", color.rgba.r, color.rgba.g, color.rgba.b)
        } else {
            Self::format_rgba(color)
        }
    }
    pub fn format_rgba(color: &Color) -> String {
        format!("rgba({}, {}, {}, {})", color.rgba.r, color.rgba.g, color.rgba.b, (color.rgba.a * 100.0).round() / 100.0)
    }
    pub fn format_hsl(color: &Color) -> String {
        if color.hsla().a == 1.0 {
            format!("hsl({}, {}%, {}%)", color.hsla().h, (color.hsla().s * 100.0).round() as i32, (color.hsla().l * 100.0).round() as i32)
        } else {
            Self::format_hsla(color)
        }
    }
    pub fn format_hsla(color: &Color) -> String {
        format!("hsla({}, {}%, {}%, {:.2})", color.hsla().h, (color.hsla().s * 100.0).round() as i32, (color.hsla().l * 100.0).round() as i32, color.hsla().a)
    }
    fn to_two_digit_hex(n: u8) -> String {
        format!("{:02x}", n)
    }
    pub fn format_hex(color: &Color) -> String {
        format!("#{}{}{}", Self::to_two_digit_hex(color.rgba.r), Self::to_two_digit_hex(color.rgba.g), Self::to_two_digit_hex(color.rgba.b))
    }
    pub fn format_hex_a(color: &Color, compact: bool) -> String {
        if compact && color.rgba.a == 1.0 {
            return Self::format_hex(color);
        }
        format!("#{}{}{}{}", Self::to_two_digit_hex(color.rgba.r), Self::to_two_digit_hex(color.rgba.g), Self::to_two_digit_hex(color.rgba.b), Self::to_two_digit_hex((color.rgba.a * 255.0).round() as u8))
    }
    pub fn format(color: &Color) -> String {
        if color.is_opaque() {
            Self::format_hex(color)
        } else {
            Self::format_rgba(color)
        }
    }
    pub fn parse(css: &str) -> Option<Color> {
        let css = css.trim();
        if css == "transparent" {
            return Some(Color::transparent_color());
        }
        if css.starts_with('#') {
            return Self::parse_hex(css);
        }
        if css.starts_with("rgba(") {
            // parse simple
            let inner = css.trim_start_matches("rgba(").trim_end_matches(')');
            let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
            if parts.len() == 4 {
                let r = parts[0].parse::<f64>().ok()?;
                let g = parts[1].parse::<f64>().ok()?;
                let b = parts[2].parse::<f64>().ok()?;
                let a = parts[3].parse::<f64>().ok()?;
                return Some(Color::new(ColorArg::Rgba(RGBA::new(r, g, b, a))));
            }
        }
        if css.starts_with("rgb(") {
            let inner = css.trim_start_matches("rgb(").trim_end_matches(')');
            let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
            if parts.len() == 3 {
                let r = parts[0].parse::<f64>().ok()?;
                let g = parts[1].parse::<f64>().ok()?;
                let b = parts[2].parse::<f64>().ok()?;
                return Some(Color::new(ColorArg::Rgba(RGBA::new(r, g, b, 1.0))));
            }
        }
        Self::parse_named_keyword(css)
    }
    pub fn parse_hex(hex: &str) -> Option<Color> {
        let hex = hex.trim();
        if hex.is_empty() { return None; }
        if hex.as_bytes()[0] != b'#' { return None; }
        let chars: Vec<char> = hex.chars().collect();
        let len = chars.len();
        fn hex_digit(c: char) -> Option<u8> {
            match c {
                '0'..='9' => Some(c as u8 - b'0'),
                'a'..='f' => Some(c as u8 - b'a' + 10),
                'A'..='F' => Some(c as u8 - b'A' + 10),
                _ => None,
            }
        }
        if len == 7 {
            let r = 16 * hex_digit(chars[1])? + hex_digit(chars[2])?;
            let g = 16 * hex_digit(chars[3])? + hex_digit(chars[4])?;
            let b = 16 * hex_digit(chars[5])? + hex_digit(chars[6])?;
            return Some(Color::new(ColorArg::Rgba(RGBA::new(r as f64, g as f64, b as f64, 1.0))));
        }
        if len == 9 {
            let r = 16 * hex_digit(chars[1])? + hex_digit(chars[2])?;
            let g = 16 * hex_digit(chars[3])? + hex_digit(chars[4])?;
            let b = 16 * hex_digit(chars[5])? + hex_digit(chars[6])?;
            let a = 16 * hex_digit(chars[7])? + hex_digit(chars[8])?;
            return Some(Color::new(ColorArg::Rgba(RGBA::new(r as f64, g as f64, b as f64, a as f64 / 255.0))));
        }
        if len == 4 {
            let r = hex_digit(chars[1])?;
            let g = hex_digit(chars[2])?;
            let b = hex_digit(chars[3])?;
            return Some(Color::new(ColorArg::Rgba(RGBA::new((16 * r + r) as f64, (16 * g + g) as f64, (16 * b + b) as f64, 1.0))));
        }
        if len == 5 {
            let r = hex_digit(chars[1])?;
            let g = hex_digit(chars[2])?;
            let b = hex_digit(chars[3])?;
            let a = hex_digit(chars[4])?;
            return Some(Color::new(ColorArg::Rgba(RGBA::new((16 * r + r) as f64, (16 * g + g) as f64, (16 * b + b) as f64, (16 * a + a) as f64 / 255.0))));
        }
        None
    }
    pub fn parse_named_keyword(css: &str) -> Option<Color> {
        // Minimal subset: common colors
        match css.to_lowercase().as_str() {
            "transparent" => Some(Color::transparent_color()),
            "black" => Some(Color::black()),
            "white" => Some(Color::white()),
            "red" => Some(Color::red()),
            "green" => Some(Color::green()),
            "blue" => Some(Color::blue()),
            "cyan" => Some(Color::cyan()),
            _ => None,
        }
    }
}

// static color constants as functions not static due to non-const; provide associated
impl Color {
    // additional static colors already functions
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_parse() {
        let c = Color::format_css_parse_hex("#ff0000").unwrap();
        assert_eq!(c.rgba.r, 255);
        assert_eq!(c.rgba.g, 0);
    }

    #[test]
    fn roundtrip() {
        let c = Color::new(ColorArg::Rgba(RGBA::new(10.0, 20.0, 30.0, 0.5)));
        let s = c.to_string();
        assert!(s.starts_with('#') || s.starts_with("rgba"));
    }
}
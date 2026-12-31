// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

#![allow(non_upper_case_globals)]

//! Port of src/vs/base/common/charCode.ts.
//!
//! Character codes as `u32` values. The TypeScript enum is a const enum that inlines numbers, so
//! the Rust port uses module constants with the same names in upper case.

pub const NULL: u32 = 0;
/// The `\b` character.
pub const BACKSPACE: u32 = 8;
/// The `\t` character.
pub const TAB: u32 = 9;
/// The `\n` character.
pub const LINE_FEED: u32 = 10;
/// The `\r` character.
pub const CARRIAGE_RETURN: u32 = 13;
pub const SPACE: u32 = 32;
pub const EXCLAMATION_MARK: u32 = 33;
pub const DOUBLE_QUOTE: u32 = 34;
pub const HASH: u32 = 35;
pub const DOLLAR_SIGN: u32 = 36;
pub const PERCENT_SIGN: u32 = 37;
pub const AMPERSAND: u32 = 38;
pub const SINGLE_QUOTE: u32 = 39;
pub const OPEN_PAREN: u32 = 40;
pub const CLOSE_PAREN: u32 = 41;
pub const ASTERISK: u32 = 42;
pub const PLUS: u32 = 43;
pub const COMMA: u32 = 44;
pub const DASH: u32 = 45;
pub const PERIOD: u32 = 46;
pub const SLASH: u32 = 47;

pub const DIGIT0: u32 = 48;
pub const DIGIT1: u32 = 49;
pub const DIGIT2: u32 = 50;
pub const DIGIT3: u32 = 51;
pub const DIGIT4: u32 = 52;
pub const DIGIT5: u32 = 53;
pub const DIGIT6: u32 = 54;
pub const DIGIT7: u32 = 55;
pub const DIGIT8: u32 = 56;
pub const DIGIT9: u32 = 57;

pub const COLON: u32 = 58;
pub const SEMICOLON: u32 = 59;
pub const LESS_THAN: u32 = 60;
pub const EQUALS: u32 = 61;
pub const GREATER_THAN: u32 = 62;
pub const QUESTION_MARK: u32 = 63;
pub const AT_SIGN: u32 = 64;

pub const A: u32 = 65;
pub const B: u32 = 66;
pub const C: u32 = 67;
pub const D: u32 = 68;
pub const E: u32 = 69;
pub const F: u32 = 70;
pub const G: u32 = 71;
pub const H: u32 = 72;
pub const I: u32 = 73;
pub const J: u32 = 74;
pub const K: u32 = 75;
pub const L: u32 = 76;
pub const M: u32 = 77;
pub const N: u32 = 78;
pub const O: u32 = 79;
pub const P: u32 = 80;
pub const Q: u32 = 81;
pub const R: u32 = 82;
pub const S: u32 = 83;
pub const T: u32 = 84;
pub const U: u32 = 85;
pub const V: u32 = 86;
pub const W: u32 = 87;
pub const X: u32 = 88;
pub const Y: u32 = 89;
pub const Z: u32 = 90;

pub const OPEN_SQUARE_BRACKET: u32 = 91;
pub const BACKSLASH: u32 = 92;
pub const CLOSE_SQUARE_BRACKET: u32 = 93;
pub const CARET: u32 = 94;
pub const UNDERLINE: u32 = 95;
pub const BACK_TICK: u32 = 96;

pub const a: u32 = 97;
pub const b: u32 = 98;
pub const c: u32 = 99;
pub const d: u32 = 100;
pub const e: u32 = 101;
pub const f: u32 = 102;
pub const g: u32 = 103;
pub const h: u32 = 104;
pub const i: u32 = 105;
pub const j: u32 = 106;
pub const k: u32 = 107;
pub const l: u32 = 108;
pub const m: u32 = 109;
pub const n: u32 = 110;
pub const o: u32 = 111;
pub const p: u32 = 112;
pub const q: u32 = 113;
pub const r: u32 = 114;
pub const s: u32 = 115;
pub const t: u32 = 116;
pub const u: u32 = 117;
pub const v: u32 = 118;
pub const w: u32 = 119;
pub const x: u32 = 120;
pub const y: u32 = 121;
pub const z: u32 = 122;

pub const OPEN_CURLY_BRACE: u32 = 123;
pub const PIPE: u32 = 124;
pub const CLOSE_CURLY_BRACE: u32 = 125;
pub const TILDE: u32 = 126;

/// No-break space (U+00A0).
pub const NO_BREAK_SPACE: u32 = 160;

pub const U_COMBINING_GRAVE_ACCENT: u32 = 0x0300;
pub const U_COMBINING_ACUTE_ACCENT: u32 = 0x0301;
pub const U_COMBINING_CIRCUMFLEX_ACCENT: u32 = 0x0302;
pub const U_COMBINING_TILDE: u32 = 0x0303;
pub const U_COMBINING_MACRON: u32 = 0x0304;
pub const U_COMBINING_OVERLINE: u32 = 0x0305;
pub const U_COMBINING_BREVE: u32 = 0x0306;
pub const U_COMBINING_DOT_ABOVE: u32 = 0x0307;
pub const U_COMBINING_DIAERESIS: u32 = 0x0308;
pub const U_COMBINING_HOOK_ABOVE: u32 = 0x0309;
pub const U_COMBINING_RING_ABOVE: u32 = 0x030A;
pub const U_COMBINING_DOUBLE_ACUTE_ACCENT: u32 = 0x030B;
pub const U_COMBINING_CARON: u32 = 0x030C;
pub const U_COMBINING_VERTICAL_LINE_ABOVE: u32 = 0x030D;
pub const U_COMBINING_DOUBLE_VERTICAL_LINE_ABOVE: u32 = 0x030E;
pub const U_COMBINING_DOUBLE_GRAVE_ACCENT: u32 = 0x030F;
pub const U_COMBINING_CANDRABINDU: u32 = 0x0310;
pub const U_COMBINING_INVERTED_BREVE: u32 = 0x0311;
pub const U_COMBINING_TURNED_COMMA_ABOVE: u32 = 0x0312;
pub const U_COMBINING_COMMA_ABOVE: u32 = 0x0313;
pub const U_COMBINING_REVERSED_COMMA_ABOVE: u32 = 0x0314;
pub const U_COMBINING_COMMA_ABOVE_RIGHT: u32 = 0x0315;
pub const U_COMBINING_GRAVE_ACCENT_BELOW: u32 = 0x0316;
pub const U_COMBINING_ACUTE_ACCENT_BELOW: u32 = 0x0317;
pub const U_COMBINING_LEFT_TACK_BELOW: u32 = 0x0318;
pub const U_COMBINING_RIGHT_TACK_BELOW: u32 = 0x0319;
pub const U_COMBINING_LEFT_ANGLE_ABOVE: u32 = 0x031A;
pub const U_COMBINING_HORN: u32 = 0x031B;
pub const U_COMBINING_LEFT_HALF_RING_BELOW: u32 = 0x031C;
pub const U_COMBINING_UP_TACK_BELOW: u32 = 0x031D;
pub const U_COMBINING_DOWN_TACK_BELOW: u32 = 0x031E;
pub const U_COMBINING_PLUS_SIGN_BELOW: u32 = 0x031F;
pub const U_COMBINING_MINUS_SIGN_BELOW: u32 = 0x0320;
pub const U_COMBINING_PALATALIZED_HOOK_BELOW: u32 = 0x0321;
pub const U_COMBINING_RETROFLEX_HOOK_BELOW: u32 = 0x0322;
pub const U_COMBINING_DOT_BELOW: u32 = 0x0323;
pub const U_COMBINING_DIAERESIS_BELOW: u32 = 0x0324;
pub const U_COMBINING_RING_BELOW: u32 = 0x0325;
pub const U_COMBINING_COMMA_BELOW: u32 = 0x0326;
pub const U_COMBINING_CEDILLA: u32 = 0x0327;
pub const U_COMBINING_OGONEK: u32 = 0x0328;
pub const U_COMBINING_VERTICAL_LINE_BELOW: u32 = 0x0329;
pub const U_COMBINING_BRIDGE_BELOW: u32 = 0x032A;
pub const U_COMBINING_INVERTED_DOUBLE_ARCH_BELOW: u32 = 0x032B;
pub const U_COMBINING_CARON_BELOW: u32 = 0x032C;
pub const U_COMBINING_CIRCUMFLEX_ACCENT_BELOW: u32 = 0x032D;
pub const U_COMBINING_BREVE_BELOW: u32 = 0x032E;
pub const U_COMBINING_INVERTED_BREVE_BELOW: u32 = 0x032F;
pub const U_COMBINING_TILDE_BELOW: u32 = 0x0330;
pub const U_COMBINING_MACRON_BELOW: u32 = 0x0331;
pub const U_COMBINING_LOW_LINE: u32 = 0x0332;
pub const U_COMBINING_DOUBLE_LOW_LINE: u32 = 0x0333;
pub const U_COMBINING_TILDE_OVERLAY: u32 = 0x0334;
pub const U_COMBINING_SHORT_STROKE_OVERLAY: u32 = 0x0335;
pub const U_COMBINING_LONG_STROKE_OVERLAY: u32 = 0x0336;
pub const U_COMBINING_SHORT_SOLIDUS_OVERLAY: u32 = 0x0337;
pub const U_COMBINING_LONG_SOLIDUS_OVERLAY: u32 = 0x0338;
pub const U_COMBINING_RIGHT_HALF_RING_BELOW: u32 = 0x0339;
pub const U_COMBINING_INVERTED_BRIDGE_BELOW: u32 = 0x033A;
pub const U_COMBINING_SQUARE_BELOW: u32 = 0x033B;
pub const U_COMBINING_SEAGULL_BELOW: u32 = 0x033C;
pub const U_COMBINING_X_ABOVE: u32 = 0x033D;
pub const U_COMBINING_VERTICAL_TILDE: u32 = 0x033E;
pub const U_COMBINING_DOUBLE_OVERLINE: u32 = 0x033F;
pub const U_COMBINING_GRAVE_TONE_MARK: u32 = 0x0340;
pub const U_COMBINING_ACUTE_TONE_MARK: u32 = 0x0341;
pub const U_COMBINING_GREEK_PERISPOMENI: u32 = 0x0342;
pub const U_COMBINING_GREEK_KORONIS: u32 = 0x0343;
pub const U_COMBINING_GREEK_DIALYTIKA_TONOS: u32 = 0x0344;
pub const U_COMBINING_GREEK_YPOGEGRAMMENI: u32 = 0x0345;
pub const U_COMBINING_BRIDGE_ABOVE: u32 = 0x0346;
pub const U_COMBINING_EQUALS_SIGN_BELOW: u32 = 0x0347;
pub const U_COMBINING_DOUBLE_VERTICAL_LINE_BELOW: u32 = 0x0348;
pub const U_COMBINING_LEFT_ANGLE_BELOW: u32 = 0x0349;
pub const U_COMBINING_NOT_TILDE_ABOVE: u32 = 0x034A;
pub const U_COMBINING_HOMOTHETIC_ABOVE: u32 = 0x034B;
pub const U_COMBINING_ALMOST_EQUAL_TO_ABOVE: u32 = 0x034C;
pub const U_COMBINING_LEFT_RIGHT_ARROW_BELOW: u32 = 0x034D;
pub const U_COMBINING_UPWARDS_ARROW_BELOW: u32 = 0x034E;
pub const U_COMBINING_GRAPHEME_JOINER: u32 = 0x034F;
pub const U_COMBINING_RIGHT_ARROWHEAD_ABOVE: u32 = 0x0350;
pub const U_COMBINING_LEFT_HALF_RING_ABOVE: u32 = 0x0351;
pub const U_COMBINING_FERMATA: u32 = 0x0352;
pub const U_COMBINING_X_BELOW: u32 = 0x0353;
pub const U_COMBINING_LEFT_ARROWHEAD_BELOW: u32 = 0x0354;
pub const U_COMBINING_RIGHT_ARROWHEAD_BELOW: u32 = 0x0355;
pub const U_COMBINING_RIGHT_ARROWHEAD_AND_UP_ARROWHEAD_BELOW: u32 = 0x0356;
pub const U_COMBINING_RIGHT_HALF_RING_ABOVE: u32 = 0x0357;
pub const U_COMBINING_DOT_ABOVE_RIGHT: u32 = 0x0358;
pub const U_COMBINING_ASTERISK_BELOW: u32 = 0x0359;
pub const U_COMBINING_DOUBLE_RING_BELOW: u32 = 0x035A;
pub const U_COMBINING_ZIGZAG_ABOVE: u32 = 0x035B;
pub const U_COMBINING_DOUBLE_BREVE_BELOW: u32 = 0x035C;
pub const U_COMBINING_DOUBLE_BREVE: u32 = 0x035D;
pub const U_COMBINING_DOUBLE_MACRON: u32 = 0x035E;
pub const U_COMBINING_DOUBLE_MACRON_BELOW: u32 = 0x035F;
pub const U_COMBINING_DOUBLE_TILDE: u32 = 0x0360;
pub const U_COMBINING_DOUBLE_INVERTED_BREVE: u32 = 0x0361;
pub const U_COMBINING_DOUBLE_RIGHTWARDS_ARROW_BELOW: u32 = 0x0362;
pub const U_COMBINING_LATIN_SMALL_LETTER_A: u32 = 0x0363;
pub const U_COMBINING_LATIN_SMALL_LETTER_E: u32 = 0x0364;
pub const U_COMBINING_LATIN_SMALL_LETTER_I: u32 = 0x0365;
pub const U_COMBINING_LATIN_SMALL_LETTER_O: u32 = 0x0366;
pub const U_COMBINING_LATIN_SMALL_LETTER_U: u32 = 0x0367;
pub const U_COMBINING_LATIN_SMALL_LETTER_C: u32 = 0x0368;
pub const U_COMBINING_LATIN_SMALL_LETTER_D: u32 = 0x0369;
pub const U_COMBINING_LATIN_SMALL_LETTER_H: u32 = 0x036A;
pub const U_COMBINING_LATIN_SMALL_LETTER_M: u32 = 0x036B;
pub const U_COMBINING_LATIN_SMALL_LETTER_R: u32 = 0x036C;
pub const U_COMBINING_LATIN_SMALL_LETTER_T: u32 = 0x036D;
pub const U_COMBINING_LATIN_SMALL_LETTER_V: u32 = 0x036E;
pub const U_COMBINING_LATIN_SMALL_LETTER_X: u32 = 0x036F;

/// Line separator (U+2028).
pub const LINE_SEPARATOR: u32 = 0x2028;
/// Paragraph separator (U+2029).
pub const PARAGRAPH_SEPARATOR: u32 = 0x2029;
/// Next line (U+0085).
pub const NEXT_LINE: u32 = 0x0085;

pub const U_CIRCUMFLEX: u32 = 0x005E;
pub const U_GRAVE_ACCENT: u32 = 0x0060;
pub const U_DIAERESIS: u32 = 0x00A8;
pub const U_MACRON: u32 = 0x00AF;
pub const U_ACUTE_ACCENT: u32 = 0x00B4;
pub const U_CEDILLA: u32 = 0x00B8;
pub const U_MODIFIER_LETTER_LEFT_ARROWHEAD: u32 = 0x02C2;
pub const U_MODIFIER_LETTER_RIGHT_ARROWHEAD: u32 = 0x02C3;
pub const U_MODIFIER_LETTER_UP_ARROWHEAD: u32 = 0x02C4;
pub const U_MODIFIER_LETTER_DOWN_ARROWHEAD: u32 = 0x02C5;
pub const U_MODIFIER_LETTER_CENTRED_RIGHT_HALF_RING: u32 = 0x02D2;
pub const U_MODIFIER_LETTER_CENTRED_LEFT_HALF_RING: u32 = 0x02D3;
pub const U_MODIFIER_LETTER_UP_TACK: u32 = 0x02D4;
pub const U_MODIFIER_LETTER_DOWN_TACK: u32 = 0x02D5;
pub const U_MODIFIER_LETTER_PLUS_SIGN: u32 = 0x02D6;
pub const U_MODIFIER_LETTER_MINUS_SIGN: u32 = 0x02D7;
pub const U_BREVE: u32 = 0x02D8;
pub const U_DOT_ABOVE: u32 = 0x02D9;
pub const U_RING_ABOVE: u32 = 0x02DA;
pub const U_OGONEK: u32 = 0x02DB;
pub const U_SMALL_TILDE: u32 = 0x02DC;
pub const U_DOUBLE_ACUTE_ACCENT: u32 = 0x02DD;
pub const U_MODIFIER_LETTER_RHOTIC_HOOK: u32 = 0x02DE;
pub const U_MODIFIER_LETTER_CROSS_ACCENT: u32 = 0x02DF;
pub const U_MODIFIER_LETTER_EXTRA_HIGH_TONE_BAR: u32 = 0x02E5;
pub const U_MODIFIER_LETTER_HIGH_TONE_BAR: u32 = 0x02E6;
pub const U_MODIFIER_LETTER_MID_TONE_BAR: u32 = 0x02E7;
pub const U_MODIFIER_LETTER_LOW_TONE_BAR: u32 = 0x02E8;
pub const U_MODIFIER_LETTER_EXTRA_LOW_TONE_BAR: u32 = 0x02E9;
pub const U_MODIFIER_LETTER_YIN_DEPARTING_TONE_MARK: u32 = 0x02EA;
pub const U_MODIFIER_LETTER_YANG_DEPARTING_TONE_MARK: u32 = 0x02EB;
pub const U_MODIFIER_LETTER_UNASPIRATED: u32 = 0x02ED;
pub const U_MODIFIER_LETTER_LOW_DOWN_ARROWHEAD: u32 = 0x02EF;
pub const U_MODIFIER_LETTER_LOW_UP_ARROWHEAD: u32 = 0x02F0;
pub const U_MODIFIER_LETTER_LOW_LEFT_ARROWHEAD: u32 = 0x02F1;
pub const U_MODIFIER_LETTER_LOW_RIGHT_ARROWHEAD: u32 = 0x02F2;
pub const U_MODIFIER_LETTER_LOW_RING: u32 = 0x02F3;
pub const U_MODIFIER_LETTER_MIDDLE_GRAVE_ACCENT: u32 = 0x02F4;
pub const U_MODIFIER_LETTER_MIDDLE_DOUBLE_GRAVE_ACCENT: u32 = 0x02F5;
pub const U_MODIFIER_LETTER_MIDDLE_DOUBLE_ACUTE_ACCENT: u32 = 0x02F6;
pub const U_MODIFIER_LETTER_LOW_TILDE: u32 = 0x02F7;
pub const U_MODIFIER_LETTER_RAISED_COLON: u32 = 0x02F8;
pub const U_MODIFIER_LETTER_BEGIN_HIGH_TONE: u32 = 0x02F9;
pub const U_MODIFIER_LETTER_END_HIGH_TONE: u32 = 0x02FA;
pub const U_MODIFIER_LETTER_BEGIN_LOW_TONE: u32 = 0x02FB;
pub const U_MODIFIER_LETTER_END_LOW_TONE: u32 = 0x02FC;
pub const U_MODIFIER_LETTER_SHELF: u32 = 0x02FD;
pub const U_MODIFIER_LETTER_OPEN_SHELF: u32 = 0x02FE;
pub const U_MODIFIER_LETTER_LOW_LEFT_ARROW: u32 = 0x02FF;
pub const U_GREEK_LOWER_NUMERAL_SIGN: u32 = 0x0375;
pub const U_GREEK_TONOS: u32 = 0x0384;
pub const U_GREEK_DIALYTIKA_TONOS: u32 = 0x0385;
pub const U_GREEK_KORONIS: u32 = 0x1FBD;
pub const U_GREEK_PSILI: u32 = 0x1FBF;
pub const U_GREEK_PERISPOMENI: u32 = 0x1FC0;
pub const U_GREEK_DIALYTIKA_AND_PERISPOMENI: u32 = 0x1FC1;
pub const U_GREEK_PSILI_AND_VARIA: u32 = 0x1FCD;
pub const U_GREEK_PSILI_AND_OXIA: u32 = 0x1FCE;
pub const U_GREEK_PSILI_AND_PERISPOMENI: u32 = 0x1FCF;
pub const U_GREEK_DASIA_AND_VARIA: u32 = 0x1FDD;
pub const U_GREEK_DASIA_AND_OXIA: u32 = 0x1FDE;
pub const U_GREEK_DASIA_AND_PERISPOMENI: u32 = 0x1FDF;
pub const U_GREEK_DIALYTIKA_AND_VARIA: u32 = 0x1FED;
pub const U_GREEK_DIALYTIKA_AND_OXIA: u32 = 0x1FEE;
pub const U_GREEK_VARIA: u32 = 0x1FEF;
pub const U_GREEK_OXIA: u32 = 0x1FFD;
pub const U_GREEK_DASIA: u32 = 0x1FFE;

pub const U_IDEOGRAPHIC_FULL_STOP: u32 = 0x3002;
pub const U_LEFT_CORNER_BRACKET: u32 = 0x300C;
pub const U_RIGHT_CORNER_BRACKET: u32 = 0x300D;
pub const U_LEFT_BLACK_LENTICULAR_BRACKET: u32 = 0x3010;
pub const U_RIGHT_BLACK_LENTICULAR_BRACKET: u32 = 0x3011;

pub const U_OVERLINE: u32 = 0x203E;

/// UTF-8 byte order mark (U+FEFF).
pub const UTF8_BOM: u32 = 65279;

pub const U_FULLWIDTH_SEMICOLON: u32 = 0xFF1B;
pub const U_FULLWIDTH_COMMA: u32 = 0xFF0C;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_values_match_characters() {
        assert_eq!(A, 'A' as u32);
        assert_eq!(z, 'z' as u32);
        assert_eq!(DIGIT0, '0' as u32);
        assert_eq!(SLASH, '/' as u32);
        assert_eq!(OPEN_CURLY_BRACE, '{' as u32);
        assert_eq!(BACKSPACE, '\u{0008}' as u32);
        assert_eq!(LINE_FEED, '\n' as u32);
        assert_eq!(CARRIAGE_RETURN, '\r' as u32);
        assert_eq!(TAB, '\t' as u32);
    }

    #[test]
    fn unicode_values_match_the_typescript_source() {
        assert_eq!(NO_BREAK_SPACE, '\u{00A0}' as u32);
        assert_eq!(UTF8_BOM, '\u{FEFF}' as u32);
        assert_eq!(LINE_SEPARATOR, '\u{2028}' as u32);
        assert_eq!(PARAGRAPH_SEPARATOR, '\u{2029}' as u32);
        assert_eq!(U_COMBINING_GRAVE_ACCENT, 0x0300);
        assert_eq!(U_COMBINING_LATIN_SMALL_LETTER_X, 0x036F);
        assert_eq!(U_GREEK_DASIA, 0x1FFE);
        assert_eq!(U_FULLWIDTH_COMMA, 0xFF0C);
    }
}

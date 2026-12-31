// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/image.ts.

use crate::common::buffer::VSBuffer;

/// Width and height of an image in pixels. The TypeScript version uses numbers that can hold an
/// unsigned 32 bit value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IImageDimensions {
    pub width: u32,
    pub height: u32,
}

/// Detects the image MIME type from the magic number prefix. Recognizes JPEG, PNG, GIF and WebP.
pub fn detect_image_mime_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return Some("image/jpeg");
    }
    if bytes.len() >= 8
        && bytes[0] == 0x89
        && bytes[1] == 0x50
        && bytes[2] == 0x4E
        && bytes[3] == 0x47
        && bytes[4] == 0x0D
        && bytes[5] == 0x0A
        && bytes[6] == 0x1A
        && bytes[7] == 0x0A
    {
        return Some("image/png");
    }
    if bytes.len() >= 6
        && bytes[0] == 0x47
        && bytes[1] == 0x49
        && bytes[2] == 0x46
        && bytes[3] == 0x38
        && (bytes[4] == 0x37 || bytes[4] == 0x39)
        && bytes[5] == 0x61
    {
        return Some("image/gif");
    }
    if bytes.len() >= 12
        && bytes[0] == 0x52
        && bytes[1] == 0x49
        && bytes[2] == 0x46
        && bytes[3] == 0x46
        && bytes[8] == 0x57
        && bytes[9] == 0x45
        && bytes[10] == 0x42
        && bytes[11] == 0x50
    {
        return Some("image/webp");
    }
    None
}

/// Reads the pixel dimensions from the encoded image bytes. Supports JPEG, PNG, GIF and WebP
/// (lossy, lossless and extended). Returns `None` when the signature is unknown or the
/// dimensions cannot be parsed.
pub fn read_image_dimensions(buffer: &VSBuffer) -> Option<IImageDimensions> {
    let bytes = buffer.buffer();
    if bytes.len() < 12 {
        return None;
    }
    if bytes[0] == 0xFF && bytes[1] == 0xD8 {
        return read_jpeg_dimensions(bytes);
    }
    if bytes[0] == 0x89
        && bytes[1] == 0x50
        && bytes[2] == 0x4E
        && bytes[3] == 0x47
        && bytes[4] == 0x0D
        && bytes[5] == 0x0A
        && bytes[6] == 0x1A
        && bytes[7] == 0x0A
    {
        return read_png_dimensions(bytes);
    }
    if bytes[0] == 0x47
        && bytes[1] == 0x49
        && bytes[2] == 0x46
        && bytes[3] == 0x38
        && (bytes[4] == 0x37 || bytes[4] == 0x39)
        && bytes[5] == 0x61
    {
        return read_gif_dimensions(bytes);
    }
    if bytes[0] == 0x52
        && bytes[1] == 0x49
        && bytes[2] == 0x46
        && bytes[3] == 0x46
        && bytes[8] == 0x57
        && bytes[9] == 0x45
        && bytes[10] == 0x42
        && bytes[11] == 0x50
    {
        return read_webp_dimensions(bytes);
    }
    None
}

fn read_jpeg_dimensions(bytes: &[u8]) -> Option<IImageDimensions> {
    let mut i = 2;
    while i + 9 < bytes.len() {
        while i < bytes.len() && bytes[i] == 0xFF {
            i += 1;
        }
        if i >= bytes.len() {
            return None;
        }
        let marker = bytes[i];
        i += 1;
        if marker == 0xD8 || marker == 0xD9 || marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            continue;
        }
        if i + 1 >= bytes.len() {
            return None;
        }
        let segment_length = ((bytes[i] as usize) << 8) | bytes[i + 1] as usize;
        if segment_length < 2 {
            return None;
        }
        if (0xC0..=0xCF).contains(&marker)
            && marker != 0xC4
            && marker != 0xC8
            && marker != 0xCC
        {
            if i + 6 >= bytes.len() {
                return None;
            }
            let height = ((bytes[i + 3] as u32) << 8) | bytes[i + 4] as u32;
            let width = ((bytes[i + 5] as u32) << 8) | bytes[i + 6] as u32;
            return Some(IImageDimensions { width, height });
        }
        i += segment_length;
    }
    None
}

fn read_png_dimensions(bytes: &[u8]) -> Option<IImageDimensions> {
    if bytes.len() < 24
        || bytes[12] != 0x49
        || bytes[13] != 0x48
        || bytes[14] != 0x44
        || bytes[15] != 0x52
    {
        return None;
    }
    let width = ((bytes[16] as u32) << 24)
        | ((bytes[17] as u32) << 16)
        | ((bytes[18] as u32) << 8)
        | bytes[19] as u32;
    let height = ((bytes[20] as u32) << 24)
        | ((bytes[21] as u32) << 16)
        | ((bytes[22] as u32) << 8)
        | bytes[23] as u32;
    Some(IImageDimensions { width, height })
}

fn read_gif_dimensions(bytes: &[u8]) -> Option<IImageDimensions> {
    if bytes.len() < 10 {
        return None;
    }
    let width = bytes[6] as u32 | ((bytes[7] as u32) << 8);
    let height = bytes[8] as u32 | ((bytes[9] as u32) << 8);
    Some(IImageDimensions { width, height })
}

fn read_webp_dimensions(bytes: &[u8]) -> Option<IImageDimensions> {
    if bytes.len() < 30 {
        return None;
    }
    let chunk_size = bytes[16] as u32
        | ((bytes[17] as u32) << 8)
        | ((bytes[18] as u32) << 16)
        | ((bytes[19] as u32) << 24);
    if chunk_size > (bytes.len() - 20) as u32 {
        return None;
    }
    if bytes[12] == 0x56 && bytes[13] == 0x50 && bytes[14] == 0x38 && bytes[15] == 0x20 {
        if chunk_size < 10 || bytes[23] != 0x9D || bytes[24] != 0x01 || bytes[25] != 0x2A {
            return None;
        }
        let width = (bytes[26] as u32 | ((bytes[27] as u32) << 8)) & 0x3FFF;
        let height = (bytes[28] as u32 | ((bytes[29] as u32) << 8)) & 0x3FFF;
        return Some(IImageDimensions { width, height });
    }
    if bytes[12] == 0x56 && bytes[13] == 0x50 && bytes[14] == 0x38 && bytes[15] == 0x4C {
        if chunk_size < 5 || bytes[20] != 0x2F {
            return None;
        }
        let width = ((bytes[21] as u32 | ((bytes[22] as u32) << 8)) & 0x3FFF) + 1;
        let height = ((((bytes[22] as u32) >> 6)
            | ((bytes[23] as u32) << 2)
            | (((bytes[24] as u32) & 0x0F) << 10))
            & 0x3FFF)
            + 1;
        return Some(IImageDimensions { width, height });
    }
    if bytes[12] == 0x56 && bytes[13] == 0x50 && bytes[14] == 0x38 && bytes[15] == 0x58 {
        if chunk_size < 10 {
            return None;
        }
        let width =
            ((bytes[24] as u32 | ((bytes[25] as u32) << 8) | ((bytes[26] as u32) << 16))
                & 0xFFFFFF)
                + 1;
        let height =
            ((bytes[27] as u32 | ((bytes[28] as u32) << 8) | ((bytes[29] as u32) << 16))
                & 0xFFFFFF)
                + 1;
        return Some(IImageDimensions { width, height });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = vec![0u8; 24];
        bytes[..8].copy_from_slice(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]);
        bytes[12..16].copy_from_slice(b"IHDR");
        bytes[16..20].copy_from_slice(&width.to_be_bytes());
        bytes[20..24].copy_from_slice(&height.to_be_bytes());
        bytes
    }

    #[test]
    fn detects_mime_types() {
        assert_eq!(detect_image_mime_type(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("image/jpeg"));
        assert_eq!(
            detect_image_mime_type(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]),
            Some("image/png")
        );
        assert_eq!(detect_image_mime_type(b"GIF87a"), Some("image/gif"));
        assert_eq!(detect_image_mime_type(b"GIF89a"), Some("image/gif"));
        let mut webp = vec![0u8; 12];
        webp[..4].copy_from_slice(b"RIFF");
        webp[8..12].copy_from_slice(b"WEBP");
        assert_eq!(detect_image_mime_type(&webp), Some("image/webp"));
        assert_eq!(detect_image_mime_type(b"GIF99a"), None);
        assert_eq!(detect_image_mime_type(b"not an image"), None);
        assert_eq!(detect_image_mime_type(&[]), None);
    }

    #[test]
    fn reads_png_and_gif_dimensions() {
        let png_buffer = VSBuffer::wrap(png(640, 480));
        assert_eq!(
            read_image_dimensions(&png_buffer),
            Some(IImageDimensions {
                width: 640,
                height: 480
            })
        );
        let mut invalid_png = png(640, 480);
        invalid_png[15] = 0;
        assert_eq!(read_image_dimensions(&VSBuffer::wrap(invalid_png)), None);

        let mut gif = vec![0u8; 12];
        gif[..6].copy_from_slice(b"GIF89a");
        gif[6] = 0x80;
        gif[7] = 0x02;
        gif[8] = 0xE0;
        gif[9] = 0x01;
        assert_eq!(
            read_image_dimensions(&VSBuffer::wrap(gif)),
            Some(IImageDimensions {
                width: 640,
                height: 480
            })
        );
    }

    #[test]
    fn reads_jpeg_dimensions_and_skips_segments() {
        let mut jpeg = vec![0xFF, 0xD8];
        // Segment without dimensions: length 2 includes the length field itself.
        jpeg.extend_from_slice(&[0xFE, 0x00, 0x02]);
        // SOF0 segment: length 17 includes length field, precision, height, width...
        jpeg.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x11, 0x08, 0x01, 0xE0, 0x02, 0x80]);
        jpeg.resize(40, 0);
        assert_eq!(
            read_image_dimensions(&VSBuffer::wrap(jpeg)),
            Some(IImageDimensions {
                width: 640,
                height: 480
            })
        );

        let bad_length = VSBuffer::wrap(vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x01, 0, 0, 0, 0, 0, 0]);
        assert_eq!(read_image_dimensions(&bad_length), None);
        let short = VSBuffer::wrap(vec![0xFF, 0xD8]);
        assert_eq!(read_image_dimensions(&short), None);
    }

    #[test]
    fn reads_webp_dimensions() {
        let mut vp8 = vec![0u8; 32];
        vp8[..4].copy_from_slice(b"RIFF");
        vp8[8..12].copy_from_slice(b"WEBP");
        vp8[12..16].copy_from_slice(b"VP8 ");
        vp8[16..20].copy_from_slice(&12u32.to_le_bytes());
        vp8[23] = 0x9D;
        vp8[24] = 0x01;
        vp8[25] = 0x2A;
        vp8[26] = 0x80;
        vp8[27] = 0x02;
        vp8[28] = 0xE0;
        vp8[29] = 0x01;
        assert_eq!(
            read_image_dimensions(&VSBuffer::wrap(vp8)),
            Some(IImageDimensions {
                width: 640,
                height: 480
            })
        );

        let mut vp8x = vec![0u8; 32];
        vp8x[..4].copy_from_slice(b"RIFF");
        vp8x[8..12].copy_from_slice(b"WEBP");
        vp8x[12..16].copy_from_slice(b"VP8X");
        vp8x[16..20].copy_from_slice(&10u32.to_le_bytes());
        vp8x[24] = 0x7F;
        vp8x[25] = 0x02;
        vp8x[27] = 0xDF;
        vp8x[28] = 0x01;
        assert_eq!(
            read_image_dimensions(&VSBuffer::wrap(vp8x)),
            Some(IImageDimensions {
                width: 640,
                height: 480
            })
        );

        let mut vp8l = vec![0u8; 32];
        vp8l[..4].copy_from_slice(b"RIFF");
        vp8l[8..12].copy_from_slice(b"WEBP");
        vp8l[12..16].copy_from_slice(b"VP8L");
        vp8l[16..20].copy_from_slice(&10u32.to_le_bytes());
        vp8l[20] = 0x2F;
        let width_minus_one: u32 = 639;
        let height_minus_one: u32 = 479;
        let bits = width_minus_one | (height_minus_one << 14);
        vp8l[21] = (bits & 0xFF) as u8;
        vp8l[22] = ((bits >> 8) & 0xFF) as u8;
        vp8l[23] = ((bits >> 16) & 0xFF) as u8;
        vp8l[24] = ((bits >> 24) & 0xFF) as u8;
        assert_eq!(
            read_image_dimensions(&VSBuffer::wrap(vp8l)),
            Some(IImageDimensions {
                width: 640,
                height: 480
            })
        );
    }
}

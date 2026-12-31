// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/media.ts.

/// Codec and container candidate. Availability must be checked at runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediaFormat {
    pub mime_type: &'static str,
    pub label: &'static str,
    pub extension: &'static str,
}

/// Approved video codec and container candidates, ordered by recording preference.
pub const SUPPORTED_VIDEO_FORMATS: &[MediaFormat] = &[
    MediaFormat {
        mime_type: "video/mp4;codecs=avc1.42001E",
        label: "MP4",
        extension: "mp4",
    },
    MediaFormat {
        mime_type: "video/webm;codecs=vp8",
        label: "WebM",
        extension: "webm",
    },
];

/// Approved audio codec and container candidates.
pub const SUPPORTED_AUDIO_FORMATS: &[MediaFormat] = &[
    MediaFormat {
        mime_type: "audio/ogg;codecs=vorbis",
        label: "Ogg",
        extension: "ogg",
    },
    MediaFormat {
        mime_type: "audio/webm;codecs=vorbis",
        label: "WebM",
        extension: "webm",
    },
    MediaFormat {
        mime_type: "audio/flac",
        label: "FLAC",
        extension: "flac",
    },
    MediaFormat {
        mime_type: "audio/mpeg",
        label: "MP3",
        extension: "mp3",
    },
    MediaFormat {
        mime_type: "audio/wav;codecs=1",
        label: "WAV",
        extension: "wav",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_supported_formats() {
        assert_eq!(SUPPORTED_VIDEO_FORMATS.len(), 2);
        assert_eq!(SUPPORTED_VIDEO_FORMATS[0].label, "MP4");
        assert_eq!(SUPPORTED_VIDEO_FORMATS[0].extension, "mp4");
        assert_eq!(SUPPORTED_VIDEO_FORMATS[1].mime_type, "video/webm;codecs=vp8");
        assert_eq!(SUPPORTED_AUDIO_FORMATS.len(), 5);
        assert_eq!(SUPPORTED_AUDIO_FORMATS[0].label, "Ogg");
        assert_eq!(SUPPORTED_AUDIO_FORMATS[4].mime_type, "audio/wav;codecs=1");
    }
}

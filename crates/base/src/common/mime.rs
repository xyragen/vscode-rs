// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/mime.ts.

use crate::common::path;

/// Common mime constants.
pub struct Mimes;

impl Mimes {
    pub const TEXT: &'static str = "text/plain";
    pub const BINARY: &'static str = "application/octet-stream";
    pub const UNKNOWN: &'static str = "application/unknown";
    pub const MARKDOWN: &'static str = "text/markdown";
    pub const LATEX: &'static str = "text/latex";
    pub const URI_LIST: &'static str = "text/uri-list";
    pub const HTML: &'static str = "text/html";
}

const EXT_TO_TEXT_MIMES: &[(&str, &[&str])] = &[
    (".css", &["text/css"]),
    (".csv", &["text/csv"]),
    (".htm", &["text/html"]),
    (".html", &["text/html"]),
    (".ics", &["text/calendar"]),
    (".js", &["text/javascript"]),
    (".json", &["application/json"]),
    (".map", &["application/json"]),
    (".mjs", &["text/javascript"]),
    (".txt", &["text/plain"]),
    (".xml", &["text/xml"]),
];

const EXT_TO_MEDIA_MIMES: &[(&str, &[&str])] = &[
    (".aac", &["audio/x-aac"]),
    (".avi", &["video/x-msvideo"]),
    (".avif", &["image/avif"]),
    (".bmp", &["image/bmp"]),
    (".flv", &["video/x-flv"]),
    (".gif", &["image/gif"]),
    (".ico", &["image/x-icon"]),
    (".jpe", &["image/jpg", "image/jpeg"]),
    (".jpeg", &["image/jpg", "image/jpeg"]),
    (".jpg", &["image/jpg", "image/jpeg"]),
    (".m1v", &["video/mpeg"]),
    (".m2a", &["audio/mpeg"]),
    (".m2v", &["video/mpeg"]),
    (".m3a", &["audio/mpeg"]),
    (".mid", &["audio/midi"]),
    (".midi", &["audio/midi"]),
    (".mk3d", &["video/x-matroska"]),
    (".mks", &["video/x-matroska"]),
    (".mkv", &["video/x-matroska"]),
    (".mov", &["video/quicktime"]),
    (".movie", &["video/x-sgi-movie"]),
    (".mp2", &["audio/mpeg"]),
    (".mp2a", &["audio/mpeg"]),
    (".mp3", &["audio/mpeg"]),
    (".mp4", &["video/mp4"]),
    (".mp4a", &["audio/mp4"]),
    (".mp4v", &["video/mp4"]),
    (".mpe", &["video/mpeg"]),
    (".mpeg", &["video/mpeg"]),
    (".mpg", &["video/mpeg"]),
    (".mpg4", &["video/mp4"]),
    (".mpga", &["audio/mpeg"]),
    (".oga", &["audio/ogg"]),
    (".ogg", &["audio/ogg"]),
    (".opus", &["audio/opus"]),
    (".ogv", &["video/ogg"]),
    (".otf", &["font/otf"]),
    (".pdf", &["application/pdf"]),
    (".png", &["image/png"]),
    (".psd", &["image/vnd.adobe.photoshop"]),
    (".qt", &["video/quicktime"]),
    (".spx", &["audio/ogg"]),
    (".svg", &["image/svg+xml"]),
    (".tga", &["image/x-tga"]),
    (".tif", &["image/tiff"]),
    (".tiff", &["image/tiff"]),
    (".ttf", &["font/ttf"]),
    (".wasm", &["application/wasm"]),
    (".wav", &["audio/x-wav"]),
    (".webm", &["video/webm"]),
    (".webp", &["image/webp"]),
    (".wma", &["audio/x-ms-wma"]),
    (".wmv", &["video/x-ms-wmv"]),
    (".woff", &["application/font-woff"]),
    (".woff2", &["font/woff2"]),
];

fn lookup(
    mapping: &'static [(&'static str, &'static [&'static str])],
    extension: &str,
) -> Option<&'static [&'static str]> {
    mapping
        .iter()
        .find(|(key, _)| *key == extension)
        .map(|(_, values)| *values)
}

/// Returns the text mime type for the path, or the media mime type when no text mime matches.
pub fn get_media_or_text_mime(path_value: &str) -> Option<&'static str> {
    let extension = path::extname(path_value).to_lowercase();
    if let Some(values) = lookup(EXT_TO_TEXT_MIMES, &extension) {
        return values.first().copied();
    }
    get_media_mime(path_value)
}

/// Returns the media mime type for the path. For mimes with several entries the first is used.
pub fn get_media_mime(path_value: &str) -> Option<&'static str> {
    let extension = path::extname(path_value).to_lowercase();
    lookup(EXT_TO_MEDIA_MIMES, &extension).and_then(|values| values.first().copied())
}

/// Returns the first extension mapped to the mime type.
pub fn get_extension_for_mime_type(mime_type: &str) -> Option<&'static str> {
    for mapping in [EXT_TO_TEXT_MIMES, EXT_TO_MEDIA_MIMES] {
        for (extension, values) in mapping {
            if values.contains(&mime_type) {
                return Some(extension);
            }
        }
    }
    None
}

fn normalize_impl(mime_type: &str) -> Option<String> {
    let slash = mime_type.rfind('/')?;
    if slash == 0 || slash + 1 >= mime_type.len() {
        return None;
    }

    let media_type = &mime_type[..slash];
    let rest = &mime_type[slash + 1..];
    let split = rest
        .char_indices()
        .find(|(index, character)| *character == ';' && *index >= 1 && *index + 1 < rest.len())
        .map(|(index, _)| index);
    let (subtype, parameters) = match split {
        Some(index) => (&rest[..index], &rest[index..]),
        None => (rest, ""),
    };

    Some(format!(
        "{}/{}{}",
        media_type.to_lowercase(),
        subtype.to_lowercase(),
        parameters
    ))
}

/// Normalizes a mime type. The media type and subtype become lowercase, parameters keep their
/// casing. With `strict` set the function returns `None` for an invalid mime type, otherwise
/// the input is returned unchanged.
pub fn normalize_mime_type(mime_type: &str, strict: bool) -> Option<String> {
    match normalize_impl(mime_type) {
        Some(normalized) => Some(normalized),
        None if strict => None,
        None => Some(mime_type.to_string()),
    }
}

/// Returns true for notebook stdout and stderr streams.
pub fn is_text_stream_mime(mime_type: &str) -> bool {
    matches!(
        mime_type,
        "application/vnd.code.notebook.stdout" | "application/vnd.code.notebook.stderr"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mime_constants() {
        assert_eq!(Mimes::TEXT, "text/plain");
        assert_eq!(Mimes::BINARY, "application/octet-stream");
        assert_eq!(Mimes::UNKNOWN, "application/unknown");
        assert_eq!(Mimes::MARKDOWN, "text/markdown");
        assert_eq!(Mimes::LATEX, "text/latex");
        assert_eq!(Mimes::URI_LIST, "text/uri-list");
        assert_eq!(Mimes::HTML, "text/html");
    }

    #[test]
    fn looks_up_mimes_by_extension() {
        assert_eq!(get_media_or_text_mime("file.CSS"), Some("text/css"));
        assert_eq!(get_media_or_text_mime("file.json"), Some("application/json"));
        assert_eq!(get_media_or_text_mime("file.png"), Some("image/png"));
        assert_eq!(get_media_or_text_mime("file.jpg"), Some("image/jpg"));
        assert_eq!(get_media_or_text_mime("file.unknown"), None);
        assert_eq!(get_media_mime("file.HTML"), None);
        assert_eq!(get_media_mime("file.woff2"), Some("font/woff2"));
        assert_eq!(get_extension_for_mime_type("text/css"), Some(".css"));
        assert_eq!(get_extension_for_mime_type("image/jpeg"), Some(".jpe"));
        assert_eq!(get_extension_for_mime_type("image/jpg"), Some(".jpe"));
        assert_eq!(get_extension_for_mime_type("text/html"), Some(".htm"));
        assert_eq!(get_extension_for_mime_type("application/unknown"), None);
    }

    #[test]
    fn normalizes_mime_types() {
        assert_eq!(
            normalize_mime_type("Text/Plain", false),
            Some("text/plain".to_string())
        );
        assert_eq!(
            normalize_mime_type("Text/HTML; Charset=UTF-8", false),
            Some("text/html; Charset=UTF-8".to_string())
        );
        assert_eq!(
            normalize_mime_type("Text/HTML;", false),
            Some("text/html;".to_string())
        );
        assert_eq!(
            normalize_mime_type("text/plain; charset=utf-8", false),
            Some("text/plain; charset=utf-8".to_string())
        );
        assert_eq!(
            normalize_mime_type("application/JSON", false),
            Some("application/json".to_string())
        );
        assert_eq!(normalize_mime_type("invalid", true), None);
        assert_eq!(
            normalize_mime_type("invalid", false),
            Some("invalid".to_string())
        );
        assert_eq!(normalize_mime_type("text/", true), None);
        assert_eq!(normalize_mime_type("/plain", true), None);
        assert_eq!(
            normalize_mime_type("A/B;X=Y/Z", false),
            Some("a/b;x=y/z".to_string())
        );
        assert_eq!(
            normalize_mime_type("text/;abc;def", false),
            Some("text/;abc;def".to_string())
        );
    }

    #[test]
    fn text_stream_mimes() {
        assert!(is_text_stream_mime("application/vnd.code.notebook.stdout"));
        assert!(is_text_stream_mime("application/vnd.code.notebook.stderr"));
        assert!(!is_text_stream_mime("text/plain"));
    }
}

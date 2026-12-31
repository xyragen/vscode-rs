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
use std::collections::HashMap;

pub mod mimes {
    pub const TEXT: &str = "text/plain";
    pub const BINARY: &str = "application/octet-stream";
    pub const UNKNOWN: &str = "application/unknown";
    pub const MARKDOWN: &str = "text/markdown";
    pub const LATEX: &str = "text/latex";
    pub const URI_LIST: &str = "text/uri-list";
    pub const HTML: &str = "text/html";
}

fn map_ext_to_text_mimes() -> HashMap<&'static str, &'static str> {
    let mut m = HashMap::new();
    m.insert(".css", "text/css");
    m.insert(".csv", "text/csv");
    m.insert(".htm", "text/html");
    m.insert(".html", "text/html");
    m.insert(".ics", "text/calendar");
    m.insert(".js", "text/javascript");
    m.insert(".json", "application/json");
    m.insert(".map", "application/json");
    m.insert(".mjs", "text/javascript");
    m.insert(".txt", "text/plain");
    m.insert(".xml", "text/xml");
    m
}

fn map_ext_to_media_mimes() -> HashMap<&'static str, Vec<&'static str>> {
    let mut m = HashMap::new();
    let single = |s: &'static str| vec![s];
    m.insert(".aac", single("audio/x-aac"));
    m.insert(".avi", single("video/x-msvideo"));
    m.insert(".avif", single("image/avif"));
    m.insert(".bmp", single("image/bmp"));
    m.insert(".flv", single("video/x-flv"));
    m.insert(".gif", single("image/gif"));
    m.insert(".ico", single("image/x-icon"));
    m.insert(".jpe", vec!["image/jpg", "image/jpeg"]);
    m.insert(".jpeg", vec!["image/jpg", "image/jpeg"]);
    m.insert(".jpg", vec!["image/jpg", "image/jpeg"]);
    m.insert(".m1v", single("video/mpeg"));
    m.insert(".m2a", single("audio/mpeg"));
    m.insert(".m2v", single("video/mpeg"));
    m.insert(".m3a", single("audio/mpeg"));
    m.insert(".mid", single("audio/midi"));
    m.insert(".midi", single("audio/midi"));
    m.insert(".mk3d", single("video/x-matroska"));
    m.insert(".mks", single("video/x-matroska"));
    m.insert(".mkv", single("video/x-matroska"));
    m.insert(".mov", single("video/quicktime"));
    m.insert(".movie", single("video/x-sgi-movie"));
    m.insert(".mp2", single("audio/mpeg"));
    m.insert(".mp2a", single("audio/mpeg"));
    m.insert(".mp3", single("audio/mpeg"));
    m.insert(".mp4", single("video/mp4"));
    m.insert(".mp4a", single("audio/mp4"));
    m.insert(".mp4v", single("video/mp4"));
    m.insert(".mpe", single("video/mpeg"));
    m.insert(".mpeg", single("video/mpeg"));
    m.insert(".mpg", single("video/mpeg"));
    m.insert(".mpg4", single("video/mp4"));
    m.insert(".mpga", single("audio/mpeg"));
    m.insert(".oga", single("audio/ogg"));
    m.insert(".ogg", single("audio/ogg"));
    m.insert(".opus", single("audio/opus"));
    m.insert(".ogv", single("video/ogg"));
    m.insert(".otf", single("font/otf"));
    m.insert(".pdf", single("application/pdf"));
    m.insert(".png", single("image/png"));
    m.insert(".psd", single("image/vnd.adobe.photoshop"));
    m.insert(".qt", single("video/quicktime"));
    m.insert(".spx", single("audio/ogg"));
    m.insert(".svg", single("image/svg+xml"));
    m.insert(".tga", single("image/x-tga"));
    m.insert(".tif", single("image/tiff"));
    m.insert(".tiff", single("image/tiff"));
    m.insert(".ttf", single("font/ttf"));
    m.insert(".wasm", single("application/wasm"));
    m.insert(".wav", single("audio/x-wav"));
    m.insert(".webm", single("video/webm"));
    m.insert(".webp", single("image/webp"));
    m.insert(".wma", single("audio/x-ms-wma"));
    m.insert(".wmv", single("video/x-ms-wmv"));
    m.insert(".woff", single("application/font-woff"));
    m.insert(".woff2", single("font/woff2"));
    m
}

pub fn get_media_or_text_mime(path_str: &str) -> Option<String> {
    let ext = path::extname(path_str);
    let text = map_ext_to_text_mimes();
    let ext_lower = ext.to_lowercase();
    if let Some(mime) = text.get(ext_lower.as_str()) {
        return Some(mime.to_string());
    }
    get_media_mime(path_str)
}

pub fn get_media_mime(path_str: &str) -> Option<String> {
    let ext = path::extname(path_str);
    let media = map_ext_to_media_mimes();
    let ext_lower = ext.to_lowercase();
    if let Some(mimes) = media.get(ext_lower.as_str()) {
        return mimes.first().map(|s| s.to_string());
    }
    None
}

pub fn get_extension_for_mime_type(mime_type: &str) -> Option<String> {
    let text = map_ext_to_text_mimes();
    for (ext, val) in &text {
        if *val == mime_type {
            return Some(ext.to_string());
        }
    }
    let media = map_ext_to_media_mimes();
    for (ext, vals) in &media {
        if vals.iter().any(|v| *v == mime_type) {
            return Some(ext.to_string());
        }
    }
    None
}

pub fn normalize_mime_type(mime_type: &str, strict: bool) -> Option<String> {
    // regex ^(.+)\/(.+?)(;.+)?$
    // parse
    let s = mime_type;
    // find slash
    if let Some(slash) = s.find('/') {
        let media = &s[..slash];
        let rest = &s[slash + 1..];
        // subtype may be followed by ;params
        let (subtype, params) = if let Some(semi) = rest.find(';') {
            (&rest[..semi], Some(&rest[semi..]))
        } else {
            (rest, None)
        };
        let normalized = format!("{}/{}{}", media.to_lowercase(), subtype.to_lowercase(), params.unwrap_or(""));
        Some(normalized)
    } else {
        if strict {
            None
        } else {
            Some(mime_type.to_string())
        }
    }
}

// overload convenience
pub fn normalize_mime_type_loose(mime_type: &str) -> String {
    normalize_mime_type(mime_type, false).unwrap_or_else(|| mime_type.to_string())
}

pub fn is_text_stream_mime(mime_type: &str) -> bool {
    mime_type == "application/vnd.code.notebook.stdout" || mime_type == "application/vnd.code.notebook.stderr"
}
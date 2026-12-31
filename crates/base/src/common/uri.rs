// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/uri.ts.
//!
//! The URI class parses, validates and formats uniform resource identifiers. Constructors that
//! throw in TypeScript return a [`UriError`] in Rust. The runtime type guards `isUri` and
//! `isUriComponents` have no Rust equivalent because the static type system covers them, and the
//! mapped type `UriDto` is only a TypeScript typing helper.
//!
//! `UriChange` uses an empty string where TypeScript accepts `null` to clear a component.
//! Parsed URIs cache their formatted string and file system path like the TypeScript `Uri` class,
//! so `to_json` and `revive` keep the cached values.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::OnceLock;

use crate::common::marshalling_ids::MarshalledId;
use crate::common::{path, platform};

const EMPTY: &str = "";
const SLASH: &str = "/";

/// Error for invalid URI input. The message matches the TypeScript `UriError`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UriError {
    pub message: String,
}

impl UriError {
    /// Creates an error with the given message.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for UriError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for UriError {}

/// URI components, mirrors `UriComponents` in TypeScript.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UriComponents {
    pub scheme: String,
    pub authority: Option<String>,
    pub path: Option<String>,
    pub query: Option<String>,
    pub fragment: Option<String>,
}

/// Change set for [`URI::with`]. `None` leaves a component unchanged and `Some("")` clears it,
/// like `undefined` and `null` in the TypeScript API.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UriChange {
    pub scheme: Option<String>,
    pub authority: Option<String>,
    pub path: Option<String>,
    pub query: Option<String>,
    pub fragment: Option<String>,
}

/// Serialized URI state, mirrors `UriState` returned by `Uri.toJSON`. Fields map to the JSON
/// names `$mid`, `external`, `fsPath`, `_sep`, `scheme`, `authority`, `path`, `query`, `fragment`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UriState {
    pub mid: Option<i32>,
    pub external: Option<String>,
    pub fs_path: Option<String>,
    pub sep: Option<i32>,
    pub scheme: Option<String>,
    pub authority: Option<String>,
    pub path: Option<String>,
    pub query: Option<String>,
    pub fragment: Option<String>,
}

/// Uniform Resource Identifier, see RFC 3986. Parses the scheme, authority, path, query and
/// fragment with minimal validation and percent encoding.
#[derive(Default)]
pub struct URI {
    /// The `http` part of `http://www.example.com/some/path?query#fragment`.
    pub scheme: String,
    /// The `www.example.com` part of the URI.
    pub authority: String,
    /// The `/some/path` part of the URI.
    pub path: String,
    /// The `query` part of the URI.
    pub query: String,
    /// The `fragment` part of the URI.
    pub fragment: String,
    formatted: OnceLock<String>,
    fs_path_cache: OnceLock<String>,
}

fn scheme_fix(scheme: &str, strict: bool) -> String {
    if scheme.is_empty() && !strict {
        "file".to_string()
    } else {
        scheme.to_string()
    }
}

fn reference_resolution(scheme: &str, path: &str) -> String {
    match scheme {
        "https" | "http" | "file" => {
            if path.is_empty() {
                SLASH.to_string()
            } else if !path.starts_with('/') {
                format!("/{}", path)
            } else {
                path.to_string()
            }
        }
        _ => path.to_string(),
    }
}

fn is_scheme_char(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_' || matches!(character, '+' | '.' | '-')
}

fn is_valid_scheme(scheme: &str) -> bool {
    let mut characters = scheme.chars();
    match characters.next() {
        Some(first) if first.is_ascii_alphanumeric() || first == '_' => {}
        _ => return false,
    }
    characters.all(is_scheme_char)
}

fn validate_uri(uri: &URI, strict: bool) -> Result<(), UriError> {
    if uri.scheme.is_empty() && strict {
        return Err(UriError::new(format!(
            "[UriError]: Scheme is missing: {{scheme: \"\", authority: \"{}\", path: \"{}\", query: \"{}\", fragment: \"{}\"}}",
            uri.authority, uri.path, uri.query, uri.fragment
        )));
    }

    if !uri.scheme.is_empty() && !is_valid_scheme(&uri.scheme) {
        let mut utf16_index = 0usize;
        let mut illegal: Vec<(usize, char)> = Vec::new();
        for character in uri.scheme.chars() {
            if !is_scheme_char(character) {
                illegal.push((utf16_index, character));
            }
            utf16_index += character.len_utf16();
        }
        let detail = match illegal.first() {
            Some((index, character)) => {
                format!(" Found '{}' at index {} ({} total)", character, index, illegal.len())
            }
            None => String::new(),
        };
        return Err(UriError::new(format!(
            "[UriError]: Scheme contains illegal characters.{} (len:{})",
            detail,
            uri.scheme.encode_utf16().count()
        )));
    }

    if !uri.path.is_empty() {
        if !uri.authority.is_empty() {
            if !uri.path.starts_with('/') {
                return Err(UriError::new("[UriError]: If a URI contains an authority component, then the path component must either be empty or begin with a slash (\"/\") character"));
            }
        } else if uri.path.starts_with("//") {
            return Err(UriError::new("[UriError]: If a URI does not contain an authority component, then the path cannot begin with two slash characters (\"//\")"));
        }
    }
    Ok(())
}

fn split_uri(value: &str) -> (String, String, String, String, String) {
    let chars: Vec<char> = value.chars().collect();
    let len = chars.len();
    let mut index = 0usize;
    let mut scheme = String::new();

    let mut probe = 0usize;
    while probe < len && !matches!(chars[probe], ':' | '/' | '?' | '#') {
        probe += 1;
    }
    if probe > 0 && chars.get(probe) == Some(&':') {
        scheme = chars[..probe].iter().collect();
        index = probe + 1;
    }

    let mut authority = String::new();
    if chars.get(index) == Some(&'/') && chars.get(index + 1) == Some(&'/') {
        index += 2;
        let start = index;
        while index < len && !matches!(chars[index], '/' | '?' | '#') {
            index += 1;
        }
        authority = chars[start..index].iter().collect();
    }

    let path_start = index;
    while index < len && !matches!(chars[index], '?' | '#') {
        index += 1;
    }
    let path: String = chars[path_start..index].iter().collect();

    let mut query = String::new();
    if chars.get(index) == Some(&'?') {
        index += 1;
        let start = index;
        while index < len && chars[index] != '#' {
            index += 1;
        }
        query = chars[start..index].iter().collect();
    }

    let mut fragment = String::new();
    if chars.get(index) == Some(&'#') {
        index += 1;
        fragment = chars[index..].iter().collect();
    }

    (scheme, authority, path, query, fragment)
}

impl URI {
    fn create_raw(
        scheme: String,
        authority: String,
        path: String,
        query: String,
        fragment: String,
    ) -> URI {
        URI {
            scheme,
            authority,
            path,
            query,
            fragment,
            formatted: OnceLock::new(),
            fs_path_cache: OnceLock::new(),
        }
    }

    fn from_parts(
        scheme: &str,
        authority: &str,
        path: &str,
        query: &str,
        fragment: &str,
        strict: bool,
    ) -> Result<URI, UriError> {
        let scheme = scheme_fix(scheme, strict);
        let path = reference_resolution(&scheme, path);
        let uri = URI::create_raw(
            scheme,
            authority.to_string(),
            path,
            query.to_string(),
            fragment.to_string(),
        );
        validate_uri(&uri, strict)?;
        Ok(uri)
    }

    /// Creates a URI from a string like `http://www.example.com/some/path`, `file:///usr/home`
    /// or `scheme:with/path`. When `strict` is false a missing scheme defaults to `file`.
    /// Returns an error when the scheme or path violates the URI rules.
    pub fn parse(value: &str, strict: bool) -> Result<URI, UriError> {
        let (scheme, authority, path, query, fragment) = split_uri(value);
        URI::from_parts(
            &scheme,
            &percent_decode(&authority),
            &percent_decode(&path),
            &percent_decode(&query),
            &percent_decode(&fragment),
            strict,
        )
    }

    /// Creates a file URI from a file system path like `c:\my\files`, `/usr/home` or
    /// `\\server\share\some\path`. On Windows backslashes are converted to forward slashes.
    pub fn file(path: &str) -> Result<URI, UriError> {
        let path = if platform::is_windows() {
            path.replace('\\', "/")
        } else {
            path.to_string()
        };
        let mut authority = String::new();
        let chars: Vec<char> = path.chars().collect();
        let path = if chars.first() == Some(&'/') && chars.get(1) == Some(&'/') {
            match chars[2..].iter().position(|character| *character == '/') {
                None => {
                    authority = chars[2..].iter().collect();
                    SLASH.to_string()
                }
                Some(offset) => {
                    let index = offset + 2;
                    authority = chars[2..index].iter().collect();
                    let rest: String = chars[index..].iter().collect();
                    if rest.is_empty() {
                        SLASH.to_string()
                    } else {
                        rest
                    }
                }
            }
        } else {
            path
        };
        URI::from_parts("file", &authority, &path, EMPTY, EMPTY, false)
    }

    /// Creates a URI from components. The components are validated; with `strict` false a
    /// missing scheme defaults to `file`.
    pub fn from(components: &UriComponents, strict: bool) -> Result<URI, UriError> {
        URI::from_parts(
            &components.scheme,
            components.authority.as_deref().unwrap_or(EMPTY),
            components.path.as_deref().unwrap_or(EMPTY),
            components.query.as_deref().unwrap_or(EMPTY),
            components.fragment.as_deref().unwrap_or(EMPTY),
            strict,
        )
    }

    /// Joins path fragments to the URI path and normalizes the result. Returns an error when the
    /// URI has no path or the resulting path is invalid.
    pub fn join_path(uri: &URI, path_fragments: &[&str]) -> Result<URI, UriError> {
        if uri.path.is_empty() {
            return Err(UriError::new(format!(
                "[UriError]: cannot call joinPath on URI without path: {}",
                uri.to_string(false)
            )));
        }
        let new_path = if platform::is_windows() && uri.scheme == "file" {
            let mut parts: Vec<String> = vec![uri_to_fs_path(uri, true)];
            parts.extend(path_fragments.iter().map(|fragment| fragment.to_string()));
            let joined = path::win32::join(&parts);
            URI::file(&joined)?.path
        } else {
            let mut parts: Vec<&str> = vec![uri.path.as_str()];
            parts.extend(path_fragments.iter().copied());
            path::posix::join(parts)
        };
        uri.with(&UriChange {
            path: Some(new_path),
            ..UriChange::default()
        })
    }

    /// Returns a copy of the URI with the changed components. Returns an error when the new
    /// components fail validation. Returns an equal clone when nothing changes.
    pub fn with(&self, change: &UriChange) -> Result<URI, UriError> {
        let scheme = change.scheme.clone().unwrap_or_else(|| self.scheme.clone());
        let authority = change
            .authority
            .clone()
            .unwrap_or_else(|| self.authority.clone());
        let path = change.path.clone().unwrap_or_else(|| self.path.clone());
        let query = change.query.clone().unwrap_or_else(|| self.query.clone());
        let fragment = change.fragment.clone().unwrap_or_else(|| self.fragment.clone());
        if scheme == self.scheme
            && authority == self.authority
            && path == self.path
            && query == self.query
            && fragment == self.fragment
        {
            return Ok(self.clone());
        }
        URI::from_parts(&scheme, &authority, &path, &query, &fragment, false)
    }

    /// Restores a URI from data produced by [`URI::to_json`]. The data is not validated and the
    /// cached formatted string and file system path are restored when present.
    pub fn revive(data: &UriState) -> URI {
        let uri = URI::create_raw(
            data.scheme.clone().unwrap_or_default(),
            data.authority.clone().unwrap_or_default(),
            data.path.clone().unwrap_or_default(),
            data.query.clone().unwrap_or_default(),
            data.fragment.clone().unwrap_or_default(),
        );
        if let Some(external) = &data.external {
            if !external.is_empty() {
                let _ = uri.formatted.set(external.clone());
            }
        }
        let sep_marker: Option<i32> = if platform::is_windows() { Some(1) } else { None };
        if data.sep == sep_marker {
            if let Some(fs_path) = &data.fs_path {
                if !fs_path.is_empty() {
                    let _ = uri.fs_path_cache.set(fs_path.clone());
                }
            }
        }
        uri
    }

    /// Returns the five URI components with every field set.
    pub fn to_components(&self) -> UriComponents {
        UriComponents {
            scheme: self.scheme.clone(),
            authority: Some(self.authority.clone()),
            path: Some(self.path.clone()),
            query: Some(self.query.clone()),
            fragment: Some(self.fragment.clone()),
        }
    }

    /// Returns the serialized form of the URI, including the marshalling id and any cached
    /// formatted string and file system path.
    pub fn to_json(&self) -> UriState {
        let mut result = UriState {
            mid: Some(MarshalledId::Uri.id()),
            ..UriState::default()
        };
        if let Some(fs_path) = self.fs_path_cache.get() {
            if !fs_path.is_empty() {
                result.fs_path = Some(fs_path.clone());
                if platform::is_windows() {
                    result.sep = Some(1);
                }
            }
        }
        if let Some(formatted) = self.formatted.get() {
            if !formatted.is_empty() {
                result.external = Some(formatted.clone());
            }
        }
        if !self.path.is_empty() {
            result.path = Some(self.path.clone());
        }
        if !self.scheme.is_empty() {
            result.scheme = Some(self.scheme.clone());
        }
        if !self.authority.is_empty() {
            result.authority = Some(self.authority.clone());
        }
        if !self.query.is_empty() {
            result.query = Some(self.query.clone());
        }
        if !self.fragment.is_empty() {
            result.fragment = Some(self.fragment.clone());
        }
        result
    }

    /// Returns the file system path for this URI. Handles UNC paths, lower cases Windows drive
    /// letters and uses the platform path separator. The result is cached.
    pub fn fs_path(&self) -> String {
        self.fs_path_cache
            .get_or_init(|| uri_to_fs_path(self, false))
            .clone()
    }

    /// Returns the string representation of the URI. When `skip_encoding` is true only `?` and
    /// `#` are encoded. The encoded form is cached.
    pub fn to_string(&self, skip_encoding: bool) -> String {
        if !skip_encoding {
            self.formatted
                .get_or_init(|| as_formatted(self, false))
                .clone()
        } else {
            as_formatted(self, true)
        }
    }
}

impl Clone for URI {
    fn clone(&self) -> Self {
        let formatted = OnceLock::new();
        if let Some(value) = self.formatted.get() {
            let _ = formatted.set(value.clone());
        }
        let fs_path_cache = OnceLock::new();
        if let Some(value) = self.fs_path_cache.get() {
            let _ = fs_path_cache.set(value.clone());
        }
        URI {
            scheme: self.scheme.clone(),
            authority: self.authority.clone(),
            path: self.path.clone(),
            query: self.query.clone(),
            fragment: self.fragment.clone(),
            formatted,
            fs_path_cache,
        }
    }
}

impl PartialEq for URI {
    fn eq(&self, other: &Self) -> bool {
        self.scheme == other.scheme
            && self.authority == other.authority
            && self.path == other.path
            && self.query == other.query
            && self.fragment == other.fragment
    }
}

impl Eq for URI {}

impl Hash for URI {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.scheme.hash(state);
        self.authority.hash(state);
        self.path.hash(state);
        self.query.hash(state);
        self.fragment.hash(state);
    }
}

impl fmt::Debug for URI {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "URI({})", self.to_string(false))
    }
}

fn encode_table(code: u32) -> Option<&'static str> {
    match code {
        58 => Some("%3A"), // :
        47 => Some("%2F"), // /
        63 => Some("%3F"), // ?
        35 => Some("%23"), // #
        91 => Some("%5B"), // [
        93 => Some("%5D"), // ]
        64 => Some("%40"), // @
        33 => Some("%21"), // !
        36 => Some("%24"), // $
        38 => Some("%26"), // &
        39 => Some("%27"), // '
        40 => Some("%28"), // (
        41 => Some("%29"), // )
        42 => Some("%2A"), // *
        43 => Some("%2B"), // +
        44 => Some("%2C"), // ,
        59 => Some("%3B"), // ;
        61 => Some("%3D"), // =
        32 => Some("%20"), // space
        _ => None,
    }
}

fn is_unreserved_for_uri_component(code: u32, is_path: bool, is_authority: bool) -> bool {
    (97..=122).contains(&code)
        || (65..=90).contains(&code)
        || (48..=57).contains(&code)
        || code == '-' as u32
        || code == '.' as u32
        || code == '_' as u32
        || code == '~' as u32
        || (is_path && code == '/' as u32)
        || (is_authority && matches!(code, 91 | 93 | 58))
}

fn is_path_char_allowed(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '_' | '.' | '~' | '/' | '-')
}

/// Percent encodes a string like JavaScript `encodeURIComponent` does.
pub fn encode_uri_component(value: &str) -> String {
    const UNESCAPED: &[u8] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_.!~*'()";
    let mut result = String::with_capacity(value.len());
    for byte in value.bytes() {
        if UNESCAPED.contains(&byte) {
            result.push(byte as char);
        } else {
            result.push_str(&format!("%{:02X}", byte));
        }
    }
    result
}

fn encode_uri_component_fast(uri_component: &str, is_path: bool, is_authority: bool) -> String {
    if is_path && uri_component.chars().all(is_path_char_allowed) {
        return uri_component.to_string();
    }

    let chars: Vec<char> = uri_component.chars().collect();
    let mut result: Option<String> = None;
    let mut native_encode_start: Option<usize> = None;

    for (pos, character) in chars.iter().enumerate() {
        let code = *character as u32;
        if is_unreserved_for_uri_component(code, is_path, is_authority) {
            if let Some(start) = native_encode_start.take() {
                let segment: String = chars[start..pos].iter().collect();
                result
                    .as_mut()
                    .unwrap()
                    .push_str(&encode_uri_component(&segment));
            }
            if let Some(ref mut value) = result {
                value.push(*character);
            }
        } else {
            if result.is_none() {
                result = Some(chars[..pos].iter().collect());
            }
            if let Some(escaped) = encode_table(code) {
                if let Some(start) = native_encode_start.take() {
                    let segment: String = chars[start..pos].iter().collect();
                    result
                        .as_mut()
                        .unwrap()
                        .push_str(&encode_uri_component(&segment));
                }
                result.as_mut().unwrap().push_str(escaped);
            } else if native_encode_start.is_none() {
                native_encode_start = Some(pos);
            }
        }
    }

    if let Some(start) = native_encode_start {
        let segment: String = chars[start..].iter().collect();
        result
            .as_mut()
            .unwrap()
            .push_str(&encode_uri_component(&segment));
    }

    result.unwrap_or_else(|| uri_component.to_string())
}

fn encode_uri_component_minimal(path: &str) -> String {
    let chars: Vec<char> = path.chars().collect();
    let question = chars.iter().position(|character| *character == '?');
    let hash = chars.iter().position(|character| *character == '#');
    let start_index = match (question, hash) {
        (Some(question_index), Some(hash_index)) if hash_index < question_index => hash_index,
        (Some(question_index), _) => question_index,
        (None, hash_index) => match hash_index {
            Some(index) => index,
            None => return path.to_string(),
        },
    };
    let mut result: String = chars[..start_index].iter().collect();
    let mut copy_start = start_index;
    let mut index = start_index;
    while index < chars.len() {
        let code = chars[index];
        if code == '#' || code == '?' {
            if copy_start < index {
                result.extend(chars[copy_start..index].iter().copied());
            }
            result.push_str(if code == '#' { "%23" } else { "%3F" });
            copy_start = index + 1;
        }
        index += 1;
    }
    if copy_start < chars.len() {
        result.extend(chars[copy_start..].iter().copied());
    }
    result
}

/// Computes the file system path for the URI. Handles UNC paths, lower cases Windows drive
/// letters unless `keep_drive_letter_casing` is true and uses the platform path separator.
pub fn uri_to_fs_path(uri: &URI, keep_drive_letter_casing: bool) -> String {
    let path_chars: Vec<char> = uri.path.chars().collect();
    let mut value: String;
    if !uri.authority.is_empty() && path_chars.len() > 1 && uri.scheme == "file" {
        value = format!("//{}{}", uri.authority, uri.path);
    } else if path_chars.first() == Some(&'/')
        && path_chars
            .get(1)
            .map(|character| character.is_ascii_alphabetic())
            .unwrap_or(false)
        && path_chars.get(2) == Some(&':')
    {
        if !keep_drive_letter_casing {
            let drive = path_chars[1].to_ascii_lowercase();
            let rest: String = path_chars[2..].iter().collect();
            value = format!("{}{}", drive, rest);
        } else {
            value = path_chars[1..].iter().collect();
        }
    } else {
        value = uri.path.clone();
    }
    if platform::is_windows() {
        value = value.replace('/', "\\");
    }
    value
}

fn as_formatted(uri: &URI, skip_encoding: bool) -> String {
    let encode = |value: &str, is_path: bool, is_authority: bool| -> String {
        if skip_encoding {
            encode_uri_component_minimal(value)
        } else {
            encode_uri_component_fast(value, is_path, is_authority)
        }
    };

    let mut res = String::new();
    let scheme = &uri.scheme;
    let mut authority = uri.authority.clone();
    let mut path = uri.path.clone();

    if !scheme.is_empty() {
        res.push_str(scheme);
        res.push(':');
    }
    if !authority.is_empty() || scheme == "file" {
        res.push('/');
        res.push('/');
    }
    if !authority.is_empty() {
        if let Some(index) = authority.find('@') {
            let userinfo = authority[..index].to_string();
            authority = authority[index + 1..].to_string();
            if let Some(colon) = userinfo.find(':') {
                res.push_str(&encode(&userinfo[..colon], false, false));
                res.push(':');
                res.push_str(&encode(&userinfo[colon + 1..], false, false));
            } else {
                res.push_str(&encode(&userinfo, false, false));
            }
            res.push('@');
        }
        authority = authority.to_lowercase();
        if let Some(index) = authority.rfind(':') {
            res.push_str(&encode(&authority[..index], false, true));
            res.push_str(&authority[index..]);
        } else {
            res.push_str(&encode(&authority, false, true));
        }
    }
    if !path.is_empty() {
        let lower_scheme = scheme.to_lowercase();
        let path_chars: Vec<char> = path.chars().collect();
        if path_chars.len() >= 3
            && path_chars.first() == Some(&'/')
            && path_chars.get(2) == Some(&':')
        {
            let code = path_chars[1];
            if code.is_ascii_uppercase() && lower_scheme != "http" && lower_scheme != "https" {
                let lowered = code.to_ascii_lowercase();
                let rest: String = path_chars[3..].iter().collect();
                path = format!("/{}:{}", lowered, rest);
            }
        } else if path_chars.len() >= 2 && path_chars.get(1) == Some(&':') {
            let code = path_chars[0];
            if code.is_ascii_uppercase() && lower_scheme != "http" && lower_scheme != "https" {
                let lowered = code.to_ascii_lowercase();
                let rest: String = path_chars[2..].iter().collect();
                path = format!("{}:{}", lowered, rest);
            }
        }
        res.push_str(&encode(&path, true, false));
    }
    if !uri.query.is_empty() {
        res.push('?');
        res.push_str(&encode(&uri.query, false, false));
    }
    if !uri.fragment.is_empty() {
        res.push('#');
        let encoded_fragment = if !skip_encoding {
            encode_uri_component_fast(&uri.fragment, false, false)
        } else {
            uri.fragment.clone()
        };
        res.push_str(&encoded_fragment);
    }
    res
}

fn hex_value(character: char) -> Option<u8> {
    match character {
        '0'..='9' => Some(character as u8 - b'0'),
        'a'..='f' => Some(character as u8 - b'a' + 10),
        'A'..='F' => Some(character as u8 - b'A' + 10),
        _ => None,
    }
}

fn decode_uri_component(value: &str) -> Option<String> {
    let chars: Vec<char> = value.chars().collect();
    let mut result = String::new();
    let mut index = 0usize;
    while index < chars.len() {
        if chars[index] != '%' {
            result.push(chars[index]);
            index += 1;
            continue;
        }
        let mut bytes: Vec<u8> = Vec::new();
        while index < chars.len() && chars[index] == '%' {
            let high = hex_value(*chars.get(index + 1)?)?;
            let low = hex_value(*chars.get(index + 2)?)?;
            bytes.push((high << 4) | low);
            index += 3;
        }
        let decoded = std::str::from_utf8(&bytes).ok()?;
        result.push_str(decoded);
    }
    Some(result)
}

fn decode_uri_component_graceful(value: &str) -> String {
    match decode_uri_component(value) {
        Some(decoded) => decoded,
        None => {
            let chars: Vec<char> = value.chars().collect();
            if chars.len() > 3 {
                let first: String = chars[..3].iter().collect();
                let rest: String = chars[3..].iter().collect();
                format!("{}{}", first, decode_uri_component_graceful(&rest))
            } else {
                value.to_string()
            }
        }
    }
}

fn encoded_hex_run_end(chars: &[char], start: usize) -> Option<usize> {
    if chars.get(start) != Some(&'%') {
        return None;
    }
    let is_hex_letter = |character: char| character.is_ascii_alphanumeric();
    if !chars
        .get(start + 1)
        .map(|character| is_hex_letter(*character))
        .unwrap_or(false)
        || !chars
            .get(start + 2)
            .map(|character| is_hex_letter(*character))
            .unwrap_or(false)
    {
        return None;
    }
    let mut end = start + 3;
    while chars.get(end) == Some(&'%')
        && chars
            .get(end + 1)
            .map(|character| is_hex_letter(*character))
            .unwrap_or(false)
        && chars
            .get(end + 2)
            .map(|character| is_hex_letter(*character))
            .unwrap_or(false)
    {
        end += 3;
    }
    Some(end)
}

fn percent_decode(value: &str) -> String {
    let chars: Vec<char> = value.chars().collect();
    let mut result = String::new();
    let mut index = 0usize;
    let mut changed = false;
    while index < chars.len() {
        if let Some(end) = encoded_hex_run_end(&chars, index) {
            let run: String = chars[index..end].iter().collect();
            result.push_str(&decode_uri_component_graceful(&run));
            index = end;
            changed = true;
        } else {
            result.push(chars[index]);
            index += 1;
        }
    }
    if changed {
        result
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_format_components() {
        let uri = URI::parse("http://example.com:8042/over/there?name=ferret#nose", false).unwrap();
        assert_eq!(uri.scheme, "http");
        assert_eq!(uri.authority, "example.com:8042");
        assert_eq!(uri.path, "/over/there");
        assert_eq!(uri.query, "name=ferret");
        assert_eq!(uri.fragment, "nose");
        assert_eq!(
            uri.to_string(false),
            "http://example.com:8042/over/there?name%3Dferret#nose"
        );
        assert_eq!(
            uri.to_string(true),
            "http://example.com:8042/over/there?name=ferret#nose"
        );

        let urn = URI::parse("urn:example:animal:ferret:nose", false).unwrap();
        assert_eq!(urn.scheme, "urn");
        assert_eq!(urn.authority, "");
        assert_eq!(urn.path, "example:animal:ferret:nose");
        assert_eq!(urn.to_string(false), "urn:example%3Aanimal%3Aferret%3Anose");
        assert_eq!(urn.to_string(true), "urn:example:animal:ferret:nose");
        let reparsed = URI::parse(&urn.to_string(false), false).unwrap();
        assert_eq!(reparsed, urn);
    }

    #[test]
    fn percent_encoding_roundtrip() {
        let uri = URI::parse("https://example.com/a%20b?q=x%20y#f%23g", false).unwrap();
        assert_eq!(uri.path, "/a b");
        assert_eq!(uri.query, "q=x y");
        assert_eq!(uri.fragment, "f#g");
        assert_eq!(
            uri.to_string(false),
            "https://example.com/a%20b?q%3Dx%20y#f%23g"
        );
        assert_eq!(uri.to_string(true), "https://example.com/a b?q=x y#f#g");

        let graceful = URI::parse("https://example.com/%41%zz", false).unwrap();
        assert_eq!(graceful.path, "/%41%zz");
        let partial = URI::parse("https://example.com/%zz%41", false).unwrap();
        assert_eq!(partial.path, "/%zzA");

        let components = UriComponents {
            scheme: "file".to_string(),
            path: Some("/foo bar/\u{00fc}".to_string()),
            ..UriComponents::default()
        };
        let encoded = URI::from(&components, false).unwrap();
        assert_eq!(encoded.to_string(false), "file:///foo%20bar/%C3%BC");
        assert_eq!(encoded.to_string(true), "file:///foo bar/\u{00fc}");
        let decoded = URI::parse(&encoded.to_string(false), false).unwrap();
        assert_eq!(decoded.path, "/foo bar/\u{00fc}");

        let auth = URI::parse("http://user:pass@Example.COM:8080/path", false).unwrap();
        assert_eq!(auth.authority, "user:pass@Example.COM:8080");
        assert_eq!(auth.to_string(false), "http://user:pass@example.com:8080/path");
    }

    #[test]
    fn file_uris_and_fs_path() {
        let uri = URI::file("/usr/home").unwrap();
        assert_eq!(uri.scheme, "file");
        assert_eq!(uri.authority, "");
        assert_eq!(uri.path, "/usr/home");
        assert_eq!(uri.to_string(false), "file:///usr/home");
        let expected_fs = if platform::is_windows() { "\\usr\\home" } else { "/usr/home" };
        assert_eq!(uri.fs_path(), expected_fs);

        let drive = URI::parse("file:///C:/far/boo", false).unwrap();
        assert_eq!(drive.path, "/C:/far/boo");
        assert_eq!(drive.to_string(false), "file:///c%3A/far/boo");
        let expected_fs = if platform::is_windows() { "c:\\far\\boo" } else { "c:/far/boo" };
        assert_eq!(uri_to_fs_path(&drive, false), expected_fs);
        let expected_keep = if platform::is_windows() { "C:\\far\\boo" } else { "C:/far/boo" };
        assert_eq!(uri_to_fs_path(&drive, true), expected_keep);

        let unc = URI::file("//server/share/file.txt").unwrap();
        assert_eq!(unc.authority, "server");
        assert_eq!(unc.path, "/share/file.txt");
        assert_eq!(unc.to_string(false), "file://server/share/file.txt");
        let expected_unc = if platform::is_windows() {
            "\\\\server\\share\\file.txt"
        } else {
            "//server/share/file.txt"
        };
        assert_eq!(unc.fs_path(), expected_unc);

        let hash_path = URI::file("/coding/c#/project1").unwrap();
        assert_eq!(hash_path.path, "/coding/c#/project1");
        assert_eq!(hash_path.fragment, "");
        assert_eq!(hash_path.to_string(false), "file:///coding/c%23/project1");
        let parsed = URI::parse("file:///coding/c#/project1", false).unwrap();
        assert_eq!(parsed.path, "/coding/c");
        assert_eq!(parsed.fragment, "/project1");
    }

    #[test]
    fn with_and_join_path() {
        let uri = URI::parse("file:///c:/foo?x=1#frag", false).unwrap();
        let changed = uri
            .with(&UriChange {
                path: Some("/d:/baz".to_string()),
                ..UriChange::default()
            })
            .unwrap();
        assert_eq!(changed.path, "/d:/baz");
        assert_eq!(changed.query, "x=1");
        assert_eq!(changed.fragment, "frag");
        assert_eq!(changed.to_string(false), "file:///d%3A/baz?x%3D1#frag");
        let same = uri.with(&UriChange::default()).unwrap();
        assert_eq!(same, uri);
        let cleared = uri
            .with(&UriChange {
                query: Some(String::new()),
                fragment: Some(String::new()),
                ..UriChange::default()
            })
            .unwrap();
        assert_eq!(cleared.query, "");
        assert_eq!(cleared.fragment, "");
        assert_eq!(cleared.to_string(false), "file:///c%3A/foo");

        let joined = URI::join_path(&uri, &["bar", "baz"]).unwrap();
        assert_eq!(joined.path, "/c:/foo/bar/baz");
        assert_eq!(joined.query, "x=1");
        assert_eq!(
            joined.to_string(false),
            "file:///c%3A/foo/bar/baz?x%3D1#frag"
        );

        let empty = URI::from(
            &UriComponents {
                scheme: "foo".to_string(),
                path: Some(String::new()),
                ..UriComponents::default()
            },
            false,
        )
        .unwrap();
        assert_eq!(empty.path, "");
        let error = URI::join_path(&empty, &["bar"]).unwrap_err();
        assert_eq!(
            error.message,
            "[UriError]: cannot call joinPath on URI without path: foo:"
        );
    }

    #[test]
    fn validation_errors() {
        let error = URI::parse("foo bar:baz", false).unwrap_err();
        assert_eq!(
            error.message,
            "[UriError]: Scheme contains illegal characters. Found ' ' at index 3 (1 total) (len:7)"
        );
        let error = URI::parse("path", true).unwrap_err();
        assert_eq!(
            error.message,
            "[UriError]: Scheme is missing: {scheme: \"\", authority: \"\", path: \"path\", query: \"\", fragment: \"\"}"
        );
        let error = URI::from(
            &UriComponents {
                scheme: "foo".to_string(),
                authority: Some("host".to_string()),
                path: Some("bar".to_string()),
                ..UriComponents::default()
            },
            false,
        )
        .unwrap_err();
        assert_eq!(
            error.message,
            "[UriError]: If a URI contains an authority component, then the path component must either be empty or begin with a slash (\"/\") character"
        );
        let error = URI::from(
            &UriComponents {
                scheme: "foo".to_string(),
                path: Some("//bar".to_string()),
                ..UriComponents::default()
            },
            false,
        )
        .unwrap_err();
        assert_eq!(
            error.message,
            "[UriError]: If a URI does not contain an authority component, then the path cannot begin with two slash characters (\"//\")"
        );

        let defaulted = URI::from(
            &UriComponents {
                scheme: String::new(),
                path: Some("/foo".to_string()),
                ..UriComponents::default()
            },
            false,
        )
        .unwrap();
        assert_eq!(defaulted.scheme, "file");
        assert_eq!(defaulted.to_string(false), "file:///foo");
    }

    #[test]
    fn json_and_revive() {
        let uri = URI::parse("https://example.com/a%20b", false).unwrap();
        let fresh = uri.to_json();
        assert_eq!(fresh.mid, Some(1));
        assert_eq!(fresh.scheme.as_deref(), Some("https"));
        assert_eq!(fresh.authority.as_deref(), Some("example.com"));
        assert_eq!(fresh.path.as_deref(), Some("/a b"));
        assert_eq!(fresh.query, None);
        assert_eq!(fresh.fragment, None);
        assert_eq!(fresh.external, None);
        assert_eq!(fresh.fs_path, None);

        assert_eq!(uri.to_string(false), "https://example.com/a%20b");
        let expected_fs = if platform::is_windows() { "\\a b" } else { "/a b" };
        assert_eq!(uri.fs_path(), expected_fs);

        let state = uri.to_json();
        assert_eq!(state.external.as_deref(), Some("https://example.com/a%20b"));
        assert_eq!(state.fs_path.as_deref(), Some(expected_fs));
        if platform::is_windows() {
            assert_eq!(state.sep, Some(1));
        } else {
            assert_eq!(state.sep, None);
        }

        let revived = URI::revive(&state);
        assert_eq!(revived, uri);
        assert_eq!(revived.to_string(false), "https://example.com/a%20b");
        assert_eq!(revived.fs_path(), expected_fs);

        let mut custom = state.clone();
        custom.external = Some("custom:external".to_string());
        custom.fs_path = Some("custom-fs".to_string());
        let custom_uri = URI::revive(&custom);
        assert_eq!(custom_uri.to_string(false), "custom:external");
        assert_eq!(custom_uri.fs_path(), "custom-fs");

        let plain = URI::revive(&UriState {
            scheme: Some("file".to_string()),
            path: Some("/x".to_string()),
            ..UriState::default()
        });
        assert_eq!(plain.to_string(false), "file:///x");
    }
}

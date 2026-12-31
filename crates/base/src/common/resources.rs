// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/resources.ts.
//!
//! Methods that build a new URI return `Result<URI, UriError>` because URI validation can fail
//! in the Rust port. The `IExtUri` interface is the set of methods on [`ExtUri`].

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use crate::common::extpath;
use crate::common::network::schemas;
use crate::common::path;
use crate::common::platform;
use crate::common::strings::{compare as str_compare, equals_ignore_case};
use crate::common::uri::{uri_to_fs_path, URI, UriChange, UriError};

/// Returns the file system path of the URI with the drive letter casing kept.
pub fn original_fs_path(uri: &URI) -> String {
    uri_to_fs_path(uri, true)
}

/// URI comparison and path helpers, mirrors the `ExtUri` class.
pub struct ExtUri {
    ignore_path_casing: Arc<dyn Fn(&URI) -> bool + Send + Sync>,
}

impl ExtUri {
    /// Creates a helper with the given path casing rule.
    pub fn new(ignore_path_casing: impl Fn(&URI) -> bool + Send + Sync + 'static) -> Self {
        Self {
            ignore_path_casing: Arc::new(ignore_path_casing),
        }
    }

    /// Compares two URIs by their comparison keys.
    pub fn compare(&self, uri1: &URI, uri2: &URI, ignore_fragment: bool) -> i32 {
        str_compare(
            &self.get_comparison_key(uri1, ignore_fragment),
            &self.get_comparison_key(uri2, ignore_fragment),
        )
    }

    /// Returns true when both URIs are equal. Two missing URIs are equal.
    pub fn is_equal(&self, uri1: Option<&URI>, uri2: Option<&URI>, ignore_fragment: bool) -> bool {
        match (uri1, uri2) {
            (None, None) => true,
            (Some(uri1), Some(uri2)) => {
                if uri1 == uri2 {
                    return true;
                }
                self.get_comparison_key(uri1, ignore_fragment)
                    == self.get_comparison_key(uri2, ignore_fragment)
            }
            _ => false,
        }
    }

    /// Returns a key for resource comparison and resource maps.
    pub fn get_comparison_key(&self, uri: &URI, ignore_fragment: bool) -> String {
        let path = if (self.ignore_path_casing)(uri) {
            Some(uri.path.to_lowercase())
        } else {
            None
        };
        let fragment = if ignore_fragment {
            Some(String::new())
        } else {
            None
        };
        uri.with(&UriChange {
            path,
            fragment,
            ..UriChange::default()
        })
        .map(|changed| changed.to_string(false))
        .unwrap_or_else(|_| uri.to_string(false))
    }

    /// Returns true when the casing of the path component should be ignored.
    pub fn ignore_path_casing(&self, uri: &URI) -> bool {
        (self.ignore_path_casing)(uri)
    }

    /// Returns true when `parent_candidate` is equal to or a parent of `base`.
    pub fn is_equal_or_parent(
        &self,
        base: &URI,
        parent_candidate: &URI,
        ignore_fragment: bool,
        force_posix_semantics: bool,
    ) -> bool {
        if base.scheme == parent_candidate.scheme {
            if base.scheme == schemas::FILE {
                return extpath::is_equal_or_parent(
                    &original_fs_path(base),
                    &original_fs_path(parent_candidate),
                    self.ignore_path_casing(base),
                    false,
                ) && base.query == parent_candidate.query
                    && (ignore_fragment || base.fragment == parent_candidate.fragment);
            }
            if self.is_equal_authority(
                Some(base.authority.as_str()),
                Some(parent_candidate.authority.as_str()),
            ) {
                let ignore_case = self.ignore_path_casing(base);
                if !extpath::is_equal_or_parent(
                    &base.path,
                    &parent_candidate.path,
                    ignore_case,
                    true,
                ) {
                    return false;
                }
                // Non-file URIs can still be backed by a Windows filesystem.
                if !force_posix_semantics
                    && (base.path.contains('\\') || parent_candidate.path.contains('\\'))
                {
                    let base_path = extpath::to_slashes(&path::win32::normalize(&original_fs_path(base)));
                    let parent_path = extpath::to_slashes(&path::win32::normalize(&original_fs_path(
                        parent_candidate,
                    )));
                    if !extpath::is_equal_or_parent(&base_path, &parent_path, ignore_case, true) {
                        return false;
                    }
                }
                return base.query == parent_candidate.query
                    && (ignore_fragment || base.fragment == parent_candidate.fragment);
            }
        }
        false
    }

    /// Joins path fragments to the URI path.
    pub fn join_path(&self, resource: &URI, path_fragment: &[&str]) -> Result<URI, UriError> {
        URI::join_path(resource, path_fragment)
    }

    /// Returns the basename of the URI path, or the authority when the path has no basename.
    pub fn basename_or_authority(&self, resource: &URI) -> String {
        let basename = self.basename(resource, None);
        if basename.is_empty() {
            resource.authority.clone()
        } else {
            basename
        }
    }

    /// Returns the basename of the URI path.
    pub fn basename(&self, resource: &URI, suffix: Option<&str>) -> String {
        path::posix::basename(&resource.path, suffix)
    }

    /// Returns the extension of the URI path.
    pub fn extname(&self, resource: &URI) -> String {
        path::posix::extname(&resource.path)
    }

    /// Returns the URI of the directory that contains the URI path.
    pub fn dirname(&self, resource: &URI) -> Result<URI, UriError> {
        if resource.path.is_empty() {
            return Ok(resource.clone());
        }
        let dirname = if resource.scheme == schemas::FILE {
            URI::file(&path::dirname(&original_fs_path(resource)))?.path
        } else {
            let mut dirname = path::posix::dirname(&resource.path);
            if !resource.authority.is_empty()
                && !dirname.is_empty()
                && !dirname.starts_with('/')
            {
                // A URI with an authority must have a path that starts with a slash.
                dirname = "/".to_string();
            }
            dirname
        };
        resource.with(&UriChange {
            path: Some(dirname),
            ..UriChange::default()
        })
    }

    /// Normalizes the path of the URI.
    pub fn normalize_path(&self, resource: &URI) -> Result<URI, UriError> {
        if resource.path.is_empty() {
            return Ok(resource.clone());
        }
        let normalized_path = if resource.scheme == schemas::FILE {
            URI::file(&path::normalize(&original_fs_path(resource)))?.path
        } else {
            path::posix::normalize(&resource.path)
        };
        resource.with(&UriChange {
            path: Some(normalized_path),
            ..UriChange::default()
        })
    }

    /// Returns the relative path from one URI to another when scheme and authority match.
    pub fn relative_path(&self, from: &URI, to: &URI) -> Option<String> {
        if from.scheme != to.scheme
            || !self.is_equal_authority(
                Some(from.authority.as_str()),
                Some(to.authority.as_str()),
            )
        {
            return None;
        }
        if from.scheme == schemas::FILE {
            let relative_path = path::relative(&original_fs_path(from), &original_fs_path(to));
            return Some(if platform::is_windows() {
                extpath::to_slashes(&relative_path)
            } else {
                relative_path
            });
        }

        let mut from_path: Vec<char> = if from.path.is_empty() {
            vec!['/']
        } else {
            from.path.chars().collect()
        };
        let to_path: Vec<char> = if to.path.is_empty() {
            vec!['/']
        } else {
            to.path.chars().collect()
        };
        if (self.ignore_path_casing)(from) {
            // Make the casing of from_path match to_path.
            let mut i = 0;
            let len = from_path.len().min(to_path.len());
            while i < len {
                if from_path[i] != to_path[i] {
                    if from_path[i].to_lowercase().to_string() != to_path[i].to_lowercase().to_string()
                    {
                        break;
                    }
                }
                i += 1;
            }
            let mut adjusted: Vec<char> = to_path[..i].to_vec();
            adjusted.extend_from_slice(&from_path[i..]);
            from_path = adjusted;
        }
        let from_text: String = from_path.into_iter().collect();
        let to_text: String = to_path.into_iter().collect();
        Some(path::posix::relative(&from_text, &to_text))
    }

    /// Resolves an absolute or relative path against a base URI. The path may be a POSIX path
    /// or a Windows path.
    pub fn resolve_path(&self, base: &URI, path: &str) -> Result<URI, UriError> {
        if base.scheme == schemas::FILE {
            let base_path = original_fs_path(base);
            let new_uri = URI::file(&path::resolve([base_path.as_str(), path]))?;
            return base.with(&UriChange {
                authority: Some(new_uri.authority),
                path: Some(new_uri.path),
                ..UriChange::default()
            });
        }
        let path = extpath::to_posix_path(path);
        let resolved = path::posix::resolve([base.path.as_str(), path.as_str()]);
        base.with(&UriChange {
            path: Some(resolved),
            ..UriChange::default()
        })
    }

    /// Returns true when the URI path is absolute.
    pub fn is_absolute_path(&self, resource: &URI) -> bool {
        !resource.path.is_empty() && resource.path.starts_with('/')
    }

    /// Returns true when both authorities are the same, ignoring case.
    pub fn is_equal_authority(&self, a1: Option<&str>, a2: Option<&str>) -> bool {
        a1 == a2
            || match (a1, a2) {
                (Some(a1), Some(a2)) => equals_ignore_case(a1, a2),
                _ => false,
            }
    }

    /// Returns true when the URI path has a trailing path separator.
    pub fn has_trailing_path_separator(&self, resource: &URI, sep: Option<&str>) -> bool {
        let sep = sep.map(str::to_string).unwrap_or_else(|| path::sep().to_string());
        if resource.scheme == schemas::FILE {
            let fsp = original_fs_path(resource);
            fsp.len() > extpath::get_root(&fsp, "/").len() && fsp.ends_with(&sep)
        } else {
            let p = &resource.path;
            p.len() > 1 && p.ends_with('/') && !is_drive_root(&resource.fs_path())
        }
    }

    /// Removes a trailing path separator when there is one.
    pub fn remove_trailing_path_separator(
        &self,
        resource: &URI,
        sep: Option<&str>,
    ) -> Result<URI, UriError> {
        if self.has_trailing_path_separator(resource, sep) {
            let mut path = resource.path.clone();
            path.pop();
            return resource.with(&UriChange {
                path: Some(path),
                ..UriChange::default()
            });
        }
        Ok(resource.clone())
    }

    /// Adds a trailing path separator when there is none.
    pub fn add_trailing_path_separator(
        &self,
        resource: &URI,
        sep: Option<&str>,
    ) -> Result<URI, UriError> {
        let mut sep = sep.map(str::to_string).unwrap_or_else(|| path::sep().to_string());
        let is_root_sep;
        if resource.scheme == schemas::FILE {
            let fsp = original_fs_path(resource);
            is_root_sep =
                fsp.len() == extpath::get_root(&fsp, "/").len() && fsp.ends_with(&sep);
        } else {
            sep = "/".to_string();
            let p = &resource.path;
            is_root_sep = p.len() == 1 && p.ends_with('/');
        }
        if !is_root_sep && !self.has_trailing_path_separator(resource, Some(&sep)) {
            return resource.with(&UriChange {
                path: Some(format!("{}/", resource.path)),
                ..UriChange::default()
            });
        }
        Ok(resource.clone())
    }
}

fn is_drive_root(fs_path: &str) -> bool {
    let chars: Vec<char> = fs_path.chars().collect();
    chars.len() == 3
        && extpath::is_windows_drive_letter(chars[0] as u32)
        && chars[1] == ':'
        && (chars[2] == '/' || chars[2] == '\\')
}

fn ext_uri_instance() -> &'static ExtUri {
    static EXT_URI: OnceLock<ExtUri> = OnceLock::new();
    EXT_URI.get_or_init(|| ExtUri::new(|_| false))
}

fn ext_uri_biased_instance() -> &'static ExtUri {
    static EXT_URI_BIASED: OnceLock<ExtUri> = OnceLock::new();
    EXT_URI_BIASED.get_or_init(|| {
        ExtUri::new(|uri: &URI| {
            // File URIs are in the same platform as the binary, other schemes come from other
            // platforms.
            if uri.scheme == schemas::FILE {
                !platform::is_linux()
            } else {
                true
            }
        })
    })
}

fn ext_uri_ignore_case_instance() -> &'static ExtUri {
    static EXT_URI_IGNORE_CASE: OnceLock<ExtUri> = OnceLock::new();
    EXT_URI_IGNORE_CASE.get_or_init(|| ExtUri::new(|_| true))
}

/// Helper that takes URIs as they are. Interchangeable with `uri.to_string()` comparison.
pub fn ext_uri() -> &'static ExtUri {
    ext_uri_instance()
}

/// Helper that ignores path casing for non-file URIs and for file URIs on non Linux platforms.
pub fn ext_uri_biased_ignore_path_case() -> &'static ExtUri {
    ext_uri_biased_instance()
}

/// Helper that always ignores path casing.
pub fn ext_uri_ignore_path_case() -> &'static ExtUri {
    ext_uri_ignore_case_instance()
}

/// Returns true when both URIs are equal according to [`ext_uri`].
pub fn is_equal(uri1: Option<&URI>, uri2: Option<&URI>, ignore_fragment: bool) -> bool {
    ext_uri().is_equal(uri1, uri2, ignore_fragment)
}

/// Returns true when `parent_candidate` is equal to or a parent of `base` according to
/// [`ext_uri`].
pub fn is_equal_or_parent(
    base: &URI,
    parent_candidate: &URI,
    ignore_fragment: bool,
    force_posix_semantics: bool,
) -> bool {
    ext_uri().is_equal_or_parent(base, parent_candidate, ignore_fragment, force_posix_semantics)
}

/// Returns the comparison key according to [`ext_uri`].
pub fn get_comparison_key(uri: &URI, ignore_fragment: bool) -> String {
    ext_uri().get_comparison_key(uri, ignore_fragment)
}

/// Returns the basename or authority according to [`ext_uri`].
pub fn basename_or_authority(resource: &URI) -> String {
    ext_uri().basename_or_authority(resource)
}

/// Returns the basename according to [`ext_uri`].
pub fn basename(resource: &URI, suffix: Option<&str>) -> String {
    ext_uri().basename(resource, suffix)
}

/// Returns the extension according to [`ext_uri`].
pub fn extname(resource: &URI) -> String {
    ext_uri().extname(resource)
}

/// Returns the parent directory URI according to [`ext_uri`].
pub fn dirname(resource: &URI) -> Result<URI, UriError> {
    ext_uri().dirname(resource)
}

/// Joins path fragments according to [`ext_uri`].
pub fn join_path(resource: &URI, path_fragment: &[&str]) -> Result<URI, UriError> {
    ext_uri().join_path(resource, path_fragment)
}

/// Normalizes the URI path according to [`ext_uri`].
pub fn normalize_path(resource: &URI) -> Result<URI, UriError> {
    ext_uri().normalize_path(resource)
}

/// Returns the relative path according to [`ext_uri`].
pub fn relative_path(from: &URI, to: &URI) -> Option<String> {
    ext_uri().relative_path(from, to)
}

/// Resolves a path against a base URI according to [`ext_uri`].
pub fn resolve_path(base: &URI, path: &str) -> Result<URI, UriError> {
    ext_uri().resolve_path(base, path)
}

/// Returns true when the URI path is absolute according to [`ext_uri`].
pub fn is_absolute_path(resource: &URI) -> bool {
    ext_uri().is_absolute_path(resource)
}

/// Compares two authorities according to [`ext_uri`].
pub fn is_equal_authority(a1: Option<&str>, a2: Option<&str>) -> bool {
    ext_uri().is_equal_authority(a1, a2)
}

/// Checks for a trailing path separator according to [`ext_uri`].
pub fn has_trailing_path_separator(resource: &URI, sep: Option<&str>) -> bool {
    ext_uri().has_trailing_path_separator(resource, sep)
}

/// Removes a trailing path separator according to [`ext_uri`].
pub fn remove_trailing_path_separator(
    resource: &URI,
    sep: Option<&str>,
) -> Result<URI, UriError> {
    ext_uri().remove_trailing_path_separator(resource, sep)
}

/// Adds a trailing path separator according to [`ext_uri`].
pub fn add_trailing_path_separator(resource: &URI, sep: Option<&str>) -> Result<URI, UriError> {
    ext_uri().add_trailing_path_separator(resource, sep)
}

/// Removes items whose resource is contained in another item of the list.
pub fn distinct_parents<T: Clone>(items: &[T], resource_accessor: impl Fn(&T) -> URI) -> Vec<T> {
    let mut result = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let candidate = resource_accessor(item);
        let is_child_of_other = items.iter().enumerate().any(|(other_index, other)| {
            if other_index == index {
                return false;
            }
            ext_uri().is_equal_or_parent(&candidate, &resource_accessor(other), false, false)
        });
        if !is_child_of_other {
            result.push(item.clone());
        }
    }
    result
}

/// Helpers for `data:` URIs, mirrors the `DataUri` namespace.
pub mod data_uri {
    use super::*;

    pub const META_DATA_LABEL: &str = "label";
    pub const META_DATA_DESCRIPTION: &str = "description";
    pub const META_DATA_SIZE: &str = "size";
    pub const META_DATA_MIME: &str = "mime";

    /// Parses metadata from a data URI path such as
    /// `image/png;size:2313;label:SomeLabel;description:SomeDescription;base64,...`.
    pub fn parse_meta_data(data_uri: &URI) -> HashMap<String, String> {
        let mut metadata = HashMap::new();
        let path = &data_uri.path;

        let first = path.find(';');
        let start = first.map(|index| index + 1).unwrap_or(0);
        let end = path.rfind(';').unwrap_or(0);
        if start < end && end <= path.len() {
            let meta = &path[start..end];
            for property in meta.split(';') {
                if let Some((key, value)) = property.split_once(':') {
                    if !key.is_empty() && !value.is_empty() {
                        metadata.insert(key.to_string(), value.to_string());
                    }
                }
            }
        }

        if let Some(index) = first {
            let mime = &path[..index];
            if !mime.is_empty() {
                metadata.insert(META_DATA_MIME.to_string(), mime.to_string());
            }
        }

        metadata
    }
}

/// Moves a resource to a local scheme, optionally with a new authority. A non-empty path gets
/// a leading slash when it has an authority.
pub fn to_local_resource(
    resource: &URI,
    authority: Option<&str>,
    local_scheme: &str,
) -> Result<URI, UriError> {
    if let Some(authority) = authority.filter(|authority| !authority.is_empty()) {
        let mut path = resource.path.clone();
        if !path.is_empty() && !path.starts_with('/') {
            path = format!("/{}", path);
        }
        return resource.with(&UriChange {
            scheme: Some(local_scheme.to_string()),
            authority: Some(authority.to_string()),
            path: Some(path),
            ..UriChange::default()
        });
    }

    resource.with(&UriChange {
        scheme: Some(local_scheme.to_string()),
        ..UriChange::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uri(value: &str) -> URI {
        URI::parse(value, false).unwrap()
    }

    #[test]
    fn comparison_keys_and_equality() {
        let a = uri("file:///c:/folder/File.txt#frag");
        let b = uri("file:///c:/folder/file.txt#other");
        assert!(!ext_uri().is_equal(Some(&a), Some(&b), false));
        let biased = ext_uri_biased_ignore_path_case();
        assert_eq!(
            biased.ignore_path_casing(&a),
            !platform::is_linux()
        );
        let ignore_case = ext_uri_ignore_path_case();
        assert!(ignore_case.is_equal(Some(&a), Some(&b), true));
        assert!(!ignore_case.is_equal(Some(&a), Some(&b), false));

        assert!(ext_uri().is_equal(None, None, false));
        assert!(!ext_uri().is_equal(Some(&a), None, false));
        assert_eq!(ext_uri().compare(&a, &a.clone(), false), 0);

        let key = get_comparison_key(&uri("file:///a/b?q=1#f"), true);
        assert_eq!(key, "file:///a/b?q%3D1");
        assert_eq!(is_equal_authority(Some("Host"), Some("host")), true);
        assert_eq!(is_equal_authority(None, None), true);
        assert_eq!(is_equal_authority(Some("a"), None), false);
    }

    #[test]
    fn parent_checks_for_file_and_non_file_uris() {
        let base = uri("file:///a/b/c.txt");
        assert!(is_equal_or_parent(&base, &uri("file:///a/b"), true, false));
        assert!(is_equal_or_parent(&base, &base.clone(), false, false));
        assert!(!is_equal_or_parent(&base, &uri("file:///a/b/c.txt?x=2"), true, false));
        assert!(!is_equal_or_parent(&uri("file:///a/b/c.txt?x=1"), &uri("file:///a/b"), true, false));
        assert!(is_equal_or_parent(&base, &uri("file:///a"), false, false));
        assert!(!is_equal_or_parent(&base, &uri("file:///x"), false, false));

        let base = uri("vscode-remote://host/a/b");
        assert!(is_equal_or_parent(&base, &uri("vscode-remote://HOST/a"), false, true));
        assert!(is_equal_or_parent(&base, &uri("vscode-remote://host/a"), false, false));
        assert!(!is_equal_or_parent(&base, &uri("vscode-remote://other/a"), false, false));
        assert!(!is_equal_or_parent(&base, &uri("file:///a"), false, false));
    }

    #[test]
    fn path_math_helpers() {
        let resource = uri("file:///c:/folder/file.tar.gz");
        assert_eq!(basename(&resource, None), "file.tar.gz");
        assert_eq!(basename(&resource, Some(".gz")), "file.tar");
        assert_eq!(extname(&resource), ".gz");
        assert_eq!(basename_or_authority(&uri("file:///")), "");
        assert_eq!(basename_or_authority(&uri("foo://authority")), "authority");

        let dir = dirname(&resource).unwrap();
        assert_eq!(dir.path, "/c:/folder");
        assert_eq!(dirname(&uri("file:///")).unwrap().path, "/");
        assert_eq!(join_path(&uri("file:///a"), &["b", "..", "c"]).unwrap().path, "/a/c");

        assert!(is_absolute_path(&resource));
        assert!(!is_absolute_path(&uri("foo:bar")));

        let relative = relative_path(&uri("file:///a/b"), &uri("file:///a/c/d"));
        let expected = if platform::is_windows() {
            "../c/d".to_string()
        } else {
            "../c/d".to_string()
        };
        assert_eq!(relative, Some(expected));
        assert_eq!(relative_path(&uri("file:/a"), &uri("foo:/a")), None);
        let remote_relative = relative_path(
            &uri("vscode-remote://host/a/b"),
            &uri("vscode-remote://host/a/c/d"),
        );
        assert_eq!(remote_relative, Some("../c/d".to_string()));
        assert_eq!(remote_relative.as_deref(), Some("../c/d"));

        let resolved = resolve_path(&uri("vscode-remote://h/a/b"), "../c").unwrap();
        assert_eq!(resolved.path, "/a/c");
        let normalized = normalize_path(&uri("vscode-remote://h/a/./b/../c")).unwrap();
        assert_eq!(normalized.path, "/a/c");
    }

    #[test]
    fn trailing_separator_helpers() {
        let dir = uri("file:///a/b/");
        assert!(has_trailing_path_separator(&dir, None) || platform::is_windows());
        let non_file = uri("vscode-remote://host/a/");
        assert!(has_trailing_path_separator(&non_file, None));
        let removed = remove_trailing_path_separator(&non_file, None).unwrap();
        assert_eq!(removed.path, "/a");
        let added = add_trailing_path_separator(&removed, None).unwrap();
        assert_eq!(added.path, "/a/");
        let root = uri("vscode-remote://host/");
        assert!(!has_trailing_path_separator(&root, None));
        assert_eq!(add_trailing_path_separator(&root, None).unwrap().path, "/");
    }

    #[test]
    fn distinct_parents_keeps_top_level_items() {
        let items = vec![
            uri("file:///a"),
            uri("file:///a/b"),
            uri("file:///c"),
        ];
        let result = distinct_parents(&items, |item| item.clone());
        assert_eq!(result, vec![uri("file:///a"), uri("file:///c")]);
    }

    #[test]
    fn data_uri_meta_data() {
        let data = URI::parse(
            "data:image/png;size:2313;label:SomeLabel;description:SomeDescription;base64,77+9",
            false,
        )
        .unwrap();
        let metadata = data_uri::parse_meta_data(&data);
        assert_eq!(metadata.get("size").map(String::as_str), Some("2313"));
        assert_eq!(metadata.get("label").map(String::as_str), Some("SomeLabel"));
        assert_eq!(
            metadata.get("description").map(String::as_str),
            Some("SomeDescription")
        );
        assert_eq!(metadata.get("mime").map(String::as_str), Some("image/png"));
        let plain = URI::parse("data:text/plain,hello", false).unwrap();
        assert!(data_uri::parse_meta_data(&plain).is_empty());
    }

    #[test]
    fn local_resource_keeps_authority_when_present() {
        let resource = uri("file:///c:/a");
        let local = to_local_resource(&resource, Some("host"), "vscode-remote").unwrap();
        assert_eq!(local.scheme, "vscode-remote");
        assert_eq!(local.authority, "host");
        assert_eq!(local.path, "/c:/a");
        let plain = to_local_resource(&uri("vscode-remote://host/a"), None, "file").unwrap();
        assert_eq!(plain.scheme, "file");
        assert_eq!(plain.authority, "host");
    }
}

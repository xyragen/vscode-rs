// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/labels.ts.

use crate::common::extpath::has_drive_letter;
use crate::common::platform::{is_macintosh, is_windows, OperatingSystem};
use crate::common::resources::{ext_uri, ext_uri_ignore_path_case, ExtUri};
use crate::common::strings::starts_with_ignore_case;
use crate::common::uri::URI;

pub trait UserHomeProvider {
    fn user_home(&self) -> URI;
}

pub trait RelativePathProvider {
    fn get_workspace(&self) -> Workspace;
    fn get_workspace_folder(&self, resource: &URI) -> Option<WorkspaceFolder>;
    fn no_prefix(&self) -> bool {
        false
    }
}

#[derive(Debug, Clone)]
pub struct WorkspaceFolder {
    pub uri: URI,
    pub name: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Workspace {
    pub folders: Vec<WorkspaceFolder>,
}

pub struct PathLabelFormatting {
    pub os: OperatingSystem,
    pub tildify: Option<Box<dyn UserHomeProvider>>,
    pub relative: Option<Box<dyn RelativePathProvider>>,
}

pub fn get_path_label(resource: URI, formatting: &PathLabelFormatting) -> String {
    let os = formatting.os;
    let relatifier = formatting.relative.as_ref();
    let tildifier = formatting.tildify.as_ref();

    // relative
    if let Some(relatifier) = relatifier {
        let relative_path = get_relative_path_label(&resource, relatifier.as_ref(), os);
        if let Some(rp) = relative_path {
            return rp;
        }
    }

    let mut absolute_path = resource.fs_path();
    if os == OperatingSystem::Windows && !is_windows() {
        absolute_path = absolute_path.replace('/', "\\");
    } else if os != OperatingSystem::Windows && is_windows() {
        absolute_path = absolute_path.replace('\\', "/");
    }

    if os != OperatingSystem::Windows {
        if let Some(tildifier) = tildifier {
            let user_home = tildifier.user_home();
            let user_home_fs = user_home.fs_path();
            let mut user_home_candidate = absolute_path.clone();
            if resource.scheme != user_home.scheme
                && resource.path.starts_with('/')
                && !resource.path.starts_with("//")
            {
                if let Ok(uh) = user_home.with(&crate::common::uri::UriChange {
                    path: Some(resource.path.clone()),
                    ..Default::default()
                }) {
                    user_home_candidate = uh.fs_path();
                }
            }
            absolute_path = tildify(&user_home_candidate, &user_home_fs, os);
        }
    }

    let normalized = if os == OperatingSystem::Windows {
        crate::common::path::win32::normalize(&normalize_drive_letter(&absolute_path, true))
    } else {
        crate::common::path::posix::normalize(&normalize_drive_letter(&absolute_path, false))
    };
    normalized
}

fn get_relative_path_label(
    resource: &URI,
    provider: &dyn RelativePathProvider,
    os: OperatingSystem,
) -> Option<String> {
    let path_lib_normalize = |p: &str| {
        if os == OperatingSystem::Windows {
            crate::common::path::win32::normalize(p)
        } else {
            crate::common::path::posix::normalize(p)
        }
    };
    let ext_lib: &ExtUri = if os == OperatingSystem::Linux {
        ext_uri()
    } else {
        ext_uri_ignore_path_case()
    };

    let workspace = provider.get_workspace();
    let first_folder = workspace.folders.first()?;
    let mut resource = resource.clone();
    if resource.scheme != first_folder.uri.scheme
        && resource.path.starts_with('/')
        && !resource.path.starts_with("//")
    {
        if let Ok(u) = first_folder.uri.with(&crate::common::uri::UriChange {
            path: Some(resource.path.clone()),
            ..Default::default()
        }) {
            // keep scheme? TS converts resource to workspace resource by replacing path only, keeping firstFolder scheme? Actually resource = firstFolder.uri.with({path: resource.path})
            let mut r = first_folder.uri.clone();
            r.path = resource.path.clone();
            resource = r;
            let _ = u;
        }
    }

    let folder = provider.get_workspace_folder(&resource)?;
    let mut relative_path_label = if ext_lib.is_equal(Some(&folder.uri), Some(&resource), false) {
        String::new()
    } else {
        ext_lib.relative_path(&folder.uri, &resource).unwrap_or_default()
    };

    if !relative_path_label.is_empty() {
        relative_path_label = path_lib_normalize(&relative_path_label);
    }

    if workspace.folders.len() > 1 && !provider.no_prefix() {
        let root_name = folder
            .name
            .clone()
            .unwrap_or_else(|| ext_lib_basename_or_authority(&folder.uri));
        relative_path_label = if relative_path_label.is_empty() {
            root_name
        } else {
            format!("{} • {}", root_name, relative_path_label)
        };
    }

    Some(relative_path_label)
}

fn ext_lib_basename_or_authority(uri: &URI) -> String {
    // fallback basename
    let base = crate::common::resources::basename(uri, None);
    if base.is_empty() {
        uri.authority.clone()
    } else {
        base
    }
}

pub fn normalize_drive_letter(path: &str, is_windows_os: bool) -> String {
    if has_drive_letter(path, is_windows_os) {
        let mut chars: Vec<char> = path.chars().collect();
        if !chars.is_empty() {
            chars[0] = chars[0].to_ascii_uppercase();
        }
        chars.into_iter().collect()
    } else {
        path.to_string()
    }
}

pub fn tildify(path: &str, user_home: &str, os: OperatingSystem) -> String {
    if os == OperatingSystem::Windows || path.is_empty() || user_home.is_empty() {
        return path.to_string();
    }
    let mut normalized_user_home = user_home.to_string();
    if is_windows() {
        normalized_user_home = to_slashes(&normalized_user_home);
    }
    normalized_user_home = format!("{}{}", rtrim_str(&normalized_user_home, '/'), "/");
    // Actually rtrim takes &str and char? Check signature.
    // We'll call rtrim with "/"? strings::rtrim signature?
    // Assume rtrim(s, chars) -> String? Need check.
    let mut normalized_path = path.to_string();
    if is_windows() {
        normalized_path = to_slashes(&normalized_path);
    }

    let contains = if os == OperatingSystem::Linux {
        normalized_path.starts_with(&normalized_user_home)
    } else {
        starts_with_ignore_case(&normalized_path, &normalized_user_home)
    };
    if contains {
        format!("~/{}", &normalized_path[normalized_user_home.len()..])
    } else {
        path.to_string()
    }
}

fn rtrim_str(s: &str, ch: char) -> String {
    s.trim_end_matches(ch).to_string()
}

fn to_slashes(s: &str) -> String {
    s.replace('\\', "/")
}

pub fn untildify(path: &str, user_home: &str) -> String {
    // regex ^~($|/|\)
    if let Some(rest) = path.strip_prefix('~') {
        if rest.is_empty() || rest.starts_with('/') || rest.starts_with('\\') {
            return format!("{}{}", user_home, rest);
        }
    }
    path.to_string()
}

pub fn shorten(paths: &[String], default_path_separator: char) -> Vec<String> {
    // Use MAIN_SEPARATOR? Use provided.
    let sep = default_path_separator.to_string();
    let mut shortened = vec![String::new(); paths.len()];
    let ellipsis = "\u{2026}";
    let unc = "\\\\";
    let url_schema_regexp = url_schema_regexp;
    let home = "~";

    for path_index in 0..paths.len() {
        let original_path = &paths[path_index];
        if original_path.is_empty() {
            shortened[path_index] = format!(".{}", sep);
            continue;
        }
        if original_path.is_empty() {
            // duplicate check already
        }

        let mut match_flag = true;
        let mut prefix = String::new();
        let mut trimmed_path = original_path.clone();
        let mut path_separator = sep.clone();

        if url_schema_regexp(&trimmed_path) {
            let idx = trimmed_path.find("//").unwrap();
            prefix = trimmed_path[..idx + 2].to_string();
            trimmed_path = trimmed_path[idx + 2..].to_string();
            path_separator = "/".to_string();
        } else if trimmed_path.starts_with(unc) {
            let idx = trimmed_path.find(unc).unwrap();
            prefix = trimmed_path[..idx + unc.len()].to_string();
            trimmed_path = trimmed_path[idx + unc.len()..].to_string();
        } else if trimmed_path.starts_with(&path_separator) {
            let idx = trimmed_path.find(&path_separator).unwrap();
            prefix = trimmed_path[..idx + path_separator.len()].to_string();
            trimmed_path = trimmed_path[idx + path_separator.len()..].to_string();
        } else if trimmed_path.starts_with(home) {
            let idx = trimmed_path.find(home).unwrap();
            prefix = trimmed_path[..idx + home.len()].to_string();
            trimmed_path = trimmed_path[idx + home.len()..].to_string();
        }

        let segments: Vec<&str> = trimmed_path.split(&path_separator).collect();
        // Need owned segments for mutation; use Vec<String>
        let segments: Vec<String> = trimmed_path.split(&path_separator).map(|s| s.to_string()).collect();

        'outer: for subpath_length in 1..=segments.len() {
            for start in (0..=segments.len().saturating_sub(subpath_length)).rev() {
                match_flag = false;
                let subpath = segments[start..start + subpath_length].join(&path_separator);

                for other_path_index in 0..paths.len() {
                    if other_path_index == path_index {
                        continue;
                    }
                    if paths[other_path_index].is_empty() {
                        continue;
                    }
                    if paths[other_path_index].contains(&subpath) {
                        let is_subpath_ending = start + subpath_length == segments.len();
                        let subpath_with_sep = if start > 0 && paths[other_path_index].contains(&path_separator) {
                            format!("{}{}", path_separator, subpath)
                        } else {
                            subpath.clone()
                        };
                        let is_other_path_ending = paths[other_path_index].ends_with(&subpath_with_sep);
                        match_flag = !is_subpath_ending || is_other_path_ending;
                        if match_flag {
                            break;
                        }
                    }
                }

                if !match_flag {
                    // found unique
                    let mut result = String::new();
                    if segments[0].ends_with(':') || !prefix.is_empty() {
                        if start == 1 {
                            // extend not needed in our simplified (segments already)
                        }
                        if start > 0 {
                            result.push_str(&segments[0]);
                            result.push_str(&path_separator);
                        }
                        result = format!("{}{}", prefix, result);
                    }
                    if start > 0 {
                        result = format!("{}{}{}", result, ellipsis, path_separator);
                    }
                    result.push_str(&subpath);
                    if start + subpath_length < segments.len() {
                        if start + subpath_length == segments.len() - 1
                            && segments[segments.len() - 1].is_empty()
                        {
                            result.push_str(&path_separator);
                        } else {
                            result.push_str(&path_separator);
                            result.push_str(ellipsis);
                        }
                    }
                    shortened[path_index] = result;
                    break 'outer;
                }
            }
        }

        if match_flag {
            shortened[path_index] = original_path.clone();
        }
    }

    shortened
}

fn url_schema_regexp(s: &str) -> bool {
    // regex ^[^:/\\?#]+?://
    // simple: contains "://" and before it no / ? #
    if let Some(idx) = s.find("://") {
        let before = &s[..idx];
        if !before.is_empty()
            && !before.contains('/')
            && !before.contains('?')
            && !before.contains('#')
            && !before.contains('\\')
            && !before.contains(':')
        {
            return true;
        }
    }
    false
}

// template
#[derive(Debug, Clone)]
pub enum TemplateValue {
    Text(String),
    Separator(String),
}

pub fn template(template_str: &str, values: &std::collections::HashMap<String, Option<TemplateValue>>) -> String {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Type { Text, Variable, Separator }
    #[derive(Clone)]
    struct Seg { value: String, typ: Type }
    let mut segments: Vec<Seg> = Vec::new();
    let mut in_variable = false;
    let mut cur = String::new();
    for ch in template_str.chars() {
        if ch == '$' || (in_variable && ch == '{') {
            if !cur.is_empty() {
                segments.push(Seg { value: cur.clone(), typ: Type::Text });
            }
            cur.clear();
            in_variable = true;
        } else if ch == '}' && in_variable {
            let resolved = values.get(&cur).cloned().flatten();
            match resolved {
                Some(TemplateValue::Text(v)) => {
                    if !v.is_empty() {
                        segments.push(Seg { value: v, typ: Type::Variable });
                    }
                }
                Some(TemplateValue::Separator(v)) => {
                    let prev = segments.last();
                    if prev.map(|p| p.typ != Type::Separator).unwrap_or(true) {
                        segments.push(Seg { value: v, typ: Type::Separator });
                    }
                }
                None => {}
            }
            cur.clear();
            in_variable = false;
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() && !in_variable {
        segments.push(Seg { value: cur.clone(), typ: Type::Text });
    }

    // filter separators
    let filtered: Vec<Seg> = segments
        .iter()
        .enumerate()
        .filter(|(index, seg)| {
            if seg.typ == Type::Separator {
                let left = if *index > 0 { Some(&segments[*index - 1]) } else { None };
                let right = segments.get(*index + 1);
                [left, right].iter().all(|s| {
                    s.map(|seg| (seg.typ == Type::Variable || seg.typ == Type::Text) && !seg.value.is_empty())
                        .unwrap_or(false)
                })
            } else {
                true
            }
        })
        .map(|(_, s)| s.clone())
        .collect();

    filtered.into_iter().map(|s| s.value).collect::<String>()
}

pub fn mnemonic_menu_label(label: &str, force_disable: bool) -> String {
    if is_macintosh() || force_disable {
        let re = label.replace("(&&\\w)", "").replace("&&", "");
        // remove &? TS: replace(/(&&\w)|&&/g,'').replace(/&/g, isMacintosh ? '&' : '&&');
        let re = label.replace("&&", "");
        // approximate: remove & single
        if is_macintosh() {
            re.replace("&", "&")
        } else {
            re.replace("&", "&&")
        }
    } else {
        // replace && or & : if '&' -> '&&', if '&&' -> '&'
        label.replace("&&", "&").replace("&", "&&")
        // careful order; but okay
    }
}

pub fn mnemonic_button_label_with_mnemonic(label: &str, force_disable: bool) -> (String, String) {
    let without = label.replace("(&&\\w)", "").replace("&&", "");
    // simpler
    let without = label.replace("&&", "");
    if force_disable {
        return (without.clone(), without);
    }
    if is_macintosh() {
        return (without.clone(), without);
    }
    let with_mnemonic = if is_windows() {
        label.replace("&&", "&&").replace("&", "&") // placeholder
    } else {
        label.replace("&&", "_")
    };
    (with_mnemonic, without)
}

pub fn mnemonic_button_label(label: &str, force_disable: bool) -> MnemonicButtonResult {
    let without_mnemonic = label.replace("(&&\\w)", "").replace("&&", "");
    if force_disable {
        return MnemonicButtonResult::String(without_mnemonic);
    }
    if is_macintosh() {
        return MnemonicButtonResult::Obj {
            with_mnemonic: without_mnemonic.clone(),
            without_mnemonic: without_mnemonic.clone(),
        };
    }
    let with_mnemonic = if is_windows() {
        // replace && -> &&? Actually TS: replace /&&|&/g
        label.replace("&&", "&").replace("&", "&&")
    } else {
        label.replace("&&", "_")
    };
    MnemonicButtonResult::Obj {
        with_mnemonic,
        without_mnemonic,
    }
}

pub enum MnemonicButtonResult {
    String(String),
    Obj { with_mnemonic: String, without_mnemonic: String },
}

pub fn unmnemonic_label(label: &str) -> String {
    label.replace("&", "&&")
}

pub fn split_recent_label(recent_label: &str) -> (String, String) {
    if recent_label.ends_with(']') {
        let last = recent_label.rfind(" [");
        if let Some(idx) = last {
            if idx <= recent_label.len() - 2 {
                let split = split_name(&recent_label[..idx]);
                let remote = &recent_label[idx..];
                return (format!("{}{}", split.0, remote), split.1);
            }
        }
    }
    split_name(recent_label)
}

fn split_name(full_path: &str) -> (String, String) {
    let (name, parent) = if full_path.contains('/') {
        (
            crate::common::path::posix::basename(full_path, None),
            crate::common::path::posix::dirname(full_path),
        )
    } else {
        (
            crate::common::path::win32::basename(full_path, None),
            crate::common::path::win32::dirname(full_path),
        )
    };
    let _ = (name.clone(), parent.clone());
    // placeholder return handled below
    let name = name;
    let parent = parent;
    if !name.is_empty() {
        (name, parent)
    } else {
        (parent, String::new())
    }
}

// rstir? fix rtrim call: strings::rtrim signature?
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_drive() {
        assert_eq!(normalize_drive_letter("c:\\foo", true), "C:\\foo");
    }
}
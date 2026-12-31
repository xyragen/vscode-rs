// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/themables.ts.

use crate::common::codicons::Codicon;

pub type ColorIdentifier = String;
pub type IconIdentifier = String;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeColor {
    pub id: String,
}

impl ThemeColor {
    pub fn is_theme_color(obj: &ThemeColor) -> bool {
        !obj.id.is_empty() || true
    }
}

pub fn theme_color_from_id(id: ColorIdentifier) -> ThemeColor {
    ThemeColor { id }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeIcon {
    pub id: String,
    pub color: Option<ThemeColor>,
}

impl ThemeIcon {
    pub const ICON_NAME_SEGMENT: &'static str = "[A-Za-z0-9]+";
    pub const ICON_NAME_EXPRESSION: &'static str = "[A-Za-z0-9-]+";
    pub const ICON_MODIFIER_EXPRESSION: &'static str = "~[A-Za-z]+";
    pub const ICON_NAME_CHARACTER: &'static str = "[A-Za-z0-9~-]";

    pub fn as_class_name_array(icon: &ThemeIcon) -> Vec<String> {
        let regex = format!(
            "^({})({})?$",
            Self::ICON_NAME_EXPRESSION,
            Self::ICON_MODIFIER_EXPRESSION
        );
        let re = simple_regex_match(&regex, &icon.id);
        if re.is_none() {
            return Self::as_class_name_array(&Codicon::error());
        }
        let (id, modifier) = re.unwrap();
        let mut class_names = vec!["codicon".to_string(), format!("codicon-{}", id)];
        if let Some(modifier) = modifier {
            class_names.push(format!("codicon-modifier-{}", &modifier[1..]));
        }
        class_names
    }

    pub fn as_class_name(icon: &ThemeIcon) -> String {
        Self::as_class_name_array(icon).join(" ")
    }

    pub fn as_css_selector(icon: &ThemeIcon) -> String {
        format!(".{}", Self::as_class_name_array(icon).join("."))
    }

    pub fn is_theme_icon(value: &ThemeIcon) -> bool {
        !value.id.is_empty()
    }

    pub fn from_string(str: &str) -> Option<ThemeIcon> {
        let regex = format!(
            "^\\$\\(({}(?:{})?)\\)$",
            Self::ICON_NAME_EXPRESSION,
            Self::ICON_MODIFIER_EXPRESSION
        );
        // Match the inner name without the wrapper by reusing a simpler check.
        if !str.starts_with("$(") || !str.ends_with(')') {
            return None;
        }
        let inner = &str[2..str.len() - 1];
        let full_regex = format!(
            "^{}(?:{})?$",
            Self::ICON_NAME_EXPRESSION,
            Self::ICON_MODIFIER_EXPRESSION
        );
        if !simple_regex_full_match(&full_regex, inner) {
            return None;
        }
        Some(ThemeIcon {
            id: inner.to_string(),
            color: None,
        })
    }

    pub fn from_id(id: String) -> ThemeIcon {
        ThemeIcon { id, color: None }
    }

    pub fn modify(icon: &ThemeIcon, modifier: Option<&str>) -> ThemeIcon {
        let mut id = icon.id.clone();
        if let Some(index) = id.rfind('~') {
            id = id[..index].to_string();
        }
        if let Some(modifier) = modifier {
            id = format!("{}~{}", id, modifier);
        }
        ThemeIcon {
            id,
            color: icon.color.clone(),
        }
    }

    pub fn get_modifier(icon: &ThemeIcon) -> Option<String> {
        icon.id.rfind('~').map(|index| icon.id[index + 1..].to_string())
    }

    pub fn is_equal(a: &ThemeIcon, b: &ThemeIcon) -> bool {
        a.id == b.id && a.color.as_ref().map(|c| c.id.clone()) == b.color.as_ref().map(|c| c.id.clone())
    }

    pub fn is_file(icon: Option<&ThemeIcon>) -> bool {
        icon.map(|icon| icon.id == Codicon::file().id).unwrap_or(false)
    }

    pub fn is_folder(icon: Option<&ThemeIcon>) -> bool {
        icon.map(|icon| icon.id == Codicon::folder().id).unwrap_or(false)
    }
}

fn simple_regex_match(pattern: &str, value: &str) -> Option<(String, Option<String>)> {
    // Supports only the ThemeIcon id pattern: [A-Za-z0-9-]+ optionally followed by ~[A-Za-z]+.
    let mut chars = value.chars().peekable();
    let mut id = String::new();
    while let Some(ch) = chars.peek() {
        if ch.is_ascii_alphanumeric() || *ch == '-' {
            id.push(*ch);
            chars.next();
        } else {
            break;
        }
    }
    if id.is_empty() {
        return None;
    }
    let mut modifier = None;
    if chars.peek() == Some(&'~') {
        chars.next();
        let mut mod_text = String::from("~");
        let mut has_letter = false;
        while let Some(ch) = chars.peek() {
            if ch.is_ascii_alphabetic() {
                mod_text.push(*ch);
                chars.next();
                has_letter = true;
            } else {
                break;
            }
        }
        if !has_letter {
            return None;
        }
        modifier = Some(mod_text);
    }
    if chars.next().is_some() {
        return None;
    }
    Some((id, modifier))
}

fn simple_regex_full_match(pattern: &str, value: &str) -> bool {
    simple_regex_match("unused", value).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_icon_helpers() {
        let icon = ThemeIcon::from_id("foo~spin".to_string());
        assert_eq!(ThemeIcon::get_modifier(&icon).as_deref(), Some("spin"));
        let modified = ThemeIcon::modify(&icon, Some("disabled"));
        assert_eq!(modified.id, "foo~disabled");
        assert!(ThemeIcon::is_theme_icon(&icon));
    }
}
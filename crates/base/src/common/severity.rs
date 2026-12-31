// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/severity.ts.

use std::fmt;

use crate::common::strings;

/// Message severity levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Ignore = 0,
    Info = 1,
    Warning = 2,
    Error = 3,
}

const ERROR_TEXT: &str = "error";
const WARNING_TEXT: &str = "warning";
const WARN_TEXT: &str = "warn";
const INFO_TEXT: &str = "info";
const IGNORE_TEXT: &str = "ignore";

impl Severity {
    /// Parses `error`, `warning`, `warn` or `info` in any casing. Falls back to
    /// [`Severity::Ignore`] for anything else.
    pub fn from_value(value: &str) -> Severity {
        if value.is_empty() {
            return Severity::Ignore;
        }
        if strings::equals_ignore_case(ERROR_TEXT, value) {
            return Severity::Error;
        }
        if strings::equals_ignore_case(WARNING_TEXT, value)
            || strings::equals_ignore_case(WARN_TEXT, value)
        {
            return Severity::Warning;
        }
        if strings::equals_ignore_case(INFO_TEXT, value) {
            return Severity::Info;
        }
        Severity::Ignore
    }

    /// Returns the lower case name of the severity.
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => ERROR_TEXT,
            Severity::Warning => WARNING_TEXT,
            Severity::Info => INFO_TEXT,
            Severity::Ignore => IGNORE_TEXT,
        }
    }

    /// Returns the lower case name of the severity.
    pub fn to_string(self) -> String {
        self.as_str().to_string()
    }
}

impl fmt::Display for Severity {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn severity_parsing_and_formatting() {
        assert_eq!(Severity::Ignore as i32, 0);
        assert_eq!(Severity::Info as i32, 1);
        assert_eq!(Severity::Warning as i32, 2);
        assert_eq!(Severity::Error as i32, 3);

        assert_eq!(Severity::from_value("Error"), Severity::Error);
        assert_eq!(Severity::from_value("WARNING"), Severity::Warning);
        assert_eq!(Severity::from_value("warn"), Severity::Warning);
        assert_eq!(Severity::from_value("info"), Severity::Info);
        assert_eq!(Severity::from_value(""), Severity::Ignore);
        assert_eq!(Severity::from_value("unknown"), Severity::Ignore);

        assert_eq!(Severity::Error.as_str(), "error");
        assert_eq!(Severity::Warning.to_string(), "warning");
        assert_eq!(Severity::Info.to_string(), "info");
        assert_eq!(Severity::Ignore.to_string(), "ignore");
        assert_eq!(format!("{}", Severity::Error), "error");
    }
}

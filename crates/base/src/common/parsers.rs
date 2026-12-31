// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/parsers.ts.

/// Severity of a parser problem. Higher values are worse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum ValidationState {
    Ok = 0,
    Info = 1,
    Warning = 2,
    Error = 3,
    Fatal = 4,
}

impl Default for ValidationState {
    fn default() -> Self {
        ValidationState::Ok
    }
}

/// Tracks the worst validation state seen so far. Setting a lower state has no effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ValidationStatus {
    state: ValidationState,
}

impl ValidationStatus {
    /// Creates a status with state [`ValidationState::Ok`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the current state.
    pub fn state(&self) -> ValidationState {
        self.state
    }

    /// Sets the state when the new value is worse than the current state.
    pub fn set_state(&mut self, value: ValidationState) {
        if value > self.state {
            self.state = value;
        }
    }

    /// Returns true when the state is [`ValidationState::Ok`].
    pub fn is_ok(&self) -> bool {
        self.state == ValidationState::Ok
    }

    /// Returns true when the state is [`ValidationState::Fatal`].
    pub fn is_fatal(&self) -> bool {
        self.state == ValidationState::Fatal
    }
}

/// Receives parser problems. Each reporting method is expected to update the status.
pub trait IProblemReporter {
    fn info(&mut self, message: &str);
    fn warn(&mut self, message: &str);
    fn error(&mut self, message: &str);
    fn fatal(&mut self, message: &str);

    /// Returns the validation status.
    fn status(&self) -> &ValidationStatus;

    /// Returns the mutable validation status.
    fn status_mut(&mut self) -> &mut ValidationStatus;
}

/// Base parser that forwards problems to a reporter.
pub struct Parser {
    problem_reporter: Box<dyn IProblemReporter>,
}

impl Parser {
    /// Creates a parser with the given reporter.
    pub fn new(problem_reporter: Box<dyn IProblemReporter>) -> Self {
        Self { problem_reporter }
    }

    /// Resets the reported validation state to [`ValidationState::Ok`]. Because
    /// [`ValidationStatus::set_state`] only raises the state, this replaces the status with a
    /// fresh status.
    pub fn reset(&mut self) {
        let status = self.problem_reporter.status_mut();
        let state = status.state();
        if state != ValidationState::Ok {
            // Recreate the status through its public API.
            let mut fresh = ValidationStatus::new();
            fresh.set_state(ValidationState::Ok);
            *status = fresh;
        }
    }

    /// Returns the problem reporter.
    pub fn problem_reporter(&self) -> &dyn IProblemReporter {
        self.problem_reporter.as_ref()
    }

    /// Returns the mutable problem reporter.
    pub fn problem_reporter_mut(&mut self) -> &mut dyn IProblemReporter {
        self.problem_reporter.as_mut()
    }

    /// Reports an info message.
    pub fn info(&mut self, message: &str) {
        self.problem_reporter.info(message);
    }

    /// Reports a warning message.
    pub fn warn(&mut self, message: &str) {
        self.problem_reporter.warn(message);
    }

    /// Reports an error message.
    pub fn error(&mut self, message: &str) {
        self.problem_reporter.error(message);
    }

    /// Reports a fatal message.
    pub fn fatal(&mut self, message: &str) {
        self.problem_reporter.fatal(message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestReporter {
        messages: Vec<(ValidationState, String)>,
        status: ValidationStatus,
    }

    impl IProblemReporter for TestReporter {
        fn info(&mut self, message: &str) {
            self.status.set_state(ValidationState::Info);
            self.messages.push((ValidationState::Info, message.to_string()));
        }

        fn warn(&mut self, message: &str) {
            self.status.set_state(ValidationState::Warning);
            self.messages.push((ValidationState::Warning, message.to_string()));
        }

        fn error(&mut self, message: &str) {
            self.status.set_state(ValidationState::Error);
            self.messages.push((ValidationState::Error, message.to_string()));
        }

        fn fatal(&mut self, message: &str) {
            self.status.set_state(ValidationState::Fatal);
            self.messages.push((ValidationState::Fatal, message.to_string()));
        }

        fn status(&self) -> &ValidationStatus {
            &self.status
        }

        fn status_mut(&mut self) -> &mut ValidationStatus {
            &mut self.status
        }
    }

    #[test]
    fn validation_status_only_keeps_worse_states() {
        let mut status = ValidationStatus::new();
        assert!(status.is_ok());
        assert!(!status.is_fatal());
        assert_eq!(status.state(), ValidationState::Ok);

        status.set_state(ValidationState::Warning);
        assert_eq!(status.state(), ValidationState::Warning);
        status.set_state(ValidationState::Info);
        assert_eq!(status.state(), ValidationState::Warning);
        status.set_state(ValidationState::Fatal);
        assert!(status.is_fatal());
        status.set_state(ValidationState::Error);
        assert!(status.is_fatal());
        assert!(ValidationState::Ok < ValidationState::Info);
        assert!(ValidationState::Error < ValidationState::Fatal);
    }

    #[test]
    fn parser_reports_and_resets() {
        let reporter = TestReporter {
            messages: Vec::new(),
            status: ValidationStatus::new(),
        };
        let mut parser = Parser::new(Box::new(reporter));
        parser.info("i");
        parser.warn("w");
        parser.error("e");
        parser.fatal("f");
        assert_eq!(parser.problem_reporter().status().state(), ValidationState::Fatal);
        let messages = &parser
            .problem_reporter_mut()
            .status_mut()
            .state();
        assert_eq!(*messages, ValidationState::Fatal);
        parser.reset();
        assert!(parser.problem_reporter().status().is_ok());
        parser.warn("after reset");
        assert_eq!(
            parser.problem_reporter().status().state(),
            ValidationState::Warning
        );
    }
}

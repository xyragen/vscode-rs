// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/errors.ts.
//!
//! JavaScript errors are not a single type, so `ErrorObject` is used for values that cross the
//! error handler API. All error types in this module implement `std::error::Error`, `Send` and `Sync`.

use std::any::Any;
use std::fmt;
use std::sync::{Arc, Mutex, OnceLock};

/// An error value that can be passed to the error handler APIs.
pub type ErrorObject = Arc<dyn Any + Send + Sync>;

/// Wraps any thread safe value into an [`ErrorObject`].
pub fn error_object<E: Any + Send + Sync + 'static>(error: E) -> ErrorObject {
    Arc::new(error)
}

/// Extracts a readable message from a caught panic payload.
pub fn panic_message(payload: Box<dyn Any + Send>) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        return (*message).to_string();
    }
    if let Some(message) = payload.downcast_ref::<String>() {
        return message.clone();
    }
    "Unknown panic".to_string()
}

/// Name used for cancellation errors. Kept identical to the TypeScript code because it is part of
/// the public API.
pub const CANCELED_NAME: &str = "Canceled";

/// Error thrown when an operation is cancelled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CancellationError {
    message: String,
}

impl CancellationError {
    /// Creates a cancellation error with the message and name `Canceled`.
    pub fn new() -> Self {
        Self {
            message: CANCELED_NAME.to_string(),
        }
    }
}

impl Default for CancellationError {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for CancellationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for CancellationError {}

/// Generic error with a name and a message. Used for simple errors that only need an identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimpleError {
    pub name: String,
    pub message: String,
}

impl SimpleError {
    /// Creates an error with the given name and message.
    pub fn new(name: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for SimpleError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for SimpleError {}

/// Error carrying an optional machine readable code. Mirrors errors that have a `code` property.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeError {
    pub name: String,
    pub message: String,
    pub code: Option<String>,
}

impl CodeError {
    /// Creates an error with a code.
    pub fn new(name: impl Into<String>, message: impl Into<String>, code: Option<String>) -> Self {
        Self {
            name: name.into(),
            message: message.into(),
            code,
        }
    }
}

impl fmt::Display for CodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for CodeError {}

/// Error that will not be logged as an unhandled error. The name stays `CodeExpectedError` for
/// compatibility with the TypeScript code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorNoTelemetry {
    pub message: String,
}

impl ErrorNoTelemetry {
    /// Creates a no telemetry error. An empty message is allowed, same as in TypeScript.
    pub fn new(message: Option<&str>) -> Self {
        Self {
            message: message.unwrap_or("").to_string(),
        }
    }

    /// Converts any error object into a no telemetry error, keeping its message.
    pub fn from_error(error: &ErrorObject) -> Self {
        Self::new(Some(&get_error_message(error)))
    }

    /// Returns true when the value is a no telemetry error.
    pub fn is_error_no_telemetry(error: &ErrorObject) -> bool {
        error.downcast_ref::<ErrorNoTelemetry>().is_some()
    }

    /// Name of this error type.
    pub fn name(&self) -> &'static str {
        "CodeExpectedError"
    }
}

impl fmt::Display for ErrorNoTelemetry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for ErrorNoTelemetry {}

/// Error that indicates a bug in the product. Do not use it for invalid user input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BugIndicatingError {
    pub message: String,
}

impl BugIndicatingError {
    /// Creates a bug indicating error. The default message matches the TypeScript code.
    pub fn new(message: Option<&str>) -> Self {
        Self {
            message: message.unwrap_or("An unexpected bug occurred.").to_string(),
        }
    }
}

impl fmt::Display for BugIndicatingError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for BugIndicatingError {}

/// Error for a pending migration. The name is `PendingMigrationError`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingMigrationError {
    pub message: String,
}

impl PendingMigrationError {
    /// Creates a pending migration error.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    /// Returns true when the value is a pending migration error.
    pub fn is(error: &ErrorObject) -> bool {
        error.downcast_ref::<PendingMigrationError>().is_some()
    }

    /// Name of this error type.
    pub fn name(&self) -> &'static str {
        "PendingMigrationError"
    }
}

impl fmt::Display for PendingMigrationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for PendingMigrationError {}

/// Error for writing to a read only property.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadonlyError {
    pub message: String,
}

impl ReadonlyError {
    /// Creates a read only error. With a name the message is `<name> is read-only and cannot be changed`.
    pub fn new(name: Option<&str>) -> Self {
        let message = match name {
            Some(name) => format!("{} is read-only and cannot be changed", name),
            None => "Cannot change read-only property".to_string(),
        };
        Self { message }
    }
}

impl fmt::Display for ReadonlyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for ReadonlyError {}

/// Error for missing implementations. The default message is `NotImplemented`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotImplementedError {
    pub message: String,
}

impl NotImplementedError {
    /// Creates a not implemented error with an optional custom message.
    pub fn new(message: Option<&str>) -> Self {
        Self {
            message: message.unwrap_or("NotImplemented").to_string(),
        }
    }
}

impl fmt::Display for NotImplementedError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for NotImplementedError {}

/// Error for unsupported operations. The default message is `NotSupported`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotSupportedError {
    pub message: String,
}

impl NotSupportedError {
    /// Creates a not supported error with an optional custom message.
    pub fn new(message: Option<&str>) -> Self {
        Self {
            message: message.unwrap_or("NotSupported").to_string(),
        }
    }
}

impl fmt::Display for NotSupportedError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for NotSupportedError {}

/// Error that is expected, so it does not need special handling by callers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectedError {
    pub message: String,
}

impl ExpectedError {
    /// Creates an expected error.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for ExpectedError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for ExpectedError {}

/// Checks if the given value is a cancellation error.
pub fn is_cancellation_error(error: &ErrorObject) -> bool {
    error.downcast_ref::<CancellationError>().is_some()
}

/// Creates a cancellation error. Same as [`CancellationError::new`] wrapped in an [`ErrorObject`].
pub fn canceled() -> ErrorObject {
    error_object(CancellationError::new())
}

/// Creates an error for an illegal argument. The message is `Illegal argument: <name>` or
/// `Illegal argument` when no name is given.
pub fn illegal_argument(name: Option<&str>) -> SimpleError {
    let message = match name {
        Some(name) => format!("Illegal argument: {}", name),
        None => "Illegal argument".to_string(),
    };
    SimpleError::new("Error", message)
}

/// Creates an error for an illegal state. The message is `Illegal state: <name>` or `Illegal state`
/// when no name is given.
pub fn illegal_state(name: Option<&str>) -> SimpleError {
    let message = match name {
        Some(name) => format!("Illegal state: {}", name),
        None => "Illegal state".to_string(),
    };
    SimpleError::new("Error", message)
}

/// Returns the message of an error object. Falls back to `Error` when no message can be found.
pub fn get_error_message(error: &ErrorObject) -> String {
    if let Some(error) = error.downcast_ref::<CancellationError>() {
        return error.message.clone();
    }
    if let Some(error) = error.downcast_ref::<SimpleError>() {
        return error.message.clone();
    }
    if let Some(error) = error.downcast_ref::<CodeError>() {
        return error.message.clone();
    }
    if let Some(error) = error.downcast_ref::<ErrorNoTelemetry>() {
        return error.message.clone();
    }
    if let Some(error) = error.downcast_ref::<BugIndicatingError>() {
        return error.message.clone();
    }
    if let Some(error) = error.downcast_ref::<PendingMigrationError>() {
        return error.message.clone();
    }
    if let Some(error) = error.downcast_ref::<ReadonlyError>() {
        return error.message.clone();
    }
    if let Some(error) = error.downcast_ref::<NotImplementedError>() {
        return error.message.clone();
    }
    if let Some(error) = error.downcast_ref::<NotSupportedError>() {
        return error.message.clone();
    }
    if let Some(error) = error.downcast_ref::<ExpectedError>() {
        return error.message.clone();
    }
    if let Some(error) = error.downcast_ref::<std::io::Error>() {
        return error.to_string();
    }
    if let Some(message) = error.downcast_ref::<String>() {
        return message.clone();
    }
    if let Some(message) = error.downcast_ref::<&'static str>() {
        return (*message).to_string();
    }
    "Error".to_string()
}

/// Returns the string code of an error, if the error carries one.
pub fn get_error_code(error: &ErrorObject) -> Option<String> {
    error
        .downcast_ref::<CodeError>()
        .and_then(|error| error.code.clone())
}

/// Returns true when the error is a broken pipe error from a write call.
pub fn is_sig_pipe_error(error: &ErrorObject) -> bool {
    match error.downcast_ref::<std::io::Error>() {
        Some(error) => error.kind() == std::io::ErrorKind::BrokenPipe,
        None => false,
    }
}

/// Serializable form of an error. Mirrors `SerializedError` in TypeScript.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SerializedError {
    pub is_error: bool,
    pub name: String,
    pub message: String,
    pub stack: String,
    pub no_telemetry: bool,
    pub code: Option<String>,
    pub cause: Option<Box<SerializedError>>,
}

/// Converts an error object into its serializable form. The cause chain is not available because
/// Rust error objects do not expose a standard cause field.
pub fn transform_error_for_serialization(error: &ErrorObject) -> SerializedError {
    let name = if error.downcast_ref::<SimpleError>().is_some() {
        error
            .downcast_ref::<SimpleError>()
            .map(|error| error.name.clone())
            .unwrap_or_default()
    } else if error.downcast_ref::<CodeError>().is_some() {
        error
            .downcast_ref::<CodeError>()
            .map(|error| error.name.clone())
            .unwrap_or_default()
    } else if error.downcast_ref::<CancellationError>().is_some() {
        CANCELED_NAME.to_string()
    } else if error.downcast_ref::<ErrorNoTelemetry>().is_some() {
        "CodeExpectedError".to_string()
    } else if error.downcast_ref::<BugIndicatingError>().is_some() {
        "BugIndicatingError".to_string()
    } else if error.downcast_ref::<PendingMigrationError>().is_some() {
        "PendingMigrationError".to_string()
    } else {
        "Error".to_string()
    };

    SerializedError {
        is_error: true,
        name,
        message: get_error_message(error),
        stack: String::new(),
        no_telemetry: ErrorNoTelemetry::is_error_no_telemetry(error),
        code: get_error_code(error),
        cause: None,
    }
}

/// Rebuilds an error object from its serializable form.
pub fn transform_error_from_serialization(data: &SerializedError) -> ErrorObject {
    if data.no_telemetry {
        return error_object(ErrorNoTelemetry::new(Some(&data.message)));
    }

    if data.code.is_some() {
        return error_object(CodeError::new(
            data.name.clone(),
            data.message.clone(),
            data.code.clone(),
        ));
    }

    if data.name == CANCELED_NAME && data.message == CANCELED_NAME {
        return error_object(CancellationError::new());
    }

    error_object(SimpleError::new(data.name.clone(), data.message.clone()))
}

/// Listener called with errors that reach the error handler.
pub type ErrorListenerCallback = Arc<dyn Fn(ErrorObject) + Send + Sync>;

/// Function returned by [`ErrorHandler::add_listener`]. Call it to remove the listener.
pub type ErrorListenerUnbind = Box<dyn FnOnce() + Send>;

type UnexpectedErrorHandler = Arc<dyn Fn(ErrorObject) + Send + Sync>;

struct ErrorHandlerInner {
    unexpected_error_handler: Mutex<UnexpectedErrorHandler>,
    listeners: Mutex<Vec<ErrorListenerCallback>>,
}

/// Collects unexpected errors and forwards them to the registered listeners.
#[derive(Clone)]
pub struct ErrorHandler {
    inner: Arc<ErrorHandlerInner>,
}

impl Default for ErrorHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl ErrorHandler {
    /// Creates a handler. The default unexpected error handler writes the error to stderr.
    pub fn new() -> Self {
        let default_handler: UnexpectedErrorHandler = Arc::new(|error| {
            eprintln!("Unexpected error: {}", get_error_message(&error));
        });
        Self {
            inner: Arc::new(ErrorHandlerInner {
                unexpected_error_handler: Mutex::new(default_handler),
                listeners: Mutex::new(Vec::new()),
            }),
        }
    }

    /// Adds a listener. Returns a function that removes the listener when called.
    pub fn add_listener(&self, listener: ErrorListenerCallback) -> ErrorListenerUnbind {
        self.inner.listeners.lock().unwrap().push(listener.clone());
        let inner = self.inner.clone();
        Box::new(move || {
            inner
                .listeners
                .lock()
                .unwrap()
                .retain(|existing| !Arc::ptr_eq(existing, &listener));
        })
    }

    /// Replaces the handler that is called for every unexpected error.
    pub fn set_unexpected_error_handler(&self, new_handler: UnexpectedErrorHandler) {
        *self.inner.unexpected_error_handler.lock().unwrap() = new_handler;
    }

    /// Returns the current unexpected error handler.
    pub fn get_unexpected_error_handler(&self) -> UnexpectedErrorHandler {
        self.inner.unexpected_error_handler.lock().unwrap().clone()
    }

    /// Calls the unexpected error handler and notifies all listeners.
    pub fn on_unexpected_error(&self, error: ErrorObject) {
        let handler = self.get_unexpected_error_handler();
        handler(error.clone());
        let listeners = self.inner.listeners.lock().unwrap().clone();
        for listener in listeners {
            listener(error.clone());
        }
    }

    /// Calls the unexpected error handler but does not notify listeners. Use it for external errors.
    pub fn on_unexpected_external_error(&self, error: ErrorObject) {
        let handler = self.get_unexpected_error_handler();
        handler(error);
    }
}

static ERROR_HANDLER: OnceLock<ErrorHandler> = OnceLock::new();

/// Returns the global error handler.
pub fn error_handler() -> &'static ErrorHandler {
    ERROR_HANDLER.get_or_init(ErrorHandler::new)
}

/// Replaces the handler that is called for every unexpected error.
pub fn set_unexpected_error_handler(new_handler: UnexpectedErrorHandler) {
    error_handler().set_unexpected_error_handler(new_handler);
}

/// Reports an error that indicates a bug in the product.
pub fn on_bug_indicating_error(error: ErrorObject) {
    error_handler().on_unexpected_error(error);
}

/// Reports an unexpected error. Cancellation errors are ignored.
pub fn on_unexpected_error(error: ErrorObject) {
    if !is_cancellation_error(&error) {
        error_handler().on_unexpected_error(error);
    }
}

/// Reports an unexpected error from an external source. Cancellation errors are ignored and
/// listeners are not called.
pub fn on_unexpected_external_error(error: ErrorObject) {
    if !is_cancellation_error(&error) {
        error_handler().on_unexpected_external_error(error);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn cancellation_error_roundtrip() {
        let error = error_object(CancellationError::new());
        assert!(is_cancellation_error(&error));
        assert_eq!(get_error_message(&error), "Canceled");

        let serialized = transform_error_for_serialization(&error);
        assert!(serialized.is_error);
        assert_eq!(serialized.name, "Canceled");
        let restored = transform_error_from_serialization(&serialized);
        assert!(is_cancellation_error(&restored));
        assert_eq!(get_error_message(&restored), "Canceled");
    }

    #[test]
    fn serialized_error_keeps_code_and_no_telemetry() {
        let error = error_object(ErrorNoTelemetry::new(Some("expected")));
        let serialized = transform_error_for_serialization(&error);
        assert!(serialized.no_telemetry);
        let restored = transform_error_from_serialization(&serialized);
        assert!(ErrorNoTelemetry::is_error_no_telemetry(&restored));

        let coded = error_object(CodeError::new("FileSystemError", "not found", Some("ENOENT".to_string())));
        let serialized = transform_error_for_serialization(&coded);
        assert_eq!(serialized.code.as_deref(), Some("ENOENT"));
        assert_eq!(get_error_code(&coded).as_deref(), Some("ENOENT"));
        let restored = transform_error_from_serialization(&serialized);
        assert_eq!(get_error_code(&restored).as_deref(), Some("ENOENT"));
    }

    #[test]
    fn handler_notifies_listeners_unless_external() {
        let handler = ErrorHandler::new();
        handler.set_unexpected_error_handler(Arc::new(|_| {}));
        let count = Arc::new(AtomicUsize::new(0));
        let listener_count = count.clone();
        let unbind = handler.add_listener(Arc::new(move |_| {
            listener_count.fetch_add(1, Ordering::SeqCst);
        }));

        handler.on_unexpected_error(error_object(CancellationError::new()));
        handler.on_unexpected_external_error(error_object("boom"));
        assert_eq!(count.load(Ordering::SeqCst), 1);

        unbind();
        handler.on_unexpected_error(error_object("boom"));
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn error_messages_and_helpers() {
        assert_eq!(illegal_argument(Some("name")).message, "Illegal argument: name");
        assert_eq!(illegal_argument(None).message, "Illegal argument");
        assert_eq!(illegal_state(Some("name")).message, "Illegal state: name");
        assert_eq!(illegal_state(None).message, "Illegal state");
        assert_eq!(
            ReadonlyError::new(Some("value")).message,
            "value is read-only and cannot be changed"
        );
        assert_eq!(ReadonlyError::new(None).message, "Cannot change read-only property");
        assert_eq!(NotImplementedError::new(None).message, "NotImplemented");
        assert_eq!(NotSupportedError::new(None).message, "NotSupported");
        assert_eq!(BugIndicatingError::new(None).message, "An unexpected bug occurred.");
        assert_eq!(PendingMigrationError::new("pending").name(), "PendingMigrationError");
        assert_eq!(get_error_message(&error_object(42)), "Error");
        assert_eq!(get_error_message(&error_object("plain")), "plain");
    }
}

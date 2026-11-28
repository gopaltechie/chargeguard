//! The one error the webview sees: `{kind, message}`.

use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct AppError {
    /// Machine-readable: `invalid`, `io`, `not_found`.
    pub kind: &'static str,
    /// One sentence the UI can show as is.
    pub message: String,
}

impl AppError {
    pub fn invalid(message: impl Into<String>) -> Self {
        Self { kind: "invalid", message: message.into() }
    }
    pub fn io(message: impl Into<String>) -> Self {
        Self { kind: "io", message: message.into() }
    }
    pub fn not_found(message: impl Into<String>) -> Self {
        Self { kind: "not_found", message: message.into() }
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for AppError {}

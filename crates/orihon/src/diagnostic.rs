//! Structured diagnostics for the agent correction loop.

use serde::{Deserialize, Serialize};

/// A deterministic source validation failure.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Diagnostic {
    /// Source path as presented to the validator.
    pub path: String,
    /// One-based source line.
    pub line: usize,
    /// One-based source column.
    pub column: usize,
    /// Stable machine-readable rule identifier.
    pub rule: String,
    /// Concrete repair-oriented explanation.
    pub message: String,
}

impl Diagnostic {
    /// Constructs a diagnostic at a source coordinate.
    pub fn new(
        path: impl Into<String>,
        line: usize,
        column: usize,
        rule: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            path: path.into(),
            line,
            column,
            rule: rule.into(),
            message: message.into(),
        }
    }
}

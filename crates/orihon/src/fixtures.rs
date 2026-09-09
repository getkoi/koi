//! Shared Rust/browser conformance fixture format.

use std::fs;
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::artifact::ArtifactArchetype;

/// Index consumed by both validation implementations.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct FixtureIndex {
    /// Format discriminator.
    pub format: String,
    /// Ordered conformance cases.
    pub cases: Vec<FixtureCase>,
}

/// Expected acceptance and rule output for one MDX file.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct FixtureCase {
    /// Stable descriptive case name.
    pub name: String,
    /// Relative MDX path below the fixture root.
    pub file: String,
    /// Archetype contract applied by both validators.
    pub archetype: ArtifactArchetype,
    /// Whether both validators must accept the source.
    pub valid: bool,
    /// Expected diagnostic rules for invalid source.
    pub rules: Vec<String>,
}

/// A fixture case paired with exact source bytes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LoadedFixture {
    /// Case expectations.
    pub case: FixtureCase,
    /// UTF-8 MDX source.
    pub source: String,
}

/// Loads and validates `cases.json` from a fixture root.
///
/// # Errors
///
/// Returns [`FixtureError`] for missing, malformed, or unsafe fixture entries.
pub fn load_fixture_index(root: &Path) -> Result<FixtureIndex, FixtureError> {
    let index = fs::read_to_string(root.join("cases.json"))?;
    let index: FixtureIndex = serde_json::from_str(&index)?;
    if index.format != "orihon.fixtures/v1" {
        return Err(FixtureError::UnsupportedFormat(index.format));
    }
    for case in &index.cases {
        validate_relative_path(&case.file)?;
    }
    Ok(index)
}

/// Loads every indexed fixture and its exact source.
///
/// # Errors
///
/// Returns [`FixtureError`] when the index or any referenced source cannot be read.
pub fn load_fixture_corpus(root: &Path) -> Result<Vec<LoadedFixture>, FixtureError> {
    load_fixture_index(root)?
        .cases
        .into_iter()
        .map(|case| {
            let source = fs::read_to_string(root.join(&case.file))?;
            Ok(LoadedFixture { case, source })
        })
        .collect()
}

fn validate_relative_path(path: &str) -> Result<(), FixtureError> {
    let path = Path::new(path);
    let valid = !path.is_absolute()
        && path
            .components()
            .all(|component| matches!(component, Component::Normal(_)));
    valid
        .then_some(())
        .ok_or_else(|| FixtureError::UnsafePath(path.to_path_buf()))
}

/// Shared fixture loading failure.
#[derive(Debug, Error)]
pub enum FixtureError {
    /// A fixture file could not be read.
    #[error("fixture I/O failed: {0}")]
    Io(#[from] std::io::Error),
    /// The fixture index is malformed.
    #[error("fixture index JSON is invalid: {0}")]
    Json(#[from] serde_json::Error),
    /// The index uses an unsupported contract version.
    #[error("unsupported fixture format: {0}")]
    UnsupportedFormat(String),
    /// A fixture path could escape its root.
    #[error("fixture path must stay below the fixture root: {}", .0.display())]
    UnsafePath(std::path::PathBuf),
}

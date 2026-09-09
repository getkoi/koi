//! Machine-readable catalog contract generated from TypeScript.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// The generated catalog consumed by Rust preflight.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CatalogManifest {
    /// Format discriminator.
    pub format: String,
    /// Monotonic catalog version.
    pub version: u32,
    /// Closed component registry.
    pub components: Vec<ComponentContract>,
    /// Guided document shapes.
    pub archetypes: Vec<ArchetypeContract>,
}

impl CatalogManifest {
    /// Parses the catalog generated and embedded at compile time.
    ///
    /// # Errors
    ///
    /// Returns [`CatalogError`] if generated output does not match the Rust contract.
    pub fn from_embedded() -> Result<Self, CatalogError> {
        Ok(serde_json::from_str(include_str!(
            "../generated/catalog.json"
        ))?)
    }
}

/// One semantic reader component.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ComponentContract {
    /// PascalCase source element name.
    pub name: String,
    /// Author-facing reason to use the component.
    pub intent: String,
    /// Whether whole-element comments require a stable ID.
    pub commentable: bool,
    /// Literal prop grammar.
    pub props: Vec<PropContract>,
    /// Catalog components allowed as direct nested children.
    pub slots: Vec<String>,
    /// Required reader semantics and interaction behavior.
    pub accessibility: String,
    /// Concise generated author guidance.
    pub guidance: String,
    /// Misuses the authoring skill should avoid.
    pub anti_patterns: Vec<String>,
}

/// One component prop accepted by the closed profile.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct PropContract {
    /// Source prop name.
    pub name: String,
    /// Whether source must provide the prop.
    pub required: bool,
    /// Accepted literal shape.
    #[serde(flatten)]
    pub kind: PropKind,
}

/// Literal values accepted for a catalog prop.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum PropKind {
    /// A literal quoted string.
    String,
    /// A literal finite number.
    Number,
    /// A literal boolean.
    Boolean,
    /// One literal string from a closed set.
    Enum {
        /// Accepted values.
        values: Vec<String>,
    },
}

/// Required component structure for one guided artifact shape.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ArchetypeContract {
    /// CLI and metadata name.
    pub name: String,
    /// Components that must occur at least once.
    pub required_components: Vec<String>,
    /// Whether the header must state an explicit reader goal.
    pub reader_goal_required: bool,
}

/// A generated catalog cannot be read by the Rust contract.
#[derive(Debug, Error)]
pub enum CatalogError {
    /// Generated JSON has drifted from the Rust shape.
    #[error("generated catalog is invalid: {0}")]
    InvalidJson(#[from] serde_json::Error),
}

//! Stable artifact identity and bundle path contracts.

use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sha2::{Digest, Sha256};
use thiserror::Error;

/// Orihon's durable project-home directory.
pub const ORIHON_HOME: &str = ".koi/orihon";
/// Draft artifact workspace below a project root.
pub const DRAFTS_RELATIVE_PATH: &str = ".koi/orihon/artifacts/drafts";
/// Exact optional Git ignore rule for disposable drafts.
pub const DRAFT_IGNORE_RULE: &str = ".koi/orihon/artifacts/drafts/";

/// The immutable identifier of an Orihon artifact.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct ArtifactId(String);

impl ArtifactId {
    /// Parses an ID matching `[a-z][a-z0-9-]{1,62}`.
    ///
    /// # Errors
    ///
    /// Returns [`ArtifactIdError`] when the value is outside the stable v1 grammar.
    pub fn parse(value: impl Into<String>) -> Result<Self, ArtifactIdError> {
        let value = value.into();
        let bytes = value.as_bytes();
        let valid = (2..=63).contains(&bytes.len())
            && bytes[0].is_ascii_lowercase()
            && bytes[1..]
                .iter()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-');

        valid.then_some(Self(value)).ok_or(ArtifactIdError::Invalid)
    }

    /// Returns the identifier as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ArtifactId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Serialize for ArtifactId {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for ArtifactId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Self::parse(value).map_err(serde::de::Error::custom)
    }
}

/// Failure to parse an artifact ID.
#[derive(Debug, Error, Eq, PartialEq)]
pub enum ArtifactIdError {
    /// The text does not match the v1 identifier grammar.
    #[error("artifact id must match [a-z][a-z0-9-]{{1,62}}")]
    Invalid,
}

/// A guided Orihon document shape.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ArtifactArchetype {
    /// A recommendation with alternatives and trade-offs.
    Proposal,
    /// A focused investigation ending in a reader response.
    QuestionDeepDive,
    /// A staged implementation plan offered for review.
    PlanReview,
    /// A guided explanation of a proposed code change.
    PrWalkthrough,
    /// Evidence and conclusions from a bounded investigation.
    ResearchBrief,
    /// A catalog-constrained artifact with an explicit reader goal.
    Freeform,
}

/// The visual family recorded in artifact metadata.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ArtifactTheme {
    /// Built-in Dotto design language.
    Dotto,
}

impl<'de> Deserialize<'de> for ArtifactTheme {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        match value.as_str() {
            "dotto" => Ok(Self::Dotto),
            "koi" => Err(serde::de::Error::custom(
                "theme `koi` is no longer valid; set `theme` to `dotto`",
            )),
            other => Err(serde::de::Error::unknown_variant(other, &["dotto"])),
        }
    }
}

/// The stable `artifact.json` identity record.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ArtifactMetadata {
    /// Format discriminator. V1 writes `orihon.artifact/v1`.
    pub format: String,
    /// Immutable artifact identifier.
    pub id: ArtifactId,
    /// Human-readable artifact title.
    pub title: String,
    /// Guided document shape.
    pub archetype: ArtifactArchetype,
    /// Catalog contract version used by the source.
    pub catalog_version: u32,
    /// Creation time in UTC.
    pub created_at: DateTime<Utc>,
    /// Visual family.
    pub theme: ArtifactTheme,
}

/// Canonical paths inside one self-contained artifact bundle.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BundlePaths {
    /// Bundle directory.
    pub root: PathBuf,
    /// Stable identity record.
    pub metadata: PathBuf,
    /// Constrained MDX source.
    pub source: PathBuf,
    /// Append-only feedback event log.
    pub feedback: PathBuf,
    /// Bundle-local asset directory.
    pub assets: PathBuf,
}

impl BundlePaths {
    /// Derives all v1 paths from the bundle root.
    #[must_use]
    pub fn new(root: impl AsRef<Path>) -> Self {
        let root = root.as_ref().to_path_buf();
        Self {
            metadata: root.join("artifact.json"),
            source: root.join("artifact.mdx"),
            feedback: root.join("feedback.jsonl"),
            assets: root.join("assets"),
            root,
        }
    }
}

/// Result of idempotent project-home initialization.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InitOutcome {
    /// Whether this call created the draft workspace.
    pub created: bool,
}

/// Exact `.gitignore` update awaiting user confirmation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IgnorePreview {
    /// Repository ignore file.
    pub path: PathBuf,
    /// Bytes observed when the preview was produced.
    pub original: String,
    /// Complete bytes to write after confirmation.
    pub updated: String,
    /// Rule added by this change, or `None` when already present.
    pub added_line: Option<String>,
}

/// Creates Orihon's project-home draft workspace if absent.
///
/// # Errors
///
/// Returns [`ArtifactError`] when the directory cannot be created.
pub fn init_project(repo: &Path) -> Result<InitOutcome, ArtifactError> {
    let drafts = repo.join(DRAFTS_RELATIVE_PATH);
    let created = !drafts.exists();
    fs::create_dir_all(drafts)?;
    Ok(InitOutcome { created })
}

/// Creates a complete draft bundle without replacing existing content.
///
/// # Errors
///
/// Returns [`ArtifactError`] if the bundle exists or any file cannot be written.
pub fn create_artifact(
    repo: &Path,
    id: &ArtifactId,
    archetype: ArtifactArchetype,
    title: &str,
) -> Result<BundlePaths, ArtifactError> {
    let root = repo.join(DRAFTS_RELATIVE_PATH).join(id.as_str());
    fs::create_dir(&root).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            ArtifactError::AlreadyExists(root.clone())
        } else {
            ArtifactError::Io(error)
        }
    })?;
    let paths = BundlePaths::new(&root);
    let result = (|| {
        fs::create_dir(&paths.assets)?;
        fs::write(&paths.feedback, [])?;
        fs::write(&paths.source, artifact_template(id, archetype, title))?;
        let metadata = ArtifactMetadata {
            format: "orihon.artifact/v1".to_owned(),
            id: id.clone(),
            title: title.to_owned(),
            archetype,
            catalog_version: 1,
            created_at: Utc::now(),
            theme: ArtifactTheme::Dotto,
        };
        fs::write(&paths.metadata, serde_json::to_vec_pretty(&metadata)?)?;
        Ok::<(), ArtifactError>(())
    })();
    if let Err(error) = result {
        let _ = fs::remove_dir_all(&root);
        return Err(error);
    }
    Ok(paths)
}

/// Copies one source file into an artifact's `assets/` directory.
///
/// # Errors
///
/// Returns [`ArtifactError`] for directories, missing names, I/O failures, or collisions.
pub fn import_asset(bundle: &BundlePaths, source: &Path) -> Result<PathBuf, ArtifactError> {
    if !source.is_file() {
        return Err(ArtifactError::NotAFile(source.to_path_buf()));
    }
    let name = source
        .file_name()
        .ok_or_else(|| ArtifactError::NotAFile(source.to_path_buf()))?;
    let destination = bundle.assets.join(name);
    let mut input = fs::File::open(source)?;
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&destination)
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::AlreadyExists {
                ArtifactError::AlreadyExists(destination.clone())
            } else {
                ArtifactError::Io(error)
            }
        })?;
    let result = std::io::copy(&mut input, &mut output).and_then(|_| output.sync_all());
    if let Err(error) = result {
        drop(output);
        let _ = fs::remove_file(&destination);
        return Err(ArtifactError::Io(error));
    }
    Ok(destination)
}

/// Moves a complete bundle below a user-selected normal project directory.
///
/// # Errors
///
/// Returns [`ArtifactError`] if the source identity is unreadable, the destination
/// exists, or the move cannot complete.
pub fn promote_artifact(
    bundle: &BundlePaths,
    destination_parent: &Path,
) -> Result<PathBuf, ArtifactError> {
    let metadata: ArtifactMetadata = serde_json::from_slice(&fs::read(&bundle.metadata)?)?;
    fs::create_dir_all(destination_parent)?;
    let destination = destination_parent.join(metadata.id.as_str());
    if destination.exists() {
        return Err(ArtifactError::AlreadyExists(destination));
    }
    if let Err(error) = fs::rename(&bundle.root, &destination) {
        if error.kind() != std::io::ErrorKind::CrossesDevices {
            return Err(error.into());
        }
        move_across_filesystems(&bundle.root, &destination)?;
    }
    Ok(destination)
}

/// Produces the exact ignore-file update without writing it.
///
/// # Errors
///
/// Returns [`ArtifactError`] if an existing ignore file cannot be read.
pub fn preview_ignore(repo: &Path) -> Result<IgnorePreview, ArtifactError> {
    let path = repo.join(".gitignore");
    let original = match fs::read_to_string(&path) {
        Ok(content) => content,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error.into()),
    };
    let present = original
        .lines()
        .any(|line| line.trim() == DRAFT_IGNORE_RULE);
    let updated = if present {
        original.clone()
    } else {
        format!(
            "{}{}{}\n",
            original,
            if original.is_empty() || original.ends_with('\n') {
                ""
            } else {
                "\n"
            },
            DRAFT_IGNORE_RULE
        )
    };
    Ok(IgnorePreview {
        path,
        original,
        updated,
        added_line: (!present).then(|| DRAFT_IGNORE_RULE.to_owned()),
    })
}

/// Applies a previously reviewed ignore update if the file has not changed.
///
/// # Errors
///
/// Returns [`ArtifactError`] on concurrent modification or an atomic-write failure.
pub fn apply_ignore(preview: &IgnorePreview) -> Result<(), ArtifactError> {
    if preview.added_line.is_none() {
        return Ok(());
    }
    let current = match fs::read_to_string(&preview.path) {
        Ok(content) => content,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error.into()),
    };
    if current != preview.original {
        return Err(ArtifactError::ChangedSincePreview(preview.path.clone()));
    }
    write_atomic(&preview.path, preview.updated.as_bytes())
}

/// Resolves the draft bundle for an artifact ID.
#[must_use]
pub fn draft_bundle(repo: &Path, id: &ArtifactId) -> BundlePaths {
    BundlePaths::new(repo.join(DRAFTS_RELATIVE_PATH).join(id.as_str()))
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), ArtifactError> {
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| ArtifactError::NotAFile(path.to_path_buf()))?;
    let temporary = path.with_file_name(format!(".{file_name}.orihon.tmp"));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    let result = file.write_all(bytes).and_then(|()| file.sync_all());
    if let Err(error) = result {
        drop(file);
        let _ = fs::remove_file(&temporary);
        return Err(error.into());
    }
    fs::rename(&temporary, path)?;
    Ok(())
}

fn move_across_filesystems(source: &Path, destination: &Path) -> Result<(), ArtifactError> {
    let parent = destination
        .parent()
        .ok_or_else(|| ArtifactError::NotAFile(destination.to_path_buf()))?;
    let temporary = parent.join(format!(".orihon-promote-{}", uuid::Uuid::now_v7()));
    let result = copy_directory(source, &temporary)
        .and_then(|()| fs::rename(&temporary, destination).map_err(ArtifactError::from))
        .and_then(|()| fs::remove_dir_all(source).map_err(ArtifactError::from));
    if let Err(error) = result {
        let _ = fs::remove_dir_all(&temporary);
        return Err(error);
    }
    Ok(())
}

fn copy_directory(source: &Path, destination: &Path) -> Result<(), ArtifactError> {
    fs::create_dir(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let from = entry.path();
        let to = destination.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_directory(&from, &to)?;
        } else {
            let mut input = fs::File::open(&from)?;
            let mut output = OpenOptions::new().write(true).create_new(true).open(&to)?;
            std::io::copy(&mut input, &mut output)?;
            output.sync_all()?;
        }
    }
    Ok(())
}

fn artifact_template(id: &ArtifactId, archetype: ArtifactArchetype, title: &str) -> String {
    let kind = archetype.as_str();
    let title = escape_attribute(title);
    let header = if archetype == ArtifactArchetype::Freeform {
        format!(
            "<ArtifactHeader title=\"{title}\" kind=\"{kind}\" readerGoal=\"State what the reader should decide or understand.\" />"
        )
    } else {
        format!("<ArtifactHeader title=\"{title}\" kind=\"{kind}\" />")
    };
    let body = match archetype {
        ArtifactArchetype::Proposal => format!(
            "<Decision id=\"{id}-decision\" question=\"What should we choose?\" status=\"open\" layout=\"columns\">\n<Option id=\"{id}-recommended\" title=\"Recommended option\" recommended>\nExplain the observable benefit.\n<Tradeoff title=\"Why this wins\" kind=\"pro\">Name the cost you accept.</Tradeoff>\n</Option>\n<Option id=\"{id}-alternative\" title=\"Alternative\">\nName the cheaper or safer path.\n<Tradeoff title=\"Why not\" kind=\"con\">The constraint it fails.</Tradeoff>\n</Option>\n</Decision>\n\n{}",
            question_template(id, archetype)
        ),
        ArtifactArchetype::QuestionDeepDive => format!(
            "<Section id=\"{id}-analysis\" title=\"What the evidence establishes\">\nPut evidence and uncertainty beside each claim.\n<Tabs>\n<Tab id=\"{id}-config\" label=\"Config\">\n<Code language=\"text\" filename=\"config\" source=\"# bounded excerpt\" />\n</Tab>\n<Tab id=\"{id}-call\" label=\"Call site\">\n<Code language=\"text\" filename=\"call\" source=\"call()\" />\n</Tab>\n</Tabs>\n<Glossary>\n<Term id=\"{id}-term\" name=\"Term\">Define the word this section depends on.</Term>\n</Glossary>\n</Section>\n\n{}",
            question_template(id, archetype)
        ),
        ArtifactArchetype::PlanReview => format!(
            "<Timeline>\n  <Step id=\"{id}-step-1\" title=\"First verified change\" when=\"Phase 1\" owner=\"Implementer\">Describe the change and its gate.</Step>\n</Timeline>\n<OpenQuestion id=\"{id}-open\" owner=\"Reviewer\">What would make this plan fail?</OpenQuestion>\n\n{}",
            question_template(id, archetype)
        ),
        ArtifactArchetype::PrWalkthrough => format!(
            "<FileCard id=\"{id}-file\" path=\"src/changed.rs\" attention=\"attention\" stats=\"+8 −2\">\n<Diff before=\"bounded before excerpt\" after=\"bounded after excerpt\" language=\"text\" filename=\"src/changed.rs\" />\n</FileCard>\n\n{}",
            question_template(id, archetype)
        ),
        ArtifactArchetype::ResearchBrief => format!(
            "<Evidence source=\"Add a traceable source\">State the supported claim.</Evidence>\n<Stat label=\"Sources\" value=\"1\" hint=\"traceable\" />\n\n{}",
            question_template(id, archetype)
        ),
        ArtifactArchetype::Freeform => String::new(),
    };
    format!(
        "{header}\n\n<Summary>\nState the short answer before the supporting detail.\n</Summary>\n\n{body}\n"
    )
}

fn escape_attribute(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn question_template(id: &ArtifactId, archetype: ArtifactArchetype) -> String {
    match archetype {
        ArtifactArchetype::Proposal => format!(
            "<Question id=\"{id}-question\" prompt=\"Which option should we take?\" why=\"The answer commits the next revision.\">\n  <Choice id=\"{id}-take-recommended\" value=\"recommended\">Take the recommended option</Choice>\n  <Choice id=\"{id}-take-alternative\" value=\"alternative\">Keep the alternative on the table</Choice>\n  <FreeResponse id=\"{id}-response\" label=\"Required change if you disagree\" placeholder=\"Name one concrete edit\" />\n</Question>"
        ),
        ArtifactArchetype::QuestionDeepDive => format!(
            "<Question id=\"{id}-question\" prompt=\"Is the claim supported?\" why=\"The answer decides whether to keep digging.\">\n  <Choice id=\"{id}-supported\" value=\"supported\">Yes, the evidence is enough</Choice>\n  <Choice id=\"{id}-weak\" value=\"weak\">No, the evidence is still weak</Choice>\n  <FreeResponse id=\"{id}-response\" label=\"Missing evidence\" placeholder=\"Name the source that would settle it\" />\n</Question>"
        ),
        ArtifactArchetype::PlanReview => format!(
            "<Question id=\"{id}-question\" prompt=\"Can this plan proceed?\" why=\"The answer is a gate, not a comment.\">\n  <Choice id=\"{id}-proceed\" value=\"proceed\">Proceed as written</Choice>\n  <Choice id=\"{id}-revise\" value=\"revise\">Revise before the next step</Choice>\n  <FreeResponse id=\"{id}-response\" label=\"The failure that would stop the plan\" placeholder=\"Be specific\" />\n</Question>"
        ),
        ArtifactArchetype::PrWalkthrough => format!(
            "<Question id=\"{id}-question\" prompt=\"Is this change ready to merge?\" why=\"File attention is labelled; approval is a separate action.\">\n  <MultiChoice id=\"{id}-attention-ok\" value=\"attention\">The attention file is understood</MultiChoice>\n  <Approval id=\"{id}-approval\" label=\"Approve this change\" />\n  <FreeResponse id=\"{id}-response\" label=\"Required revision\" placeholder=\"Name the file and the fix\" />\n</Question>"
        ),
        ArtifactArchetype::ResearchBrief | ArtifactArchetype::Freeform => format!(
            "<Question id=\"{id}-question\" prompt=\"What should happen next?\" why=\"The answer directs the next revision.\">\n  <FreeResponse id=\"{id}-response\" label=\"Your answer\" placeholder=\"Be specific\" />\n</Question>"
        ),
    }
}

impl ArtifactArchetype {
    /// Returns the metadata and catalog spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Proposal => "proposal",
            Self::QuestionDeepDive => "question-deep-dive",
            Self::PlanReview => "plan-review",
            Self::PrWalkthrough => "pr-walkthrough",
            Self::ResearchBrief => "research-brief",
            Self::Freeform => "freeform",
        }
    }
}

/// Artifact lifecycle failure.
#[derive(Debug, Error)]
pub enum ArtifactError {
    /// A filesystem operation failed.
    #[error("artifact I/O failed: {0}")]
    Io(#[from] std::io::Error),
    /// Metadata could not be encoded or decoded.
    #[error("artifact metadata is invalid: {0}")]
    Metadata(#[from] serde_json::Error),
    /// A no-overwrite operation found existing content.
    #[error("path already exists and will not be overwritten: {}", .0.display())]
    AlreadyExists(PathBuf),
    /// An asset source or output target is not a normal file.
    #[error("expected a file path: {}", .0.display())]
    NotAFile(PathBuf),
    /// The reviewed ignore diff is stale.
    #[error("file changed after preview; review the diff again: {}", .0.display())]
    ChangedSincePreview(PathBuf),
}

/// A content-addressed revision of exact `artifact.mdx` bytes.
#[derive(Clone, Debug, Eq, Hash, PartialEq, Serialize)]
#[serde(transparent)]
pub struct SourceRevision(String);

impl SourceRevision {
    /// Hashes exact source bytes using SHA-256.
    #[must_use]
    pub fn from_bytes(source: &[u8]) -> Self {
        Self(format!("sha256:{}", hex::encode(Sha256::digest(source))))
    }

    /// Parses and validates a source revision.
    ///
    /// # Errors
    ///
    /// Returns [`SourceRevisionError`] unless the value is `sha256:` plus 64 hex digits.
    pub fn parse(value: impl Into<String>) -> Result<Self, SourceRevisionError> {
        let value = value.into();
        let digest = value.strip_prefix("sha256:");
        let valid = digest.is_some_and(|digest| {
            digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
        });
        valid
            .then_some(Self(value))
            .ok_or(SourceRevisionError::Invalid)
    }

    /// Returns the `sha256:<hex>` representation.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<'de> Deserialize<'de> for SourceRevision {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Self::parse(String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

/// Failure to parse a source revision.
#[derive(Debug, Error, Eq, PartialEq)]
pub enum SourceRevisionError {
    /// The value is not a complete SHA-256 revision.
    #[error("source revision must be `sha256:` followed by 64 hexadecimal digits")]
    Invalid,
}

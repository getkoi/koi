//! Optional publication. Network failures never alter engineering state.
pub mod agent;
mod api_token;
pub mod bridge;
pub mod commands;
pub mod credentials;
pub mod jira;
pub mod mcp;
pub mod oauth;
pub mod publish;
pub mod setup;

use crate::{
    board::{self, Board, Card},
    operations,
};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{File, OpenOptions},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub const ENDPOINT: &str = "https://mcp.atlassian.com/v2/mcp";
pub const PROTOCOL: &str = "2025-06-18";

#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub struct RemoteError {
    pub message: String,
    pub ambiguous: bool,
    pub resource_metadata: Option<String>,
}
impl RemoteError {
    pub fn new(message: impl Into<String>, ambiguous: bool) -> Self {
        Self {
            message: message.into(),
            ambiguous,
            resource_metadata: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    pub target: String,
    #[serde(default)]
    pub equivalent: Vec<String>,
    #[serde(default)]
    pub from: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub schema_version: u32,
    pub cloud_id: String,
    pub board_id: Value,
    pub project_key: String,
    pub parent_type: String,
    pub child_type: String,
    pub states: BTreeMap<String, Rule>,
    #[serde(default)]
    pub parent_states: Option<BTreeMap<String, Rule>>,
    pub efforts: Vec<String>,
    pub credential_id: String,
    pub reviewed: bool,
    #[serde(default)]
    pub required_fields: BTreeMap<String, serde_json::Map<String, Value>>,
    #[serde(default)]
    pub metadata_args: BTreeMap<String, Value>,
    #[serde(default)]
    pub effort_settings: BTreeMap<String, Value>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}
impl Profile {
    pub fn validate(&self) -> Result<()> {
        if self.schema_version != 1 || !self.reviewed {
            bail!("reviewed Jira profile required");
        }
        if self.cloud_id.is_empty()
            || self.credential_id.is_empty()
            || self.parent_type.trim().is_empty()
            || self.child_type.trim().is_empty()
            || self.board_id.is_null()
            || self.project_key.is_empty()
            || !self.project_key.bytes().all(|c| c.is_ascii_alphanumeric())
        {
            bail!("invalid Jira destination or issue types");
        }
        for rules in std::iter::once(&self.states).chain(self.parent_states.iter()) {
            for state in ["todo", "active", "done"] {
                let rule = rules.get(state).context("missing Jira state mapping")?;
                if rule.target.trim().is_empty() {
                    bail!("empty Jira target status");
                }
            }
        }
        Ok(())
    }
    pub fn for_effort(&self, id: &str) -> Result<Self> {
        let mut value = serde_json::to_value(self)?;
        if let Some(settings) = self.effort_settings.get(id) {
            let fields = settings
                .as_object()
                .context("effort settings must be an object")?;
            for key in fields.keys() {
                if ![
                    "parent_type",
                    "child_type",
                    "states",
                    "parent_states",
                    "required_fields",
                    "hierarchy_mode",
                ]
                .contains(&key.as_str())
                {
                    bail!("unsupported effort setting: {key}");
                }
            }
            value
                .as_object_mut()
                .context("profile object")?
                .extend(fields.clone());
        }
        let profile: Self = serde_json::from_value(value)?;
        profile.validate()?;
        Ok(profile)
    }
}
pub fn load_profile(home: &Path) -> Result<Profile> {
    let profile: Profile =
        serde_json::from_slice(&std::fs::read(home.join("adapters/jira.json"))?)?;
    profile.validate()?;
    Ok(profile)
}
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub fn hash(value: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(value.as_ref()))
}
pub fn card_scope(card: &Card) -> Result<String> {
    Ok(hash(serde_json::to_vec(
        &json!({"phase_id":card.phase_id,"title":card.title,"description":card.description,"depends_on":card.depends_on,"gated":card.gated}),
    )?))
}
pub fn proof_path(home: &Path, project: &str, card: &str) -> PathBuf {
    home.join(format!(
        "visibility/verified-{}.json",
        hash(format!("{project}:{card}"))
    ))
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Proof {
    pub commit: String,
    pub card: String,
    pub effort: String,
    pub scope: String,
}
pub fn proof_for(home: &Path, project: &str, card: &Card) -> Result<Option<Proof>> {
    let bytes = match std::fs::read(proof_path(home, project, &card.id)) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let proof: Proof = serde_json::from_slice(&bytes)?;
    Ok((proof.card == card.id && proof.scope == card_scope(card)?).then_some(proof))
}
pub fn record_proof(home: &Path, b: &Board, phase: &str, commit: &str) -> Result<()> {
    let effort = b.active()?;
    let card = effort
        .cards
        .iter()
        .find(|c| c.phase_id == phase)
        .context("unknown phase")?;
    if card.status != crate::domain::PhaseStatus::Done {
        bail!("completion claim must be committed on the board");
    }
    let proof = Proof {
        commit: commit.into(),
        card: card.id.clone(),
        effort: effort.id.clone(),
        scope: card_scope(card)?,
    };
    board::atomic_write(
        &proof_path(home, &b.project_id, &card.id),
        &serde_json::to_vec(&proof)?,
    )
}
pub fn standalone_verified(wf: &Path, repo: &Path, phase: &str, commit: &str) -> Result<()> {
    let b = board::read(&board::path(wf))?;
    let card = b
        .active()?
        .cards
        .iter()
        .find(|c| c.phase_id == phase)
        .context("unknown phase")?;
    let head = operations::git(repo, &["rev-parse", "HEAD"])?;
    if head.trim() != commit {
        bail!("verification receipt must name the current commit");
    }
    let home = crate::project_home_of(wf);
    let relative_home = home
        .strip_prefix(repo)?
        .to_string_lossy()
        .replace('\\', "/");
    let relative = board::path(wf).strip_prefix(repo)?.to_owned();
    let committed: Board = serde_json::from_str(&operations::git(
        repo,
        &["show", &format!("{commit}:{}", relative.display())],
    )?)?;
    committed.validate()?;
    let changes = operations::git(
        repo,
        &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
    )?;
    let mut entries = changes.split('\0').filter(|s| !s.is_empty());
    while let Some(entry) = entries.next() {
        let path = entry.get(3..).context("invalid Git status")?;
        let runtime = path == format!("{relative_home}/.board.lock")
            || path.starts_with(&format!("{relative_home}/visibility/"))
            || Path::new(path) == wf.strip_prefix(repo)?.join("BACKLOG.md")
            || Path::new(path) == wf.strip_prefix(repo)?.join(crate::proposal::FILE)
            || (Path::new(path) == relative
                && crate::proposal::review_metadata_only(&committed, &b)?);
        if !runtime {
            bail!("verification receipt requires clean committed work: {path}");
        }
        if entry.starts_with('R') || entry.starts_with('C') {
            entries.next();
        }
    }
    let committed_card = committed
        .active()?
        .cards
        .iter()
        .find(|c| c.id == card.id)
        .context("completion identity is not committed")?;
    if committed.project_id != b.project_id || card_scope(committed_card)? != card_scope(card)? {
        bail!("completion scope must be committed before recording verification");
    }
    record_proof(&home, &committed, phase, commit)
}
pub fn publication_lock(home: &Path) -> Result<File> {
    let dir = home.join("visibility");
    std::fs::create_dir_all(&dir)?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("publisher.lock"))?;
    file.try_lock()
        .context("another Jira publisher is active")?;
    Ok(file)
}

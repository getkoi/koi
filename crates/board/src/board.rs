//! Mandatory local execution contract (framework ADR-0012).
//!
//! The JSON board is authoritative. BACKLOG.md is a replaceable rendering;
//! legacy Markdown is read only by explicit migration.

use crate::domain::{BuildStrategy, ModelTier, Phase, PhaseStatus};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};

pub const VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Board {
    pub schema_version: u32,
    pub revision: u64,
    pub project_id: String,
    pub active_effort: Option<String>,
    pub efforts: Vec<Effort>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Effort {
    pub id: String,
    pub title: String,
    pub next_action: String,
    #[serde(default)]
    pub carry_forward: String,
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub deliverable: Option<String>,
    pub cards: Vec<Card>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_proposal: Option<crate::proposal::PendingProposal>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Card {
    pub id: String,
    pub phase_id: String,
    pub title: String,
    pub description: String,
    pub status: PhaseStatus,
    #[serde(default)]
    pub gated: bool,
    #[serde(default)]
    pub depends_on: Vec<String>,
    #[serde(default)]
    pub blocked: Option<String>,
    #[serde(default)]
    pub plan: Option<String>,
    #[serde(default)]
    pub outcome: Option<String>,
    #[serde(default)]
    pub legacy_strategy: Option<BuildStrategy>,
    #[serde(default)]
    pub legacy_tier: Option<ModelTier>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl Card {
    pub fn phase(&self) -> Phase {
        Phase {
            id: self.phase_id.clone(),
            title: self.title.clone(),
            status: self.status,
            gated: self.gated,
            strategy: self.legacy_strategy.unwrap_or_default(),
            tier: self.legacy_tier.unwrap_or_default(),
        }
    }

    /// Execution failures do not implicitly block a card.
    pub fn state(&self) -> &'static str {
        if self.blocked.is_some() {
            "blocked"
        } else {
            match self.status {
                PhaseStatus::Todo => "todo",
                PhaseStatus::Done => "done",
                _ => "active",
            }
        }
    }
}

impl Board {
    pub fn active(&self) -> Result<&Effort> {
        let id = self
            .active_effort
            .as_deref()
            .context("board has no active effort — use /junji begin")?;
        self.efforts
            .iter()
            .find(|e| e.id == id && !e.archived)
            .context("active effort is missing or archived")
    }

    pub fn active_mut(&mut self) -> Result<&mut Effort> {
        let id = self
            .active_effort
            .as_deref()
            .context("board has no active effort")?;
        self.efforts
            .iter_mut()
            .find(|e| e.id == id && !e.archived)
            .context("active effort is missing or archived")
    }

    pub fn validate(&self) -> Result<()> {
        if self.schema_version != VERSION {
            bail!(
                "unsupported board schema {}; expected {VERSION}",
                self.schema_version
            );
        }
        if self.project_id.trim().is_empty() {
            bail!("board project_id is empty");
        }
        let mut efforts = BTreeSet::new();
        let mut cards = BTreeSet::new();
        for effort in &self.efforts {
            if effort.id.trim().is_empty() || !efforts.insert(&effort.id) {
                bail!("empty or duplicate effort ID");
            }
            if let Some(pending) = &effort.pending_proposal {
                if effort.archived
                    || pending.id.trim().is_empty()
                    || pending.digest.len() != 64
                    || !pending.digest.bytes().all(|c| c.is_ascii_hexdigit())
                    || pending.board_revision > self.revision
                {
                    bail!("invalid pending backlog review metadata");
                }
            }
            let mut phases = BTreeSet::new();
            if let Some(retired) = effort.extra.get("retired_cards") {
                #[derive(Deserialize)]
                struct Retirement {
                    card: Card,
                    reason: String,
                }
                let retired: Vec<Retirement> = serde_json::from_value(retired.clone())?;
                for item in retired {
                    if item.card.id.trim().is_empty()
                        || item.card.status != PhaseStatus::Todo
                        || item.reason.trim().is_empty()
                        || !valid_phase_id(&item.card.phase_id)
                        || !cards.insert(item.card.id.clone())
                        || !phases.insert(item.card.phase_id.clone())
                    {
                        bail!("invalid or reused retired card identity");
                    }
                }
            }
            for card in &effort.cards {
                if card.id.trim().is_empty() || !cards.insert(card.id.clone()) {
                    bail!("empty or duplicate card ID");
                }
                if !valid_phase_id(&card.phase_id) || !phases.insert(card.phase_id.clone()) {
                    bail!("invalid or duplicate phase ID {}", card.phase_id);
                }
                if card.title.trim().is_empty() || card.title.contains(['\n', '\r']) {
                    bail!("{} needs a single-line title", card.phase_id);
                }
                if card.blocked.as_ref().is_some_and(|s| s.trim().is_empty()) {
                    bail!("{} has an empty blocking reason", card.phase_id);
                }
                if card.status == PhaseStatus::Done && card.blocked.is_some() {
                    bail!("{} cannot be both done and blocked", card.phase_id);
                }
                if let Some(plan) = &card.plan {
                    validate_artifact_path(plan)?;
                }
            }
            let active_phases: BTreeSet<_> = effort
                .cards
                .iter()
                .map(|card| card.phase_id.as_str())
                .collect();
            for card in &effort.cards {
                for dep in &card.depends_on {
                    if dep == &card.phase_id || !active_phases.contains(dep.as_str()) {
                        bail!("{} has invalid dependency {dep}", card.phase_id);
                    }
                }
                let mut visiting = BTreeSet::new();
                check_cycle(effort, &card.phase_id, &mut visiting)?;
            }
            if effort
                .cards
                .iter()
                .filter(|c| c.status.is_inflight())
                .count()
                > 1
            {
                bail!("multiple in-flight cards in effort {}", effort.id);
            }
        }
        if self.active_effort.is_some() {
            self.active()?;
        }
        Ok(())
    }
}

fn check_cycle(effort: &Effort, id: &str, visiting: &mut BTreeSet<String>) -> Result<()> {
    if !visiting.insert(id.to_owned()) {
        bail!("cyclic dependency at {id}");
    }
    if let Some(card) = effort.cards.iter().find(|c| c.phase_id == id) {
        for dep in &card.depends_on {
            check_cycle(effort, dep, visiting)?;
        }
    }
    visiting.remove(id);
    Ok(())
}

fn valid_phase_id(id: &str) -> bool {
    id.strip_prefix('P')
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
}

fn validate_artifact_path(path: &str) -> Result<()> {
    if Path::new(path).is_absolute()
        || Path::new(path)
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        bail!("phase plan paths must be repo-relative: {path}");
    }
    Ok(())
}

pub fn path(working_folder: &Path) -> PathBuf {
    crate::project_home_of(working_folder).join("board.json")
}

pub fn read(path: &Path) -> Result<Board> {
    let data = std::fs::read(path).with_context(|| {
        format!(
            "reading {} — legacy efforts require explicit `yokai migrate`",
            path.display()
        )
    })?;
    let board: Board = serde_json::from_slice(&data)
        .with_context(|| format!("malformed board {}", path.display()))?;
    board.validate()?;
    Ok(board)
}

/// Locks the inode shared with standalone tooling; releasing the handle releases the lock.
pub fn lock(home: &Path) -> Result<File> {
    std::fs::create_dir_all(home)?;
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(home.join(".board.lock"))?;
    file.lock()?;
    Ok(file)
}

pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().context("file has no parent")?;
    std::fs::create_dir_all(parent)?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // Versioned metadata and receipts contain no credentials and must remain
        // readable across the host/container UID boundary after atomic replacement.
        tmp.as_file()
            .set_permissions(std::fs::Permissions::from_mode(0o644))?;
    }
    tmp.as_file().sync_all()?;
    tmp.persist(path).map_err(|e| e.error)?;
    File::open(parent)?.sync_all()?;
    Ok(())
}

/// Compare-and-swap a board revision. Rendering failure never rolls back committed JSON.
pub fn update<F>(working_folder: &Path, expected: u64, mutate: F) -> Result<Board>
where
    F: FnOnce(&mut Board) -> Result<()>,
{
    let p = path(working_folder);
    let _lock = lock(p.parent().context("board has no parent")?)?;
    let mut board = read(&p)?;
    if board.revision != expected {
        bail!(
            "stale board revision: expected {expected}, found {}",
            board.revision
        );
    }
    mutate(&mut board)?;
    save_revision(working_folder, &mut board)?;
    Ok(board)
}

/// Caller holds .board.lock. Persist one validated revision and refresh its summary.
pub(crate) fn save_revision(working_folder: &Path, board: &mut Board) -> Result<()> {
    if let Some(effort) = board
        .efforts
        .iter_mut()
        .find(|e| Some(&e.id) == board.active_effort.as_ref())
    {
        if effort.pending_proposal.is_some() {
            effort.next_action = crate::proposal::REVIEW_ACTION.into();
        }
    }
    board.revision = board
        .revision
        .checked_add(1)
        .context("board revision overflow")?;
    board.validate()?;
    atomic_write(&path(working_folder), &serde_json::to_vec_pretty(&board)?)?;
    if let Err(e) = if board.active_effort.is_some() {
        render(board, working_folder)
    } else {
        Ok(())
    } {
        eprintln!("board saved; generated BACKLOG.md is stale: {e}");
    }
    Ok(())
}

pub fn phases(working_folder: &Path) -> Result<Vec<Phase>> {
    Ok(read(&path(working_folder))?
        .active()?
        .cards
        .iter()
        .map(Card::phase)
        .collect())
}

#[derive(Debug, thiserror::Error)]
pub enum PendingExecution {
    #[error("backlog proposal {0} awaits acceptance or discard; review it with show-proposal")]
    Review(String),
    #[error("board has no accepted cards; use /junji refine and accept the proposed backlog")]
    Unaccepted,
}

pub fn ensure_stage_allowed(effort: &Effort, id: &str, status: PhaseStatus) -> Result<()> {
    if effort.pending_proposal.is_some()
        && status != PhaseStatus::Todo
        && effort
            .cards
            .iter()
            .any(|c| c.phase_id == id && c.status == PhaseStatus::Todo)
    {
        return Err(PendingExecution::Review(
            effort
                .pending_proposal
                .as_ref()
                .context("pending review")?
                .id
                .clone(),
        )
        .into());
    }
    Ok(())
}

/// Respect order, review boundaries, resume stages, blocks and completed dependencies.
pub fn next(working_folder: &Path) -> Result<Option<Phase>> {
    let board = read(&path(working_folder))?;
    let effort = board.active()?;
    if !effort.cards.iter().any(|c| c.status.is_inflight()) {
        if let Some(pending) = &effort.pending_proposal {
            return Err(PendingExecution::Review(pending.id.clone()).into());
        }
    }
    if effort.cards.is_empty() {
        return Err(PendingExecution::Unaccepted.into());
    }
    let mut candidates = effort
        .cards
        .iter()
        .filter(|c| c.status.is_inflight())
        .chain(
            effort
                .cards
                .iter()
                .filter(|c| c.status == PhaseStatus::Todo),
        );
    if let Some(card) = candidates.next() {
        if let Some(reason) = &card.blocked {
            bail!("{} is blocked: {reason}", card.phase_id);
        }
        if let Some(dep) = card.depends_on.iter().find(|dep| {
            !effort
                .cards
                .iter()
                .any(|c| &c.phase_id == *dep && c.status == PhaseStatus::Done)
        }) {
            bail!("{} waits for dependency {dep}", card.phase_id);
        }
        return Ok(Some(card.phase()));
    }
    Ok(None)
}

pub fn set_status(working_folder: &Path, id: &str, status: PhaseStatus) -> Result<bool> {
    let board = read(&path(working_folder))?;
    if !board.active()?.cards.iter().any(|c| c.phase_id == id) {
        return Ok(false);
    }
    update(working_folder, board.revision, |b| {
        ensure_stage_allowed(b.active()?, id, status)?;
        let card = b
            .active_mut()?
            .cards
            .iter_mut()
            .find(|c| c.phase_id == id)
            .context("missing card")?;
        card.status = status;
        if status == PhaseStatus::Done {
            card.blocked = None;
        }
        Ok(())
    })?;
    Ok(true)
}

pub fn summary(board: &Board) -> Result<String> {
    let effort = board.active()?;
    let mut text = format!("# Backlog — {}\n\n<!-- Generated from board.json; edit through board tooling. -->\n\n**Next action:** `{}`\n\n## Carry-forward decisions\n\n{}\n\n## Tasks\n\n", effort.title, effort.next_action, effort.carry_forward);
    if let Some(pending) = &effort.pending_proposal {
        text.push_str(&format!("**Backlog review pending:** `{}`. An in-flight phase may finish; no new phase starts until acceptance or discard.\n\n", pending.id));
    }
    if effort.cards.is_empty() {
        text.push_str(
            "No accepted cards. Review and accept the backlog proposal before execution.\n\n",
        );
    }
    for card in &effort.cards {
        text.push_str("### ");
        if card.gated {
            text.push_str("[gated] ");
        }
        if let Some(s) = card.legacy_strategy {
            text.push_str(s.tag());
            text.push(' ');
        }
        if let Some(t) = card.legacy_tier {
            text.push_str(t.tag());
            text.push(' ');
        }
        text.push_str(&format!(
            "{} {} - {}\n{}\n\n",
            card.status.tag(),
            card.phase_id,
            card.title,
            card.description
        ));
    }
    Ok(text)
}

pub fn render(board: &Board, working_folder: &Path) -> Result<()> {
    atomic_write(
        &working_folder.join("BACKLOG.md"),
        summary(board)?.as_bytes(),
    )
}

/// Explicit legacy import, retaining complete original bytes and unknown Markdown.
pub fn migrate(working_folder: &Path) -> Result<bool> {
    let source = working_folder.join("BACKLOG.md");
    let p = path(working_folder);
    let _lock = lock(p.parent().context("board has no parent")?)?;
    if p.exists() {
        read(&p)?;
        let summary_text = match std::fs::read_to_string(&source) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e).context("reading existing summary during migration"),
        };
        if !summary_text.is_empty() && !summary_text.contains("<!-- Generated from board.json;") {
            bail!(
                "board and legacy backlog both exist; reconcile explicitly (neither overwritten)"
            );
        }
        return Ok(false);
    }
    let bytes = std::fs::read(&source).context("no legacy BACKLOG.md to migrate")?;
    let text = std::str::from_utf8(&bytes).context("legacy backlog is not UTF-8")?;
    let mut board = from_markdown(text)?;
    let nonce = tempfile::NamedTempFile::new_in(p.parent().context("board parent")?)?;
    board.project_id = format!(
        "project-{:x}",
        Sha256::digest(
            format!(
                "{}:{:?}:{}",
                nonce.path().display(),
                std::time::SystemTime::now(),
                std::process::id()
            )
            .as_bytes()
        )
    );
    let backup = working_folder.join("BACKLOG.md.legacy");
    if backup.exists() {
        if std::fs::read(&backup)? != bytes {
            bail!("BACKLOG.md.legacy differs; refusing to overwrite recoverable original");
        }
    } else {
        atomic_write(&backup, &bytes)?;
    }
    atomic_write(&p, &serde_json::to_vec_pretty(&board)?)?;
    render(&board, working_folder)?;
    Ok(true)
}

pub fn from_markdown(text: &str) -> Result<Board> {
    let digest = format!("{:x}", Sha256::digest(text.as_bytes()));
    let id = format!("effort-{}", &digest[..16]);
    let phases = crate::legacy::parse_str(text);
    let mut cards = Vec::new();
    for (index, phase) in phases.iter().enumerate() {
        let lines: Vec<_> = text.lines().collect();
        let start = lines
            .iter()
            .position(|l| {
                crate::legacy::parse_str(l)
                    .first()
                    .is_some_and(|p| p.id == phase.id)
            })
            .context("missing phase heading")?;
        let end = lines[start + 1..]
            .iter()
            .position(|l| l.trim_start().starts_with('#'))
            .map_or(lines.len(), |n| start + 1 + n);
        let description = lines[start + 1..end].join("\n").trim().to_owned();
        let mut depends_on = Vec::new();
        for line in description
            .lines()
            .filter(|l| l.trim_start().starts_with("depends_on:"))
        {
            for token in line.split(|c: char| !c.is_ascii_alphanumeric()) {
                if valid_phase_id(token) {
                    depends_on.push(token.to_owned());
                }
            }
        }
        let heading = lines[start];
        cards.push(Card {
            id: format!("{id}-{}", phase.id),
            phase_id: phase.id.clone(),
            title: phase.title.clone(),
            description,
            status: phase.status,
            gated: phase.gated,
            depends_on,
            blocked: None,
            plan: None,
            outcome: None,
            legacy_strategy: heading
                .contains(phase.strategy.tag())
                .then_some(phase.strategy),
            legacy_tier: heading.contains(phase.tier.tag()).then_some(phase.tier),
            extra: BTreeMap::from([("legacy_order".into(), Value::from(index))]),
        });
    }
    let next_action = text
        .lines()
        .find_map(|l| l.strip_prefix("**Next action:**"))
        .map(|s| s.trim().trim_matches('`').to_owned())
        .unwrap_or_else(|| "/junji next".into());
    let carry_forward = text
        .split_once("## Carry-forward")
        .map(|(_, s)| {
            s.split_once('\n')
                .map_or("", |(_, body)| body)
                .split("\n## ")
                .next()
                .unwrap_or("")
                .trim()
                .to_owned()
        })
        .unwrap_or_default();
    let mut extra = BTreeMap::new();
    extra.insert("legacy_markdown".into(), Value::String(text.to_owned()));
    let title = text
        .lines()
        .find_map(|l| l.strip_prefix("# "))
        .unwrap_or("Imported effort")
        .to_owned();
    let board = Board {
        schema_version: VERSION,
        revision: 0,
        project_id: format!("project-{}", &digest[..16]),
        active_effort: Some(id.clone()),
        efforts: vec![Effort {
            id,
            title,
            next_action,
            carry_forward,
            archived: false,
            deliverable: None,
            cards,
            pending_proposal: None,
            extra,
        }],
        extra: BTreeMap::new(),
    };
    board.validate()?;
    Ok(board)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn board_is_authoritative_and_revision_checks_preserve_unknown_fields() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("BACKLOG.md"),
            "### [todo] P0 - Work\nDescription\n",
        )
        .unwrap();
        migrate(dir.path()).unwrap();
        let b = read(&path(dir.path())).unwrap();
        update(dir.path(), b.revision, |b| {
            b.extra.insert("custom".into(), Value::from(7));
            Ok(())
        })
        .unwrap();
        assert!(update(dir.path(), b.revision, |_| Ok(())).is_err());
        std::fs::write(dir.path().join("BACKLOG.md"), "### [done] P0 - Fake\n").unwrap();
        assert_eq!(next(dir.path()).unwrap().unwrap().status, PhaseStatus::Todo);
        set_status(dir.path(), "P0", PhaseStatus::Building).unwrap();
        assert_eq!(read(&path(dir.path())).unwrap().extra["custom"], 7);
    }

    #[test]
    fn migration_retains_original_and_rejects_conflicting_sources() {
        let dir = tempfile::tempdir().unwrap();
        let original =
            "# Custom\nExtra notes\n### [swarm] [high] [sealing] P7 - Work\nUser scope\n";
        std::fs::write(dir.path().join("BACKLOG.md"), original).unwrap();
        migrate(dir.path()).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.path().join("BACKLOG.md.legacy")).unwrap(),
            original
        );
        assert_eq!(
            next(dir.path()).unwrap().unwrap().status,
            PhaseStatus::Sealing
        );
        std::fs::write(dir.path().join("BACKLOG.md"), original).unwrap();
        assert!(migrate(dir.path()).is_err());
    }

    #[test]
    fn malformed_missing_and_cyclic_boards_fail_closed() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("BACKLOG.md"), "### [todo] P0 - Legacy").unwrap();
        assert!(next(dir.path()).is_err());
        assert!(from_markdown(
            "### [todo] P0 - A\ndepends_on: P1\n### [todo] P1 - B\ndepends_on: P0"
        )
        .is_err());
        atomic_write(&path(dir.path()), b"{}").unwrap();
        assert!(next(dir.path()).is_err());
    }
}

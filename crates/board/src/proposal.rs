//! Backlog proposals have no executable identities until explicitly accepted.
use crate::{
    board::{self, Board, Card},
    domain::PhaseStatus,
    operations::new_id,
};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

pub const FILE: &str = "BACKLOG.proposed.json";
pub const REVIEW_ACTION: &str = "/junji refine";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingProposal {
    pub id: String,
    pub digest: String,
    pub board_revision: u64,
    pub previous_next_action: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    /// Complete proposed card order, including unchanged accepted cards.
    pub cards: Vec<Entry>,
    #[serde(default)]
    pub retire: Vec<Retirement>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Entry {
    Existing(Existing),
    New(NewCard),
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Existing {
    pub existing: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depends_on: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gated: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub correction: Option<Correction>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Correction {
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewCard {
    pub label: String,
    pub title: String,
    pub description: String,
    #[serde(default)]
    pub depends_on: Vec<String>,
    #[serde(default)]
    pub gated: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Retirement {
    pub phase_id: String,
    pub reason: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Saved {
    pub schema_version: u32,
    pub id: String,
    pub project_id: String,
    pub effort_id: String,
    pub board_revision: u64,
    pub proposal: Input,
}
impl Entry {
    fn key(&self) -> &str {
        match self {
            Self::Existing(c) => &c.existing,
            Self::New(c) => &c.label,
        }
    }
}
pub fn path(wf: &Path) -> PathBuf {
    wf.join(FILE)
}
fn digest(saved: &Saved) -> Result<String> {
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(saved)?)))
}
fn check_revision(b: &Board, expected: u64) -> Result<()> {
    if b.revision != expected {
        bail!("stale board revision: expected {expected}, found {}; refresh and review the proposal again", b.revision);
    }
    Ok(())
}
fn check_cycle(
    key: &str,
    dependencies: &BTreeMap<String, Vec<String>>,
    stack: &mut BTreeSet<String>,
) -> Result<()> {
    if !stack.insert(key.into()) {
        bail!("proposal dependency cycle at {key}");
    }
    for dep in dependencies
        .get(key)
        .context("unknown proposal reference")?
    {
        check_cycle(dep, dependencies, stack)?;
    }
    stack.remove(key);
    Ok(())
}
impl Input {
    pub fn validate(&self, b: &Board) -> Result<()> {
        let effort = b.active()?;
        if self.cards.is_empty() {
            bail!("a backlog proposal needs at least one card");
        }
        let accepted: BTreeMap<_, _> = effort
            .cards
            .iter()
            .map(|c| (c.phase_id.as_str(), c))
            .collect();
        let mut keys = BTreeSet::new();
        let mut kept = BTreeSet::new();
        let mut dependencies = BTreeMap::new();
        for entry in &self.cards {
            if !keys.insert(entry.key()) {
                bail!("duplicate proposal reference {}", entry.key());
            }
            let deps = match entry {
                Entry::Existing(item) => {
                    let old = accepted
                        .get(item.existing.as_str())
                        .context("proposal references an unknown accepted phase")?;
                    kept.insert(item.existing.as_str());
                    if old.status != PhaseStatus::Todo
                        && (item.correction.is_some()
                            || item
                                .depends_on
                                .as_ref()
                                .is_some_and(|d| d != &old.depends_on)
                            || item.gated.is_some_and(|g| g != old.gated))
                    {
                        bail!(
                            "started/completed phase {} must remain unchanged",
                            old.phase_id
                        );
                    }
                    if let Some(correction) = &item.correction {
                        if correction.reason.trim().is_empty() {
                            bail!("wording corrections require a reason; scope changes require retirement and replacement");
                        }
                        if correction
                            .title
                            .as_ref()
                            .is_some_and(|t| t.trim().is_empty() || t.contains(['\n', '\r']))
                        {
                            bail!("correction title must be a nonempty single line");
                        }
                    }
                    item.depends_on
                        .clone()
                        .unwrap_or_else(|| old.depends_on.clone())
                }
                Entry::New(item) => {
                    if item.label.is_empty()
                        || item.label.starts_with('P')
                            && item.label[1..].bytes().all(|b| b.is_ascii_digit())
                        || !item
                            .label
                            .bytes()
                            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
                    {
                        bail!(
                            "new cards need temporary labels, not permanent P<digits> identities"
                        );
                    }
                    if item.title.trim().is_empty() || item.title.contains(['\n', '\r']) {
                        bail!("proposal card needs a single-line title");
                    }
                    item.depends_on.clone()
                }
            };
            dependencies.insert(entry.key().to_owned(), deps);
        }
        let mut retired = BTreeSet::new();
        for removal in &self.retire {
            let card = accepted
                .get(removal.phase_id.as_str())
                .context("cannot retire an unknown phase")?;
            if card.status != PhaseStatus::Todo || removal.reason.trim().is_empty() {
                bail!("only unstarted cards may be retired, with an explicit reason");
            }
            if kept.contains(removal.phase_id.as_str())
                || !retired.insert(removal.phase_id.as_str())
            {
                bail!("each retired card must be listed once and omitted from the proposed order");
            }
        }
        if accepted
            .keys()
            .any(|id| !kept.contains(id) && !retired.contains(id))
        {
            bail!("every accepted card must be kept or explicitly retired with a reason");
        }
        let historical: Vec<_> = effort
            .cards
            .iter()
            .filter(|c| c.status != PhaseStatus::Todo)
            .map(|c| c.phase_id.as_str())
            .collect();
        let proposed: Vec<_> = self
            .cards
            .iter()
            .filter_map(|entry| match entry {
                Entry::Existing(item)
                    if accepted[item.existing.as_str()].status != PhaseStatus::Todo =>
                {
                    Some(item.existing.as_str())
                }
                _ => None,
            })
            .collect();
        if historical != proposed {
            bail!("started/completed cards must retain their historical order");
        }
        for (key, deps) in &dependencies {
            if deps
                .iter()
                .any(|dep| dep == key || !keys.contains(dep.as_str()))
            {
                bail!("{key} has an unknown, retired or self dependency");
            }
            check_cycle(key, &dependencies, &mut BTreeSet::new())?;
        }
        Ok(())
    }
}

pub fn propose(wf: &Path, revision: u64, input: Input) -> Result<(Board, Saved)> {
    let _lock = board::lock(&crate::project_home_of(wf))?;
    let mut b = board::read(&board::path(wf))?;
    check_revision(&b, revision)?;
    input.validate(&b)?;
    let next_revision = b
        .revision
        .checked_add(1)
        .context("board revision overflow")?;
    let effort = b.active()?;
    let previous_next_action = effort.pending_proposal.as_ref().map_or_else(
        || effort.next_action.clone(),
        |p| p.previous_next_action.clone(),
    );
    let saved = Saved {
        schema_version: 1,
        id: new_id("proposal"),
        project_id: b.project_id.clone(),
        effort_id: effort.id.clone(),
        board_revision: next_revision,
        proposal: input,
    };
    let pending = PendingProposal {
        id: saved.id.clone(),
        digest: digest(&saved)?,
        board_revision: next_revision,
        previous_next_action,
    };
    b.active_mut()?.pending_proposal = Some(pending);
    // Publish the review artifact first. A failed board write leaves an unlinked draft,
    // never executable work; the board marker and digest remain the authority.
    board::atomic_write(&path(wf), &serde_json::to_vec_pretty(&saved)?)?;
    board::save_revision(wf, &mut b)?;
    Ok((b, saved))
}
fn load(wf: &Path, b: &Board) -> Result<Saved> {
    let pending = b
        .active()?
        .pending_proposal
        .as_ref()
        .context("no backlog proposal awaits acceptance")?;
    let saved: Saved = serde_json::from_slice(
        &std::fs::read(path(wf))
            .context("pending proposal is missing or unreadable; refresh it or discard review")?,
    )?;
    if saved.schema_version != 1
        || saved.id != pending.id
        || saved.project_id != b.project_id
        || saved.effort_id != b.active()?.id
        || saved.board_revision != pending.board_revision
        || digest(&saved)? != pending.digest
    {
        bail!("proposal content changed; propose it again before review/acceptance");
    }
    Ok(saved)
}
pub fn show(wf: &Path) -> Result<String> {
    let b = board::read(&board::path(wf))?;
    let saved = load(wf, &b)?;
    render(&b, &saved)
}
pub fn render(b: &Board, saved: &Saved) -> Result<String> {
    let mut output = format!("# Proposed backlog — {}\n\nProposal: {}\nReviewed board revision: {}\nCurrent board revision: {}\n\nDraft only: acceptance is required before these changes execute or publish.\n\n", b.active()?.title, saved.id, saved.board_revision, b.revision);
    if b.revision != saved.board_revision {
        output.push_str("STALE: refresh and review this proposal again before acceptance.\n\n");
    }
    for (i, entry) in saved.proposal.cards.iter().enumerate() {
        match entry {
            Entry::New(card) => output.push_str(&format!(
                "{}. NEW [{}] {}{}\n{}\nDependencies: {}\n\n",
                i + 1,
                card.label,
                card.title,
                if card.gated { " [human-gated]" } else { "" },
                card.description,
                card.depends_on.join(", ")
            )),
            Entry::Existing(item) => {
                let card = b
                    .active()?
                    .cards
                    .iter()
                    .find(|c| c.phase_id == item.existing)
                    .context("proposal references missing accepted card; refresh it")?;
                let title = item
                    .correction
                    .as_ref()
                    .and_then(|c| c.title.as_deref())
                    .unwrap_or(&card.title);
                let description = item
                    .correction
                    .as_ref()
                    .and_then(|c| c.description.as_deref())
                    .unwrap_or(&card.description);
                let deps = item.depends_on.as_ref().unwrap_or(&card.depends_on);
                output.push_str(&format!(
                    "{}. KEEP {} — {}{} ({})\n{}\nDependencies: {}\n",
                    i + 1,
                    card.phase_id,
                    title,
                    if item.gated.unwrap_or(card.gated) {
                        " [human-gated]"
                    } else {
                        ""
                    },
                    card.status.tag(),
                    description,
                    deps.join(", ")
                ));
                if let Some(correction) = &item.correction {
                    output.push_str(&format!("Wording correction: {}\n", correction.reason));
                }
                output.push('\n');
            }
        }
    }
    for retired in &saved.proposal.retire {
        output.push_str(&format!(
            "RETIRE {}: {}\n",
            retired.phase_id, retired.reason
        ));
    }
    Ok(output)
}
fn next_number(b: &Board) -> Result<u64> {
    let effort = b.active()?;
    let retired = effort
        .extra
        .get("retired_cards")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|r| r["card"]["phase_id"].as_str());
    let mut next = 0;
    for phase in effort
        .cards
        .iter()
        .map(|c| c.phase_id.as_str())
        .chain(retired)
    {
        let number = phase
            .strip_prefix('P')
            .context("invalid phase identity")?
            .parse::<u64>()
            .context("phase identity exceeds supported numbering range")?;
        next = next.max(number.checked_add(1).context("phase numbering overflow")?);
    }
    Ok(next)
}
pub fn accept(wf: &Path, revision: u64, proposal_id: &str) -> Result<Board> {
    let _lock = board::lock(&crate::project_home_of(wf))?;
    let mut b = board::read(&board::path(wf))?;
    check_revision(&b, revision)?;
    let saved = load(wf, &b)?;
    if saved.id != proposal_id {
        bail!("proposal ID changed; review the current proposal");
    }
    if saved.board_revision != b.revision {
        bail!(
            "board changed during review; refresh and review the proposal again before acceptance"
        );
    }
    if b.active()?.cards.iter().any(|c| c.status.is_inflight()) {
        bail!("let the in-flight phase finish before accepting a replacement backlog; then refresh and review");
    }
    saved.proposal.validate(&b)?;
    let mut next = next_number(&b)?;
    let mut identities = BTreeMap::new();
    for entry in &saved.proposal.cards {
        let phase = match entry {
            Entry::Existing(c) => c.existing.clone(),
            Entry::New(_) => {
                let phase = format!("P{next}");
                next = next.checked_add(1).context("phase numbering overflow")?;
                phase
            }
        };
        identities.insert(entry.key().to_owned(), phase);
    }
    let effort = b.active_mut()?;
    let mut old: BTreeMap<_, _> = effort
        .cards
        .drain(..)
        .map(|c| (c.phase_id.clone(), c))
        .collect();
    for entry in &saved.proposal.cards {
        let (mut card, deps) = match entry {
            Entry::Existing(item) => {
                let mut card = old
                    .remove(&item.existing)
                    .context("accepted card disappeared")?;
                if let Some(correction) = &item.correction {
                    if let Some(title) = &correction.title {
                        card.title.clone_from(title);
                    }
                    if let Some(description) = &correction.description {
                        card.description.clone_from(description);
                    }
                }
                if let Some(gated) = item.gated {
                    card.gated = gated;
                }
                let deps = item
                    .depends_on
                    .clone()
                    .unwrap_or_else(|| card.depends_on.clone());
                (card, deps)
            }
            Entry::New(item) => {
                let phase = identities
                    .get(&item.label)
                    .context("missing allocated identity")?;
                (
                    Card {
                        id: format!("{}-{phase}", effort.id),
                        phase_id: phase.clone(),
                        title: item.title.clone(),
                        description: item.description.clone(),
                        status: PhaseStatus::Todo,
                        gated: item.gated,
                        depends_on: vec![],
                        blocked: None,
                        plan: None,
                        outcome: None,
                        legacy_strategy: None,
                        legacy_tier: None,
                        extra: BTreeMap::new(),
                    },
                    item.depends_on.clone(),
                )
            }
        };
        card.depends_on = deps
            .iter()
            .map(|dep| {
                identities
                    .get(dep)
                    .cloned()
                    .context("unknown proposal dependency")
            })
            .collect::<Result<_>>()?;
        effort.cards.push(card);
    }
    for retirement in &saved.proposal.retire {
        let card = old
            .remove(&retirement.phase_id)
            .context("missing retired card")?;
        effort
            .extra
            .entry("retired_cards".into())
            .or_insert_with(|| serde_json::json!([]))
            .as_array_mut()
            .context("invalid retired history")?
            .push(serde_json::json!({"card":card,"reason":retirement.reason}));
    }
    effort.pending_proposal = None;
    effort.next_action = "/junji next".into();
    board::save_revision(wf, &mut b)?;
    cleanup(wf);
    Ok(b)
}
pub fn discard(wf: &Path, revision: u64, proposal_id: &str) -> Result<Board> {
    let _lock = board::lock(&crate::project_home_of(wf))?;
    let mut b = board::read(&board::path(wf))?;
    check_revision(&b, revision)?;
    let effort = b.active_mut()?;
    let pending = effort
        .pending_proposal
        .as_ref()
        .context("no proposal awaits review")?;
    if pending.id != proposal_id {
        bail!("proposal ID changed; inspect the current proposal before discarding");
    }
    effort.next_action.clone_from(&pending.previous_next_action);
    effort.pending_proposal = None;
    board::save_revision(wf, &mut b)?;
    cleanup(wf);
    Ok(b)
}
fn cleanup(wf: &Path) {
    if let Err(error) = std::fs::remove_file(path(wf)) {
        if error.kind() != std::io::ErrorKind::NotFound {
            eprintln!("review resolved; unlinked proposal file could not be removed: {error}");
        }
    }
}

/// A concurrent review may change only review metadata, never committed execution facts.
pub fn review_metadata_only(committed: &Board, current: &Board) -> Result<bool> {
    if !committed
        .efforts
        .iter()
        .chain(&current.efforts)
        .any(|e| e.pending_proposal.is_some())
    {
        return Ok(false);
    }
    fn normalized(source: &Board) -> Board {
        let mut b = source.clone();
        b.revision = 0;
        for effort in &mut b.efforts {
            if let Some(pending) = effort.pending_proposal.take() {
                effort.next_action = pending.previous_next_action;
            }
        }
        b
    }
    Ok(serde_json::to_value(normalized(committed))? == serde_json::to_value(normalized(current))?)
}

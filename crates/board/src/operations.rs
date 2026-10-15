//! Validated operations shared by the CLI and the driver.
use crate::{
    board::{self, Board, Card, Effort},
    domain::PhaseStatus,
};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path, process::Command};

pub fn new_id(prefix: &str) -> String {
    format!("{prefix}-{:032x}", rand::random::<u128>())
}

pub fn init(wf: &Path, title: &str) -> Result<Board> {
    if title.trim().is_empty() || title.contains(['\n', '\r']) {
        bail!("effort needs a single-line title");
    }
    let path = board::path(wf);
    let _lock = board::lock(path.parent().context("board parent")?)?;
    let mut b = match std::fs::read(&path) {
        Ok(_) => board::read(&path)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Board {
            schema_version: board::VERSION,
            revision: 0,
            project_id: new_id("project"),
            active_effort: None,
            efforts: vec![],
            extra: BTreeMap::new(),
        },
        Err(e) => return Err(e.into()),
    };
    if b.active_effort.is_some() {
        bail!("active effort already exists; use show/apply");
    }
    let id = new_id("effort");
    b.active_effort = Some(id.clone());
    b.efforts.push(Effort {
        id,
        title: title.into(),
        next_action: "/junji plan".into(),
        carry_forward: String::new(),
        archived: false,
        deliverable: None,
        cards: vec![],
        pending_proposal: None,
        extra: BTreeMap::new(),
    });
    b.revision = b
        .revision
        .checked_add(1)
        .context("board revision overflow")?;
    b.validate()?;
    board::atomic_write(&path, &serde_json::to_vec_pretty(&b)?)?;
    if let Err(e) = board::render(&b, wf) {
        eprintln!("board saved; summary is stale: {e}");
    }
    Ok(b)
}

/// Partial object updates preserve all fields absent from the patch.
pub fn apply(b: &mut Board, patch: &Value) -> Result<()> {
    let patch = patch.as_object().context("patch must be an object")?;
    for key in patch.keys() {
        if !["effort", "cards", "remove", "order"].contains(&key.as_str()) {
            bail!("unsupported board patch: {key}");
        }
    }
    let e = b.active_mut()?;
    if e.pending_proposal.is_some() && (patch.contains_key("remove") || patch.contains_key("order"))
    {
        bail!("backlog review is pending; revise the proposal instead of reshaping accepted cards");
    }
    if let Some(fields) = patch.get("effort") {
        for (key, value) in fields
            .as_object()
            .context("effort patch must be an object")?
        {
            let target = match key.as_str() {
                "title" => &mut e.title,
                "next_action" => &mut e.next_action,
                "carry_forward" => &mut e.carry_forward,
                _ => bail!("unsupported effort patch: {key}"),
            };
            *target = value
                .as_str()
                .context("effort fields must be strings")?
                .into();
        }
    }
    if let Some(cards) = patch.get("cards") {
        for incoming in cards.as_array().context("cards must be an array")? {
            let fields = incoming
                .as_object()
                .context("card patch must be an object")?;
            let phase = fields
                .get("phase_id")
                .and_then(Value::as_str)
                .context("card patch requires phase_id")?;
            if e.pending_proposal.is_some() {
                if fields.keys().any(|key| {
                    !["phase_id", "status", "plan", "outcome", "blocked"].contains(&key.as_str())
                }) || !e.cards.iter().any(|c| c.phase_id == phase)
                {
                    bail!("backlog review is pending; revise the proposal instead of editing accepted scope");
                }
                if let Some(state) = fields.get("status") {
                    board::ensure_stage_allowed(e, phase, serde_json::from_value(state.clone())?)?;
                }
            }
            if let Some(index) = e.cards.iter().position(|c| c.phase_id == phase) {
                if fields
                    .get("id")
                    .is_some_and(|v| v.as_str() != Some(&e.cards[index].id))
                {
                    bail!("card identity is immutable");
                }
                let mut merged = serde_json::to_value(&e.cards[index])?;
                merged
                    .as_object_mut()
                    .context("card object")?
                    .extend(fields.clone());
                e.cards[index] = serde_json::from_value(merged)?;
            } else {
                let mut value = json!({"id":format!("{}-{phase}", e.id),"phase_id":phase,"status":"todo","description":""});
                value
                    .as_object_mut()
                    .context("card object")?
                    .extend(fields.clone());
                e.cards.push(serde_json::from_value::<Card>(value)?);
            }
        }
    }
    if let Some(removals) = patch.get("remove") {
        for removal in removals.as_array().context("remove must be an array")? {
            let phase = removal["phase_id"]
                .as_str()
                .context("removal requires phase_id")?;
            let reason = removal["reason"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .context("removal requires a reason")?;
            let index = e
                .cards
                .iter()
                .position(|c| c.phase_id == phase && c.status == PhaseStatus::Todo)
                .context("only unstarted cards may be removed")?;
            let card = e.cards.remove(index);
            e.extra
                .entry("retired_cards".into())
                .or_insert_with(|| json!([]))
                .as_array_mut()
                .context("invalid retired history")?
                .push(json!({"card":card,"reason":reason}));
        }
    }
    if let Some(order) = patch.get("order") {
        let order: Vec<String> = serde_json::from_value(order.clone())?;
        let mut cards: BTreeMap<_, _> =
            e.cards.drain(..).map(|c| (c.phase_id.clone(), c)).collect();
        if order.len() != cards.len() {
            bail!("order must contain every phase exactly once");
        }
        for phase in order {
            e.cards.push(
                cards
                    .remove(&phase)
                    .context("duplicate or unknown phase in order")?,
            );
        }
    }
    b.validate()
}

pub fn status(wf: &Path, revision: u64, phase: &str, state: PhaseStatus) -> Result<Board> {
    board::update(wf, revision, |b| {
        board::ensure_stage_allowed(b.active()?, phase, state)?;
        let card = b
            .active_mut()?
            .cards
            .iter_mut()
            .find(|c| c.phase_id == phase)
            .context("unknown phase")?;
        card.status = state;
        if state == PhaseStatus::Done {
            card.blocked = None;
        }
        Ok(())
    })
}

pub fn git(repo: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git").args(args).current_dir(repo).output()?;
    if !out.status.success() {
        bail!(
            "git {} failed: {}",
            args.first().copied().unwrap_or(""),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    Ok(String::from_utf8(out.stdout)?)
}

pub fn consolidate(wf: &Path, repo: &Path, revision: u64, deliverable: &str) -> Result<Board> {
    let path = Path::new(deliverable);
    if path.is_absolute()
        || path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
        || !repo.join(path).is_file()
    {
        bail!("consolidated deliverable must exist at a repo-relative path");
    }
    let commit = git(repo, &["rev-parse", "HEAD"])?.trim().to_owned();
    board::update(wf, revision, |b| {
        let e = b.active_mut()?;
        if e.pending_proposal.is_some() {
            bail!("accept or discard the backlog proposal before consolidation");
        }
        if e.cards.is_empty() {
            bail!("cannot consolidate an effort with no accepted cards");
        }
        if e.cards.iter().any(|c| c.status != PhaseStatus::Done) {
            bail!("cannot consolidate unfinished cards");
        }
        for card in &mut e.cards {
            if let Some(plan) = card.plan.take() {
                git(repo, &["cat-file", "-e", &format!("{commit}:{plan}")])?;
                if card.outcome.as_ref().is_none_or(|s| s.trim().is_empty()) {
                    let text = std::fs::read_to_string(repo.join(&plan))?;
                    if let Some((_, body)) = text.split_once("## Outcome\n") {
                        card.outcome =
                            Some(body.split("\n## ").next().unwrap_or("").trim().to_owned());
                    }
                }
                card.extra
                    .insert("archived_plan".into(), json!({"path":plan,"commit":commit}));
            }
            if card.outcome.as_ref().is_none_or(|s| s.trim().is_empty()) {
                bail!("record an outcome before consolidating {}", card.phase_id);
            }
        }
        e.archived = true;
        e.deliverable = Some(deliverable.into());
        e.next_action.clear();
        b.active_effort = None;
        Ok(())
    })
}

/// Public apply edits execution bookkeeping; decomposition requires reviewed proposals.
pub fn apply_progress(b: &mut Board, patch: &Value) -> Result<()> {
    let fields = patch.as_object().context("patch must be an object")?;
    if fields
        .keys()
        .any(|key| !["effort", "cards"].contains(&key.as_str()))
    {
        bail!("backlog shape changes require propose and accept-proposal");
    }
    if let Some(cards) = fields.get("cards") {
        for card in cards.as_array().context("cards must be an array")? {
            let fields = card.as_object().context("card patch must be an object")?;
            let phase = fields
                .get("phase_id")
                .and_then(Value::as_str)
                .context("card patch needs phase_id")?;
            if !b.active()?.cards.iter().any(|c| c.phase_id == phase)
                || fields.keys().any(|key| {
                    !["phase_id", "status", "plan", "outcome", "blocked"].contains(&key.as_str())
                })
            {
                bail!("creating cards or changing accepted scope requires propose and accept-proposal; send only stage/outcome/plan/blocking fields to apply");
            }
        }
    }
    apply(b, patch)
}

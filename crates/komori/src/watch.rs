//! Watch loop: poll unresolved threads, at most one turn per step, then a group
//! host check and one ff-push with a reply on each pending thread.

use crate::approval::{Approver, Decision, StdinApprover, Stop};
use crate::checkout::{origin_remote, parse_origin_url, preflight, Halted, Remote};
use crate::cli::{Cli, ThemeArg};
use crate::dispatch::{
    assemble_prompt, eligible_for_dispatch, extract_reply, require_adapter, turn_request,
    Eligibility, Inherit, PromptVars,
};
use crate::host::{self, Gh, HostSink, PublishSpec, Verify};
use crate::inbox::{
    classify, parse_review_threads, ClassifiedThread, CommentVersion, ReviewThread, ThreadState,
};
use crate::persist::{self, ThreadRecord, WatchFile};
use anyhow::{anyhow, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use tokio::sync::mpsc::{unbounded_channel, Sender, UnboundedReceiver, UnboundedSender};
use tori::{AgentConnector, PermissionMode, ProgressEvent};

const DEFAULT_POLL: u64 = 60;
const PR_QUERY: &str = "query($owner:String!,$name:String!,$number:Int!){repository(owner:$owner,name:$name){pullRequest(number:$number){number headRefName isDraft url}}}";
const THREADS_QUERY: &str = "query($owner:String!,$name:String!,$number:Int!){repository(owner:$owner,name:$name){pullRequest(number:$number){reviewThreads(first:100){nodes{id isResolved path line comments(first:100){nodes{id updatedAt body author{login __typename}}}}}}}}";

fn halted(reason: impl Into<String>) -> anyhow::Error {
    anyhow!(Halted {
        reason: reason.into(),
    })
}

/// Flags, then `{invoking}/komori.yml`, then defaults.
#[derive(Debug, Clone)]
pub struct Overlay {
    pub pr: u32,
    pub poll: u64,
    pub check: Option<String>,
    pub allow_bot: Vec<String>,
    pub max_cost: Option<f64>,
    pub max_attempts: Option<u32>,
    pub headless: bool,
    pub guarded: bool,
    pub permission: Option<PermissionMode>,
    /// Launch-only cockpit palette. Never read from `komori.yml`.
    pub theme: ThemeArg,
}

#[derive(Debug, Default, Deserialize)]
struct KomoriYml {
    poll: Option<u64>,
    check: Option<String>,
    allow_bot: Option<Vec<String>>,
    max_cost: Option<f64>,
    max_attempts: Option<u32>,
}

/// GraphQL PR identity used for checkout and the turn prompt.
#[derive(Debug, Clone)]
pub struct PullRequestInfo {
    pub number: u32,
    pub head_ref_name: String,
    pub is_draft: bool,
    pub url: String,
}

/// Inputs for one [`step_once`].
pub struct StepInput<'a> {
    pub work: &'a Path,
    pub remote: &'a Remote,
    pub pr: u32,
    pub url: &'a str,
    pub branch: &'a str,
    pub gh: &'a Gh,
    pub watch_path: &'a Path,
    pub allow_bot: &'a [String],
    pub inherit: &'a Inherit,
    pub permission: Option<PermissionMode>,
    pub check: Option<&'a [String]>,
    pub max_cost: Option<f64>,
    pub max_attempts: Option<u32>,
    pub guarded: bool,
    pub approver: Option<&'a dyn Approver>,
}

/// Result of one poll + at most one thread. Not an exit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepOutcome {
    Quiet {
        parked: usize,
    },
    Progressed,
    /// Cockpit `[q]` confirmed during `run_turn`. Leaves `working` on disk.
    Quit,
}

/// Commands from the cockpit into the Watch. Escape hatches, not pacing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Control {
    /// Cancel in-flight `run_turn`; persist `parked` (`aborted`).
    Abort,
    /// Every `parked` record → `unseen` (keep seen version). Wake Quiet sleep.
    RetryParked,
    /// Skip the Quiet sleep only.
    PollNow,
    /// Leave the Watch (process exit 0). Mid-turn leaves `working`.
    Quit,
}

/// Header status line (WORKING / QUIET · N parked).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeaderStatus {
    Working,
    Quiet { parked: usize },
}

/// One inbox row. `subject` is cockpit-only; headless lines stay id / path / state.
/// `reason` is the persisted park/halt cause, shown mute after subject in the TUI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboxRow {
    pub id: String,
    pub path: Option<String>,
    pub state: ThreadState,
    pub subject: String,
    pub reason: Option<String>,
}

/// Komori-owned supervisor events. Not yokai's enum.
#[derive(Debug, Clone)]
pub enum SupervisorEvent {
    Header {
        agent: String,
        model: Option<String>,
        cost_usd: f64,
        pr: u32,
        status: HeaderStatus,
    },
    Inbox(Vec<InboxRow>),
    Watching,
    Poll {
        seconds: u64,
    },
    HostVerify,
    HostCheck,
    HostPublish,
    HostFfPush,
    HostOid {
        detail: String,
    },
    HostReply,
    HostLog(String),
    Progress(ProgressEvent),
    Parked {
        id: String,
        reason: String,
    },
    Replied {
        id: String,
    },
    Halted(String),
    Awaiting(Stop),
    /// Cockpit side-band: `run_turn` is in flight. Headless `format_event` is `None`.
    TurnLive(bool),
}

/// Overlay: flag if present, else yaml, else default. Missing yaml is fine.
pub fn overlay(cli: &Cli, invoking: &Path) -> Result<Overlay> {
    if let Some((a, b)) = cli.pr_conflict() {
        return Err(halted(format!("PR number conflict: {a} vs --pr {b}")));
    }
    let pr = cli
        .pr_number()
        .ok_or_else(|| halted("PR number required"))?;

    let yaml_path = invoking.join("komori.yml");
    let yaml = if yaml_path.is_file() {
        let raw = fs::read_to_string(&yaml_path)
            .map_err(|e| halted(format!("unreadable YAML at {}: {e}", yaml_path.display())))?;
        serde_yaml::from_str::<KomoriYml>(&raw)
            .map_err(|e| halted(format!("unreadable YAML at {}: {e}", yaml_path.display())))?
    } else {
        KomoriYml::default()
    };

    let allow_bot = if cli.allow_bot.is_empty() {
        yaml.allow_bot.unwrap_or_default()
    } else {
        cli.allow_bot.clone()
    };

    Ok(Overlay {
        pr,
        poll: cli.poll.or(yaml.poll).unwrap_or(DEFAULT_POLL),
        check: cli.check.clone().or(yaml.check),
        allow_bot,
        max_cost: cli.max_cost.or(yaml.max_cost),
        max_attempts: cli.max_attempts.or(yaml.max_attempts),
        headless: cli.headless,
        guarded: cli.guarded,
        permission: cli.permission.map(Into::into),
        theme: cli.theme.unwrap_or(ThemeArg::Terminal),
    })
}

/// `--check` / yaml string → `bash -lc`. Else `{work}/.koi/sensors/*.sh` as one `bash -c`.
pub fn resolve_check(check: Option<&str>, work: &Path) -> Result<Option<Vec<String>>> {
    if let Some(cmd) = check {
        return Ok(Some(vec!["bash".into(), "-lc".into(), cmd.to_string()]));
    }
    let scripts = discover_sensors(&work.join(".koi").join("sensors"))?;
    if scripts.is_empty() {
        return Ok(None);
    }
    let mut body = String::from("set -e\n");
    for path in &scripts {
        body.push_str("bash ");
        body.push_str(&shell_single_quote(&path.to_string_lossy()));
        body.push('\n');
    }
    Ok(Some(vec!["bash".into(), "-c".into(), body]))
}

/// Filename-sort `*.sh`. Skip dotfiles and non-files. Missing dir ⇒ empty.
fn discover_sensors(sensors_dir: &Path) -> Result<Vec<PathBuf>> {
    if !sensors_dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut scripts = Vec::new();
    for entry in fs::read_dir(sensors_dir)? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !name.ends_with(".sh") || name.starts_with('.') {
            continue;
        }
        scripts.push(path);
    }
    scripts.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
    Ok(scripts)
}

fn shell_single_quote(s: &str) -> String {
    let mut out = String::from("'");
    for (i, part) in s.split('\'').enumerate() {
        if i > 0 {
            out.push_str("'\\''");
        }
        out.push_str(part);
    }
    out.push('\'');
    out
}

/// Halted on non-zero `gh auth status`.
pub fn gh_auth_status(gh: &Gh, host: &str) -> Result<()> {
    let mut cmd = Command::new(&gh.program);
    cmd.arg("auth").arg("status");
    if host != "github.com" {
        cmd.arg("--hostname").arg(host);
    }
    let out = cmd
        .output()
        .map_err(|e| halted(format!("gh failed: {e}")))?;
    if !out.status.success() {
        return Err(halted(format!(
            "gh auth status failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(())
}

/// GraphQL `pullRequest { number headRefName isDraft url }`. Missing PR ⇒ Halted.
pub fn fetch_pull_request(gh: &Gh, remote: &Remote, pr: u32) -> Result<PullRequestInfo> {
    let value = host::gh_graphql(
        gh,
        &remote.host,
        PR_QUERY,
        json!({
            "owner": remote.owner,
            "name": remote.repo,
            "number": pr,
        }),
    )?;
    let Some(pr_val) = value
        .pointer("/data/repository/pullRequest")
        .filter(|v| !v.is_null())
    else {
        return Err(halted("missing pull request"));
    };
    let head_ref_name = pr_val
        .get("headRefName")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| halted("missing pull request"))?;
    let url = pr_val
        .get("url")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let is_draft = pr_val
        .get("isDraft")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let number = pr_val
        .get("number")
        .and_then(Value::as_u64)
        .map(|n| n as u32)
        .unwrap_or(pr);
    Ok(PullRequestInfo {
        number,
        head_ref_name: head_ref_name.to_string(),
        is_draft,
        url,
    })
}

fn fetch_review_threads(gh: &Gh, remote: &Remote, pr: u32) -> Result<Vec<ReviewThread>> {
    let value = host::gh_graphql(
        gh,
        &remote.host,
        THREADS_QUERY,
        json!({
            "owner": remote.owner,
            "name": remote.repo,
            "number": pr,
        }),
    )?;
    let json = serde_json::to_string(&value).map_err(|e| halted(format!("gh JSON: {e}")))?;
    parse_review_threads(&json).map_err(|e| halted(e.to_string()))
}

fn load_watch(path: &Path, remote: &Remote, pr: u32) -> Result<WatchFile> {
    if !path.exists() {
        return Ok(WatchFile::new(
            &remote.host,
            &remote.owner,
            &remote.repo,
            pr,
        ));
    }
    persist::load(path)
}

fn head_oid(work: &Path) -> Result<String> {
    let out = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(work)
        .output()
        .map_err(|e| halted(format!("git rev-parse HEAD failed: {e}")))?;
    if !out.status.success() {
        return Err(halted(format!(
            "git rev-parse HEAD failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn next_thread(classified: &[ClassifiedThread]) -> Option<&ClassifiedThread> {
    classified.iter().find(|t| t.state == ThreadState::Unseen)
}

fn has_draft(rec: &ThreadRecord) -> bool {
    rec.reply_draft
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty())
}

fn is_pending(rec: &ThreadRecord, head: &str) -> bool {
    rec.state == ThreadState::Working
        && has_draft(rec)
        && rec.reply_id.is_none()
        && rec.baseline_oid.as_deref().is_some_and(|b| b != head)
}

fn is_abandoned_working(rec: &ThreadRecord, head: &str) -> bool {
    rec.state == ThreadState::Working
        && (!has_draft(rec) || rec.baseline_oid.as_deref() == Some(head))
}

fn unseen_remain(classified: &[ClassifiedThread]) -> bool {
    classified.iter().any(|t| t.state == ThreadState::Unseen)
}

fn pending_in_order(classified: &[ClassifiedThread], watch: &WatchFile, head: &str) -> Vec<String> {
    let mut ids = Vec::new();
    for t in classified {
        if watch
            .threads
            .get(&t.id)
            .is_some_and(|r| is_pending(r, head))
        {
            ids.push(t.id.clone());
        }
    }
    for (id, rec) in &watch.threads {
        if is_pending(rec, head) && !ids.iter().any(|existing| existing == id) {
            ids.push(id.clone());
        }
    }
    ids
}

fn mark_replied(rec: &mut ThreadRecord, produced_commit: String, reply_id: String) {
    rec.state = ThreadState::Replied;
    rec.reason = None;
    rec.reply_draft = None;
    rec.produced_commit = Some(produced_commit);
    rec.seen_comment_id = reply_id.clone();
    rec.reply_id = Some(reply_id);
}

fn parked_count(classified: &[ClassifiedThread]) -> usize {
    classified
        .iter()
        .filter(|t| t.state == ThreadState::Parked)
        .count()
}

fn short_id(id: &str) -> &str {
    id.rsplit('_').next().unwrap_or(id)
}

fn inbox_subject(body: &str) -> String {
    let first = body.lines().next().unwrap_or("").trim();
    first.chars().take(72).collect()
}

fn inbox_rows(classified: &[ClassifiedThread], watch: &WatchFile) -> Vec<InboxRow> {
    classified
        .iter()
        .map(|t| {
            let reason = match t.state {
                ThreadState::Parked | ThreadState::Halted => {
                    watch.threads.get(&t.id).and_then(|r| r.reason.clone())
                }
                _ => None,
            };
            InboxRow {
                id: t.id.clone(),
                path: t.path.clone(),
                state: t.state,
                subject: inbox_subject(&t.version.body),
                reason,
            }
        })
        .collect()
}

fn state_label(state: ThreadState) -> &'static str {
    match state {
        ThreadState::Unseen => "unseen",
        ThreadState::Working => "working",
        ThreadState::Replied => "replied",
        ThreadState::Parked => "parked",
        ThreadState::Halted => "halted",
    }
}

fn cost_ceiling_halt(spent: f64, max_cost: Option<f64>) -> Option<String> {
    let limit = max_cost?;
    if spent >= limit {
        Some(format!(
            "cost ceiling reached — the run has spent ${spent:.2}, at or above the --max-cost \
             ${limit:.2} ceiling; halting before the next turn (raise --max-cost to continue)"
        ))
    } else {
        None
    }
}

fn record_for(watch: &WatchFile, id: &str, version: &CommentVersion) -> ThreadRecord {
    watch
        .threads
        .get(id)
        .cloned()
        .unwrap_or_else(|| ThreadRecord {
            state: ThreadState::Unseen,
            seen_comment_id: version.id.clone(),
            seen_updated_at: version.updated_at.clone(),
            baseline_oid: None,
            attempt: 0,
            produced_commit: None,
            reply_id: None,
            reply_draft: None,
            reason: None,
            last_host_step: None,
        })
}

fn park(
    watch: &mut WatchFile,
    id: &str,
    version: &CommentVersion,
    existing: ThreadRecord,
    reason: &str,
) -> ThreadRecord {
    let mut rec = existing;
    rec.state = ThreadState::Parked;
    rec.reason = Some(reason.to_string());
    rec.seen_comment_id = version.id.clone();
    rec.seen_updated_at = version.updated_at.clone();
    watch.threads.insert(id.to_string(), rec.clone());
    rec
}

fn halt_reason(err: &anyhow::Error) -> String {
    err.downcast_ref::<Halted>()
        .map(|h| h.reason.clone())
        .unwrap_or_else(|| err.to_string())
}

fn ask(input: &StepInput<'_>, stop: &Stop) -> Result<Decision> {
    let Some(approver) = input.approver else {
        return Err(halted("no TTY for guarded approval"));
    };
    approver.decide(stop)
}

async fn emit(tx: &Sender<SupervisorEvent>, ev: SupervisorEvent) {
    let _ = tx.send(ev).await;
}

fn header_event(input: &StepInput<'_>, spent: f64, status: HeaderStatus) -> SupervisorEvent {
    SupervisorEvent::Header {
        agent: input.inherit.agent_or_default(),
        model: input.inherit.model.clone(),
        cost_usd: spent,
        pr: input.pr,
        status,
    }
}

/// Header line. Quiet omits the parked clause when N is 0.
pub fn format_header(
    agent: &str,
    model: Option<&str>,
    cost_usd: f64,
    pr: u32,
    status: &HeaderStatus,
) -> String {
    let model = model.unwrap_or("—");
    let status = match status {
        HeaderStatus::Working => "WORKING".to_string(),
        HeaderStatus::Quiet { parked: 0 } => "QUIET".to_string(),
        HeaderStatus::Quiet { parked } => format!("QUIET · {parked} parked"),
    };
    format!("komori · {agent} · {model} · ${cost_usd:.2} · PR #{pr} · {status}")
}

fn format_progress(p: &ProgressEvent) -> Option<String> {
    match p {
        ProgressEvent::AgentText(t) | ProgressEvent::Thought(t) => Some(t.clone()),
        ProgressEvent::ToolCall { name, .. } => Some(format!("  {name}")),
        ProgressEvent::FileEdit { path } => Some(format!("  {path}")),
        ProgressEvent::Notice(n) => Some(n.clone()),
        ProgressEvent::Model(m) => Some(format!("  model: {m}")),
        ProgressEvent::Usage { used, size } => Some(format!("  context {used}/{size}")),
        ProgressEvent::ContextWindow { size } => Some(format!("  context window {size}")),
        ProgressEvent::Raw(r) => Some(r.clone()),
    }
}

/// Map one event to a headless line (or several, joined). Inbox/progress may be `None`.
pub fn format_event(ev: &SupervisorEvent) -> Option<String> {
    match ev {
        SupervisorEvent::Header {
            agent,
            model,
            cost_usd,
            pr,
            status,
        } => Some(format_header(
            agent,
            model.as_deref(),
            *cost_usd,
            *pr,
            status,
        )),
        SupervisorEvent::Inbox(rows) => {
            if rows.is_empty() {
                return None;
            }
            Some(
                rows.iter()
                    .map(|row| {
                        let path = row.path.as_deref().unwrap_or("(none)");
                        format!("inbox {} {path} {}", row.id, state_label(row.state))
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
            )
        }
        SupervisorEvent::Watching => Some("watching".into()),
        SupervisorEvent::Poll { seconds } => Some(format!("next poll in {seconds}s")),
        SupervisorEvent::HostVerify => Some("host  verify".into()),
        SupervisorEvent::HostCheck => Some("host  check".into()),
        SupervisorEvent::HostPublish => Some("host  publish (uncancellable)".into()),
        SupervisorEvent::HostFfPush => Some("host  ff-push".into()),
        SupervisorEvent::HostOid { detail } => Some(format!("host  oid {detail}")),
        SupervisorEvent::HostReply => Some("host  reply".into()),
        SupervisorEvent::HostLog(line) => Some(line.clone()),
        SupervisorEvent::Progress(p) => format_progress(p),
        SupervisorEvent::Parked { id, reason } => Some(format!("parked {id} — {reason}")),
        SupervisorEvent::Replied { id } => Some(format!("replied {id}")),
        SupervisorEvent::Halted(r) => Some(format!("halt — {r}")),
        SupervisorEvent::Awaiting(Stop::Dispatch { id, .. }) => {
            Some(format!("guarded  dispatch  {id}"))
        }
        SupervisorEvent::Awaiting(Stop::Publish { id, .. }) => {
            Some(format!("guarded  publish  {id}"))
        }
        SupervisorEvent::TurnLive(_) => None,
    }
}

/// Print one event as a line. Never labels Quiet `done` / `merge-ready`. Default terminal.
pub fn print_event(ev: &SupervisorEvent) {
    match ev {
        SupervisorEvent::Halted(r) => eprintln!("⚠ halt — {r}"),
        SupervisorEvent::Inbox(rows) => {
            for row in rows {
                let path = row.path.as_deref().unwrap_or("(none)");
                println!("inbox {} {path} {}", row.id, state_label(row.state));
            }
        }
        other => {
            if let Some(line) = format_event(other) {
                print_maybe_partial(&line, other);
            }
        }
    }
}

fn print_maybe_partial(line: &str, ev: &SupervisorEvent) {
    match ev {
        SupervisorEvent::Progress(ProgressEvent::AgentText(_) | ProgressEvent::Thought(_)) => {
            print!("{line}");
        }
        _ => println!("{line}"),
    }
}

/// One poll + at most one thread. Caller sleeps `poll` seconds only after Quiet.
pub async fn step_once(
    connector: &dyn AgentConnector,
    input: &StepInput<'_>,
    spent_cost: &mut f64,
    events: Sender<SupervisorEvent>,
) -> Result<StepOutcome> {
    let mut deferred = Vec::new();
    step_once_ctrl(connector, input, spent_cost, events, None, &mut deferred).await
}

enum TurnWait {
    Finished(Result<tori::TurnSummary>),
    Abort,
    Quit,
}

fn drain_stale_abort(rx: &mut UnboundedReceiver<Control>, deferred: &mut Vec<Control>) {
    while let Ok(msg) = rx.try_recv() {
        match msg {
            Control::Abort => {}
            other => deferred.push(other),
        }
    }
}

fn drain_stale_abort_opt(
    control: Option<&mut UnboundedReceiver<Control>>,
    deferred: &mut Vec<Control>,
) {
    if let Some(rx) = control {
        drain_stale_abort(rx, deferred);
    }
}

async fn wait_turn(
    fut: impl Future<Output = Result<tori::TurnSummary>>,
    control: Option<&mut UnboundedReceiver<Control>>,
    deferred: &mut Vec<Control>,
) -> TurnWait {
    let Some(rx) = control else {
        return TurnWait::Finished(fut.await);
    };
    tokio::pin!(fut);
    loop {
        tokio::select! {
            result = &mut fut => return TurnWait::Finished(result),
            msg = rx.recv() => match msg {
                None | Some(Control::Quit) => return TurnWait::Quit,
                Some(Control::Abort) => return TurnWait::Abort,
                Some(other) => deferred.push(other),
            }
        }
    }
}

/// Same as [`step_once`], with an optional Control receiver selected only around `run_turn`.
pub(crate) async fn step_once_ctrl(
    connector: &dyn AgentConnector,
    input: &StepInput<'_>,
    spent_cost: &mut f64,
    events: Sender<SupervisorEvent>,
    mut control: Option<&mut UnboundedReceiver<Control>>,
    deferred: &mut Vec<Control>,
) -> Result<StepOutcome> {
    let threads = fetch_review_threads(input.gh, input.remote, input.pr)?;
    crate::debug::log(format!(
        "fetched {} reviewThreads for PR #{}",
        threads.len(),
        input.pr
    ));
    for t in &threads {
        let latest = t
            .latest
            .as_ref()
            .map(|v| {
                format!(
                    "comment={} author={:?} typ={:?} updated={}",
                    v.id, v.author_login, v.author_typename, v.updated_at
                )
            })
            .unwrap_or_else(|| "no comments".into());
        crate::debug::log(format!(
            "  thread {} resolved={} path={:?} line={:?} {latest}",
            t.id, t.is_resolved, t.path, t.line
        ));
    }
    let mut watch = load_watch(input.watch_path, input.remote, input.pr)?;
    crate::debug::log(format!(
        "watch file {} ({} records)",
        input.watch_path.display(),
        watch.threads.len()
    ));
    let mut classified = classify(&threads, &watch);
    crate::debug::log(format!(
        "classified {} unresolved: {}",
        classified.len(),
        classified
            .iter()
            .map(|t| format!("{}={:?}", short_id(&t.id), t.state))
            .collect::<Vec<_>>()
            .join(" ")
    ));
    emit(
        &events,
        SupervisorEvent::Inbox(inbox_rows(&classified, &watch)),
    )
    .await;

    let head = head_oid(input.work)?;
    let mut resume_work =
        reap_abandoned_working(&mut watch, &classified, &head, input.watch_path, &events).await?;
    let posted_halted = complete_halted_replies(input, &mut watch, &threads, &events).await?;
    if !posted_halted.is_empty() {
        resume_work = true;
    }
    if promote_retry_pending(&mut watch, &classified, &head) {
        persist::save(input.watch_path, &watch)?;
        resume_work = true;
    }
    if resume_work {
        classified = classify(&threads, &watch);
        // `mark_replied` advances `seen_*` to the host reply; this snapshot may
        // still show the reviewer comment. Do not wake the threads we just posted.
        for t in &mut classified {
            if posted_halted.iter().any(|id| id == &t.id) {
                t.state = ThreadState::Replied;
            }
        }
        emit(
            &events,
            SupervisorEvent::Inbox(inbox_rows(&classified, &watch)),
        )
        .await;
    }

    if !unseen_remain(&classified) {
        if !pending_in_order(&classified, &watch, &head).is_empty() {
            return flush_pending(input, &mut watch, &threads, &events).await;
        }
        if resume_work {
            return Ok(StepOutcome::Progressed);
        }
        let parked = parked_count(&classified);
        emit(
            &events,
            header_event(input, *spent_cost, HeaderStatus::Quiet { parked }),
        )
        .await;
        emit(&events, SupervisorEvent::Watching).await;
        return Ok(StepOutcome::Quiet { parked });
    }

    let Some(chosen) = next_thread(&classified) else {
        let parked = parked_count(&classified);
        emit(
            &events,
            header_event(input, *spent_cost, HeaderStatus::Quiet { parked }),
        )
        .await;
        emit(&events, SupervisorEvent::Watching).await;
        return Ok(StepOutcome::Quiet { parked });
    };

    let id = chosen.id.clone();
    let version = chosen.version.clone();
    let path = chosen.path.clone();
    let line = chosen.line;

    crate::debug::log(format!(
        "dispatch candidate {} author={:?} typ={:?} allow_bot={:?}",
        id, version.author_login, version.author_typename, input.allow_bot
    ));
    if eligible_for_dispatch(&version, input.allow_bot) == Eligibility::SkipBot {
        let existing = record_for(&watch, &id, &version);
        park(&mut watch, &id, &version, existing, "bot");
        persist::save(input.watch_path, &watch)?;
        emit(
            &events,
            header_event(input, *spent_cost, HeaderStatus::Working),
        )
        .await;
        emit(
            &events,
            SupervisorEvent::Parked {
                id: id.clone(),
                reason: "bot".into(),
            },
        )
        .await;
        if let Some(out) = flush_if_group_done(input, &mut watch, &threads, &events).await? {
            return Ok(out);
        }
        return Ok(StepOutcome::Progressed);
    }

    let existing = record_for(&watch, &id, &version);
    if let Some(n) = input.max_attempts {
        if existing.attempt >= n {
            park(&mut watch, &id, &version, existing, "attempt cap");
            persist::save(input.watch_path, &watch)?;
            emit(
                &events,
                header_event(input, *spent_cost, HeaderStatus::Working),
            )
            .await;
            emit(
                &events,
                SupervisorEvent::Parked {
                    id,
                    reason: "attempt cap".into(),
                },
            )
            .await;
            if let Some(out) = flush_if_group_done(input, &mut watch, &threads, &events).await? {
                return Ok(out);
            }
            return Ok(StepOutcome::Progressed);
        }
    }

    if let Some(reason) = cost_ceiling_halt(*spent_cost, input.max_cost) {
        emit(&events, SupervisorEvent::Halted(reason.clone())).await;
        return Err(halted(reason));
    }

    emit(
        &events,
        header_event(input, *spent_cost, HeaderStatus::Working),
    )
    .await;

    if input.guarded {
        let stop = Stop::Dispatch {
            id: id.clone(),
            path: path.clone(),
        };
        emit(&events, SupervisorEvent::Awaiting(stop.clone())).await;
        match ask(input, &stop) {
            Ok(Decision::Deny) => {
                park(&mut watch, &id, &version, existing, "denied dispatch");
                persist::save(input.watch_path, &watch)?;
                emit(
                    &events,
                    SupervisorEvent::Parked {
                        id,
                        reason: "denied dispatch".into(),
                    },
                )
                .await;
                if let Some(out) = flush_if_group_done(input, &mut watch, &threads, &events).await?
                {
                    return Ok(out);
                }
                return Ok(StepOutcome::Progressed);
            }
            Ok(Decision::Approve) => {}
            Err(err) => {
                let reason = halt_reason(&err);
                emit(&events, SupervisorEvent::Halted(reason.clone())).await;
                return Err(halted(reason));
            }
        }
    }

    let mut rec = existing;
    rec.attempt += 1;
    rec.state = ThreadState::Working;
    rec.reason = None;
    rec.last_host_step = None;
    rec.reply_draft = None;
    // Own-reply as latest is not a new comment version; do not wipe a landed reply.
    if rec.reply_id.as_deref() != Some(version.id.as_str()) {
        rec.produced_commit = None;
        rec.reply_id = None;
    }
    rec.seen_comment_id = version.id.clone();
    rec.seen_updated_at = version.updated_at.clone();
    rec.baseline_oid = Some(head_oid(input.work)?);
    watch.threads.insert(id.clone(), rec.clone());
    persist::save(input.watch_path, &watch)?;
    let mut live_rows = inbox_rows(&classified, &watch);
    if let Some(row) = live_rows.iter_mut().find(|r| r.id == id) {
        row.state = ThreadState::Working;
        row.reason = None;
    }
    emit(&events, SupervisorEvent::Inbox(live_rows)).await;

    drain_stale_abort_opt(control.as_deref_mut(), deferred);
    emit(&events, SupervisorEvent::TurnLive(true)).await;

    let sha = rec.baseline_oid.clone().unwrap_or_default();
    let prompt = assemble_prompt(&PromptVars {
        pr: input.pr,
        url: input.url,
        branch: input.branch,
        sha: &sha,
        thread_id: &id,
        path: path.as_deref(),
        line,
        author_login: version.author_login.as_deref(),
        body: &version.body,
    });
    let mut req = turn_request(
        input.work,
        &input.inherit.agent_or_default(),
        input.inherit.model.clone(),
        input.inherit.effort.clone(),
        prompt,
    )?;
    if let Some(p) = input.permission.clone() {
        req.permission = p;
    }

    let (prog_tx, mut prog_rx) = tori::progress_channel();
    let events_prog = events.clone();
    let drain = tokio::spawn(async move {
        let mut text = String::new();
        while let Some(ev) = prog_rx.recv().await {
            if let ProgressEvent::AgentText(t) = &ev {
                text.push_str(t);
            }
            let _ = events_prog.send(SupervisorEvent::Progress(ev)).await;
        }
        text
    });

    let turn = wait_turn(
        connector.run_turn(req, prog_tx),
        control.as_deref_mut(),
        deferred,
    )
    .await;
    emit(&events, SupervisorEvent::TurnLive(false)).await;
    match turn {
        TurnWait::Quit => {
            drain.abort();
            Ok(StepOutcome::Quit)
        }
        TurnWait::Abort => {
            drain.abort();
            rec.state = ThreadState::Parked;
            rec.reason = Some("aborted".into());
            watch.threads.insert(id.clone(), rec);
            persist::save(input.watch_path, &watch)?;
            emit(
                &events,
                SupervisorEvent::Parked {
                    id,
                    reason: "aborted".into(),
                },
            )
            .await;
            if let Some(out) = flush_if_group_done(input, &mut watch, &threads, &events).await? {
                return Ok(out);
            }
            Ok(StepOutcome::Progressed)
        }
        TurnWait::Finished(turn) => {
            let agent_text = drain.await.unwrap_or_default();
            drain_stale_abort_opt(control.as_deref_mut(), deferred);
            let out = finish_after_turn(
                turn, agent_text, rec, &mut watch, &id, input, spent_cost, &events, &threads,
            )
            .await;
            drain_stale_abort_opt(control, deferred);
            out
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn finish_after_turn(
    turn: Result<tori::TurnSummary>,
    agent_text: String,
    rec: ThreadRecord,
    watch: &mut WatchFile,
    id: &str,
    input: &StepInput<'_>,
    spent_cost: &mut f64,
    events: &Sender<SupervisorEvent>,
    threads: &[ReviewThread],
) -> Result<StepOutcome> {
    let mut rec = watch.threads.get(id).cloned().unwrap_or(rec);

    let after = match turn {
        Err(_) => AfterTurn::Park {
            reason: "turn error".into(),
        },
        Ok(summary) => {
            *spent_cost += summary.cost_usd.unwrap_or(0.0);
            if summary.is_error {
                AfterTurn::Park {
                    reason: "turn error".into(),
                }
            } else {
                match extract_reply(&agent_text) {
                    None => {
                        crate::debug::log(format!(
                            "extract_reply miss id={} agent_text_len={} tail={:?}",
                            id,
                            agent_text.len(),
                            agent_text
                                .chars()
                                .rev()
                                .take(240)
                                .collect::<String>()
                                .chars()
                                .rev()
                                .collect::<String>()
                        ));
                        AfterTurn::Park {
                            reason: "empty reply".into(),
                        }
                    }
                    Some(body) => {
                        crate::debug::log(format!(
                            "extract_reply ok id={} draft_len={}",
                            id,
                            body.len()
                        ));
                        AfterTurn::Publish { body }
                    }
                }
            }
        }
    };

    match after {
        AfterTurn::Park { reason } => {
            rec.state = ThreadState::Parked;
            rec.reason = Some(reason.clone());
            watch.threads.insert(id.to_string(), rec);
            persist::save(input.watch_path, watch)?;
            emit(
                events,
                SupervisorEvent::Parked {
                    id: id.to_string(),
                    reason,
                },
            )
            .await;
            if let Some(out) = flush_if_group_done(input, watch, threads, events).await? {
                return Ok(out);
            }
            Ok(StepOutcome::Progressed)
        }
        AfterTurn::Publish { body } => {
            rec.reply_draft = Some(body);
            watch.threads.insert(id.to_string(), rec.clone());
            persist::save(input.watch_path, watch)?;
            persist_pending_after_tree_verify(input, watch, threads, events, id).await
        }
    }
}

async fn persist_pending_after_tree_verify(
    input: &StepInput<'_>,
    watch: &mut WatchFile,
    threads: &[ReviewThread],
    events: &Sender<SupervisorEvent>,
    id: &str,
) -> Result<StepOutcome> {
    let mut rec = match watch.threads.get(id).cloned() {
        Some(rec) => rec,
        None => {
            return Err(halted("missing thread record"));
        }
    };
    let Some(baseline) = rec.baseline_oid.clone() else {
        rec.state = ThreadState::Halted;
        rec.reason = Some("missing baseline_oid".into());
        watch.threads.insert(id.to_string(), rec);
        persist::save(input.watch_path, watch)?;
        return Err(halted("missing baseline_oid"));
    };

    let (host_tx, fwd) = start_host_fwd(events);
    let mut last_step = None;
    let outcome = {
        let mut sink = EventSink {
            tx: host_tx,
            last: &mut last_step,
        };
        host::verify(input.work, &baseline, None, Some(&mut sink))
    };
    rec.last_host_step = last_step;
    let _ = fwd.await;

    match outcome {
        Ok(Verify::Park { reason }) => {
            rec.state = ThreadState::Parked;
            rec.reason = Some(reason.clone());
            watch.threads.insert(id.to_string(), rec);
            persist::save(input.watch_path, watch)?;
            emit(
                events,
                SupervisorEvent::Parked {
                    id: id.to_string(),
                    reason,
                },
            )
            .await;
            if let Some(out) = flush_if_group_done(input, watch, threads, events).await? {
                return Ok(out);
            }
            Ok(StepOutcome::Progressed)
        }
        Ok(Verify::Ready { produced_commit }) => {
            rec.state = ThreadState::Working;
            rec.produced_commit = Some(produced_commit);
            rec.last_host_step = Some("verify".into());
            watch.threads.insert(id.to_string(), rec);
            persist::save(input.watch_path, watch)?;
            if let Some(out) = flush_if_group_done(input, watch, threads, events).await? {
                return Ok(out);
            }
            Ok(StepOutcome::Progressed)
        }
        Err(err) => {
            rec.state = ThreadState::Halted;
            rec.reason = Some(halt_reason(&err));
            watch.threads.insert(id.to_string(), rec);
            persist::save(input.watch_path, watch)?;
            let reason = halt_reason(&err);
            emit(events, SupervisorEvent::Halted(reason.clone())).await;
            Err(halted(reason))
        }
    }
}

struct EventSink<'a> {
    tx: UnboundedSender<SupervisorEvent>,
    last: &'a mut Option<String>,
}

impl HostSink for EventSink<'_> {
    fn step(&mut self, name: &str, detail: Option<&str>) {
        if name != "publish" {
            *self.last = Some(name.to_string());
        }
        let ev = match name {
            "verify" => SupervisorEvent::HostVerify,
            "check" => SupervisorEvent::HostCheck,
            "publish" => SupervisorEvent::HostPublish,
            "ff-push" => SupervisorEvent::HostFfPush,
            "oid" => SupervisorEvent::HostOid {
                detail: detail.unwrap_or("").to_string(),
            },
            "reply" => SupervisorEvent::HostReply,
            _ => return,
        };
        let _ = self.tx.send(ev);
    }

    fn log(&mut self, line: &str) {
        let _ = self.tx.send(SupervisorEvent::HostLog(line.to_string()));
    }
}

fn start_host_fwd(
    events: &Sender<SupervisorEvent>,
) -> (
    UnboundedSender<SupervisorEvent>,
    tokio::task::JoinHandle<()>,
) {
    let (host_tx, mut host_rx) = unbounded_channel();
    let events_fwd = events.clone();
    let fwd = tokio::spawn(async move {
        while let Some(ev) = host_rx.recv().await {
            emit(&events_fwd, ev).await;
        }
    });
    (host_tx, fwd)
}

async fn reap_abandoned_working(
    watch: &mut WatchFile,
    classified: &[ClassifiedThread],
    head: &str,
    watch_path: &Path,
    events: &Sender<SupervisorEvent>,
) -> Result<bool> {
    let ids: Vec<String> = watch
        .threads
        .iter()
        .filter(|(id, rec)| {
            classified.iter().any(|t| t.id == **id) && is_abandoned_working(rec, head)
        })
        .map(|(id, _)| id.clone())
        .collect();
    if ids.is_empty() {
        return Ok(false);
    }
    for id in &ids {
        let Some(mut rec) = watch.threads.get(id).cloned() else {
            continue;
        };
        let reason = if rec.baseline_oid.as_deref() == Some(head) {
            "no commit"
        } else {
            "empty reply"
        };
        rec.state = ThreadState::Parked;
        rec.reason = Some(reason.into());
        if let Some(t) = classified.iter().find(|t| t.id == *id) {
            rec.seen_comment_id = t.version.id.clone();
            rec.seen_updated_at = t.version.updated_at.clone();
        }
        watch.threads.insert(id.clone(), rec);
        emit(
            events,
            SupervisorEvent::Parked {
                id: id.clone(),
                reason: reason.into(),
            },
        )
        .await;
    }
    persist::save(watch_path, watch)?;
    Ok(true)
}

fn promote_retry_pending(
    watch: &mut WatchFile,
    classified: &[ClassifiedThread],
    head: &str,
) -> bool {
    let mut any = false;
    for t in classified {
        if t.state != ThreadState::Unseen {
            continue;
        }
        let Some(rec) = watch.threads.get_mut(&t.id) else {
            continue;
        };
        if rec.seen_comment_id != t.version.id || rec.seen_updated_at != t.version.updated_at {
            continue;
        }
        if rec.reply_id.is_some() || !has_draft(rec) {
            continue;
        }
        if rec.baseline_oid.as_deref() == Some(head) {
            continue;
        }
        rec.state = ThreadState::Working;
        any = true;
    }
    any
}

async fn complete_halted_replies(
    input: &StepInput<'_>,
    watch: &mut WatchFile,
    threads: &[ReviewThread],
    events: &Sender<SupervisorEvent>,
) -> Result<Vec<String>> {
    let head = head_oid(input.work)?;
    let mut targets: Vec<(String, String, String)> = Vec::new();
    for (id, rec) in &watch.threads {
        if rec.state != ThreadState::Halted || rec.reply_id.is_some() || !has_draft(rec) {
            continue;
        }
        if !threads.iter().any(|t| t.id == *id && !t.is_resolved) {
            continue;
        }
        let commit = rec.produced_commit.clone().or_else(|| {
            rec.baseline_oid
                .as_deref()
                .filter(|b| *b != head)
                .map(|_| head.clone())
        });
        let Some(commit) = commit else {
            continue;
        };
        if !host::origin_contains(input.work, &commit, input.branch) {
            continue;
        }
        let Some(draft) = rec.reply_draft.clone() else {
            continue;
        };
        targets.push((id.clone(), draft, commit));
    }
    if targets.is_empty() {
        return Ok(Vec::new());
    }

    let mut posted = Vec::new();
    for (id, draft, commit) in targets {
        let spec = PublishSpec {
            branch: input.branch,
            remote: input.remote,
            pr: input.pr,
            thread_id: &id,
            gh: input.gh,
        };
        let (host_tx, fwd) = start_host_fwd(events);
        let mut last_step = None;
        let batch = {
            let mut sink = EventSink {
                tx: host_tx,
                last: &mut last_step,
            };
            host::publish_batch(
                input.work,
                &commit,
                &[(&id, draft.as_str())],
                &spec,
                Some(&mut sink),
            )
        };
        let _ = fwd.await;
        {
            let Some(rec) = watch.threads.get_mut(&id) else {
                continue;
            };
            rec.last_host_step = last_step;
            match &batch {
                Ok(published) => match published.replies.first() {
                    Some((_, Ok(one))) => {
                        mark_replied(rec, commit.clone(), one.reply_id.clone());
                    }
                    Some((_, Err(reason))) => {
                        rec.state = ThreadState::Halted;
                        rec.reason = Some(reason.clone());
                    }
                    None => {
                        rec.state = ThreadState::Halted;
                        rec.reason = Some("missing reply id".into());
                    }
                },
                Err(err) => {
                    rec.state = ThreadState::Halted;
                    rec.reason = Some(halt_reason(err));
                }
            }
        }
        persist::save(input.watch_path, watch)?;
        match batch {
            Ok(published) => match published.replies.into_iter().next() {
                Some((_, Ok(_))) => {
                    emit(events, SupervisorEvent::Replied { id: id.clone() }).await;
                    posted.push(id);
                }
                Some((_, Err(reason))) => {
                    emit(events, SupervisorEvent::Halted(reason.clone())).await;
                    return Err(halted(reason));
                }
                None => return Err(halted("missing reply id")),
            },
            Err(err) => {
                let reason = halt_reason(&err);
                emit(events, SupervisorEvent::Halted(reason.clone())).await;
                return Err(halted(reason));
            }
        }
    }
    Ok(posted)
}

async fn flush_if_group_done(
    input: &StepInput<'_>,
    watch: &mut WatchFile,
    threads: &[ReviewThread],
    events: &Sender<SupervisorEvent>,
) -> Result<Option<StepOutcome>> {
    let classified = classify(threads, watch);
    let head = head_oid(input.work)?;
    if unseen_remain(&classified) {
        return Ok(None);
    }
    if pending_in_order(&classified, watch, &head).is_empty() {
        return Ok(None);
    }
    Ok(Some(flush_pending(input, watch, threads, events).await?))
}

async fn flush_pending(
    input: &StepInput<'_>,
    watch: &mut WatchFile,
    threads: &[ReviewThread],
    events: &Sender<SupervisorEvent>,
) -> Result<StepOutcome> {
    let classified = classify(threads, watch);
    let head = head_oid(input.work)?;
    let ids = pending_in_order(&classified, watch, &head);
    if ids.is_empty() {
        return Ok(StepOutcome::Progressed);
    }

    let first_id = ids[0].clone();
    let first_baseline = watch
        .threads
        .get(&first_id)
        .and_then(|r| r.baseline_oid.clone())
        .ok_or_else(|| halted("missing baseline_oid"))?;
    let first_body = watch
        .threads
        .get(&first_id)
        .and_then(|r| r.reply_draft.clone())
        .unwrap_or_default();

    let (host_tx, fwd) = start_host_fwd(events);
    let mut last_step = None;
    let verified = {
        let mut sink = EventSink {
            tx: host_tx.clone(),
            last: &mut last_step,
        };
        host::verify(input.work, &first_baseline, input.check, Some(&mut sink))
    };

    match verified {
        Ok(Verify::Park { reason }) => {
            drop(host_tx);
            let _ = fwd.await;
            park_all_pending(watch, &ids, &reason, last_step, input.watch_path)?;
            for id in &ids {
                emit(
                    events,
                    SupervisorEvent::Parked {
                        id: id.clone(),
                        reason: reason.clone(),
                    },
                )
                .await;
            }
            Ok(StepOutcome::Progressed)
        }
        Err(err) => {
            drop(host_tx);
            let _ = fwd.await;
            let reason = halt_reason(&err);
            halt_all_pending(watch, &ids, &reason, last_step, input.watch_path)?;
            emit(events, SupervisorEvent::Halted(reason.clone())).await;
            Err(halted(reason))
        }
        Ok(Verify::Ready { produced_commit }) => {
            if input.guarded {
                let stop = Stop::Publish {
                    id: first_id.clone(),
                    produced_commit: produced_commit.clone(),
                    body: first_body,
                };
                emit(events, SupervisorEvent::Awaiting(stop.clone())).await;
                match ask(input, &stop) {
                    Ok(Decision::Deny) => {
                        drop(host_tx);
                        let _ = fwd.await;
                        park_all_pending(
                            watch,
                            &ids,
                            "denied publish",
                            last_step,
                            input.watch_path,
                        )?;
                        for id in &ids {
                            emit(
                                events,
                                SupervisorEvent::Parked {
                                    id: id.clone(),
                                    reason: "denied publish".into(),
                                },
                            )
                            .await;
                        }
                        return Ok(StepOutcome::Progressed);
                    }
                    Ok(Decision::Approve) => {}
                    Err(err) => {
                        drop(host_tx);
                        let _ = fwd.await;
                        let reason = halt_reason(&err);
                        halt_all_pending(watch, &ids, &reason, last_step, input.watch_path)?;
                        emit(events, SupervisorEvent::Halted(reason.clone())).await;
                        return Err(halted(reason));
                    }
                }
            }

            let pairs: Vec<(String, String)> = ids
                .iter()
                .filter_map(|id| {
                    let rec = watch.threads.get(id)?;
                    Some((id.clone(), rec.reply_draft.clone()?))
                })
                .collect();
            let refs: Vec<(&str, &str)> = pairs
                .iter()
                .map(|(id, body)| (id.as_str(), body.as_str()))
                .collect();
            let spec = PublishSpec {
                branch: input.branch,
                remote: input.remote,
                pr: input.pr,
                thread_id: first_id.as_str(),
                gh: input.gh,
            };
            let batch = {
                let mut sink = EventSink {
                    tx: host_tx,
                    last: &mut last_step,
                };
                host::publish_batch(input.work, &produced_commit, &refs, &spec, Some(&mut sink))
            };
            let _ = fwd.await;

            match batch {
                Err(err) => {
                    let reason = halt_reason(&err);
                    halt_all_pending(watch, &ids, &reason, last_step, input.watch_path)?;
                    emit(events, SupervisorEvent::Halted(reason.clone())).await;
                    Err(halted(reason))
                }
                Ok(published) => {
                    let mut halt_msg = None;
                    for (thread_id, result) in published.replies {
                        let Some(rec) = watch.threads.get_mut(&thread_id) else {
                            continue;
                        };
                        rec.last_host_step = last_step.clone();
                        match result {
                            Ok(one) => {
                                mark_replied(rec, produced_commit.clone(), one.reply_id);
                                emit(
                                    events,
                                    SupervisorEvent::Replied {
                                        id: thread_id.clone(),
                                    },
                                )
                                .await;
                            }
                            Err(reason) => {
                                rec.state = ThreadState::Halted;
                                rec.reason = Some(reason.clone());
                                if halt_msg.is_none() {
                                    halt_msg = Some(reason);
                                }
                            }
                        }
                    }
                    persist::save(input.watch_path, watch)?;
                    if let Some(reason) = halt_msg {
                        emit(events, SupervisorEvent::Halted(reason.clone())).await;
                        return Err(halted(reason));
                    }
                    Ok(StepOutcome::Progressed)
                }
            }
        }
    }
}

fn park_all_pending(
    watch: &mut WatchFile,
    ids: &[String],
    reason: &str,
    last_step: Option<String>,
    watch_path: &Path,
) -> Result<()> {
    for id in ids {
        if let Some(rec) = watch.threads.get_mut(id) {
            rec.state = ThreadState::Parked;
            rec.reason = Some(reason.to_string());
            rec.last_host_step = last_step.clone();
        }
    }
    persist::save(watch_path, watch)
}

fn halt_all_pending(
    watch: &mut WatchFile,
    ids: &[String],
    reason: &str,
    last_step: Option<String>,
    watch_path: &Path,
) -> Result<()> {
    for id in ids {
        if let Some(rec) = watch.threads.get_mut(id) {
            rec.state = ThreadState::Halted;
            rec.reason = Some(reason.to_string());
            rec.last_host_step = last_step.clone();
        }
    }
    persist::save(watch_path, watch)
}

enum AfterTurn {
    Park { reason: String },
    Publish { body: String },
}

fn apply_retry_parked(watch_path: &Path, remote: &Remote, pr: u32) -> Result<()> {
    let mut watch = load_watch(watch_path, remote, pr)?;
    if persist::retry_parked(&mut watch) > 0 {
        persist::save(watch_path, &watch)?;
    }
    Ok(())
}

fn take_deferred(
    deferred: &mut Vec<Control>,
    watch_path: &Path,
    remote: &Remote,
    pr: u32,
    skip_sleep: &mut bool,
) -> Result<bool> {
    for ctrl in deferred.drain(..) {
        match ctrl {
            Control::Quit => return Ok(true),
            Control::RetryParked => apply_retry_parked(watch_path, remote, pr)?,
            Control::PollNow => *skip_sleep = true,
            Control::Abort => {}
        }
    }
    Ok(false)
}

/// Event sink and optional cockpit seams. Headless passes `control` / `extra_approver` as `None`.
pub struct WatchIo {
    pub events: Sender<SupervisorEvent>,
    pub control: Option<UnboundedReceiver<Control>>,
    pub extra_approver: Option<Box<dyn Approver>>,
}

/// Preflight, then loop `step_once` until Halted. Quiet sleeps `poll` seconds.
/// `WatchIo.control` is `None` for headless (never recv). `extra_approver` overrides
/// stdin when the cockpit owns the keyboard; autonomous still passes `None`.
pub async fn run_watch(
    overlay: Overlay,
    inherit: Inherit,
    invoking: &Path,
    gh: Gh,
    connector: Box<dyn AgentConnector>,
    worktrees_root: &Path,
    io: WatchIo,
) -> Result<()> {
    let WatchIo {
        events,
        mut control,
        extra_approver,
    } = io;
    let remote = parse_origin_url(&origin_remote(invoking)?)?;
    crate::debug::log(format!(
        "run_watch remote={}/{}/{} pr={} agent={} model={:?}",
        remote.host,
        remote.owner,
        remote.repo,
        overlay.pr,
        inherit.agent_or_default(),
        inherit.model
    ));
    gh_auth_status(&gh, &remote.host)?;
    let pr_info = fetch_pull_request(&gh, &remote, overlay.pr)?;
    crate::debug::log(format!(
        "pr #{} branch={} draft={} url={}",
        pr_info.number, pr_info.head_ref_name, pr_info.is_draft, pr_info.url
    ));
    let prepared = preflight(
        invoking,
        &pr_info.head_ref_name,
        overlay.pr,
        worktrees_root,
        pr_info.is_draft,
    )?;
    require_adapter(&inherit.agent_or_default())?;
    let check = resolve_check(overlay.check.as_deref(), &prepared.path)?;
    let common = persist::git_common_dir(invoking)?;
    let watch_path = persist::watch_path(
        &common,
        &prepared.remote.host,
        &prepared.remote.owner,
        &prepared.remote.repo,
        overlay.pr,
    );
    crate::debug::log(format!(
        "checkout={} watch_path={}",
        prepared.path.display(),
        watch_path.display()
    ));
    let stdin_approver = StdinApprover;
    let approver: Option<&dyn Approver> = if overlay.guarded {
        extra_approver
            .as_deref()
            .map(|a| a as &dyn Approver)
            .or(Some(&stdin_approver))
    } else {
        None
    };
    let mut spent_cost = 0.0;
    let input = StepInput {
        work: &prepared.path,
        remote: &prepared.remote,
        pr: overlay.pr,
        url: &pr_info.url,
        branch: &pr_info.head_ref_name,
        gh: &gh,
        watch_path: &watch_path,
        allow_bot: &overlay.allow_bot,
        inherit: &inherit,
        permission: overlay.permission.clone(),
        check: check.as_deref(),
        max_cost: overlay.max_cost,
        max_attempts: overlay.max_attempts,
        guarded: overlay.guarded,
        approver,
    };
    let mut deferred = Vec::new();
    let mut skip_sleep = false;
    loop {
        if take_deferred(
            &mut deferred,
            &watch_path,
            &prepared.remote,
            overlay.pr,
            &mut skip_sleep,
        )? {
            return Ok(());
        }
        match step_once_ctrl(
            connector.as_ref(),
            &input,
            &mut spent_cost,
            events.clone(),
            control.as_mut(),
            &mut deferred,
        )
        .await?
        {
            StepOutcome::Quit => return Ok(()),
            StepOutcome::Progressed => {}
            StepOutcome::Quiet { .. } => {
                if take_deferred(
                    &mut deferred,
                    &watch_path,
                    &prepared.remote,
                    overlay.pr,
                    &mut skip_sleep,
                )? {
                    return Ok(());
                }
                if skip_sleep {
                    skip_sleep = false;
                    continue;
                }
                emit(
                    &events,
                    SupervisorEvent::Poll {
                        seconds: overlay.poll,
                    },
                )
                .await;
                match control.as_mut() {
                    None => {
                        tokio::time::sleep(Duration::from_secs(overlay.poll)).await;
                    }
                    Some(rx) => loop {
                        tokio::select! {
                            _ = tokio::time::sleep(Duration::from_secs(overlay.poll)) => break,
                            msg = rx.recv() => match msg.unwrap_or(Control::Quit) {
                                Control::Quit => return Ok(()),
                                Control::PollNow => break,
                                Control::RetryParked => {
                                    apply_retry_parked(&watch_path, &prepared.remote, overlay.pr)?;
                                    break;
                                }
                                Control::Abort => {}
                            }
                        }
                    },
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::approval::{parse_line, Approver, ChannelApprover, Decision, Stop};
    use crate::cli::Cli;
    use crate::dispatch::overlay_inherit;
    use crate::inbox::{is_quiet, CommentVersion, ReviewThread};
    use crate::persist::retry_parked;
    use async_trait::async_trait;
    use clap::Parser;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use tokio::sync::{mpsc::unbounded_channel, Notify};
    use tori::{ProgressEvent, TurnRequest, TurnSummary, PROGRESS_CHANNEL_CAP};

    const BRANCH: &str = "feat/pr";
    const PR: u32 = 51;
    const URL: &str = "https://github.com/getkoi/koi/pull/51";
    const THREAD: &str = "PRRT_unseen_kw";
    const REPLY_ID: &str = "PRRC_reply1";
    const REPLY_FENCE: &str = "```reply\nhost will post this\n```\n";

    fn fixture_json(name: &str) -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name);
        fs::read_to_string(&path).unwrap_or_else(|e| panic!("reading {}: {e}", path.display()))
    }

    fn host_reply_as_latest_json() -> String {
        format!(
            r#"{{
          "data": {{
            "repository": {{
              "pullRequest": {{
                "reviewThreads": {{
                  "nodes": [{{
                    "id": "{THREAD}",
                    "isResolved": false,
                    "path": "src/lib.rs",
                    "line": 10,
                    "comments": {{
                      "nodes": [
                        {{
                          "id": "PRRC_kw2",
                          "updatedAt": "2026-08-01T00:00:00Z",
                          "body": "last node is the latest comment",
                          "author": {{ "login": "bob" }}
                        }},
                        {{
                          "id": "{REPLY_ID}",
                          "updatedAt": "2026-08-01T00:05:00Z",
                          "body": "host will post this",
                          "author": {{ "login": "host" }}
                        }}
                      ]
                    }}
                  }}]
                }}
              }}
            }}
          }}
        }}"#
        )
    }

    fn git(dir: &Path, args: &[&str]) {
        let out = Command::new("git")
            .args([
                "-c",
                "user.email=t@example.com",
                "-c",
                "user.name=t",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn git_init(dir: &Path) {
        let init_branch = format!("init.defaultBranch={BRANCH}");
        let out = Command::new("git")
            .args(["-c", &init_branch, "init"])
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git init: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn sha(dir: &Path) -> String {
        head_oid(dir).unwrap()
    }

    fn chmod_exec(path: &Path) {
        let mut perms = fs::metadata(path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(path, perms).unwrap();
    }

    fn write_gh_mock(
        dir: &Path,
        log: &Path,
        threads_json: &Path,
        head_json: &Path,
        reply_json: &Path,
        pr_json: &Path,
    ) -> PathBuf {
        let path = dir.join("mock-gh");
        let script = format!(
            r#"#!/bin/sh
log='{log}'
threads_json='{threads}'
head_json='{head}'
reply_json='{reply}'
pr_json='{pr}'
if [ "$1" = "auth" ]; then
  exit 0
fi
if [ "$1" = "--hostname" ]; then
  echo 'gh: unknown flag --hostname (pass after api)' >&2
  exit 1
fi
input=$(cat)
printf '%s\n' "$*" >> "$log"
printf '%s\n' "$input" >> "$log"
case "$input $* " in
  *addPullRequestReviewThreadReply*)
    cat "$reply_json"
    ;;
  *headRefOid*)
    cat "$head_json"
    ;;
  *reviewThreads*)
    cat "$threads_json"
    ;;
  *headRefName*)
    cat "$pr_json"
    ;;
  *)
    echo '{{"errors":[{{"message":"unexpected gh mock query"}}]}}' >&2
    exit 1
    ;;
esac
"#,
            log = log.display(),
            threads = threads_json.display(),
            head = head_json.display(),
            reply = reply_json.display(),
            pr = pr_json.display(),
        );
        fs::write(&path, script).unwrap();
        chmod_exec(&path);
        path
    }

    struct FakeConnector {
        calls: AtomicUsize,
        commit: AtomicBool,
        fail: AtomicBool,
        is_error: AtomicBool,
        cost_usd: Mutex<Option<f64>>,
        reply: Mutex<String>,
        work: PathBuf,
        head_json: PathBuf,
    }

    impl FakeConnector {
        fn new(work: PathBuf, head_json: PathBuf) -> Self {
            Self {
                calls: AtomicUsize::new(0),
                commit: AtomicBool::new(true),
                fail: AtomicBool::new(false),
                is_error: AtomicBool::new(false),
                cost_usd: Mutex::new(None),
                reply: Mutex::new(REPLY_FENCE.into()),
                work,
                head_json,
            }
        }

        fn calls(&self) -> usize {
            self.calls.load(Ordering::SeqCst)
        }

        fn set_reply(&self, text: &str) {
            *self.reply.lock().unwrap() = text.to_string();
        }

        fn set_commit(&self, commit: bool) {
            self.commit.store(commit, Ordering::SeqCst);
        }
    }

    #[async_trait]
    impl AgentConnector for FakeConnector {
        async fn run_turn(
            &self,
            _req: TurnRequest,
            events: tokio::sync::mpsc::Sender<ProgressEvent>,
        ) -> Result<TurnSummary> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if self.fail.load(Ordering::SeqCst) {
                anyhow::bail!("connector failed");
            }
            if self.commit.load(Ordering::SeqCst) {
                git(&self.work, &["commit", "--allow-empty", "-m", "turn"]);
                let produced = sha(&self.work);
                fs::write(
                    &self.head_json,
                    format!(
                        r#"{{"data":{{"repository":{{"pullRequest":{{"headRefOid":"{produced}"}}}}}}}}"#
                    ),
                )
                .unwrap();
            }
            let text = self.reply.lock().unwrap().clone();
            let _ = events.try_send(ProgressEvent::AgentText(text));
            Ok(TurnSummary {
                is_error: self.is_error.load(Ordering::SeqCst),
                cost_usd: *self.cost_usd.lock().unwrap(),
                ..TurnSummary::default()
            })
        }

        fn for_parallel(&self) -> Box<dyn AgentConnector> {
            Box::new(Self::new(self.work.clone(), self.head_json.clone()))
        }
    }

    struct ScriptedApprover {
        queued: Mutex<Vec<Decision>>,
        stops: Mutex<Vec<Stop>>,
    }

    impl ScriptedApprover {
        fn new(decisions: &[Decision]) -> Self {
            Self {
                queued: Mutex::new(decisions.to_vec()),
                stops: Mutex::new(Vec::new()),
            }
        }

        fn stops(&self) -> Vec<Stop> {
            self.stops.lock().unwrap().clone()
        }

        fn decide_count(&self) -> usize {
            self.stops.lock().unwrap().len()
        }
    }

    impl Approver for ScriptedApprover {
        fn decide(&self, stop: &Stop) -> Result<Decision> {
            self.stops.lock().unwrap().push(stop.clone());
            let mut queued = self.queued.lock().unwrap();
            assert!(
                !queued.is_empty(),
                "unexpected decide for {stop:?} with no scripted decision"
            );
            Ok(queued.remove(0))
        }
    }

    fn event_tx() -> Sender<SupervisorEvent> {
        let (tx, mut rx) = tokio::sync::mpsc::channel(PROGRESS_CHANNEL_CAP);
        tokio::spawn(async move { while rx.recv().await.is_some() {} });
        tx
    }

    struct Fixture {
        work: tempfile::TempDir,
        origin: tempfile::TempDir,
        gh_home: tempfile::TempDir,
        remote: Remote,
        baseline: String,
        watch_path: PathBuf,
    }

    impl Fixture {
        fn new() -> Self {
            let work = tempfile::tempdir().unwrap();
            git_init(work.path());
            git(work.path(), &["commit", "--allow-empty", "-m", "init"]);

            let origin = tempfile::tempdir().unwrap();
            let init_branch = format!("init.defaultBranch={BRANCH}");
            let bare = Command::new("git")
                .args(["-c", &init_branch, "init", "--bare"])
                .current_dir(origin.path())
                .output()
                .unwrap();
            assert!(
                bare.status.success(),
                "git init --bare: {}",
                String::from_utf8_lossy(&bare.stderr)
            );
            let origin_url = origin.path().to_str().unwrap();
            git(work.path(), &["remote", "add", "origin", origin_url]);
            let refspec = format!("HEAD:refs/heads/{BRANCH}");
            git(work.path(), &["push", "origin", &refspec]);

            let gh_home = tempfile::tempdir().unwrap();
            let log = gh_home.path().join("gh.log");
            let threads_json = gh_home.path().join("threads.json");
            let head_json = gh_home.path().join("head.json");
            let reply_json = gh_home.path().join("reply.json");
            let pr_json = gh_home.path().join("pr.json");
            fs::write(&log, "").unwrap();
            fs::write(&threads_json, fixture_json("graphql_mixed.json")).unwrap();
            fs::write(&head_json, "{}").unwrap();
            fs::write(
                &reply_json,
                format!(
                    r#"{{"data":{{"addPullRequestReviewThreadReply":{{"comment":{{"id":"{REPLY_ID}"}}}}}}}}"#
                ),
            )
            .unwrap();
            fs::write(
                &pr_json,
                format!(
                    r#"{{"data":{{"repository":{{"pullRequest":{{"number":{PR},"headRefName":"{BRANCH}","isDraft":false,"url":"{URL}"}}}}}}}}"#
                ),
            )
            .unwrap();
            write_gh_mock(
                gh_home.path(),
                &log,
                &threads_json,
                &head_json,
                &reply_json,
                &pr_json,
            );

            let remote = Remote {
                host: "github.com".into(),
                owner: "getkoi".into(),
                repo: "koi".into(),
            };
            let common = persist::git_common_dir(work.path()).unwrap();
            let watch_path =
                persist::watch_path(&common, &remote.host, &remote.owner, &remote.repo, PR);

            Self {
                baseline: sha(work.path()),
                work,
                origin,
                gh_home,
                remote,
                watch_path,
            }
        }

        fn gh(&self) -> Gh {
            Gh {
                program: self.gh_home.path().join("mock-gh"),
            }
        }

        fn set_threads(&self, json: &str) {
            fs::write(self.gh_home.path().join("threads.json"), json).unwrap();
        }

        fn gh_log(&self) -> String {
            fs::read_to_string(self.gh_home.path().join("gh.log")).unwrap()
        }

        fn origin_sha(&self) -> String {
            let out = Command::new("git")
                .args(["rev-parse", &format!("refs/heads/{BRANCH}")])
                .current_dir(self.origin.path())
                .output()
                .unwrap();
            assert!(out.status.success());
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        }

        fn head_json(&self) -> PathBuf {
            self.gh_home.path().join("head.json")
        }

        fn inherit() -> Inherit {
            Inherit::default()
        }

        fn input<'a>(
            &'a self,
            gh: &'a Gh,
            inherit: &'a Inherit,
            allow_bot: &'a [String],
            check: Option<&'a [String]>,
            max_cost: Option<f64>,
            max_attempts: Option<u32>,
        ) -> StepInput<'a> {
            StepInput {
                work: self.work.path(),
                remote: &self.remote,
                pr: PR,
                url: URL,
                branch: BRANCH,
                gh,
                watch_path: &self.watch_path,
                allow_bot,
                inherit,
                permission: None,
                check,
                max_cost,
                max_attempts,
                guarded: false,
                approver: None,
            }
        }

        fn loaded(&self) -> WatchFile {
            persist::load(&self.watch_path).unwrap()
        }
    }

    fn assert_halted(err: anyhow::Error) -> Halted {
        match err.downcast::<Halted>() {
            Ok(h) => h,
            Err(other) => panic!("expected Halted, got {other}"),
        }
    }

    #[test]
    fn yaml_poll_and_check_apply_when_flags_omit() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("komori.yml"),
            "poll: 15\ncheck: cargo test\nallow_bot:\n  - cursor[bot]\nmax_cost: 3.5\nmax_attempts: 4\npermission: deny-all\n",
        )
        .unwrap();
        let cli = Cli::try_parse_from(["komori", "142"]).unwrap();
        let got = overlay(&cli, dir.path()).unwrap();
        assert_eq!(got.poll, 15);
        assert_eq!(got.check.as_deref(), Some("cargo test"));
        assert_eq!(got.allow_bot, ["cursor[bot]"]);
        assert_eq!(got.max_cost, Some(3.5));
        assert_eq!(got.max_attempts, Some(4));
        assert!(got.permission.is_none());
        assert!(!got.guarded);
    }

    #[test]
    fn check_flag_wins_over_yaml() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("komori.yml"), "check: false\npoll: 15\n").unwrap();
        let cli =
            Cli::try_parse_from(["komori", "142", "--check", "true", "--poll", "60"]).unwrap();
        let got = overlay(&cli, dir.path()).unwrap();
        assert_eq!(got.check.as_deref(), Some("true"));
        assert_eq!(got.poll, 60);
    }

    #[test]
    fn yaml_guarded_is_ignored() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("komori.yml"), "guarded: true\npoll: 9\n").unwrap();
        let cli = Cli::try_parse_from(["komori", "142"]).unwrap();
        let got = overlay(&cli, dir.path()).unwrap();
        assert!(!got.guarded);
        assert_eq!(got.poll, 9);
        assert_eq!(got.theme, ThemeArg::Terminal);
    }

    #[test]
    fn yaml_theme_is_ignored_and_flag_sets_hour() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("komori.yml"), "theme: yoru\npoll: 9\n").unwrap();
        let cli = Cli::try_parse_from(["komori", "142"]).unwrap();
        let got = overlay(&cli, dir.path()).unwrap();
        assert_eq!(got.theme, ThemeArg::Terminal);
        assert_eq!(got.poll, 9);
        let flagged = overlay(
            &Cli::try_parse_from(["komori", "142", "--theme", "yoru"]).unwrap(),
            dir.path(),
        )
        .unwrap();
        assert_eq!(flagged.theme, ThemeArg::Yoru);
    }

    #[test]
    fn overlay_default_theme_is_terminal() {
        let dir = tempfile::tempdir().unwrap();
        let cli = Cli::try_parse_from(["komori", "142"]).unwrap();
        let got = overlay(&cli, dir.path()).unwrap();
        assert_eq!(got.theme, ThemeArg::Terminal);
    }

    #[test]
    fn missing_yaml_is_not_halted() {
        let dir = tempfile::tempdir().unwrap();
        let cli = Cli::try_parse_from(["komori", "142"]).unwrap();
        let got = overlay(&cli, dir.path()).unwrap();
        assert_eq!(got.poll, 60);
        assert_eq!(got.check, None);
        assert!(got.allow_bot.is_empty());
        assert_eq!(got.max_cost, None);
        assert_eq!(got.max_attempts, None);
    }

    #[test]
    fn unreadable_yaml_is_halted() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("komori.yml"), "poll: [\n").unwrap();
        let cli = Cli::try_parse_from(["komori", "142"]).unwrap();
        let err = overlay(&cli, dir.path()).unwrap_err();
        let h = assert_halted(err);
        assert!(h.reason.contains("unreadable YAML"), "{}", h.reason);
    }

    #[test]
    fn allow_bot_flag_replaces_yaml() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("komori.yml"),
            "allow_bot:\n  - cursor[bot]\n",
        )
        .unwrap();
        let cli = Cli::try_parse_from(["komori", "1", "--allow-bot", "other[bot]"]).unwrap();
        let got = overlay(&cli, dir.path()).unwrap();
        assert_eq!(got.allow_bot, ["other[bot]"]);
    }

    #[test]
    fn komori_yml_does_not_read_koi_config() {
        let dir = tempfile::tempdir().unwrap();
        let koi = dir.path().join(".koi").join("run");
        fs::create_dir_all(&koi).unwrap();
        fs::write(
            koi.join("config.yml"),
            "agent: cursor\npermission: deny-all\nbuild:\n  max_iters: 3\n",
        )
        .unwrap();
        fs::write(dir.path().join("komori.yml"), "poll: 9\n").unwrap();
        let cli = Cli::try_parse_from(["komori", "1"]).unwrap();
        let got = overlay(&cli, dir.path()).unwrap();
        assert_eq!(got.poll, 9);
        assert!(got.permission.is_none());
    }

    #[test]
    fn inherit_koi_still_copies_only_three_keys() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.yml");
        fs::write(
            &path,
            "agent: cursor\nmodel: opus\neffort: high\npermission: deny-all\nbuild:\n  max_iters: 3\n",
        )
        .unwrap();
        let got = crate::dispatch::inherit_koi(&path).unwrap();
        assert_eq!(got.agent.as_deref(), Some("cursor"));
        assert_eq!(got.model.as_deref(), Some("opus"));
        assert_eq!(got.effort.as_deref(), Some("high"));
        let over = overlay_inherit(got, None, None, None);
        let req = turn_request(
            dir.path(),
            &over.agent_or_default(),
            over.model,
            over.effort,
            "hi".into(),
        )
        .unwrap();
        assert!(matches!(req.permission, PermissionMode::ApproveAll));
        assert!(req.session_options.is_empty());
        assert!(req.resume_session_id.is_none());
        assert!(req.live_session_path.is_none());
    }

    #[test]
    fn resolve_check_flag_is_bash_lc() {
        let dir = tempfile::tempdir().unwrap();
        let argv = resolve_check(Some("cargo test --workspace"), dir.path())
            .unwrap()
            .unwrap();
        assert_eq!(argv, ["bash", "-lc", "cargo test --workspace"]);
    }

    #[test]
    fn resolve_check_sensors_filename_order() {
        let dir = tempfile::tempdir().unwrap();
        let sensors = dir.path().join(".koi").join("sensors");
        fs::create_dir_all(&sensors).unwrap();
        fs::write(sensors.join("20-b.sh"), "#!/bin/sh\nexit 0\n").unwrap();
        fs::write(sensors.join("10-a.sh"), "#!/bin/sh\nexit 0\n").unwrap();
        fs::write(sensors.join(".hidden.sh"), "#!/bin/sh\nexit 1\n").unwrap();
        fs::create_dir(sensors.join("dir.sh")).unwrap();
        let argv = resolve_check(None, dir.path()).unwrap().unwrap();
        assert_eq!(argv[0], "bash");
        assert_eq!(argv[1], "-c");
        let body = &argv[2];
        assert!(body.starts_with("set -e\n"), "{body}");
        let pos10 = body.find("10-a.sh").expect(body);
        let pos20 = body.find("20-b.sh").expect(body);
        assert!(pos10 < pos20, "{body}");
        assert!(!body.contains(".hidden.sh"), "{body}");
        assert!(!body.contains("dir.sh"), "{body}");
    }

    #[test]
    fn resolve_check_missing_sensors_is_none() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(resolve_check(None, dir.path()).unwrap(), None);
    }

    #[test]
    fn resolve_check_flag_skips_sensors() {
        let dir = tempfile::tempdir().unwrap();
        let sensors = dir.path().join(".koi").join("sensors");
        fs::create_dir_all(&sensors).unwrap();
        fs::write(sensors.join("10-fail.sh"), "#!/bin/sh\nexit 1\n").unwrap();
        let argv = resolve_check(Some("true"), dir.path()).unwrap().unwrap();
        assert_eq!(argv, ["bash", "-lc", "true"]);
    }

    #[test]
    fn headless_lines_obey_design() {
        let quiet = format_header("claude", None, 0.0, 142, &HeaderStatus::Quiet { parked: 3 });
        assert!(quiet.contains("QUIET · 3 parked"), "{quiet}");
        assert!(!quiet.to_lowercase().contains("done"), "{quiet}");
        assert!(!quiet.contains("merge-ready"), "{quiet}");
        assert!(!quiet.contains("yoru"), "{quiet}");
        let zero = format_header(
            "claude",
            Some("opus"),
            1.5,
            142,
            &HeaderStatus::Quiet { parked: 0 },
        );
        assert!(zero.contains("QUIET"), "{zero}");
        assert!(!zero.contains("parked"), "{zero}");
        assert!(!zero.contains("WORKING"), "{zero}");
        let working = format_header("claude", None, 0.0, 1, &HeaderStatus::Working);
        assert!(working.contains("WORKING"), "{working}");
        assert_eq!(
            format_event(&SupervisorEvent::HostVerify).as_deref(),
            Some("host  verify")
        );
        assert_eq!(
            format_event(&SupervisorEvent::HostCheck).as_deref(),
            Some("host  check")
        );
        assert_eq!(
            format_event(&SupervisorEvent::HostPublish).as_deref(),
            Some("host  publish (uncancellable)")
        );
        assert_eq!(
            format_event(&SupervisorEvent::HostFfPush).as_deref(),
            Some("host  ff-push")
        );
        assert_eq!(
            format_event(&SupervisorEvent::HostOid {
                detail: "abc123".into()
            })
            .as_deref(),
            Some("host  oid abc123")
        );
        assert_eq!(
            format_event(&SupervisorEvent::HostReply).as_deref(),
            Some("host  reply")
        );
        assert_eq!(
            format_event(&SupervisorEvent::HostLog("remote: counting".into())).as_deref(),
            Some("remote: counting")
        );
        assert_eq!(
            format_event(&SupervisorEvent::Watching).as_deref(),
            Some("watching")
        );
        let watching = format_event(&SupervisorEvent::Watching).unwrap();
        assert!(!watching.contains("done"));
        assert!(!watching.contains("complete"));
        assert!(!watching.contains("merge-ready"));
        let dispatch = format_event(&SupervisorEvent::Awaiting(Stop::Dispatch {
            id: "PRRT_1".into(),
            path: None,
        }))
        .unwrap();
        assert_eq!(dispatch, "guarded  dispatch  PRRT_1");
        assert!(!dispatch.contains("done"));
        assert!(!dispatch.contains("yoru"));
        let publish = format_event(&SupervisorEvent::Awaiting(Stop::Publish {
            id: "PRRT_1".into(),
            produced_commit: "abc".into(),
            body: "draft".into(),
        }))
        .unwrap();
        assert_eq!(publish, "guarded  publish  PRRT_1");
        assert!(!publish.contains("done"));
        assert!(!publish.contains("yoru"));
        assert!(!publish.contains("complete"));
        assert!(!publish.contains("merge-ready"));
        assert!(format_event(&SupervisorEvent::TurnLive(true)).is_none());
        assert!(format_event(&SupervisorEvent::TurnLive(false)).is_none());
    }

    #[test]
    fn production_source_has_no_yokai_or_exit_on_quiet() {
        let src = include_str!("watch.rs");
        let code = src.split("#[cfg(test)]").next().unwrap();
        assert!(!code.contains("PhaseStarted"));
        assert!(!code.contains("ActStarted"));
        assert!(!code.contains("SensorResult"));
        assert!(!code.contains("JudgeStarted"));
        assert!(!code.contains("GateStarted"));
        assert!(!code.contains("process::exit"));
        assert!(!code.contains("yokai::"));
        assert!(!code.contains("bind_live_session"));
        assert!(!code.contains("auth_probe"));
        assert!(!code.contains("resolveReviewThread"));
        let code = src.split("#[cfg(test)]").next().unwrap();
        assert!(!code.contains("PhaseStarted"));
        assert!(!code.contains("ActStarted"));
        assert!(!code.contains("SensorResult"));
        assert!(!code.contains("JudgeStarted"));
        assert!(!code.contains("GateStarted"));
        assert!(!code.contains("process::exit"));
        assert!(!code.contains("yokai::"));
        assert!(!code.contains("bind_live_session"));
        assert!(!code.contains("auth_probe"));
        assert!(!code.contains("resolveReviewThread"));
        let dispatch = include_str!("dispatch.rs");
        let dispatch_code = dispatch.split("#[cfg(test)]").next().unwrap();
        assert!(!dispatch_code.contains("run_turn"));
        let cargo = include_str!("../Cargo.toml");
        assert!(!cargo.contains("yokai"));
        assert!(!cargo.contains("tachyonfx"));
    }

    #[tokio::test]
    async fn same_body_after_replied_does_not_dispatch_again() {
        let fx = Fixture::new();
        let fake = FakeConnector::new(fx.work.path().to_path_buf(), fx.head_json());
        let gh = fx.gh();
        let inherit = Fixture::inherit();
        let none: [String; 0] = [];
        let check = resolve_check(Some("true"), fx.work.path()).unwrap();
        let input = fx.input(&gh, &inherit, &none, check.as_deref(), None, None);
        let mut spent = 0.0;
        let first = step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        assert_eq!(first, StepOutcome::Progressed);
        assert_eq!(fake.calls(), 1);
        let rec = &fx.loaded().threads[THREAD];
        assert_eq!(rec.state, ThreadState::Replied);
        assert_eq!(fx.origin_sha(), sha(fx.work.path()));
        assert!(fx.gh_log().contains("addPullRequestReviewThreadReply"));

        fx.set_threads(&host_reply_as_latest_json());
        let second = step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        assert!(matches!(second, StepOutcome::Quiet { .. }), "{second:?}");
        assert_eq!(fake.calls(), 1);
    }

    #[tokio::test]
    async fn host_reply_as_latest_comment_does_not_start_another_turn() {
        let fx = Fixture::new();
        let fake = FakeConnector::new(fx.work.path().to_path_buf(), fx.head_json());
        let gh = fx.gh();
        let inherit = Fixture::inherit();
        let none: [String; 0] = [];
        let check = resolve_check(Some("true"), fx.work.path()).unwrap();
        let input = fx.input(&gh, &inherit, &none, check.as_deref(), None, None);
        let mut spent = 0.0;
        let first = step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        assert_eq!(first, StepOutcome::Progressed);
        assert_eq!(fake.calls(), 1);
        assert_eq!(fx.loaded().threads[THREAD].state, ThreadState::Replied);
        assert_eq!(
            fx.loaded().threads[THREAD].reply_id.as_deref(),
            Some(REPLY_ID)
        );
        assert_eq!(fx.loaded().threads[THREAD].seen_comment_id, REPLY_ID);

        fx.set_threads(&host_reply_as_latest_json());
        let second = step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        assert!(
            matches!(second, StepOutcome::Quiet { parked: 0 }),
            "{second:?}"
        );
        assert_eq!(fake.calls(), 1);
    }

    #[tokio::test]
    async fn red_check_parks_without_push_or_reply() {
        let fx = Fixture::new();
        let fake = FakeConnector::new(fx.work.path().to_path_buf(), fx.head_json());
        let gh = fx.gh();
        let inherit = Fixture::inherit();
        let none: [String; 0] = [];
        let check = resolve_check(Some("false"), fx.work.path()).unwrap();
        let input = fx.input(&gh, &inherit, &none, check.as_deref(), None, None);
        let mut spent = 0.0;
        let got = step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        assert_eq!(got, StepOutcome::Progressed);
        assert_eq!(fake.calls(), 1);
        assert_eq!(fx.loaded().threads[THREAD].state, ThreadState::Parked);
        assert_eq!(
            fx.loaded().threads[THREAD].reason.as_deref(),
            Some("red check")
        );
        assert_eq!(fx.origin_sha(), fx.baseline);
        assert!(!fx.gh_log().contains("addPullRequestReviewThreadReply"));
    }

    #[tokio::test]
    async fn sensors_red_check_parks_without_push() {
        let fx = Fixture::new();
        let sensors = fx.work.path().join(".koi").join("sensors");
        fs::create_dir_all(&sensors).unwrap();
        let script = sensors.join("10-fail.sh");
        fs::write(&script, "#!/bin/sh\nexit 1\n").unwrap();
        chmod_exec(&script);
        git(fx.work.path(), &["add", "-A"]);
        git(fx.work.path(), &["commit", "-m", "sensors"]);
        let fake = FakeConnector::new(fx.work.path().to_path_buf(), fx.head_json());
        let gh = fx.gh();
        let inherit = Fixture::inherit();
        let none: [String; 0] = [];
        let check = resolve_check(None, fx.work.path()).unwrap();
        assert!(check.is_some());
        let input = fx.input(&gh, &inherit, &none, check.as_deref(), None, None);
        let mut spent = 0.0;
        step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        assert_eq!(fx.loaded().threads[THREAD].state, ThreadState::Parked);
        assert_eq!(fx.origin_sha(), fx.baseline);
        assert!(!fx.gh_log().contains("addPullRequestReviewThreadReply"));
    }

    #[tokio::test]
    async fn parked_only_stays_quiet_and_does_not_exit() {
        let fx = Fixture::new();
        let mut watch = WatchFile::new("github.com", "getkoi", "koi", PR);
        watch.threads.insert(
            THREAD.into(),
            ThreadRecord {
                state: ThreadState::Parked,
                seen_comment_id: "PRRC_kw2".into(),
                seen_updated_at: "2026-08-01T00:00:00Z".into(),
                baseline_oid: None,
                attempt: 1,
                produced_commit: None,
                reply_id: None,
                reply_draft: None,
                reason: Some("no commit".into()),
                last_host_step: Some("verify".into()),
            },
        );
        persist::save(&fx.watch_path, &watch).unwrap();

        let fake = FakeConnector::new(fx.work.path().to_path_buf(), fx.head_json());
        fake.set_commit(false);
        let gh = fx.gh();
        let inherit = Fixture::inherit();
        let none: [String; 0] = [];
        let input = fx.input(&gh, &inherit, &none, None, None, None);
        let mut spent = 0.0;
        let a = step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        let b = step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        assert_eq!(a, StepOutcome::Quiet { parked: 1 });
        assert_eq!(b, StepOutcome::Quiet { parked: 1 });
        assert_eq!(fake.calls(), 0);
        let threads = fetch_review_threads(&gh, &fx.remote, PR).unwrap();
        let classified = classify(&threads, &fx.loaded());
        assert!(is_quiet(&classified));
        assert!(parked_count(&classified) > 0);
    }

    #[tokio::test]
    async fn bot_skip_persists_parked_without_a_turn() {
        let fx = Fixture::new();
        fx.set_threads(
            r#"{
          "data": {
            "repository": {
              "pullRequest": {
                "reviewThreads": {
                  "nodes": [{
                    "id": "PRRT_bot",
                    "isResolved": false,
                    "path": "x.rs",
                    "line": 1,
                    "comments": {
                      "nodes": [{
                        "id": "PRRC_bot",
                        "updatedAt": "2026-08-01T00:00:00Z",
                        "body": "from a bot",
                        "author": {
                          "__typename": "Bot",
                          "login": "dependabot[bot]"
                        }
                      }]
                    }
                  }]
                }
              }
            }
          }
        }"#,
        );
        let fake = FakeConnector::new(fx.work.path().to_path_buf(), fx.head_json());
        let gh = fx.gh();
        let inherit = Fixture::inherit();
        let none: [String; 0] = [];
        let input = fx.input(&gh, &inherit, &none, None, None, None);
        let mut spent = 0.0;
        let got = step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        assert_eq!(got, StepOutcome::Progressed);
        assert_eq!(fake.calls(), 0);
        let rec = &fx.loaded().threads["PRRT_bot"];
        assert_eq!(rec.state, ThreadState::Parked);
        assert_eq!(rec.reason.as_deref(), Some("bot"));
        assert_eq!(rec.attempt, 0);
    }

    #[tokio::test]
    async fn max_attempts_parks_second_unseen_without_another_turn() {
        let fx = Fixture::new();
        let fake = FakeConnector::new(fx.work.path().to_path_buf(), fx.head_json());
        fake.set_reply("no fence");
        fake.set_commit(false);
        let gh = fx.gh();
        let inherit = Fixture::inherit();
        let none: [String; 0] = [];
        let input = fx.input(&gh, &inherit, &none, None, None, Some(1));
        let mut spent = 0.0;
        step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        assert_eq!(fake.calls(), 1);
        assert_eq!(fx.loaded().threads[THREAD].attempt, 1);
        assert_eq!(fx.loaded().threads[THREAD].state, ThreadState::Parked);

        fx.set_threads(&fixture_json("graphql_new_comment.json"));
        let second = step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        assert_eq!(second, StepOutcome::Progressed);
        assert_eq!(fake.calls(), 1);
        let rec = &fx.loaded().threads[THREAD];
        assert_eq!(rec.state, ThreadState::Parked);
        assert_eq!(rec.attempt, 1);
        assert_eq!(rec.seen_comment_id, "PRRC_kw3");
    }

    #[tokio::test]
    async fn max_cost_halts_watch_before_the_next_turn() {
        let fx = Fixture::new();
        let fake = FakeConnector::new(fx.work.path().to_path_buf(), fx.head_json());
        let gh = fx.gh();
        let inherit = Fixture::inherit();
        let none: [String; 0] = [];
        let input = fx.input(&gh, &inherit, &none, None, Some(0.0), None);
        let mut spent = 0.0;
        let err = step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap_err();
        let h = assert_halted(err);
        assert!(h.reason.contains("cost ceiling"), "{}", h.reason);
        assert_eq!(fake.calls(), 0);
        assert!(!fx.watch_path.exists() || !fx.loaded().threads.contains_key(THREAD));
    }

    #[tokio::test]
    async fn empty_reply_parks_without_publish() {
        let fx = Fixture::new();
        let fake = FakeConnector::new(fx.work.path().to_path_buf(), fx.head_json());
        fake.set_reply("no fence");
        fake.set_commit(true);
        let gh = fx.gh();
        let inherit = Fixture::inherit();
        let none: [String; 0] = [];
        let input = fx.input(&gh, &inherit, &none, None, None, None);
        let mut spent = 0.0;
        step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        assert_eq!(fx.loaded().threads[THREAD].state, ThreadState::Parked);
        assert_eq!(fx.origin_sha(), fx.baseline);
        assert!(!fx.gh_log().contains("addPullRequestReviewThreadReply"));
    }

    fn guarded<'a>(
        fx: &'a Fixture,
        gh: &'a Gh,
        inherit: &'a Inherit,
        allow_bot: &'a [String],
        check: Option<&'a [String]>,
        approver: &'a dyn Approver,
    ) -> StepInput<'a> {
        let mut input = fx.input(gh, inherit, allow_bot, check, None, None);
        input.guarded = true;
        input.approver = Some(approver);
        input
    }

    #[test]
    fn clap_flag_sets_overlay_guarded() {
        let dir = tempfile::tempdir().unwrap();
        let cli = Cli::try_parse_from(["komori", "142", "--guarded"]).unwrap();
        let got = overlay(&cli, dir.path()).unwrap();
        assert!(got.guarded);
        let bare = overlay(&Cli::try_parse_from(["komori", "142"]).unwrap(), dir.path()).unwrap();
        assert!(!bare.guarded);
    }

    #[tokio::test]
    async fn guarded_deny_publish_skips_push_and_reply() {
        let fx = Fixture::new();
        let fake = FakeConnector::new(fx.work.path().to_path_buf(), fx.head_json());
        let approver = ScriptedApprover::new(&[Decision::Approve, Decision::Deny]);
        let gh = fx.gh();
        let inherit = Fixture::inherit();
        let none: [String; 0] = [];
        let check = resolve_check(Some("true"), fx.work.path()).unwrap();
        let input = guarded(&fx, &gh, &inherit, &none, check.as_deref(), &approver);
        let mut spent = 0.0;
        let got = step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        assert_eq!(got, StepOutcome::Progressed);
        assert_eq!(fake.calls(), 1);
        assert_eq!(fx.loaded().threads[THREAD].state, ThreadState::Parked);
        assert_eq!(fx.origin_sha(), fx.baseline);
        assert!(!fx.gh_log().contains("addPullRequestReviewThreadReply"));
        let stops = approver.stops();
        assert!(
            matches!(stops.get(1), Some(Stop::Publish { id, .. }) if id == THREAD),
            "{stops:?}"
        );
    }

    #[tokio::test]
    async fn guarded_deny_dispatch_does_not_run_turn_and_second_step_is_quiet() {
        let fx = Fixture::new();
        let fake = FakeConnector::new(fx.work.path().to_path_buf(), fx.head_json());
        let approver = ScriptedApprover::new(&[Decision::Deny]);
        let gh = fx.gh();
        let inherit = Fixture::inherit();
        let none: [String; 0] = [];
        let input = guarded(&fx, &gh, &inherit, &none, None, &approver);
        let mut spent = 0.0;
        let first = step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        assert_eq!(first, StepOutcome::Progressed);
        assert_eq!(fake.calls(), 0);
        let rec = &fx.loaded().threads[THREAD];
        assert_eq!(rec.state, ThreadState::Parked);
        assert_eq!(rec.attempt, 0);
        assert!(
            matches!(approver.stops().as_slice(), [Stop::Dispatch { id, .. }] if id == THREAD),
            "{:?}",
            approver.stops()
        );

        let second = step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        assert!(matches!(second, StepOutcome::Quiet { .. }), "{second:?}");
        assert_eq!(fake.calls(), 0);
        assert_eq!(approver.decide_count(), 1);
    }

    #[tokio::test]
    async fn guarded_approve_both_replies_and_pushes() {
        let fx = Fixture::new();
        let fake = FakeConnector::new(fx.work.path().to_path_buf(), fx.head_json());
        let approver = ScriptedApprover::new(&[Decision::Approve, Decision::Approve]);
        let gh = fx.gh();
        let inherit = Fixture::inherit();
        let none: [String; 0] = [];
        let check = resolve_check(Some("true"), fx.work.path()).unwrap();
        let input = guarded(&fx, &gh, &inherit, &none, check.as_deref(), &approver);
        let mut spent = 0.0;
        let got = step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        assert_eq!(got, StepOutcome::Progressed);
        assert_eq!(fake.calls(), 1);
        let rec = &fx.loaded().threads[THREAD];
        assert_eq!(rec.state, ThreadState::Replied);
        assert_eq!(fx.origin_sha(), sha(fx.work.path()));
        assert!(fx.gh_log().contains("addPullRequestReviewThreadReply"));
        let stops = approver.stops();
        assert!(
            matches!(
                stops.as_slice(),
                [Stop::Dispatch { id: d, .. }, Stop::Publish { id: p, .. }]
                    if d == THREAD && p == THREAD
            ),
            "{stops:?}"
        );
    }

    #[tokio::test]
    async fn autonomous_does_not_call_approver() {
        let fx = Fixture::new();
        let fake = FakeConnector::new(fx.work.path().to_path_buf(), fx.head_json());
        let approver = ScriptedApprover::new(&[]);
        let gh = fx.gh();
        let inherit = Fixture::inherit();
        let none: [String; 0] = [];
        let check = resolve_check(Some("true"), fx.work.path()).unwrap();
        let mut input = fx.input(&gh, &inherit, &none, check.as_deref(), None, None);
        input.approver = Some(&approver);
        assert!(!input.guarded);
        let mut spent = 0.0;
        let first = step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        assert_eq!(first, StepOutcome::Progressed);
        assert_eq!(fx.loaded().threads[THREAD].state, ThreadState::Replied);
        assert_eq!(approver.decide_count(), 0);
    }

    #[tokio::test]
    async fn guarded_red_check_parks_with_no_publish_stop() {
        let fx = Fixture::new();
        let fake = FakeConnector::new(fx.work.path().to_path_buf(), fx.head_json());
        let approver = ScriptedApprover::new(&[Decision::Approve]);
        let gh = fx.gh();
        let inherit = Fixture::inherit();
        let none: [String; 0] = [];
        let check = resolve_check(Some("false"), fx.work.path()).unwrap();
        let input = guarded(&fx, &gh, &inherit, &none, check.as_deref(), &approver);
        let mut spent = 0.0;
        let got = step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        assert_eq!(got, StepOutcome::Progressed);
        assert_eq!(fake.calls(), 1);
        assert_eq!(fx.loaded().threads[THREAD].state, ThreadState::Parked);
        assert_eq!(fx.origin_sha(), fx.baseline);
        assert!(!fx.gh_log().contains("addPullRequestReviewThreadReply"));
        assert!(
            matches!(approver.stops().as_slice(), [Stop::Dispatch { .. }]),
            "{:?}",
            approver.stops()
        );
    }

    #[tokio::test]
    async fn guarded_empty_reply_parks_with_no_publish_stop() {
        let fx = Fixture::new();
        let fake = FakeConnector::new(fx.work.path().to_path_buf(), fx.head_json());
        fake.set_reply("no fence");
        fake.set_commit(true);
        let approver = ScriptedApprover::new(&[Decision::Approve]);
        let gh = fx.gh();
        let inherit = Fixture::inherit();
        let none: [String; 0] = [];
        let input = guarded(&fx, &gh, &inherit, &none, None, &approver);
        let mut spent = 0.0;
        step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        assert_eq!(fx.loaded().threads[THREAD].state, ThreadState::Parked);
        assert_eq!(fx.origin_sha(), fx.baseline);
        assert!(!fx.gh_log().contains("addPullRequestReviewThreadReply"));
        assert!(
            matches!(approver.stops().as_slice(), [Stop::Dispatch { .. }]),
            "{:?}",
            approver.stops()
        );
    }

    fn sample_rec(state: ThreadState, comment_id: &str, updated_at: &str) -> ThreadRecord {
        ThreadRecord {
            state,
            seen_comment_id: comment_id.into(),
            seen_updated_at: updated_at.into(),
            baseline_oid: None,
            attempt: 1,
            produced_commit: None,
            reply_id: None,
            reply_draft: None,
            reason: None,
            last_host_step: None,
        }
    }

    #[test]
    fn retry_parked_matching_version_stays_unseen_so_next_thread_picks_it() {
        let mut watch = WatchFile::new("github.com", "getkoi", "koi", 51);
        watch.threads.insert(
            "p1".into(),
            sample_rec(ThreadState::Parked, "c1", "2026-08-01T00:00:00Z"),
        );
        watch.threads.insert(
            "p2".into(),
            sample_rec(ThreadState::Parked, "c2", "2026-08-01T00:00:00Z"),
        );
        watch.threads.insert(
            "p3".into(),
            sample_rec(ThreadState::Parked, "c3", "2026-08-01T00:00:00Z"),
        );
        watch.threads.insert(
            "h1".into(),
            sample_rec(ThreadState::Halted, "c4", "2026-08-01T00:00:00Z"),
        );
        assert_eq!(retry_parked(&mut watch), 3);
        assert_eq!(watch.threads["p1"].state, ThreadState::Unseen);
        assert_eq!(watch.threads["h1"].state, ThreadState::Halted);

        let threads = vec![ReviewThread {
            id: "p1".into(),
            is_resolved: false,
            path: Some("src/lib.rs".into()),
            line: Some(1),
            latest: Some(CommentVersion {
                id: "c1".into(),
                updated_at: "2026-08-01T00:00:00Z".into(),
                body: "please fix this".into(),
                author_login: Some("alice".into()),
                author_typename: Some("User".into()),
            }),
        }];
        let got = classify(&threads, &watch);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].state, ThreadState::Unseen);
        assert_eq!(next_thread(&got).unwrap().id, "p1");
        let rows = inbox_rows(&got, &watch);
        assert_eq!(rows[0].subject, "please fix this");
        assert_eq!(
            format_event(&SupervisorEvent::Inbox(rows.clone())).as_deref(),
            Some("inbox p1 src/lib.rs unseen")
        );
        assert!(!format_event(&SupervisorEvent::Inbox(rows))
            .unwrap()
            .contains("please fix"));
    }

    struct HangConnector {
        entered: Arc<Notify>,
    }

    #[async_trait]
    impl AgentConnector for HangConnector {
        async fn run_turn(
            &self,
            _req: TurnRequest,
            _events: tokio::sync::mpsc::Sender<ProgressEvent>,
        ) -> Result<TurnSummary> {
            self.entered.notify_one();
            std::future::pending::<()>().await;
            unreachable!()
        }

        fn for_parallel(&self) -> Box<dyn AgentConnector> {
            Box::new(Self {
                entered: self.entered.clone(),
            })
        }
    }

    #[tokio::test]
    async fn control_abort_parks_in_flight_turn_without_publish() {
        let fx = Fixture::new();
        let hang = HangConnector {
            entered: Arc::new(Notify::new()),
        };
        let entered = hang.entered.clone();
        let gh = fx.gh();
        let inherit = Fixture::inherit();
        let none: [String; 0] = [];
        let input = fx.input(&gh, &inherit, &none, None, None, None);
        let (ctrl_tx, mut ctrl_rx) = unbounded_channel();
        let mut deferred = Vec::new();
        let mut spent = 0.0;
        let step = step_once_ctrl(
            &hang,
            &input,
            &mut spent,
            event_tx(),
            Some(&mut ctrl_rx),
            &mut deferred,
        );
        tokio::pin!(step);
        tokio::select! {
            _ = entered.notified() => {}
            early = &mut step => panic!("step finished before abort: {early:?}"),
            _ = tokio::time::sleep(Duration::from_secs(5)) => panic!("run_turn never started"),
        }
        ctrl_tx.send(Control::Abort).unwrap();
        let got = step.await.unwrap();
        assert_eq!(got, StepOutcome::Progressed);
        assert_eq!(fx.loaded().threads[THREAD].state, ThreadState::Parked);
        assert_eq!(fx.origin_sha(), fx.baseline);
        assert!(!fx.gh_log().contains("addPullRequestReviewThreadReply"));
        assert!(!fx.gh_log().contains("git push"));
    }

    fn two_unseen_threads_json() -> String {
        r#"{
  "data": {
    "repository": {
      "pullRequest": {
        "reviewThreads": {
          "nodes": [
            {
              "id": "PRRT_unseen_kw",
              "isResolved": false,
              "path": "src/lib.rs",
              "line": 10,
              "comments": {
                "nodes": [
                  {
                    "id": "PRRC_kw2",
                    "updatedAt": "2026-08-01T00:00:00Z",
                    "body": "last node is the latest comment",
                    "author": { "login": "bob" }
                  }
                ]
              }
            },
            {
              "id": "PRRT_unseen_b",
              "isResolved": false,
              "path": "src/b.rs",
              "line": 2,
              "comments": {
                "nodes": [
                  {
                    "id": "PRRC_b1",
                    "updatedAt": "2026-08-01T00:00:00Z",
                    "body": "second unseen",
                    "author": { "login": "bob" }
                  }
                ]
              }
            }
          ]
        }
      }
    }
  }
}"#
        .into()
    }

    #[tokio::test]
    async fn leftover_abort_after_turn_does_not_cancel_next_run_turn() {
        let fx = Fixture::new();
        fx.set_threads(&two_unseen_threads_json());
        let fake = FakeConnector::new(fx.work.path().to_path_buf(), fx.head_json());
        let gh = fx.gh();
        let inherit = Fixture::inherit();
        let none: [String; 0] = [];
        let check = resolve_check(Some("true"), fx.work.path()).unwrap();
        let input = fx.input(&gh, &inherit, &none, check.as_deref(), None, None);
        let (ctrl_tx, mut ctrl_rx) = unbounded_channel();
        let mut deferred = Vec::new();
        let mut spent = 0.0;
        let first = step_once_ctrl(
            &fake,
            &input,
            &mut spent,
            event_tx(),
            Some(&mut ctrl_rx),
            &mut deferred,
        )
        .await
        .unwrap();
        assert_eq!(first, StepOutcome::Progressed);
        assert_eq!(fx.loaded().threads[THREAD].state, ThreadState::Working);
        assert!(fx.loaded().threads[THREAD].reply_draft.is_some());
        ctrl_tx.send(Control::Abort).unwrap();

        let hang = HangConnector {
            entered: Arc::new(Notify::new()),
        };
        let entered = hang.entered.clone();
        let step = step_once_ctrl(
            &hang,
            &input,
            &mut spent,
            event_tx(),
            Some(&mut ctrl_rx),
            &mut deferred,
        );
        tokio::pin!(step);
        tokio::select! {
            _ = entered.notified() => {}
            early = &mut step => panic!("leftover Abort cancelled the next turn: {early:?}"),
            _ = tokio::time::sleep(Duration::from_secs(5)) => panic!("run_turn never started"),
        }
        ctrl_tx.send(Control::Abort).unwrap();
        let got = step.await.unwrap();
        assert_eq!(got, StepOutcome::Progressed);
        assert_eq!(fx.loaded().threads[THREAD].state, ThreadState::Replied);
        assert_eq!(
            fx.loaded().threads["PRRT_unseen_b"].state,
            ThreadState::Parked
        );
    }

    #[tokio::test]
    async fn inbox_reemits_working_and_turn_live_is_silent() {
        let fx = Fixture::new();
        let fake = FakeConnector::new(fx.work.path().to_path_buf(), fx.head_json());
        let gh = fx.gh();
        let inherit = Fixture::inherit();
        let none: [String; 0] = [];
        let check = resolve_check(Some("true"), fx.work.path()).unwrap();
        let input = fx.input(&gh, &inherit, &none, check.as_deref(), None, None);
        let (tx, mut rx) = tokio::sync::mpsc::channel(PROGRESS_CHANNEL_CAP);
        let mut spent = 0.0;
        step_once(&fake, &input, &mut spent, tx).await.unwrap();
        let mut saw_working = false;
        let mut saw_turn_live = false;
        while let Ok(ev) = rx.try_recv() {
            match &ev {
                SupervisorEvent::Inbox(rows) => {
                    if rows
                        .iter()
                        .any(|r| r.id == THREAD && r.state == ThreadState::Working)
                    {
                        saw_working = true;
                    }
                }
                SupervisorEvent::TurnLive(true) => saw_turn_live = true,
                SupervisorEvent::TurnLive(_) => {}
                _ => {}
            }
            assert!(format_event(&ev)
                .map(|s| !s.contains("done") && !s.contains("merge-ready"))
                .unwrap_or(true));
        }
        assert!(saw_working, "inbox must show working during the live turn");
        assert!(saw_turn_live);
    }

    #[tokio::test]
    async fn channel_approver_deny_publish_matches_p6() {
        let fx = Fixture::new();
        let fake = FakeConnector::new(fx.work.path().to_path_buf(), fx.head_json());
        let (approver, tx) = ChannelApprover::pair();
        std::thread::spawn(move || {
            tx.send(parse_line("y")).unwrap();
            tx.send(parse_line("n")).unwrap();
        });
        let gh = fx.gh();
        let inherit = Fixture::inherit();
        let none: [String; 0] = [];
        let check = resolve_check(Some("true"), fx.work.path()).unwrap();
        let input = guarded(&fx, &gh, &inherit, &none, check.as_deref(), &approver);
        let mut spent = 0.0;
        let got = step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        assert_eq!(got, StepOutcome::Progressed);
        assert_eq!(fake.calls(), 1);
        assert_eq!(fx.loaded().threads[THREAD].state, ThreadState::Parked);
        assert_eq!(fx.origin_sha(), fx.baseline);
        assert!(!fx.gh_log().contains("addPullRequestReviewThreadReply"));
    }

    #[tokio::test]
    async fn autonomous_path_never_calls_channel_approver() {
        let fx = Fixture::new();
        let fake = FakeConnector::new(fx.work.path().to_path_buf(), fx.head_json());
        let (approver, tx) = ChannelApprover::pair();
        drop(tx);
        let gh = fx.gh();
        let inherit = Fixture::inherit();
        let none: [String; 0] = [];
        let check = resolve_check(Some("true"), fx.work.path()).unwrap();
        let mut input = fx.input(&gh, &inherit, &none, check.as_deref(), None, None);
        input.approver = Some(&approver);
        assert!(!input.guarded);
        let mut spent = 0.0;
        let got = step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        assert_eq!(got, StepOutcome::Progressed);
        assert_eq!(fx.loaded().threads[THREAD].state, ThreadState::Replied);
    }

    fn reply_mutations(log: &str) -> usize {
        log.matches("addPullRequestReviewThreadReply").count()
    }

    fn leftover_rec(
        fx: &Fixture,
        state: ThreadState,
        draft: Option<&str>,
        produced: Option<&str>,
    ) -> ThreadRecord {
        ThreadRecord {
            state,
            seen_comment_id: "PRRC_kw2".into(),
            seen_updated_at: "2026-08-01T00:00:00Z".into(),
            baseline_oid: Some(fx.baseline.clone()),
            attempt: 1,
            produced_commit: produced.map(str::to_string),
            reply_id: None,
            reply_draft: draft.map(str::to_string),
            reason: None,
            last_host_step: Some("verify".into()),
        }
    }

    fn write_head_oid(fx: &Fixture, oid: &str) {
        fs::write(
            fx.head_json(),
            format!(r#"{{"data":{{"repository":{{"pullRequest":{{"headRefOid":"{oid}"}}}}}}}}"#),
        )
        .unwrap();
    }

    #[tokio::test]
    async fn two_unseen_commit_and_draft_one_push_two_replies_check_once() {
        let fx = Fixture::new();
        fx.set_threads(&two_unseen_threads_json());
        let fake = FakeConnector::new(fx.work.path().to_path_buf(), fx.head_json());
        let gh = fx.gh();
        let inherit = Fixture::inherit();
        let none: [String; 0] = [];
        let check = resolve_check(Some("printf x >> .check-ran"), fx.work.path()).unwrap();
        let input = fx.input(&gh, &inherit, &none, check.as_deref(), None, None);
        let mut spent = 0.0;

        let first = step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        assert_eq!(first, StepOutcome::Progressed);
        assert_eq!(fake.calls(), 1);
        assert_eq!(fx.origin_sha(), fx.baseline);
        assert_eq!(reply_mutations(&fx.gh_log()), 0);
        let rec = &fx.loaded().threads[THREAD];
        assert_eq!(rec.state, ThreadState::Working);
        assert!(rec.reply_draft.is_some());
        assert!(!fx.work.path().join(".check-ran").exists());

        let second = step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        assert_eq!(second, StepOutcome::Progressed);
        assert_eq!(fake.calls(), 2);
        assert_eq!(fx.origin_sha(), sha(fx.work.path()));
        assert_eq!(reply_mutations(&fx.gh_log()), 2);
        assert_eq!(fx.loaded().threads[THREAD].state, ThreadState::Replied);
        assert_eq!(
            fx.loaded().threads["PRRT_unseen_b"].state,
            ThreadState::Replied
        );
        assert_eq!(fx.loaded().threads[THREAD].reply_draft, None);
        let ran = fs::read_to_string(fx.work.path().join(".check-ran")).unwrap();
        assert_eq!(ran, "x");
    }

    #[tokio::test]
    async fn second_thread_no_commit_still_flushes_first_pending() {
        let fx = Fixture::new();
        fx.set_threads(&two_unseen_threads_json());
        let fake = FakeConnector::new(fx.work.path().to_path_buf(), fx.head_json());
        let gh = fx.gh();
        let inherit = Fixture::inherit();
        let none: [String; 0] = [];
        let input = fx.input(&gh, &inherit, &none, None, None, None);
        let mut spent = 0.0;

        step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        assert_eq!(fx.loaded().threads[THREAD].state, ThreadState::Working);
        fake.set_commit(false);

        let second = step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        assert_eq!(second, StepOutcome::Progressed);
        assert_eq!(fake.calls(), 2);
        assert_eq!(fx.origin_sha(), sha(fx.work.path()));
        assert_eq!(reply_mutations(&fx.gh_log()), 1);
        assert_eq!(fx.loaded().threads[THREAD].state, ThreadState::Replied);
        let parked = &fx.loaded().threads["PRRT_unseen_b"];
        assert_eq!(parked.state, ThreadState::Parked);
        assert_eq!(parked.reason.as_deref(), Some("no commit"));
    }

    #[tokio::test]
    async fn leftover_working_draft_and_head_moved_flushes_without_turn() {
        let fx = Fixture::new();
        git(
            fx.work.path(),
            &["commit", "--allow-empty", "-m", "leftover"],
        );
        let produced = sha(fx.work.path());
        write_head_oid(&fx, &produced);
        let mut watch = WatchFile::new("github.com", "getkoi", "koi", PR);
        watch.threads.insert(
            THREAD.into(),
            leftover_rec(&fx, ThreadState::Working, Some("resume draft"), None),
        );
        persist::save(&fx.watch_path, &watch).unwrap();

        let fake = FakeConnector::new(fx.work.path().to_path_buf(), fx.head_json());
        let gh = fx.gh();
        let inherit = Fixture::inherit();
        let none: [String; 0] = [];
        let input = fx.input(&gh, &inherit, &none, None, None, None);
        let mut spent = 0.0;
        let got = step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        assert_eq!(got, StepOutcome::Progressed);
        assert_eq!(fake.calls(), 0);
        assert_eq!(fx.origin_sha(), produced);
        assert_eq!(reply_mutations(&fx.gh_log()), 1);
        let rec = &fx.loaded().threads[THREAD];
        assert_eq!(rec.state, ThreadState::Replied);
        assert_eq!(rec.reply_draft, None);
        assert!(fx.gh_log().contains("resume draft"), "{}", fx.gh_log());
    }

    #[tokio::test]
    async fn leftover_working_no_draft_at_baseline_parks_without_turn() {
        let fx = Fixture::new();
        let mut watch = WatchFile::new("github.com", "getkoi", "koi", PR);
        watch.threads.insert(
            THREAD.into(),
            leftover_rec(&fx, ThreadState::Working, None, None),
        );
        persist::save(&fx.watch_path, &watch).unwrap();

        let fake = FakeConnector::new(fx.work.path().to_path_buf(), fx.head_json());
        let gh = fx.gh();
        let inherit = Fixture::inherit();
        let none: [String; 0] = [];
        let input = fx.input(&gh, &inherit, &none, None, None, None);
        let mut spent = 0.0;
        let got = step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        assert_eq!(got, StepOutcome::Progressed);
        assert_eq!(fake.calls(), 0);
        assert_eq!(fx.origin_sha(), fx.baseline);
        assert_eq!(reply_mutations(&fx.gh_log()), 0);
        let rec = &fx.loaded().threads[THREAD];
        assert_eq!(rec.state, ThreadState::Parked);
        assert_eq!(rec.reason.as_deref(), Some("no commit"));
    }

    #[tokio::test]
    async fn halted_commit_on_origin_with_draft_replies_without_turn() {
        let fx = Fixture::new();
        git(fx.work.path(), &["commit", "--allow-empty", "-m", "landed"]);
        let produced = sha(fx.work.path());
        git(
            fx.work.path(),
            &["push", "origin", &format!("HEAD:refs/heads/{BRANCH}")],
        );
        write_head_oid(&fx, &produced);
        let mut rec = leftover_rec(
            &fx,
            ThreadState::Halted,
            Some("halt resume draft"),
            Some(&produced),
        );
        rec.reason = Some("remote OID does not contain produced commit".into());
        rec.last_host_step = Some("oid".into());
        let mut watch = WatchFile::new("github.com", "getkoi", "koi", PR);
        watch.threads.insert(THREAD.into(), rec);
        persist::save(&fx.watch_path, &watch).unwrap();

        let fake = FakeConnector::new(fx.work.path().to_path_buf(), fx.head_json());
        let gh = fx.gh();
        let inherit = Fixture::inherit();
        let none: [String; 0] = [];
        let input = fx.input(&gh, &inherit, &none, None, None, None);
        let mut spent = 0.0;
        let origin_before = fx.origin_sha();
        let got = step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        assert_eq!(got, StepOutcome::Progressed);
        assert_eq!(fake.calls(), 0);
        assert_eq!(fx.origin_sha(), origin_before);
        assert_eq!(fx.origin_sha(), produced);
        assert_eq!(reply_mutations(&fx.gh_log()), 1);
        let rec = &fx.loaded().threads[THREAD];
        assert_eq!(rec.state, ThreadState::Replied);
        assert_eq!(rec.reply_id.as_deref(), Some(REPLY_ID));
        assert_eq!(rec.reply_draft, None);
        assert!(fx.gh_log().contains("halt resume draft"), "{}", fx.gh_log());
    }

    #[tokio::test]
    async fn parked_red_check_with_draft_does_not_flush_on_quiet() {
        let fx = Fixture::new();
        git(fx.work.path(), &["commit", "--allow-empty", "-m", "parked"]);
        let produced = sha(fx.work.path());
        let mut rec = leftover_rec(
            &fx,
            ThreadState::Parked,
            Some("parked draft"),
            Some(&produced),
        );
        rec.reason = Some("red check".into());
        rec.last_host_step = Some("check".into());
        let mut watch = WatchFile::new("github.com", "getkoi", "koi", PR);
        watch.threads.insert(THREAD.into(), rec);
        persist::save(&fx.watch_path, &watch).unwrap();

        let fake = FakeConnector::new(fx.work.path().to_path_buf(), fx.head_json());
        let gh = fx.gh();
        let inherit = Fixture::inherit();
        let none: [String; 0] = [];
        let input = fx.input(&gh, &inherit, &none, None, None, None);
        let mut spent = 0.0;
        let got = step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        assert_eq!(got, StepOutcome::Quiet { parked: 1 });
        assert_eq!(fake.calls(), 0);
        assert_eq!(fx.origin_sha(), fx.baseline);
        assert_eq!(reply_mutations(&fx.gh_log()), 0);
        assert_eq!(fx.loaded().threads[THREAD].state, ThreadState::Parked);
    }

    #[tokio::test]
    async fn retry_parked_red_check_with_draft_flushes_without_turn() {
        let fx = Fixture::new();
        git(fx.work.path(), &["commit", "--allow-empty", "-m", "retry"]);
        let produced = sha(fx.work.path());
        write_head_oid(&fx, &produced);
        let mut rec = leftover_rec(
            &fx,
            ThreadState::Parked,
            Some("retry draft"),
            Some(&produced),
        );
        rec.reason = Some("red check".into());
        rec.last_host_step = Some("check".into());
        let mut watch = WatchFile::new("github.com", "getkoi", "koi", PR);
        watch.threads.insert(THREAD.into(), rec);
        persist::retry_parked(&mut watch);
        persist::save(&fx.watch_path, &watch).unwrap();

        let fake = FakeConnector::new(fx.work.path().to_path_buf(), fx.head_json());
        let gh = fx.gh();
        let inherit = Fixture::inherit();
        let none: [String; 0] = [];
        let input = fx.input(&gh, &inherit, &none, None, None, None);
        let mut spent = 0.0;
        let got = step_once(&fake, &input, &mut spent, event_tx())
            .await
            .unwrap();
        assert_eq!(got, StepOutcome::Progressed);
        assert_eq!(fake.calls(), 0);
        assert_eq!(fx.origin_sha(), produced);
        assert_eq!(reply_mutations(&fx.gh_log()), 1);
        assert_eq!(fx.loaded().threads[THREAD].state, ThreadState::Replied);
    }
}

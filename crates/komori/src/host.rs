//! Host verify and publish after a turn: ff-push, remote OID, then thread reply.

use crate::checkout::{current_branch, dirty_paths, origin_remote, Halted, Remote};
use crate::inbox::ThreadState;
use crate::persist::ThreadRecord;
use anyhow::{anyhow, Context, Result};
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::Duration;

/// GraphQL `headRefOid` reads after a successful push. First read is immediate.
const HEAD_OID_ATTEMPTS: u32 = 12;

/// `gh api graphql` tries. Transient transport flakes retry; other errors do not.
const GH_GRAPHQL_ATTEMPTS: u32 = 3;

const HEAD_QUERY: &str = "query($owner:String!,$name:String!,$number:Int!){repository(owner:$owner,name:$name){pullRequest(number:$number){headRefOid}}}";
const REPLY_MUTATION: &str = "mutation($pullRequestReviewThreadId:ID!,$body:String!){addPullRequestReviewThreadReply(input:{pullRequestReviewThreadId:$pullRequestReviewThreadId,body:$body}){comment{id}}}";

/// Invoked as `{program} api [--hostname <host>] graphql --input -`. Tests inject a script.
#[derive(Debug, Clone)]
pub struct Gh {
    pub program: PathBuf,
}

/// Branch, PR, thread, and `gh` program for a publish.
#[derive(Debug, Clone, Copy)]
pub struct PublishSpec<'a> {
    pub branch: &'a str,
    pub remote: &'a Remote,
    pub pr: u32,
    pub thread_id: &'a str,
    pub gh: &'a Gh,
}

/// Result of [`verify`]: ready to publish, or parked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verify {
    Ready { produced_commit: String },
    Park { reason: String },
}

/// Successful publish: remote OID contained our commit and a reply was posted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Published {
    pub reply_id: String,
    pub remote_oid: String,
}

/// One push plus per-thread replies. Outer failure is push / containment / empty body.
/// A reply mutation miss is `Err` for that thread only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchPublished {
    pub remote_oid: String,
    pub replies: Vec<(String, Result<Published, String>)>,
}

/// [`verify_then_publish`] when we did not halt. Halted is an error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Proceed {
    Replied {
        produced_commit: String,
        reply_id: String,
    },
    Parked {
        reason: String,
    },
}

/// Observer for host verify / publish. Sync; unaware of tokio Control.
pub trait HostSink {
    fn step(&mut self, name: &str, detail: Option<&str>);
    fn log(&mut self, line: &str);
}

fn halted(reason: impl Into<String>) -> anyhow::Error {
    anyhow!(Halted {
        reason: reason.into(),
    })
}

fn halt_reason(err: &anyhow::Error) -> String {
    err.downcast_ref::<Halted>()
        .map(|h| h.reason.clone())
        .unwrap_or_else(|| err.to_string())
}

fn sink_step(sink: &mut Option<&mut dyn HostSink>, name: &str, detail: Option<&str>) {
    if let Some(s) = sink {
        s.step(name, detail);
    }
}

fn sink_log(sink: &mut Option<&mut dyn HostSink>, line: &str) {
    if let Some(s) = sink {
        s.log(line);
    }
}

thread_local! {
    static LS_REMOTE_UNAVAILABLE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn git_output(cwd: &Path, args: &[&str]) -> Result<Output> {
    Command::new("git")
        .args(args)
        .current_dir(cwd)
        .output()
        .with_context(|| format!("running git {}", args.join(" ")))
}

fn git_stdout(cwd: &Path, args: &[&str]) -> Result<String> {
    let out = git_output(cwd, args)?;
    if !out.status.success() {
        return Err(halted(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn head(work: &Path) -> Result<String> {
    git_stdout(work, &["rev-parse", "HEAD"])
}

fn is_ancestor(work: &Path, maybe_ancestor: &str, oid: &str) -> Result<bool> {
    let out = git_output(work, &["merge-base", "--is-ancestor", maybe_ancestor, oid])?;
    match out.status.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        _ => Err(halted(format!(
            "git merge-base --is-ancestor failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))),
    }
}

fn push_command_args(branch: &str) -> Vec<String> {
    vec![
        "push".to_string(),
        "origin".to_string(),
        format!("HEAD:refs/heads/{branch}"),
    ]
}

/// `gh api` argv. `--hostname` is an `api` flag, not a root `gh` flag.
pub(crate) fn gh_api_args(host: &str) -> Vec<String> {
    let mut args = vec!["api".to_string()];
    if host != "github.com" {
        args.push("--hostname".to_string());
        args.push(host.to_string());
    }
    args.push("graphql".to_string());
    args.push("--input".to_string());
    args.push("-".to_string());
    args
}

fn run_command_streaming(
    mut cmd: Command,
    sink: &mut Option<&mut dyn HostSink>,
) -> Result<(std::process::ExitStatus, String)> {
    if sink.is_none() {
        let out = cmd
            .output()
            .map_err(|e| halted(format!("command failed to start: {e}")))?;
        let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
        return Ok((out.status, stderr));
    }

    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| halted(format!("command failed to start: {e}")))?;
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let (tx, rx) = std::sync::mpsc::channel::<String>();

    fn spawn_pipe(
        stream: impl std::io::Read + Send + 'static,
        tx: std::sync::mpsc::Sender<String>,
    ) -> thread::JoinHandle<String> {
        thread::spawn(move || {
            use std::io::{BufRead, BufReader};
            let mut collected = String::new();
            let mut reader = BufReader::new(stream);
            loop {
                let mut buf = Vec::new();
                match reader.read_until(b'\n', &mut buf) {
                    Ok(0) => break,
                    Ok(_) => {
                        let line = String::from_utf8_lossy(&buf);
                        collected.push_str(&line);
                        let _ = tx.send(line.trim_end_matches(['\n', '\r']).to_string());
                    }
                    Err(_) => break,
                }
            }
            collected
        })
    }

    let t_out = stdout.map(|s| spawn_pipe(s, tx.clone()));
    let t_err = stderr.map(|s| spawn_pipe(s, tx.clone()));
    drop(tx);
    while let Ok(line) = rx.recv() {
        sink_log(sink, &line);
    }
    let _stdout_text = t_out.and_then(|t| t.join().ok()).unwrap_or_default();
    let stderr_text = t_err.and_then(|t| t.join().ok()).unwrap_or_default();
    let status = child
        .wait()
        .map_err(|e| halted(format!("command failed: {e}")))?;
    Ok((status, stderr_text))
}

/// Clean tree, HEAD moved vs `baseline_oid`, optional check argv. Order is fixed.
pub fn verify(
    work: &Path,
    baseline_oid: &str,
    check: Option<&[String]>,
    mut sink: Option<&mut dyn HostSink>,
) -> Result<Verify> {
    sink_step(&mut sink, "verify", None);
    crate::debug::log(format!(
        "verify work={} baseline={}",
        work.display(),
        baseline_oid
    ));
    if !dirty_paths(work)?.is_empty() {
        crate::debug::log("verify halt: dirty tree we did not make");
        return Err(halted("dirty tree we did not make"));
    }
    if current_branch(work)?.is_none() {
        return Err(halted("detached HEAD"));
    }

    let produced = head(work)?;
    crate::debug::log(format!(
        "verify HEAD={} baseline={} moved={}",
        produced,
        baseline_oid,
        produced != baseline_oid
    ));
    if produced == baseline_oid {
        return Ok(Verify::Park {
            reason: "no commit".into(),
        });
    }
    if !is_ancestor(work, baseline_oid, &produced)? {
        return Err(halted("baseline is not an ancestor of HEAD"));
    }

    if let Some(argv) = check {
        if let Some((program, args)) = argv.split_first() {
            sink_step(&mut sink, "check", None);
            let mut cmd = Command::new(program);
            cmd.args(args).current_dir(work);
            let (status, _) = run_command_streaming(cmd, &mut sink)?;
            if !status.success() {
                return Ok(Verify::Park {
                    reason: "red check".into(),
                });
            }
        }
    }

    Ok(Verify::Ready {
        produced_commit: produced,
    })
}

fn ff_push(work: &Path, branch: &str, sink: &mut Option<&mut dyn HostSink>) -> Result<()> {
    origin_remote(work)?;
    let args = push_command_args(branch);
    let mut cmd = Command::new("git");
    cmd.args(&args).current_dir(work);
    let (status, stderr) = run_command_streaming(cmd, sink)?;
    if !status.success() {
        return Err(halted(format!("push failed: {}", stderr.trim())));
    }
    Ok(())
}

pub(crate) fn gh_graphql(gh: &Gh, host: &str, query: &str, variables: Value) -> Result<Value> {
    let payload = serde_json::to_string(&json!({
        "query": query,
        "variables": variables,
    }))
    .map_err(|e| halted(format!("gh JSON: {e}")))?;

    let mut attempt = 0;
    loop {
        let delay = retry_delay(attempt);
        if !delay.is_zero() {
            thread::sleep(delay);
        }
        match gh_graphql_once(gh, host, &payload) {
            Ok(value) => return Ok(value),
            Err(err) => {
                attempt += 1;
                if attempt < GH_GRAPHQL_ATTEMPTS && err.transient {
                    crate::debug::log(format!(
                        "gh graphql retry {attempt}/{GH_GRAPHQL_ATTEMPTS}: {}",
                        halt_reason(&err.err)
                    ));
                    continue;
                }
                return Err(err.err);
            }
        }
    }
}

struct GhAttemptErr {
    transient: bool,
    err: anyhow::Error,
}

fn halt_gh(reason: impl Into<String>, transient: bool) -> GhAttemptErr {
    GhAttemptErr {
        transient,
        err: halted(reason.into()),
    }
}

fn is_transient_io(err: &std::io::Error) -> bool {
    use std::io::ErrorKind::{
        ConnectionAborted, ConnectionReset, Interrupted, TimedOut, UnexpectedEof,
    };
    matches!(
        err.kind(),
        TimedOut | ConnectionReset | ConnectionAborted | UnexpectedEof | Interrupted
    ) || is_transient_gh_stderr(&err.to_string())
}

/// Tight matcher for `gh` transport flakes. Auth and GraphQL application
/// errors stay false even when a status digit appears in a larger token.
fn is_transient_gh_stderr(stderr: &str) -> bool {
    let s = stderr.to_ascii_lowercase();
    if looks_like_auth_failure(&s) {
        return false;
    }
    s.contains("tls")
        || s.contains("timeout")
        || s.contains("timed out")
        || s.contains("connection reset")
        || s.contains("connection-reset")
        || s.contains("eof")
        || contains_http_status(&s, &["502", "503", "504"])
}

fn looks_like_auth_failure(s: &str) -> bool {
    s.contains("gh auth") || contains_http_status(s, &["401", "403"])
}

fn contains_http_status(s: &str, codes: &[&str]) -> bool {
    for code in codes {
        if s.contains(&format!("http {code}"))
            || s.contains(&format!(" {code}"))
            || s.contains(&format!("{code}:"))
            || s.contains(&format!("{code} "))
        {
            return true;
        }
    }
    false
}

fn gh_graphql_once(gh: &Gh, host: &str, payload: &str) -> Result<Value, GhAttemptErr> {
    let mut cmd = Command::new(&gh.program);
    cmd.args(gh_api_args(host))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| halt_gh(format!("gh failed: {e}"), is_transient_io(&e)))?;
    let write_result = if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(payload.as_bytes())
            .map_err(|e| halted(format!("gh failed: {e}")))
    } else {
        Err(halted("gh stdin"))
    };
    let out = child
        .wait_with_output()
        .map_err(|e| halt_gh(format!("gh failed: {e}"), is_transient_io(&e)))?;
    if let Err(err) = write_result {
        return Err(GhAttemptErr {
            transient: false,
            err,
        });
    }
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let trimmed = stderr.trim();
        return Err(halt_gh(
            format!("gh failed: {trimmed}"),
            is_transient_gh_stderr(trimmed),
        ));
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    serde_json::from_str(&stdout).map_err(|e| halt_gh(format!("gh JSON: {e}"), false))
}

fn pull_request_head_oid(spec: &PublishSpec<'_>) -> Result<String> {
    let value = gh_graphql(
        spec.gh,
        &spec.remote.host,
        HEAD_QUERY,
        json!({
            "owner": spec.remote.owner,
            "name": spec.remote.repo,
            "number": spec.pr,
        }),
    )?;
    let oid = value
        .pointer("/data/repository/pullRequest/headRefOid")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| halted("missing pull request head OID"))?;
    Ok(oid.to_string())
}

/// Delay before attempt `i` (0-based). First attempt is immediate.
/// Tests skip the sleep so retry loops stay unit tests, not timer tests.
fn retry_delay(attempt: u32) -> Duration {
    if attempt == 0 || cfg!(test) {
        return Duration::ZERO;
    }
    let shift = (attempt - 1).min(3);
    Duration::from_millis(250u64 << shift)
}

/// GitHub's PR `headRefOid` replica often lags the git ref we just pushed.
/// Prefer `git ls-remote` (the actual origin SHA). GraphQL is a secondary wait
/// if ls-remote is unavailable or does not yet contain `produced_commit`.
fn wait_for_remote_containment(
    work: &Path,
    produced_commit: &str,
    spec: &PublishSpec<'_>,
) -> Result<String> {
    let mut last_oid = String::new();
    for attempt in 0..HEAD_OID_ATTEMPTS {
        let delay = retry_delay(attempt);
        if !delay.is_zero() {
            thread::sleep(delay);
        }
        if let Some(oid) = ls_remote_oid(work, spec.branch) {
            last_oid.clone_from(&oid);
            if ls_remote_contains(work, produced_commit, &oid, spec.branch)? {
                return Ok(oid);
            }
        }
        last_oid = pull_request_head_oid(spec)?;
        if is_ancestor(work, produced_commit, &last_oid)? {
            return Ok(last_oid);
        }
    }
    Err(halted(format!(
        "remote OID does not contain produced commit (head {last_oid}, produced {produced_commit})"
    )))
}

fn ls_remote_oid(work: &Path, branch: &str) -> Option<String> {
    #[cfg(test)]
    if LS_REMOTE_UNAVAILABLE.with(std::cell::Cell::get) {
        return None;
    }
    let spec = format!("refs/heads/{branch}");
    let out = git_output(work, &["ls-remote", "origin", &spec]).ok()?;
    if !out.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let oid = stdout.split_whitespace().next()?.trim();
    if oid.is_empty() {
        return None;
    }
    Some(oid.to_string())
}

/// Fetch `oid` into the local object db if needed, then test ancestry.
/// Returns `false` (not a halt) when the object cannot be loaded — GraphQL
/// still gets a chance this attempt.
fn ls_remote_contains(work: &Path, produced: &str, oid: &str, branch: &str) -> Result<bool> {
    if !ensure_local_oid(work, oid, branch) {
        return Ok(false);
    }
    is_ancestor(work, produced, oid)
}

fn ensure_local_oid(work: &Path, oid: &str, branch: &str) -> bool {
    if git_output(work, &["cat-file", "-e", oid])
        .map(|o| o.status.success())
        .unwrap_or(false)
    {
        return true;
    }
    let branch_ref = format!("refs/heads/{branch}");
    let _ = git_output(work, &["fetch", "--no-tags", "origin", oid]);
    if git_output(work, &["cat-file", "-e", oid])
        .map(|o| o.status.success())
        .unwrap_or(false)
    {
        return true;
    }
    let _ = git_output(work, &["fetch", "origin", &branch_ref]);
    git_output(work, &["cat-file", "-e", oid])
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn post_reply(spec: &PublishSpec<'_>, body: &str) -> Result<String> {
    let value = gh_graphql(
        spec.gh,
        &spec.remote.host,
        REPLY_MUTATION,
        json!({
            "pullRequestReviewThreadId": spec.thread_id,
            "body": body,
        }),
    )?;
    let id = value
        .pointer("/data/addPullRequestReviewThreadReply/comment/id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| halted("missing reply id"))?;
    Ok(id.to_string())
}

/// True when `git ls-remote` already has `produced_commit` on the branch.
pub(crate) fn origin_contains(work: &Path, produced_commit: &str, branch: &str) -> bool {
    let Some(oid) = ls_remote_oid(work, branch) else {
        return false;
    };
    ls_remote_contains(work, produced_commit, &oid, branch).unwrap_or(false)
}

fn push_and_wait(
    work: &Path,
    produced_commit: &str,
    spec: &PublishSpec<'_>,
    sink: &mut Option<&mut dyn HostSink>,
) -> Result<String> {
    if !origin_contains(work, produced_commit, spec.branch) {
        sink_step(sink, "ff-push", None);
        ff_push(work, spec.branch, sink)?;
    }
    sink_step(sink, "oid", Some(produced_commit));
    wait_for_remote_containment(work, produced_commit, spec)
}

/// One ff-push (skipped when origin already contains the commit), one containment
/// wait, then one reply per `(thread_id, body)`. Does not force-push.
pub fn publish_batch(
    work: &Path,
    produced_commit: &str,
    replies: &[(&str, &str)],
    spec: &PublishSpec<'_>,
    mut sink: Option<&mut dyn HostSink>,
) -> Result<BatchPublished> {
    sink_step(&mut sink, "publish", None);
    crate::debug::log(format!(
        "publish_batch branch={} pr={} produced={} replies={}",
        spec.branch,
        spec.pr,
        produced_commit,
        replies.len()
    ));
    if replies.iter().any(|(_, body)| body.trim().is_empty()) {
        return Err(halted("empty reply body"));
    }
    let remote_oid = push_and_wait(work, produced_commit, spec, &mut sink)?;
    crate::debug::log(format!("publish_batch remote_oid={remote_oid}"));
    let mut posted = Vec::with_capacity(replies.len());
    for (thread_id, body) in replies {
        sink_step(&mut sink, "reply", None);
        let mut one = *spec;
        one.thread_id = thread_id;
        match post_reply(&one, body) {
            Ok(reply_id) => {
                crate::debug::log(format!("reply ok thread={thread_id} reply_id={reply_id}"));
                posted.push((
                    (*thread_id).to_string(),
                    Ok(Published {
                        reply_id,
                        remote_oid: remote_oid.clone(),
                    }),
                ));
            }
            Err(err) => {
                let reason = halt_reason(&err);
                crate::debug::log(format!("reply fail thread={thread_id} reason={reason}"));
                posted.push(((*thread_id).to_string(), Err(reason)));
            }
        }
    }
    Ok(BatchPublished {
        remote_oid,
        replies: posted,
    })
}

/// ff-push, confirm remote OID contains `produced_commit`, then post the reply body.
pub fn publish(
    work: &Path,
    produced_commit: &str,
    body: &str,
    spec: &PublishSpec<'_>,
    sink: Option<&mut dyn HostSink>,
) -> Result<Published> {
    let batch = publish_batch(work, produced_commit, &[(spec.thread_id, body)], spec, sink)?;
    match batch.replies.into_iter().next() {
        Some((_, Ok(published))) => Ok(published),
        Some((_, Err(reason))) => Err(halted(reason)),
        None => Err(halted("missing reply id")),
    }
}

struct LastStepSink<'a> {
    last: &'a mut Option<String>,
}

impl HostSink for LastStepSink<'_> {
    fn step(&mut self, name: &str, _detail: Option<&str>) {
        if name != "publish" {
            *self.last = Some(name.to_string());
        }
    }

    fn log(&mut self, _line: &str) {}
}

/// Run [`verify`] then [`publish`] and write Replied / Parked / Halted onto `record`.
/// Does not increment `attempt`.
pub fn verify_then_publish(
    work: &Path,
    record: &mut ThreadRecord,
    check: Option<&[String]>,
    body: &str,
    spec: &PublishSpec<'_>,
) -> Result<Proceed> {
    let Some(baseline) = record.baseline_oid.clone() else {
        record.state = ThreadState::Halted;
        record.reason = Some("missing baseline_oid".into());
        return Err(halted("missing baseline_oid"));
    };

    let mut last_step = None;
    let outcome = {
        let mut step_sink = LastStepSink {
            last: &mut last_step,
        };
        match verify(work, &baseline, check, Some(&mut step_sink)) {
            Ok(Verify::Park { reason }) => Ok(Proceed::Parked { reason }),
            Ok(Verify::Ready { produced_commit }) => {
                match publish(work, &produced_commit, body, spec, Some(&mut step_sink)) {
                    Ok(published) => Ok(Proceed::Replied {
                        produced_commit,
                        reply_id: published.reply_id,
                    }),
                    Err(err) => Err(err),
                }
            }
            Err(err) => Err(err),
        }
    };
    record.last_host_step = last_step;

    match outcome {
        Ok(Proceed::Parked { reason }) => {
            record.state = ThreadState::Parked;
            record.reason = Some(reason.clone());
            Ok(Proceed::Parked { reason })
        }
        Ok(Proceed::Replied {
            produced_commit,
            reply_id,
        }) => {
            record.state = ThreadState::Replied;
            record.reason = None;
            record.reply_draft = None;
            record.produced_commit = Some(produced_commit.clone());
            record.reply_id = Some(reply_id.clone());
            Ok(Proceed::Replied {
                produced_commit,
                reply_id,
            })
        }
        Err(err) => {
            record.state = ThreadState::Halted;
            record.reason = Some(halt_reason(&err));
            Err(err)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checkout::Remote;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;
    use std::process::Command;

    const BRANCH: &str = "feat/pr";
    const PR: u32 = 51;
    const THREAD: &str = "PRRT_t1";
    const BODY: &str = "replied from the host";
    const REPLY_ID: &str = "PRRC_reply1";
    const ATTEMPT: u32 = 3;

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
        head(dir).unwrap()
    }

    fn chmod_exec(path: &Path) {
        let mut perms = fs::metadata(path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(path, perms).unwrap();
    }

    fn write_gh_mock(dir: &Path, log: &Path, head_json: &Path, reply_json: &Path) -> PathBuf {
        let path = dir.join("mock-gh");
        let script = format!(
            r#"#!/bin/sh
log='{log}'
head_json='{head}'
reply_json='{reply}'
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
    count_file="${{head_json}}.count"
    n=0
    if [ -f "$count_file" ]; then
      n=$(cat "$count_file")
    fi
    n=$((n+1))
    printf '%s' "$n" > "$count_file"
    sequenced="${{head_json}}.$n"
    if [ -f "$sequenced" ]; then
      cat "$sequenced"
    else
      cat "$head_json"
    fi
    ;;
  *)
    echo '{{"errors":[{{"message":"unexpected gh mock query"}}]}}' >&2
    exit 1
    ;;
esac
"#,
            log = log.display(),
            head = head_json.display(),
            reply = reply_json.display(),
        );
        fs::write(&path, script).unwrap();
        chmod_exec(&path);
        path
    }

    struct Fixture {
        work: tempfile::TempDir,
        origin: tempfile::TempDir,
        gh_home: tempfile::TempDir,
        remote: Remote,
        baseline: String,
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
            let head_json = gh_home.path().join("head.json");
            let reply_json = gh_home.path().join("reply.json");
            fs::write(&log, "").unwrap();
            fs::write(&head_json, "{}").unwrap();
            fs::write(
                &reply_json,
                format!(
                    r#"{{"data":{{"addPullRequestReviewThreadReply":{{"comment":{{"id":"{REPLY_ID}"}}}}}}}}"#
                ),
            )
            .unwrap();
            write_gh_mock(gh_home.path(), &log, &head_json, &reply_json);

            Self {
                baseline: sha(work.path()),
                work,
                origin,
                gh_home,
                remote: Remote {
                    host: "github.com".into(),
                    owner: "getkoi".into(),
                    repo: "koi".into(),
                },
            }
        }

        fn gh(&self) -> Gh {
            Gh {
                program: self.gh_home.path().join("mock-gh"),
            }
        }

        fn spec<'a>(&'a self, gh: &'a Gh) -> PublishSpec<'a> {
            PublishSpec {
                branch: BRANCH,
                remote: &self.remote,
                pr: PR,
                thread_id: THREAD,
                gh,
            }
        }

        fn head_oid_json(oid: &str) -> String {
            format!(r#"{{"data":{{"repository":{{"pullRequest":{{"headRefOid":"{oid}"}}}}}}}}"#)
        }

        fn set_head_oid(&self, oid: &str) {
            fs::write(
                self.gh_home.path().join("head.json"),
                Self::head_oid_json(oid),
            )
            .unwrap();
        }

        /// First GraphQL `headRefOid` read returns `first`; later reads return `then`.
        fn set_head_oid_then(&self, first: &str, then: &str) {
            fs::write(
                self.gh_home.path().join("head.json.1"),
                Self::head_oid_json(first),
            )
            .unwrap();
            self.set_head_oid(then);
        }

        fn head_oid_query_count(&self) -> usize {
            self.gh_log().matches("headRefOid").count()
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
            assert!(
                out.status.success(),
                "origin rev-parse: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        }

        fn record(&self) -> ThreadRecord {
            ThreadRecord {
                state: ThreadState::Working,
                seen_comment_id: "PRRC_a".into(),
                seen_updated_at: "2026-08-01T00:00:00Z".into(),
                baseline_oid: Some(self.baseline.clone()),
                attempt: ATTEMPT,
                produced_commit: None,
                reply_id: None,
                reply_draft: None,
                reason: None,
                last_host_step: None,
            }
        }
    }

    fn assert_halted(err: anyhow::Error) -> Halted {
        match err.downcast::<Halted>() {
            Ok(h) => h,
            Err(other) => panic!("expected Halted, got {other}"),
        }
    }

    fn assert_no_reply_mutation(log: &str) {
        assert!(
            !log.contains("addPullRequestReviewThreadReply"),
            "reply mutation invoked: {log}"
        );
        assert!(!log.contains("resolveReviewThread"), "{log}");
        assert!(!log.contains("resolve"), "{log}");
    }

    fn diverge_origin(origin: &Path) {
        let tmp = tempfile::tempdir().unwrap();
        let clone = tmp.path().join("clone");
        let origin_url = origin.to_str().unwrap();
        let clone_path = clone.to_str().unwrap();
        let out = Command::new("git")
            .args(["clone", "-b", BRANCH, origin_url, clone_path])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git clone: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        git(&clone, &["commit", "--allow-empty", "-m", "diverge"]);
        let refspec = format!("HEAD:refs/heads/{BRANCH}");
        git(&clone, &["push", "origin", &refspec]);
    }

    struct LsRemoteUnavailable;
    impl Drop for LsRemoteUnavailable {
        fn drop(&mut self) {
            LS_REMOTE_UNAVAILABLE.with(|c| c.set(false));
        }
    }

    fn ls_remote_unavailable() -> LsRemoteUnavailable {
        LS_REMOTE_UNAVAILABLE.with(|c| c.set(true));
        LsRemoteUnavailable
    }

    struct VecSink {
        steps: Vec<String>,
        logs: Vec<String>,
    }

    impl VecSink {
        fn new() -> Self {
            Self {
                steps: Vec::new(),
                logs: Vec::new(),
            }
        }
    }

    impl HostSink for VecSink {
        fn step(&mut self, name: &str, _detail: Option<&str>) {
            self.steps.push(name.to_string());
        }

        fn log(&mut self, line: &str) {
            self.logs.push(line.to_string());
        }
    }

    #[test]
    fn push_args_are_ff_only() {
        let args = push_command_args(BRANCH);
        assert_eq!(args, ["push", "origin", "HEAD:refs/heads/feat/pr"]);
        for a in &args {
            assert_ne!(a.as_str(), "--force");
            assert_ne!(a.as_str(), "-f");
            assert_ne!(a.as_str(), "--force-with-lease");
        }
    }

    #[test]
    fn gh_hostname_is_an_api_flag() {
        assert_eq!(
            gh_api_args("github.com"),
            ["api", "graphql", "--input", "-"]
        );
        assert_eq!(
            gh_api_args("ghe.example.com"),
            [
                "api",
                "--hostname",
                "ghe.example.com",
                "graphql",
                "--input",
                "-"
            ]
        );
    }

    #[test]
    fn source_posts_reply_and_never_force_or_thread_close() {
        let src = include_str!("host.rs");
        let code = src.split("#[cfg(test)]").next().unwrap();
        assert!(code.contains("addPullRequestReviewThreadReply"));
        assert!(code.contains("--input"));
        assert!(code.contains("gh_api_args"));
        assert!(!code.contains("resolveReviewThread"));
        assert!(!code.contains("resolve"));
        assert!(!code.contains("--force"));
        assert!(!code.contains("--force-with-lease"));
        assert!(!code.contains("\"-f\""));
        assert!(!code.contains("\"-F\""));
    }

    #[test]
    fn happy_path_replies_after_ff_push_and_remote_oid() {
        let fx = Fixture::new();
        git(fx.work.path(), &["commit", "--allow-empty", "-m", "work"]);
        let produced = sha(fx.work.path());
        fx.set_head_oid(&produced);

        let mut rec = fx.record();
        let gh = fx.gh();
        let spec = fx.spec(&gh);
        let check = ["true".to_string()];
        let got = verify_then_publish(fx.work.path(), &mut rec, Some(&check), BODY, &spec).unwrap();

        assert_eq!(
            got,
            Proceed::Replied {
                produced_commit: produced.clone(),
                reply_id: REPLY_ID.into(),
            }
        );
        assert_eq!(rec.state, ThreadState::Replied);
        assert_eq!(rec.produced_commit.as_deref(), Some(produced.as_str()));
        assert_eq!(rec.reply_id.as_deref(), Some(REPLY_ID));
        assert_eq!(rec.reason, None);
        assert_eq!(rec.last_host_step.as_deref(), Some("reply"));
        assert_eq!(rec.baseline_oid.as_deref(), Some(fx.baseline.as_str()));
        assert_eq!(rec.attempt, ATTEMPT);
        assert_eq!(rec.seen_comment_id, "PRRC_a");
        assert_eq!(fx.origin_sha(), produced);

        let log = fx.gh_log();
        assert!(log.contains("addPullRequestReviewThreadReply"), "{log}");
        assert!(log.contains("--input"), "{log}");
        assert!(log.contains(BODY), "{log}");
        assert!(!log.contains("resolveReviewThread"), "{log}");
        assert!(!log.contains("--hostname"), "{log}");
        assert!(!log.contains("--force"), "{log}");
        assert!(!log.contains("--force-with-lease"), "{log}");
    }

    #[test]
    fn mention_body_is_posted_as_written() {
        let fx = Fixture::new();
        git(fx.work.path(), &["commit", "--allow-empty", "-m", "work"]);
        let produced = sha(fx.work.path());
        fx.set_head_oid(&produced);

        let mut rec = fx.record();
        let gh = fx.gh();
        let spec = fx.spec(&gh);
        let body = "@octocat please look";
        verify_then_publish(fx.work.path(), &mut rec, None, body, &spec).unwrap();
        assert_eq!(rec.state, ThreadState::Replied);
        let log = fx.gh_log();
        assert!(log.contains("--input"), "{log}");
        assert!(log.contains(body), "{log}");
        assert!(!log.contains(&format!("body={body}")), "{log}");
    }

    #[test]
    fn dirty_tree_is_halted_without_push_or_reply() {
        let fx = Fixture::new();
        git(fx.work.path(), &["commit", "--allow-empty", "-m", "work"]);
        fs::write(fx.work.path().join("dirt.txt"), "x\n").unwrap();

        let mut rec = fx.record();
        let gh = fx.gh();
        let spec = fx.spec(&gh);
        let err = verify_then_publish(fx.work.path(), &mut rec, None, BODY, &spec).unwrap_err();
        let halted = assert_halted(err);
        assert!(
            halted.reason.contains("dirty tree we did not make"),
            "{}",
            halted.reason
        );
        assert_eq!(rec.state, ThreadState::Halted);
        assert_eq!(rec.reason.as_deref(), Some("dirty tree we did not make"));
        assert_eq!(rec.last_host_step.as_deref(), Some("verify"));
        assert_eq!(rec.produced_commit, None);
        assert_eq!(rec.reply_id, None);
        assert_eq!(rec.attempt, ATTEMPT);
        assert_eq!(fx.origin_sha(), fx.baseline);
        assert_no_reply_mutation(&fx.gh_log());
        assert!(!fx.gh_log().contains("headRefOid"));
    }

    #[test]
    fn head_equals_baseline_is_parked_without_push() {
        let fx = Fixture::new();
        let mut rec = fx.record();
        let gh = fx.gh();
        let spec = fx.spec(&gh);
        let got = verify_then_publish(fx.work.path(), &mut rec, None, BODY, &spec).unwrap();
        assert!(matches!(got, Proceed::Parked { .. }));
        assert_eq!(rec.state, ThreadState::Parked);
        assert_eq!(rec.reason.as_deref(), Some("no commit"));
        assert_eq!(rec.last_host_step.as_deref(), Some("verify"));
        assert_eq!(rec.attempt, ATTEMPT);
        assert_eq!(rec.produced_commit, None);
        assert_eq!(fx.origin_sha(), fx.baseline);
        assert_no_reply_mutation(&fx.gh_log());
    }

    #[test]
    fn red_check_is_parked_without_push() {
        let fx = Fixture::new();
        git(fx.work.path(), &["commit", "--allow-empty", "-m", "work"]);
        let mut rec = fx.record();
        let gh = fx.gh();
        let spec = fx.spec(&gh);
        let check = ["false".to_string()];
        let got = verify_then_publish(fx.work.path(), &mut rec, Some(&check), BODY, &spec).unwrap();
        assert_eq!(
            got,
            Proceed::Parked {
                reason: "red check".into(),
            }
        );
        assert_eq!(rec.state, ThreadState::Parked);
        assert_eq!(rec.reason.as_deref(), Some("red check"));
        assert_eq!(rec.last_host_step.as_deref(), Some("check"));
        assert_eq!(rec.attempt, ATTEMPT);
        assert_eq!(fx.origin_sha(), fx.baseline);
        assert_no_reply_mutation(&fx.gh_log());
    }

    #[test]
    fn skipped_check_does_not_run_sensors() {
        let dir = tempfile::tempdir().unwrap();
        git_init(dir.path());
        let sensors = dir.path().join(".koi").join("sensors");
        fs::create_dir_all(&sensors).unwrap();
        let script = sensors.join("10-fail.sh");
        fs::write(&script, "#!/bin/sh\nexit 1\n").unwrap();
        chmod_exec(&script);
        git(dir.path(), &["add", "-A"]);
        git(dir.path(), &["commit", "-m", "init"]);
        let baseline = sha(dir.path());
        git(dir.path(), &["commit", "--allow-empty", "-m", "work"]);
        let got = verify(dir.path(), &baseline, None, None).unwrap();
        assert!(matches!(got, Verify::Ready { .. }));
    }

    #[test]
    fn detached_is_halted() {
        let fx = Fixture::new();
        git(fx.work.path(), &["commit", "--allow-empty", "-m", "work"]);
        git(fx.work.path(), &["checkout", "--detach"]);
        let err = verify(fx.work.path(), &fx.baseline, None, None).unwrap_err();
        assert_halted(err);
    }

    #[test]
    fn non_ff_push_is_halted_without_reply() {
        let fx = Fixture::new();
        git(fx.work.path(), &["commit", "--allow-empty", "-m", "work"]);
        diverge_origin(fx.origin.path());
        fx.set_head_oid(&sha(fx.work.path()));

        let mut rec = fx.record();
        let gh = fx.gh();
        let spec = fx.spec(&gh);
        let err = verify_then_publish(fx.work.path(), &mut rec, None, BODY, &spec).unwrap_err();
        assert_halted(err);
        assert_eq!(rec.state, ThreadState::Halted);
        assert_eq!(rec.reply_id, None);
        assert_eq!(rec.last_host_step.as_deref(), Some("ff-push"));
        assert_no_reply_mutation(&fx.gh_log());
        assert!(!fx.gh_log().contains("headRefOid"));
        assert_ne!(fx.origin_sha(), sha(fx.work.path()));
    }

    #[test]
    fn stale_graphql_ls_remote_contains_produced_replies() {
        let fx = Fixture::new();
        git(fx.work.path(), &["commit", "--allow-empty", "-m", "work"]);
        let produced = sha(fx.work.path());
        fx.set_head_oid(&fx.baseline);

        let mut rec = fx.record();
        let gh = fx.gh();
        let spec = fx.spec(&gh);
        let got = verify_then_publish(fx.work.path(), &mut rec, None, BODY, &spec).unwrap();

        assert_eq!(
            got,
            Proceed::Replied {
                produced_commit: produced.clone(),
                reply_id: REPLY_ID.into(),
            }
        );
        assert_eq!(rec.state, ThreadState::Replied);
        assert_eq!(rec.reason, None);
        assert_eq!(rec.last_host_step.as_deref(), Some("reply"));
        assert_eq!(fx.origin_sha(), produced);
        assert_eq!(fx.head_oid_query_count(), 0);
        let log = fx.gh_log();
        assert!(log.contains("addPullRequestReviewThreadReply"), "{log}");
        assert!(!log.contains("headRefOid"), "{log}");
    }

    #[test]
    fn remote_oid_without_produced_is_halted_without_reply() {
        let fx = Fixture::new();
        git(fx.work.path(), &["commit", "--allow-empty", "-m", "work"]);
        let produced = sha(fx.work.path());
        fx.set_head_oid(&fx.baseline);

        let gh = fx.gh();
        let spec = fx.spec(&gh);
        let err = wait_for_remote_containment(fx.work.path(), &produced, &spec).unwrap_err();
        let halted = assert_halted(err);
        assert!(
            halted.reason.contains("remote OID does not contain"),
            "{}",
            halted.reason
        );
        assert_eq!(fx.origin_sha(), fx.baseline);
        assert_ne!(produced, fx.baseline);
        let log = fx.gh_log();
        assert_eq!(fx.head_oid_query_count(), HEAD_OID_ATTEMPTS as usize);
        assert!(log.contains("headRefOid"), "{log}");
        assert_no_reply_mutation(&log);
    }

    #[test]
    fn stale_then_current_head_oid_still_replies() {
        let _guard = ls_remote_unavailable();
        let fx = Fixture::new();
        git(fx.work.path(), &["commit", "--allow-empty", "-m", "work"]);
        let produced = sha(fx.work.path());
        fx.set_head_oid_then(&fx.baseline, &produced);

        let mut rec = fx.record();
        let gh = fx.gh();
        let spec = fx.spec(&gh);
        let got = verify_then_publish(fx.work.path(), &mut rec, None, BODY, &spec).unwrap();

        assert_eq!(
            got,
            Proceed::Replied {
                produced_commit: produced.clone(),
                reply_id: REPLY_ID.into(),
            }
        );
        assert_eq!(rec.state, ThreadState::Replied);
        assert_eq!(fx.origin_sha(), produced);
        assert_eq!(fx.head_oid_query_count(), 2);
        let log = fx.gh_log();
        assert!(log.contains("addPullRequestReviewThreadReply"), "{log}");
    }

    #[test]
    fn check_stdout_streams_to_sink_before_status() {
        let fx = Fixture::new();
        git(fx.work.path(), &["commit", "--allow-empty", "-m", "work"]);
        let script_dir = tempfile::tempdir().unwrap();
        let script = script_dir.path().join("echo-check.sh");
        fs::write(&script, "#!/bin/sh\necho check-hello\nexit 0\n").unwrap();
        chmod_exec(&script);
        let check = [script.to_string_lossy().into_owned()];
        let mut sink = VecSink::new();
        let got = verify(fx.work.path(), &fx.baseline, Some(&check), Some(&mut sink)).unwrap();
        assert!(matches!(got, Verify::Ready { .. }));
        assert!(sink.steps.iter().any(|s| s == "verify"), "{:?}", sink.steps);
        assert!(sink.steps.iter().any(|s| s == "check"), "{:?}", sink.steps);
        assert!(
            sink.logs.iter().any(|l| l.contains("check-hello")),
            "{:?}",
            sink.logs
        );
    }

    #[test]
    fn empty_body_is_halted_before_push() {
        let fx = Fixture::new();
        git(fx.work.path(), &["commit", "--allow-empty", "-m", "work"]);
        fx.set_head_oid(&sha(fx.work.path()));

        let mut rec = fx.record();
        let gh = fx.gh();
        let spec = fx.spec(&gh);
        let err = verify_then_publish(fx.work.path(), &mut rec, None, "  \n", &spec).unwrap_err();
        let halted = assert_halted(err);
        assert!(
            halted.reason.contains("empty reply body"),
            "{}",
            halted.reason
        );
        assert_eq!(rec.state, ThreadState::Halted);
        assert_eq!(rec.reason.as_deref(), Some("empty reply body"));
        assert_eq!(fx.origin_sha(), fx.baseline);
        assert_no_reply_mutation(&fx.gh_log());
        assert!(!fx.gh_log().contains("headRefOid"));
    }

    #[test]
    fn ghe_passes_hostname() {
        let mut fx = Fixture::new();
        fx.remote.host = "ghe.example.com".into();
        git(fx.work.path(), &["commit", "--allow-empty", "-m", "work"]);
        let produced = sha(fx.work.path());
        fx.set_head_oid(&produced);

        let mut rec = fx.record();
        let gh = fx.gh();
        let spec = fx.spec(&gh);
        verify_then_publish(fx.work.path(), &mut rec, None, BODY, &spec).unwrap();
        let log = fx.gh_log();
        assert!(
            log.contains("api --hostname ghe.example.com graphql"),
            "{log}"
        );
        assert!(
            !log.contains("--hostname ghe.example.com api"),
            "hostname must follow api, not precede it: {log}"
        );
        assert_eq!(rec.state, ThreadState::Replied);
    }

    fn write_counted_gh(dir: &Path, after_count: &str) -> (Gh, PathBuf) {
        let count = dir.join("gh.count");
        let path = dir.join("mock-gh");
        let mut script = format!(
            "#!/bin/sh\n\
             count='{count}'\n\
             n=0\n\
             if [ -f \"$count\" ] && [ -s \"$count\" ]; then\n\
               n=$(cat \"$count\")\n\
             fi\n\
             n=$((n+1))\n\
             printf '%s' \"$n\" > \"$count\"\n\
             cat >/dev/null\n",
            count = count.display(),
        );
        script.push_str(after_count);
        fs::write(&path, script).unwrap();
        chmod_exec(&path);
        (Gh { program: path }, count)
    }

    fn read_gh_count(count: &Path) -> u32 {
        fs::read_to_string(count)
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0)
    }

    #[test]
    fn gh_graphql_should_return_ok_when_first_attempt_is_tls_timeout() {
        let dir = tempfile::tempdir().unwrap();
        let (gh, count) = write_counted_gh(
            dir.path(),
            r#"if [ "$n" -eq 1 ]; then
  echo 'Post "https://api.github.com/graphql": net/http: TLS handshake timeout' >&2
  exit 1
fi
printf '%s\n' '{"data":{"ok":true}}'
"#,
        );
        let value = gh_graphql(&gh, "github.com", "query { ok }", json!({})).unwrap();
        assert_eq!(
            value.pointer("/data/ok").and_then(Value::as_bool),
            Some(true)
        );
        assert_eq!(read_gh_count(&count), 2);
    }

    #[test]
    fn gh_graphql_should_halt_without_retry_when_auth_fails() {
        let dir = tempfile::tempdir().unwrap();
        let (gh, count) = write_counted_gh(
            dir.path(),
            "echo 'error: you are not logged into any GitHub hosts. To log in, run: gh auth login' >&2\n\
             exit 1\n",
        );
        let err = gh_graphql(&gh, "github.com", "query { ok }", json!({})).unwrap_err();
        let halted = assert_halted(err);
        assert!(halted.reason.contains("gh failed:"), "{}", halted.reason);
        assert!(halted.reason.contains("gh auth"), "{}", halted.reason);
        assert_eq!(read_gh_count(&count), 1);
    }

    #[test]
    fn transient_gh_stderr_should_match_tls_timeout_and_gateway_flakes() {
        assert!(is_transient_gh_stderr(
            r#"Post "https://api.github.com/graphql": net/http: TLS handshake timeout"#
        ));
        assert!(is_transient_gh_stderr("read: connection reset by peer"));
        assert!(is_transient_gh_stderr("unexpected EOF"));
        assert!(is_transient_gh_stderr("HTTP 502: Bad Gateway"));
        assert!(is_transient_gh_stderr("HTTP 503"));
        assert!(is_transient_gh_stderr("HTTP 504: Gateway Timeout"));
    }

    #[test]
    fn transient_gh_stderr_should_reject_auth_and_graphql_errors() {
        assert!(!is_transient_gh_stderr(
            "error: you are not logged into any GitHub hosts. To log in, run: gh auth login"
        ));
        assert!(!is_transient_gh_stderr("HTTP 401: Bad credentials"));
        assert!(!is_transient_gh_stderr("HTTP 403: Resource not accessible"));
        assert!(!is_transient_gh_stderr(
            r#"{"errors":[{"message":"Could not resolve to a PullRequest"}]}"#
        ));
    }
}

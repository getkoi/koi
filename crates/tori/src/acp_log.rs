//! The opt-in ACP traffic log (ADR-0072): a debugging aid that records the
//! JSON-RPC lines Tori exchanges with an agent adapter, plus the adapter's
//! stderr, as JSON Lines.
//!
//! Tori retains nothing by default, and this is the one explicit exception, so
//! it is built to stay small and loud:
//!
//! - **Off unless the caller opens one.** Tori never chooses a path or reads a
//!   flag: the caller creates an [`AcpLog`] and hands it to a turn
//!   ([`crate::TurnRequest::acp_log`], `None` by default). Without it no line is
//!   captured, copied or queued.
//! - **Raw lines, tapped where the SDK offers it.** `AcpAgent::with_debug` sees
//!   every line written to the adapter's stdin, read from its stdout and read
//!   from its stderr. That is the whole tap: no `tracing` subscriber, no fork of
//!   the SDK.
//! - **Redacted before it is queued.** A JSON-RPC line is parsed and every string
//!   (keys included) goes through [`crate::redact`]; a line that is not JSON, or
//!   is too long to parse, is redacted as text. The log still holds prompts, file
//!   contents and diffs by nature: redaction masks secrets and control sequences,
//!   not code.
//! - **Bounded.** One record keeps at most [`MESSAGE_BYTES`] of message (cut with
//!   `"truncated": true` and the original size); the file stops growing at
//!   [`FILE_BYTES`] (a `cap_reached` line says so, later lines are counted, not
//!   written); the queue to the writer holds at most [`QUEUE_LINES`] lines and
//!   [`QUEUE_BYTES`] bytes.
//! - **Never slows the agent.** Recording happens inside the SDK's transport, so
//!   it never waits: when the queue is full the line is dropped and counted, and
//!   the writer records a `dropped` line before the next one it writes.
//! - **Whole lines.** One writer thread owns the file and writes each record with
//!   one `write_all`, so parallel turns never interleave partial lines.
//! - **A new, private file.** [`AcpLog::create`] refuses a path inside any folder
//!   the caller names (yokai names the repository and the working folder, which
//!   can be committed), opens with `create_new` (an existing file or a symlink
//!   at the path is refused, never followed, appended to or replaced) and mode
//!   `0600` on Unix.

use crate::events as ev;
use anyhow::{anyhow, bail, Context, Result};
use serde::Serialize;
use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Most bytes of one message kept in a record (the `msg` once serialized, or the
/// `line` text). Longer messages are cut and flagged `"truncated": true`.
pub const MESSAGE_BYTES: usize = 32 * 1024;
/// The file never grows past this many bytes.
pub const FILE_BYTES: u64 = 64 * 1024 * 1024;
/// Most bytes waiting for the writer; past it lines are dropped and counted.
pub const QUEUE_BYTES: usize = 8 * 1024 * 1024;
/// Most lines waiting for the writer; past it lines are dropped and counted.
pub const QUEUE_LINES: usize = 4096;
/// Format version written in the `start` line.
pub const FORMAT_VERSION: u32 = 1;
/// The warning the `start` line carries, so a log read on its own still says what it holds.
pub const CONTENT_WARNING: &str =
    "This file holds prompts, file contents and diffs from an agent run. \
Secrets with a known shape or a secret-named environment variable are masked; nothing else is. \
Review it before sharing.";

/// Room kept below [`FILE_BYTES`] for the `cap_reached` and `end` lines.
const TRAILER_RESERVE: u64 = 4 * 1024;
/// A JSON-RPC line longer than this many multiples of the message cap is not
/// parsed: it will be cut anyway, so it is redacted as text (bounded work).
const PARSE_FACTOR: usize = 4;
/// How long [`AcpLog::finish`] waits for the writer to drain.
const FINISH_WAIT: Duration = Duration::from_secs(2);

/// Which way a line went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Tori → adapter (its stdin).
    Sent,
    /// Adapter → Tori (its stdout).
    Received,
    /// The adapter's stderr.
    Stderr,
}

impl Direction {
    pub fn as_str(self) -> &'static str {
        match self {
            Direction::Sent => "sent",
            Direction::Received => "received",
            Direction::Stderr => "stderr",
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Limits {
    message: usize,
    file: u64,
    queue_bytes: usize,
    queue_lines: usize,
}

const LIMITS: Limits = Limits {
    message: MESSAGE_BYTES,
    file: FILE_BYTES,
    queue_bytes: QUEUE_BYTES,
    queue_lines: QUEUE_LINES,
};

/// Counters shared with the writer thread.
#[derive(Default)]
struct Counters {
    /// Bytes queued and not yet written.
    queued: AtomicUsize,
    /// Lines dropped since the writer last reported them.
    dropped: AtomicU64,
}

enum Msg {
    Line(String),
    Finish(mpsc::Sender<()>),
}

struct Shared {
    tx: SyncSender<Msg>,
    counters: Arc<Counters>,
    turns: AtomicU64,
    path: Option<PathBuf>,
    limits: Limits,
}

impl Drop for Shared {
    /// The last handle is gone: let the writer drain and write its `end` line.
    fn drop(&mut self) {
        let (ack, done) = mpsc::channel();
        if self.tx.send(Msg::Finish(ack)).is_ok() {
            let _ = done.recv_timeout(FINISH_WAIT);
        }
    }
}

/// An open ACP traffic log. Cheap to clone; every clone writes to the same file
/// through one writer thread. Created only by the caller ([`Self::create`]).
#[derive(Clone)]
pub struct AcpLog(Arc<Shared>);

impl std::fmt::Debug for AcpLog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AcpLog")
            .field("path", &self.0.path)
            .finish()
    }
}

impl AcpLog {
    /// Create a new log file at `path` (relative paths resolve against the
    /// current directory). Fails, writing nothing, when:
    /// - the folder that would hold it does not exist;
    /// - it would land inside any of `refuse_inside` (after resolving symlinks);
    /// - anything already exists at `path`, a symlink included (never followed,
    ///   appended to or replaced).
    ///
    /// The file is created owner-only (`0600`) on Unix and starts with a `start`
    /// line carrying [`CONTENT_WARNING`] and the caps.
    pub fn create(path: &Path, refuse_inside: &[&Path]) -> Result<Self> {
        let target = resolve_target(path, refuse_inside)?;
        let file = open_new(&target)?;
        Self::start(Box::new(file), Some(target), LIMITS)
    }

    fn start(out: Box<dyn Write + Send>, path: Option<PathBuf>, limits: Limits) -> Result<Self> {
        let (tx, rx) = mpsc::sync_channel(limits.queue_lines);
        let counters = Arc::new(Counters::default());
        let writer = Writer {
            out,
            counters: counters.clone(),
            limits,
            written: 0,
            lines: 0,
            capped: false,
            over_cap: 0,
            queue_drops: 0,
            failed: false,
            ended: false,
        };
        std::thread::Builder::new()
            .name("tori-acp-log".into())
            .spawn(move || writer.run(rx))
            .context("starting the ACP log writer")?;
        let log = Self(Arc::new(Shared {
            tx,
            counters,
            turns: AtomicU64::new(0),
            path,
            limits,
        }));
        log.enqueue(meta_line(
            "start",
            serde_json::json!({
                "format": FORMAT_VERSION,
                "tori": env!("CARGO_PKG_VERSION"),
                "warning": CONTENT_WARNING,
                "message_bytes": limits.message,
                "file_bytes": limits.file,
            }),
        ));
        Ok(log)
    }

    /// The file this log writes (resolved), if it writes one.
    pub fn path(&self) -> Option<&Path> {
        self.0.path.as_deref()
    }

    /// Open one connection's scope: every line recorded through it carries a turn
    /// number (unique in this log), the agent and the role. `kind` says what the
    /// connection is for (`turn`, `handshake`, `listing`); a `turn_start` line
    /// opens the scope.
    pub fn turn(&self, kind: &str, agent: &str, role: Option<&str>) -> TurnLog {
        let turn = self.0.turns.fetch_add(1, Ordering::SeqCst) + 1;
        let t = TurnLog {
            log: self.clone(),
            turn,
            agent: crate::redact(agent).into(),
            role: role.map(|r| crate::redact(r).into()),
            session: Arc::new(Mutex::new(None)),
        };
        t.meta("turn_start", serde_json::json!({ "kind": kind }));
        t
    }

    /// Wait (at most 2 s) for every queued line to be written and write the `end`
    /// line. Later records are dropped. Call before `std::process::exit`, which
    /// skips destructors; dropping the last handle does the same.
    pub fn finish(&self) {
        let (ack, done) = mpsc::channel();
        if self.0.tx.send(Msg::Finish(ack)).is_ok() {
            let _ = done.recv_timeout(FINISH_WAIT);
        }
    }

    /// Queue one finished record. Never blocks: a full queue drops the line and
    /// counts it.
    fn enqueue(&self, line: String) {
        let len = line.len();
        let c = &self.0.counters;
        if c.queued.fetch_add(len, Ordering::SeqCst) + len > self.0.limits.queue_bytes {
            c.queued.fetch_sub(len, Ordering::SeqCst);
            c.dropped.fetch_add(1, Ordering::SeqCst);
            return;
        }
        match self.0.tx.try_send(Msg::Line(line)) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => {
                c.queued.fetch_sub(len, Ordering::SeqCst);
                c.dropped.fetch_add(1, Ordering::SeqCst);
            }
            // Finished: the log is closed, nothing more is written.
            Err(TrySendError::Disconnected(_)) => {
                c.queued.fetch_sub(len, Ordering::SeqCst);
            }
        }
    }
}

/// One connection's scope in an [`AcpLog`] (see [`AcpLog::turn`]).
#[derive(Clone)]
pub struct TurnLog {
    log: AcpLog,
    turn: u64,
    agent: Arc<str>,
    role: Option<Arc<str>>,
    session: Arc<Mutex<Option<String>>>,
}

impl std::fmt::Debug for TurnLog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TurnLog")
            .field("turn", &self.turn)
            .field("agent", &self.agent)
            .finish()
    }
}

impl TurnLog {
    /// The turn number lines of this scope carry.
    pub fn number(&self) -> u64 {
        self.turn
    }

    /// Record one line as it crossed the adapter's stdio. Redacts, caps and
    /// queues it; never blocks.
    pub fn record(&self, dir: Direction, raw: &str) {
        let (msg, line, bytes) = payload(raw, dir, self.log.0.limits.message);
        let session = self.session.lock().unwrap().clone();
        self.log.enqueue(to_line(&Record {
            ts: timestamp(),
            dir: dir.as_str(),
            event: None,
            turn: Some(self.turn),
            agent: Some(&self.agent),
            role: self.role.as_deref(),
            session,
            msg,
            line,
            truncated: bytes.map(|_| true),
            bytes,
            detail: None,
        }));
    }

    /// Lines recorded from now on carry this session id.
    pub fn set_session(&self, id: &str) {
        *self.session.lock().unwrap() = Some(crate::events::short(id, ev::SHORT_FIELD_BYTES));
    }

    /// Close the scope with a `turn_end` line (`detail`: how it ended).
    pub fn end(&self, detail: Value) {
        self.meta("turn_end", detail);
    }

    fn meta(&self, event: &str, mut detail: Value) {
        redact_value(&mut detail);
        let session = self.session.lock().unwrap().clone();
        self.log.enqueue(to_line(&Record {
            ts: timestamp(),
            dir: "meta",
            event: Some(event),
            turn: Some(self.turn),
            agent: Some(&self.agent),
            role: self.role.as_deref(),
            session,
            detail: Some(detail),
            ..Record::default()
        }));
    }
}

/// One JSON Lines record. Field order is the reading order.
#[derive(Serialize, Default)]
struct Record<'a> {
    ts: String,
    /// `sent` | `received` | `stderr` | `meta`.
    dir: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    event: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    turn: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    agent: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    role: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    session: Option<String>,
    /// The JSON-RPC message, redacted, when it parsed and fit.
    #[serde(skip_serializing_if = "Option::is_none")]
    msg: Option<Value>,
    /// The line as redacted text, when it was not JSON or did not fit.
    #[serde(skip_serializing_if = "Option::is_none")]
    line: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    truncated: Option<bool>,
    /// The original size in bytes, when the line was cut.
    #[serde(skip_serializing_if = "Option::is_none")]
    bytes: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<Value>,
}

fn to_line(record: &Record<'_>) -> String {
    // Serializing a struct of strings and numbers cannot fail.
    serde_json::to_string(record).unwrap_or_default()
}

fn meta_line(event: &str, detail: Value) -> String {
    to_line(&Record {
        ts: timestamp(),
        dir: "meta",
        event: Some(event),
        detail: Some(detail),
        ..Record::default()
    })
}

/// Redact and cap one raw line: `(msg, line, original size if cut)`. A JSON
/// message is parsed and redacted string by string, so a secret spelled with
/// JSON escapes is masked once decoded; anything else is redacted as text, the
/// redaction running before the cut so a token is never left half visible.
fn payload(
    raw: &str,
    dir: Direction,
    limit: usize,
) -> (Option<Value>, Option<String>, Option<usize>) {
    if dir != Direction::Stderr && raw.len() <= limit.saturating_mul(PARSE_FACTOR) {
        if let Ok(mut value) = serde_json::from_str::<Value>(raw) {
            redact_value(&mut value);
            let text = serde_json::to_string(&value).unwrap_or_default();
            if text.len() <= limit {
                return (Some(value), None, None);
            }
            let (kept, _) = ev::clip(&text, limit, 0);
            return (None, Some(cut_marker(kept)), Some(raw.len()));
        }
    }
    let (kept, cut) = ev::clip(raw, limit, 0);
    if cut {
        (None, Some(cut_marker(kept)), Some(raw.len()))
    } else {
        (None, Some(kept), None)
    }
}

/// End a cut line with `…` (within the same byte budget).
fn cut_marker(mut kept: String) -> String {
    let mark = '…';
    let mut end = kept.len().saturating_sub(mark.len_utf8());
    while end > 0 && !kept.is_char_boundary(end) {
        end -= 1;
    }
    kept.truncate(end);
    kept.push(mark);
    kept
}

/// Redact every string in a JSON value, object keys included.
fn redact_value(value: &mut Value) {
    match value {
        Value::String(s) => *s = crate::redact(s),
        Value::Array(items) => items.iter_mut().for_each(redact_value),
        Value::Object(map) => {
            let old = std::mem::take(map);
            for (k, mut v) in old {
                redact_value(&mut v);
                map.insert(crate::redact(&k), v);
            }
        }
        _ => {}
    }
}

/// Resolve where the file goes, and refuse the forbidden folders.
fn resolve_target(path: &Path, refuse_inside: &[&Path]) -> Result<PathBuf> {
    let name = path
        .file_name()
        .ok_or_else(|| anyhow!("`{}` does not name a file for the ACP log", path.display()))?;
    let parent = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    let dir = std::fs::canonicalize(parent).with_context(|| {
        format!(
            "the folder for the ACP log `{}` does not exist (it is never created)",
            path.display()
        )
    })?;
    let target = dir.join(name);
    for root in refuse_inside {
        let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
        if target.starts_with(&root) {
            bail!(
                "refusing to write the ACP log inside `{}`: files there can end up in a commit. \
                 Choose a path outside the repository and the working folder (e.g. /tmp/acp.jsonl)",
                root.display()
            );
        }
    }
    Ok(target)
}

/// Create the file new and owner-only. `create_new` is `O_CREAT | O_EXCL`: it
/// fails on anything already there, a symlink included, without following it.
fn open_new(target: &Path) -> Result<std::fs::File> {
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        opts.mode(0o600);
    }
    opts.open(target).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            anyhow!(
                "refusing to use `{}` for the ACP log: something already exists there. The log \
                 is always a new file (an existing file or symlink is never followed, appended \
                 to or replaced); pick a new path or remove the old one",
                target.display()
            )
        } else {
            anyhow!("creating the ACP log `{}`: {e}", target.display())
        }
    })
}

/// The writer thread: owns the file, writes whole lines, enforces the file cap.
struct Writer {
    out: Box<dyn Write + Send>,
    counters: Arc<Counters>,
    limits: Limits,
    written: u64,
    lines: u64,
    capped: bool,
    over_cap: u64,
    queue_drops: u64,
    failed: bool,
    ended: bool,
}

impl Writer {
    fn run(mut self, rx: Receiver<Msg>) {
        loop {
            match rx.recv() {
                Ok(Msg::Line(line)) => {
                    self.counters.queued.fetch_sub(line.len(), Ordering::SeqCst);
                    self.report_drops();
                    self.put(&line);
                }
                Ok(Msg::Finish(ack)) => {
                    self.end();
                    let _ = ack.send(());
                    return;
                }
                Err(_) => {
                    self.end();
                    return;
                }
            }
        }
    }

    /// Lines the queue dropped since the last report become one `dropped` line.
    fn report_drops(&mut self) {
        let n = self.counters.dropped.swap(0, Ordering::SeqCst);
        if n > 0 {
            self.queue_drops += n;
            self.put(&meta_line(
                "dropped",
                serde_json::json!({ "count": n, "reason": "queue_full" }),
            ));
        }
    }

    fn put(&mut self, line: &str) {
        if self.capped || self.failed {
            self.over_cap += u64::from(self.capped);
            return;
        }
        let room = self.limits.file.saturating_sub(TRAILER_RESERVE);
        if self.written + line.len() as u64 + 1 > room {
            self.capped = true;
            self.over_cap += 1;
            self.write_raw(&meta_line(
                "cap_reached",
                serde_json::json!({ "file_bytes": self.limits.file }),
            ));
            return;
        }
        self.write_raw(line);
        self.lines += 1;
    }

    fn write_raw(&mut self, line: &str) {
        if self.failed {
            return;
        }
        let mut buf = Vec::with_capacity(line.len() + 1);
        buf.extend_from_slice(line.as_bytes());
        buf.push(b'\n');
        match self.out.write_all(&buf).and_then(|()| self.out.flush()) {
            Ok(()) => self.written += buf.len() as u64,
            Err(_) => self.failed = true,
        }
    }

    fn end(&mut self) {
        if self.ended {
            return;
        }
        self.ended = true;
        self.report_drops();
        let line = meta_line(
            "end",
            serde_json::json!({
                "lines": self.lines,
                "dropped_queue_full": self.queue_drops,
                "dropped_over_cap": self.over_cap,
            }),
        );
        self.write_raw(&line);
    }
}

/// Now as RFC 3339 UTC with milliseconds (`2026-12-04T10:15:02.123Z`).
fn timestamp() -> String {
    let d = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format_utc(d.as_secs(), d.subsec_millis())
}

fn format_utc(secs: u64, millis: u32) -> String {
    let (y, m, d) = civil_from_days((secs / 86_400) as i64);
    let rem = secs % 86_400;
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{millis:03}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// Days since 1970-01-01 → (year, month, day), proleptic Gregorian (H. Hinnant).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::Receiver as StdReceiver;

    fn scratch(name: &str) -> PathBuf {
        let n = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("tori-acplog-{name}-{n}"));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn lines(path: &Path) -> Vec<Value> {
        std::fs::read_to_string(path)
            .unwrap()
            .lines()
            .map(|l| {
                serde_json::from_str(l).unwrap_or_else(|e| panic!("not one JSON line ({e}): {l}"))
            })
            .collect()
    }

    fn events(lines: &[Value], event: &str) -> Vec<Value> {
        lines
            .iter()
            .filter(|l| l["event"] == event)
            .cloned()
            .collect()
    }

    #[test]
    fn utc_timestamps_are_rfc3339() {
        assert_eq!(format_utc(0, 0), "1970-01-01T00:00:00.000Z");
        assert_eq!(
            format_utc(1_704_067_200 + 3_723, 45),
            "2024-01-01T01:02:03.045Z"
        );
        assert_eq!(format_utc(951_782_400, 999), "2000-02-29T00:00:00.999Z");
        assert_eq!(format_utc(4_102_444_799, 0), "2099-12-31T23:59:59.000Z");
    }

    #[test]
    fn a_turn_records_both_directions_as_whole_json_lines() {
        let dir = scratch("dirs");
        let path = dir.join("acp.jsonl");
        let log = AcpLog::create(&path, &[]).unwrap();
        let t = log.turn("turn", "cursor", Some("coder"));
        t.record(
            Direction::Sent,
            r#"{"jsonrpc":"2.0","id":"1","method":"initialize","params":{"protocolVersion":1}}"#,
        );
        t.set_session("s1");
        t.record(
            Direction::Received,
            r#"{"jsonrpc":"2.0","id":"1","result":{"protocolVersion":1}}"#,
        );
        t.record(Direction::Stderr, "adapter: \u{1b}[31mready\u{1b}[0m");
        t.end(serde_json::json!({ "stop_reason": "end_turn" }));
        log.finish();
        let got = lines(&path);
        assert_eq!(got[0]["event"], "start");
        assert_eq!(got[0]["detail"]["warning"], CONTENT_WARNING);
        assert_eq!(got[1]["event"], "turn_start");
        assert_eq!(got[2]["dir"], "sent");
        assert_eq!(got[2]["msg"]["method"], "initialize");
        assert_eq!(got[2]["turn"], 1);
        assert_eq!(got[2]["agent"], "cursor");
        assert_eq!(got[2]["role"], "coder");
        assert!(got[2].get("session").is_none());
        assert_eq!(got[3]["dir"], "received");
        assert_eq!(got[3]["session"], "s1");
        assert_eq!(got[4]["dir"], "stderr");
        assert_eq!(
            got[4]["line"], "adapter: ready",
            "control sequences are stripped"
        );
        assert_eq!(got[5]["event"], "turn_end");
        assert_eq!(got.last().unwrap()["event"], "end");
        assert!(got[2]["ts"].as_str().unwrap().ends_with('Z'));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_long_message_is_cut_with_a_marker_and_its_size() {
        let dir = scratch("cut");
        let path = dir.join("acp.jsonl");
        let log = AcpLog::create(&path, &[]).unwrap();
        let t = log.turn("turn", "cursor", None);
        let big = format!(
            r#"{{"jsonrpc":"2.0","method":"session/update","params":{{"text":"{}"}}}}"#,
            "word ".repeat(20_000)
        );
        t.record(Direction::Received, &big);
        t.record(Direction::Stderr, &"e".repeat(200_000));
        log.finish();
        let got = lines(&path);
        for rec in [&got[2], &got[3]] {
            let line = rec["line"].as_str().unwrap();
            assert!(line.len() <= MESSAGE_BYTES, "{}", line.len());
            assert!(line.ends_with('…'));
            assert_eq!(rec["truncated"], true);
            assert!(rec.get("msg").is_none());
        }
        assert_eq!(got[2]["bytes"], big.len());
        assert_eq!(got[3]["bytes"], 200_000);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_file_stops_at_its_cap_and_says_so() {
        let buf = SharedBuf::default();
        let limits = Limits {
            message: 1024,
            file: 16 * 1024,
            queue_bytes: QUEUE_BYTES,
            queue_lines: QUEUE_LINES,
        };
        let log = AcpLog::start(Box::new(buf.clone()), None, limits).unwrap();
        let t = log.turn("turn", "cursor", None);
        for i in 0..2_000 {
            t.record(Direction::Stderr, &format!("line {i} {}", "x".repeat(200)));
        }
        log.finish();
        let text = buf.text();
        assert!(text.len() as u64 <= limits.file, "{} bytes", text.len());
        let got: Vec<Value> = text
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(events(&got, "cap_reached").len(), 1);
        let end = &events(&got, "end")[0];
        assert!(end["detail"]["dropped_over_cap"].as_u64().unwrap() > 1_000);
        buf.0.lock().unwrap().clear();
    }

    #[test]
    fn a_full_queue_drops_lines_counts_them_and_never_blocks() {
        let (gate_tx, gate_rx) = mpsc::channel::<()>();
        let out = Gated {
            gate: gate_rx,
            buf: SharedBuf::default(),
        };
        let buf = out.buf.clone();
        let limits = Limits {
            message: 1024,
            file: FILE_BYTES,
            queue_bytes: QUEUE_BYTES,
            queue_lines: 4,
        };
        let log = AcpLog::start(Box::new(out), None, limits).unwrap();
        let t = log.turn("turn", "cursor", None);
        let started = std::time::Instant::now();
        for i in 0..100 {
            t.record(Direction::Stderr, &format!("line {i}"));
        }
        assert!(
            started.elapsed() < Duration::from_secs(1),
            "recording must not wait for the writer"
        );
        // Release the writer: everything queued is written, then the drops.
        drop(gate_tx);
        t.record(Direction::Stderr, "after");
        log.finish();
        let got: Vec<Value> = buf
            .text()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        let dropped: u64 = events(&got, "dropped")
            .iter()
            .map(|d| d["detail"]["count"].as_u64().unwrap())
            .sum();
        let written = got.iter().filter(|l| l["dir"] == "stderr").count() as u64;
        // start + turn_start + 100 lines + "after" were offered.
        assert!(dropped > 0, "{got:?}");
        assert_eq!(
            written + dropped + 2,
            103,
            "every line is written or counted"
        );
        let end = &events(&got, "end")[0];
        assert_eq!(
            end["detail"]["dropped_queue_full"].as_u64().unwrap(),
            dropped
        );
    }

    #[test]
    fn the_queue_is_bounded_in_bytes_too() {
        let (gate_tx, gate_rx) = mpsc::channel::<()>();
        let limits = Limits {
            message: 64 * 1024,
            file: FILE_BYTES,
            queue_bytes: 64 * 1024,
            queue_lines: QUEUE_LINES,
        };
        let out = Gated {
            gate: gate_rx,
            buf: SharedBuf::default(),
        };
        let log = AcpLog::start(Box::new(out), None, limits).unwrap();
        let t = log.turn("turn", "cursor", None);
        for _ in 0..100 {
            t.record(Direction::Stderr, &"y ".repeat(8 * 1024));
        }
        let c = &log.0.counters;
        assert!(c.queued.load(Ordering::SeqCst) <= limits.queue_bytes);
        assert!(c.dropped.load(Ordering::SeqCst) > 90);
        drop(gate_tx);
    }

    #[test]
    fn parallel_turns_keep_every_line_whole() {
        let dir = scratch("parallel");
        let path = dir.join("acp.jsonl");
        let log = AcpLog::create(&path, &[]).unwrap();
        let threads: Vec<_> = (0..8)
            .map(|n| {
                let log = log.clone();
                std::thread::spawn(move || {
                    let t = log.turn("turn", &format!("agent{n}"), Some("coder"));
                    for i in 0..200 {
                        t.record(
                            Direction::Received,
                            &format!(
                                r#"{{"jsonrpc":"2.0","method":"session/update","params":{{"n":{n},"i":{i},"pad":"{}"}}}}"#,
                                "p".repeat(1000)
                            ),
                        );
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        log.finish();
        let got = lines(&path);
        let records = got.iter().filter(|l| l["dir"] == "received").count();
        let dropped: u64 = events(&got, "dropped")
            .iter()
            .map(|d| d["detail"]["count"].as_u64().unwrap())
            .sum();
        assert_eq!(records as u64 + dropped, 8 * 200);
        for rec in got.iter().filter(|l| l["dir"] == "received") {
            assert_eq!(rec["msg"]["params"]["pad"].as_str().unwrap().len(), 1000);
            let agent = rec["agent"].as_str().unwrap();
            assert_eq!(format!("agent{}", rec["msg"]["params"]["n"]), agent);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn the_file_is_owner_only() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = scratch("mode");
        let path = dir.join("acp.jsonl");
        let log = AcpLog::create(&path, &[]).unwrap();
        log.finish();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "{mode:o}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_path_inside_a_refused_folder_is_rejected_and_nothing_is_written() {
        let dir = scratch("refuse");
        let repo = dir.join("repo");
        std::fs::create_dir_all(repo.join(".koi/run")).unwrap();
        for inside in [repo.join("acp.jsonl"), repo.join(".koi/run/acp.jsonl")] {
            let err = AcpLog::create(&inside, &[&repo]).unwrap_err().to_string();
            assert!(
                err.contains("refusing to write the ACP log inside"),
                "{err}"
            );
            assert!(!inside.exists());
        }
        // A sneaky spelling through `..` resolves to the same folder.
        let sneaky = dir.join("repo/.koi/../acp.jsonl");
        assert!(AcpLog::create(&sneaky, &[&repo]).is_err());
        // Outside is fine.
        let outside = dir.join("acp.jsonl");
        AcpLog::create(&outside, &[&repo]).unwrap().finish();
        assert!(outside.is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_through_the_folder_does_not_escape_the_refusal() {
        let dir = scratch("dirlink");
        let repo = dir.join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        let alias = dir.join("alias");
        std::os::unix::fs::symlink(&repo, &alias).unwrap();
        assert!(AcpLog::create(&alias.join("acp.jsonl"), &[&repo]).is_err());
        assert!(!repo.join("acp.jsonl").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_at_the_target_is_refused_not_followed() {
        let dir = scratch("link");
        let victim = dir.join("victim.txt");
        std::fs::write(&victim, "keep me").unwrap();
        let link = dir.join("acp.jsonl");
        std::os::unix::fs::symlink(&victim, &link).unwrap();
        let err = AcpLog::create(&link, &[]).unwrap_err().to_string();
        assert!(err.contains("already exists"), "{err}");
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "keep me");
        // A dangling link is refused too (O_EXCL never follows it).
        let dangling = dir.join("dangling.jsonl");
        std::os::unix::fs::symlink(dir.join("nowhere"), &dangling).unwrap();
        assert!(AcpLog::create(&dangling, &[]).is_err());
        assert!(!dir.join("nowhere").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_existing_file_is_never_clobbered_or_appended_to() {
        let dir = scratch("exists");
        let path = dir.join("acp.jsonl");
        std::fs::write(&path, "unrelated\n").unwrap();
        assert!(AcpLog::create(&path, &[]).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "unrelated\n");
        // A missing folder is not created.
        let missing = dir.join("no/such/dir/acp.jsonl");
        let err = AcpLog::create(&missing, &[]).unwrap_err().to_string();
        assert!(err.contains("does not exist"), "{err}");
        assert!(!dir.join("no").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn json_escapes_cannot_smuggle_a_token_past_redaction() {
        let dir = scratch("escape");
        let path = dir.join("acp.jsonl");
        let log = AcpLog::create(&path, &[]).unwrap();
        let t = log.turn("turn", "cursor", None);
        let token = format!("ghp_{}", "A1b2C3d4".repeat(5));
        // `g` is `g`: textual redaction alone would miss this spelling.
        let escaped = token.replacen('g', "\\u0067", 1);
        t.record(
            Direction::Sent,
            &format!(r#"{{"jsonrpc":"2.0","method":"x","params":{{"{token}":"{escaped}"}}}}"#),
        );
        log.finish();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains(&token[4..]), "{text}");
        assert!(text.contains(crate::redact::REDACTED));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An in-memory sink shared with the test.
    #[derive(Clone, Default)]
    struct SharedBuf(Arc<Mutex<Vec<u8>>>);

    impl SharedBuf {
        fn text(&self) -> String {
            String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
        }
    }

    impl Write for SharedBuf {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// A sink that blocks until its gate closes — a writer that cannot keep up.
    struct Gated {
        gate: StdReceiver<()>,
        buf: SharedBuf,
    }

    impl Write for Gated {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            // Blocks until the sender is dropped (recv then errors).
            let _ = self.gate.recv();
            self.buf.write(b)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
}

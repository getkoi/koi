//! Bounded progress emission with text coalescing under backpressure.
//!
//! ACP notification handlers must never `await` a full channel (that would stall
//! the agent). Callers create a bounded [`mpsc`] channel of [`PROGRESS_CHANNEL_CAP`]
//! and wrap the sender in [`ProgressEmitter`]. What happens when the channel is
//! full, per variant (ADR-0069):
//!
//! - `AgentText` / `Thought`: on `try_send` Full, append into a pending buffer and
//!   flush on the next successful send (or when a non-text event forces a flush).
//!   Pending buffers themselves are hard-capped at [`PENDING_TEXT_CAP`] so a slow
//!   consumer cannot grow RAM without bound.
//! - `ToolCall`: parked in a pending queue, **merged by tool-call id** (latest
//!   field wins, a `Some` list replaces the whole list), so intermediate statuses
//!   collapse into the latest and a terminal status (`completed` / `failed`) is
//!   kept. The queue holds at most [`PENDING_TOOL_CALLS`] ids; when full, the
//!   oldest id that is *not* terminal is dropped first.
//! - `Plan`, `AvailableCommands`, `Mode`: one pending slot each, latest wins
//!   (each is a complete snapshot).
//! - `SessionInfo`: one pending slot, later fields merged in.
//! - `ConfigChanged`: one pending list, merged by option id (latest value wins),
//!   capped at [`crate::events::CONFIG_VALUES`].
//! - `Notice` / `Raw` / `NonTextContent`: dropped when the channel is full. A
//!   `Notice` / `Raw` first releases held stream text, so it never overtakes it.
//! - `Usage`: keep only the latest if Full (side-band gauge).
//! - Other events: flush pending text and pending structured events first, then
//!   `try_send` (drop on Full).
//!
//! Pending structured events go out, oldest kind first, on the next emit or
//! [`ProgressEmitter::flush`]; [`ProgressEmitter::settle`] (end of a turn, when
//! the agent is done) waits a short, bounded time for the consumer to take them.
//! Under backpressure the order *between* kinds (text vs tool calls vs plan) is
//! approximate; each kind keeps its own order.
//!
//! Every text-bearing event is sanitized here ([`crate::sanitize`]: terminal
//! control sequences stripped), so every consumer (headless, TUI, `.koi/run/`
//! files) receives text that cannot drive a terminal; the payloads of the
//! structured variants are sanitized *and* bounded by their `sanitized()`
//! ([`crate::events`]). Content is not filtered otherwise. Streamed
//! `AgentText` / `Thought` chunks pass through a small per-stream *carry*: an
//! escape sequence left unterminated at the end of a chunk is held (at most
//! [`STREAM_HOLD_CAP`] bytes) until the next chunk, a non-text event, or
//! [`ProgressEmitter::flush`] completes it, so a split sequence is stripped whole.

use crate::events::{self, CommandList, ConfigValue, PlanSnapshot, SessionInfo, ToolCallEvent};
use crate::sanitize::{sanitize, stream_cut};
use crate::ProgressEvent;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc::{self, Receiver, Sender};

/// Default capacity for progress channels. Bounds in-flight events under a slow consumer.
pub const PROGRESS_CHANNEL_CAP: usize = 256;

/// Hard cap on coalesced pending `AgentText` / `Thought` bytes under backpressure.
pub const PENDING_TEXT_CAP: usize = 256 * 1024;

/// Most bytes of a streamed chunk held back, unsanitized, waiting for the rest of
/// an unterminated escape sequence. A longer open sequence is released (and
/// stripped to the end of what has arrived).
pub const STREAM_HOLD_CAP: usize = 4 * 1024;

/// Most distinct tool-call ids parked while the channel is full (each one merged
/// into a single latest-state event; see module docs).
pub const PENDING_TOOL_CALLS: usize = 32;

/// Create a bounded progress channel at [`PROGRESS_CHANNEL_CAP`].
pub fn progress_channel() -> (Sender<ProgressEvent>, Receiver<ProgressEvent>) {
    mpsc::channel(PROGRESS_CHANNEL_CAP)
}

/// Wraps a bounded [`Sender`] and coalesces streamed text when the consumer falls behind.
#[derive(Clone)]
pub struct ProgressEmitter {
    inner: Arc<Inner>,
}

struct Inner {
    tx: Sender<ProgressEvent>,
    pending_text: Mutex<String>,
    pending_thought: Mutex<String>,
    pending_usage: Mutex<Option<(u64, u64)>>,
    /// Raw tails of streamed text not yet sanitized (see module docs).
    carry_text: Mutex<String>,
    carry_thought: Mutex<String>,
    /// Structured events parked under backpressure (see module docs).
    pending: Mutex<Pending>,
}

/// Structured events waiting for a free channel slot.
#[derive(Default)]
struct Pending {
    tools: VecDeque<ToolCallEvent>,
    plan: Option<PlanSnapshot>,
    info: Option<SessionInfo>,
    commands: Option<CommandList>,
    mode: Option<(String, Option<String>)>,
    config: Vec<ConfigValue>,
}

impl Pending {
    fn is_empty(&self) -> bool {
        self.tools.is_empty()
            && self.plan.is_none()
            && self.info.is_none()
            && self.commands.is_none()
            && self.mode.is_none()
            && self.config.is_empty()
    }

    /// Park one structured event (already sanitized), merging per the rules.
    fn park(&mut self, ev: ProgressEvent) {
        match ev {
            ProgressEvent::ToolCall(tc) => {
                if let Some(prev) = self.tools.iter_mut().find(|p| p.id == tc.id) {
                    prev.merge(tc);
                    return;
                }
                if self.tools.len() >= PENDING_TOOL_CALLS {
                    let victim = self
                        .tools
                        .iter()
                        .position(|p| !p.status.is_some_and(|s| s.is_terminal()))
                        .unwrap_or(0);
                    self.tools.remove(victim);
                }
                self.tools.push_back(tc);
            }
            ProgressEvent::Plan(p) => self.plan = Some(p),
            ProgressEvent::SessionInfo(i) => match &mut self.info {
                Some(prev) => prev.merge(i),
                None => self.info = Some(i),
            },
            ProgressEvent::AvailableCommands(c) => self.commands = Some(c),
            ProgressEvent::Mode { id, name } => self.mode = Some((id, name)),
            ProgressEvent::ConfigChanged(values) => {
                for v in values {
                    if let Some(prev) = self.config.iter_mut().find(|p| p.id == v.id) {
                        *prev = v;
                    } else if self.config.len() < events::CONFIG_VALUES {
                        self.config.push(v);
                    }
                }
            }
            _ => {}
        }
    }

    /// The oldest parked event, removed.
    fn take_next(&mut self) -> Option<ProgressEvent> {
        if let Some(tc) = self.tools.pop_front() {
            return Some(ProgressEvent::ToolCall(tc));
        }
        if let Some(p) = self.plan.take() {
            return Some(ProgressEvent::Plan(p));
        }
        if let Some(i) = self.info.take() {
            return Some(ProgressEvent::SessionInfo(i));
        }
        if let Some(c) = self.commands.take() {
            return Some(ProgressEvent::AvailableCommands(c));
        }
        if let Some((id, name)) = self.mode.take() {
            return Some(ProgressEvent::Mode { id, name });
        }
        if !self.config.is_empty() {
            return Some(ProgressEvent::ConfigChanged(std::mem::take(
                &mut self.config,
            )));
        }
        None
    }

    /// Put back an event that did not fit, ahead of anything parked later.
    fn put_back(&mut self, ev: ProgressEvent) {
        match ev {
            ProgressEvent::ToolCall(tc) => {
                if let Some(pos) = self.tools.iter().position(|p| p.id == tc.id) {
                    let later = self.tools.remove(pos).expect("position is in range");
                    let mut tc = tc;
                    tc.merge(later);
                    self.tools.push_front(tc);
                } else {
                    self.tools.push_front(tc);
                }
            }
            ProgressEvent::SessionInfo(mut i) => {
                if let Some(later) = self.info.take() {
                    i.merge(later);
                }
                self.info = Some(i);
            }
            ProgressEvent::ConfigChanged(mut values) => {
                for later in std::mem::take(&mut self.config) {
                    match values.iter_mut().find(|v| v.id == later.id) {
                        Some(v) => *v = later,
                        None => values.push(later),
                    }
                }
                values.truncate(events::CONFIG_VALUES);
                self.config = values;
            }
            // Snapshots: a newer one parked meanwhile wins.
            ProgressEvent::Plan(p) => {
                self.plan.get_or_insert(p);
            }
            ProgressEvent::AvailableCommands(c) => {
                self.commands.get_or_insert(c);
            }
            ProgressEvent::Mode { id, name } => {
                self.mode.get_or_insert((id, name));
            }
            _ => {}
        }
    }
}

impl ProgressEmitter {
    pub fn new(tx: Sender<ProgressEvent>) -> Self {
        Self {
            inner: Arc::new(Inner {
                tx,
                pending_text: Mutex::new(String::new()),
                pending_thought: Mutex::new(String::new()),
                pending_usage: Mutex::new(None),
                carry_text: Mutex::new(String::new()),
                carry_thought: Mutex::new(String::new()),
                pending: Mutex::new(Pending::default()),
            }),
        }
    }

    /// Emit one progress event without blocking. See module docs for backpressure rules.
    pub fn emit(&self, ev: ProgressEvent) {
        match ev {
            ProgressEvent::AgentText(t) => self.emit_streamed(false, t),
            ProgressEvent::Thought(t) => self.emit_streamed(true, t),
            ProgressEvent::Usage { used, size } => self.emit_usage(used, size),
            // A notice ("stop: end_turn", "agent adapter session closed") must
            // never overtake text the stream carry is still holding: release the
            // held tail (sanitized) first, so the agent's last words come before it.
            ProgressEvent::Notice(n) => {
                self.flush_pending_streams(true);
                let _ = self.inner.tx.try_send(ProgressEvent::Notice(sanitize(&n)));
            }
            ProgressEvent::Raw(r) => {
                self.flush_pending_streams(true);
                let _ = self.inner.tx.try_send(ProgressEvent::Raw(sanitize(&r)));
            }
            ProgressEvent::NonTextContent { thought, block } => {
                self.flush_pending_streams(true);
                self.flush_structured();
                let _ = self.inner.tx.try_send(ProgressEvent::NonTextContent {
                    thought,
                    block: block.sanitized(),
                });
            }
            ev @ (ProgressEvent::ToolCall(_)
            | ProgressEvent::Plan(_)
            | ProgressEvent::SessionInfo(_)
            | ProgressEvent::AvailableCommands(_)
            | ProgressEvent::Mode { .. }
            | ProgressEvent::ConfigChanged(_)) => self.emit_structured(sanitize_event(ev)),
            other => {
                self.flush_pending_streams(true);
                self.flush_structured();
                let _ = self.inner.tx.try_send(other);
            }
        }
    }

    /// Flush any coalesced text / thought / usage and parked structured events,
    /// releasing (sanitized) any held stream tail. Never blocks.
    pub fn flush(&self) {
        self.flush_pending_streams(true);
        self.flush_structured();
        if let Some((used, size)) = self.inner.pending_usage.lock().unwrap().take() {
            let _ = self.inner.tx.try_send(ProgressEvent::Usage { used, size });
        }
    }

    /// [`Self::flush`], then wait at most `wait` for the consumer to free slots
    /// for whatever is still pending (a terminal tool-call status, the last plan).
    /// For the end of a turn, when the agent is done and nothing upstream can
    /// stall; whatever is left after `wait` is dropped.
    pub async fn settle(&self, wait: Duration) {
        let deadline = tokio::time::Instant::now() + wait;
        loop {
            self.flush();
            if !self.has_pending() {
                return;
            }
            match tokio::time::timeout_at(deadline, self.inner.tx.reserve()).await {
                // A slot opened: release it and flush again.
                Ok(Ok(permit)) => drop(permit),
                _ => return,
            }
        }
    }

    fn has_pending(&self) -> bool {
        !self.inner.pending_text.lock().unwrap().is_empty()
            || !self.inner.pending_thought.lock().unwrap().is_empty()
            || self.inner.pending_usage.lock().unwrap().is_some()
            || !self.inner.pending.lock().unwrap().is_empty()
    }

    /// Send a sanitized structured event, or park it (merged) if the channel is
    /// full or older structured events are still parked (keeps their order).
    fn emit_structured(&self, ev: ProgressEvent) {
        self.flush_pending_streams(true);
        self.flush_structured();
        let mut pending = self.inner.pending.lock().unwrap();
        if !pending.is_empty() {
            pending.park(ev);
            return;
        }
        match self.inner.tx.try_send(ev) {
            Ok(()) => {}
            Err(mpsc::error::TrySendError::Full(ev)) => pending.park(ev),
            Err(mpsc::error::TrySendError::Closed(_)) => {}
        }
    }

    /// Send parked structured events, oldest kind first, until the channel is full.
    fn flush_structured(&self) {
        let mut pending = self.inner.pending.lock().unwrap();
        while let Some(ev) = pending.take_next() {
            match self.inner.tx.try_send(ev) {
                Ok(()) => {}
                Err(mpsc::error::TrySendError::Full(ev)) => {
                    pending.put_back(ev);
                    return;
                }
                Err(mpsc::error::TrySendError::Closed(_)) => {
                    *pending = Pending::default();
                    return;
                }
            }
        }
    }

    fn emit_streamed(&self, thought: bool, chunk: String) {
        if chunk.is_empty() {
            return;
        }
        // Switching between thought and message text completes the other
        // stream's held tail, so it is not shown after the new stream's text.
        if !self.carry(!thought).is_empty() {
            self.release_carry(!thought);
            self.flush_one(!thought);
        }
        let ready = {
            let mut carry = self.carry(thought);
            carry.push_str(&chunk);
            let cut = stream_cut(&carry, STREAM_HOLD_CAP);
            if cut == 0 {
                return;
            }
            let ready = sanitize(&carry[..cut]);
            carry.drain(..cut);
            ready
        };
        self.send_streamed(thought, ready);
    }

    fn carry(&self, thought: bool) -> std::sync::MutexGuard<'_, String> {
        if thought {
            self.inner.carry_thought.lock().unwrap()
        } else {
            self.inner.carry_text.lock().unwrap()
        }
    }

    /// Sanitize whatever the carry holds and queue it as pending text.
    fn release_carry(&self, thought: bool) {
        let held = std::mem::take(&mut *self.carry(thought));
        if held.is_empty() {
            return;
        }
        let clean = sanitize(&held);
        if clean.is_empty() {
            return;
        }
        let mut pending = if thought {
            self.inner.pending_thought.lock().unwrap()
        } else {
            self.inner.pending_text.lock().unwrap()
        };
        pending.push_str(&clean);
        trim_pending_front(&mut pending, PENDING_TEXT_CAP);
    }

    /// Send already-sanitized streamed text, coalescing into pending when full.
    fn send_streamed(&self, thought: bool, chunk: String) {
        if chunk.is_empty() {
            return;
        }
        let mut pending = if thought {
            self.inner.pending_thought.lock().unwrap()
        } else {
            self.inner.pending_text.lock().unwrap()
        };
        if !pending.is_empty() {
            pending.push_str(&chunk);
        } else {
            *pending = chunk;
        }
        trim_pending_front(&mut pending, PENDING_TEXT_CAP);
        let to_send = std::mem::take(&mut *pending);
        let ev = if thought {
            ProgressEvent::Thought(to_send)
        } else {
            ProgressEvent::AgentText(to_send)
        };
        match self.inner.tx.try_send(ev) {
            Ok(()) => {}
            Err(mpsc::error::TrySendError::Full(ev)) => match ev {
                ProgressEvent::AgentText(s) | ProgressEvent::Thought(s) => {
                    *pending = s;
                    trim_pending_front(&mut pending, PENDING_TEXT_CAP);
                }
                _ => {}
            },
            Err(mpsc::error::TrySendError::Closed(_)) => {}
        }
    }

    fn emit_usage(&self, used: u64, size: u64) {
        // Side-band: flush sanitized pending text, but keep held tails held so a
        // usage tick cannot split an escape sequence.
        self.flush_pending_streams(false);
        match self.inner.tx.try_send(ProgressEvent::Usage { used, size }) {
            Ok(()) => {
                *self.inner.pending_usage.lock().unwrap() = None;
            }
            Err(mpsc::error::TrySendError::Full(_)) => {
                *self.inner.pending_usage.lock().unwrap() = Some((used, size));
            }
            Err(mpsc::error::TrySendError::Closed(_)) => {}
        }
    }

    fn flush_pending_streams(&self, release_carry: bool) {
        if release_carry {
            self.release_carry(false);
            self.release_carry(true);
        }
        self.flush_one(false);
        self.flush_one(true);
    }

    fn flush_one(&self, thought: bool) {
        let mut pending = if thought {
            self.inner.pending_thought.lock().unwrap()
        } else {
            self.inner.pending_text.lock().unwrap()
        };
        if pending.is_empty() {
            return;
        }
        let to_send = std::mem::take(&mut *pending);
        let ev = if thought {
            ProgressEvent::Thought(to_send)
        } else {
            ProgressEvent::AgentText(to_send)
        };
        match self.inner.tx.try_send(ev) {
            Ok(()) => {}
            Err(mpsc::error::TrySendError::Full(ev)) => match ev {
                ProgressEvent::AgentText(s) | ProgressEvent::Thought(s) => {
                    *pending = s;
                    trim_pending_front(&mut pending, PENDING_TEXT_CAP);
                }
                _ => {}
            },
            Err(mpsc::error::TrySendError::Closed(_)) => {}
        }
    }
}

/// Sanitize and bound the payload of a structured event ([`crate::events`]).
fn sanitize_event(ev: ProgressEvent) -> ProgressEvent {
    match ev {
        ProgressEvent::ToolCall(tc) => ProgressEvent::ToolCall(tc.sanitized()),
        ProgressEvent::Plan(p) => ProgressEvent::Plan(p.sanitized()),
        ProgressEvent::SessionInfo(i) => ProgressEvent::SessionInfo(i.sanitized()),
        ProgressEvent::AvailableCommands(c) => ProgressEvent::AvailableCommands(c.sanitized()),
        ProgressEvent::Mode { id, name } => ProgressEvent::Mode {
            id: events::short(&id, 128),
            name: name.map(|n| events::short(&n, 256)),
        },
        ProgressEvent::ConfigChanged(v) => ProgressEvent::ConfigChanged(events::sanitize_config(v)),
        other => other,
    }
}

/// Drop oldest bytes from the front of `pending` so `len() <= cap`, keeping a
/// leading `…` when anything was discarded.
fn trim_pending_front(pending: &mut String, cap: usize) {
    if pending.len() <= cap {
        return;
    }
    let ellipsis = '…';
    let ellipsis_len = ellipsis.len_utf8();
    let keep = cap.saturating_sub(ellipsis_len);
    let mut drop_to = pending.len() - keep;
    while drop_to < pending.len() && !pending.is_char_boundary(drop_to) {
        drop_to += 1;
    }
    let kept = pending[drop_to..].to_string();
    pending.clear();
    pending.push(ellipsis);
    pending.push_str(&kept);
    // Guard: if keep was 0, we may still exceed — truncate hard.
    if pending.len() > cap {
        let mut end = cap;
        while end > 0 && !pending.is_char_boundary(end) {
            end -= 1;
        }
        pending.truncate(end);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ToolStatus;

    #[test]
    fn a_notice_never_overtakes_held_agent_text() {
        // The closing notices of a turn must come after the agent's last text,
        // even when the stream carry holds an open escape sequence (the "READY
        // after session closed" ordering glitch).
        let (tx, mut rx) = progress_channel();
        let em = ProgressEmitter::new(tx);
        em.emit(ProgressEvent::AgentText("all done: READY\u{1b}[1".into()));
        em.emit(ProgressEvent::Notice("stop: end_turn".into()));
        em.emit(ProgressEvent::Raw("stderr: bye".into()));
        let mut order = Vec::new();
        while let Ok(ev) = rx.try_recv() {
            order.push(match ev {
                ProgressEvent::AgentText(t) => format!("text:{t}"),
                ProgressEvent::Notice(n) => format!("notice:{n}"),
                ProgressEvent::Raw(r) => format!("raw:{r}"),
                other => format!("{other:?}"),
            });
        }
        let text: String = order
            .iter()
            .filter_map(|o| o.strip_prefix("text:"))
            .collect();
        assert_eq!(text, "all done: READY", "{order:?}");
        let last_text = order.iter().rposition(|o| o.starts_with("text:")).unwrap();
        let notice = order.iter().position(|o| o.starts_with("notice:")).unwrap();
        assert!(last_text < notice, "{order:?}");
        assert_eq!(order.last().unwrap(), "raw:stderr: bye");
    }

    #[tokio::test]
    async fn coalesces_text_when_channel_full() {
        let (tx, mut rx) = mpsc::channel(1);
        let em = ProgressEmitter::new(tx);

        em.emit(ProgressEvent::AgentText("a ".into()));
        // Fill: second send goes to pending (capacity 1, one already queued).
        em.emit(ProgressEvent::AgentText("b ".into()));
        em.emit(ProgressEvent::AgentText("c ".into()));

        let first = rx.recv().await.expect("first chunk");
        assert!(matches!(first, ProgressEvent::AgentText(t) if t == "a "));

        // Drain freed a slot; flush pushes coalesced "b c ".
        em.flush();
        let second = rx.recv().await.expect("coalesced");
        assert!(matches!(second, ProgressEvent::AgentText(t) if t == "b c "));
    }

    #[tokio::test]
    async fn pending_text_stays_within_cap_under_backpressure() {
        let (tx, mut rx) = mpsc::channel(1);
        let em = ProgressEmitter::new(tx);

        // Occupy the single slot so further text piles into pending.
        em.emit(ProgressEvent::AgentText("head".into()));
        let chunk = "x".repeat(64 * 1024);
        for _ in 0..8 {
            em.emit(ProgressEvent::AgentText(chunk.clone()));
        }

        let pending_len = {
            let guard = em.inner.pending_text.lock().unwrap();
            guard.len()
        };
        assert!(
            pending_len <= PENDING_TEXT_CAP,
            "pending {pending_len} exceeds cap {PENDING_TEXT_CAP}"
        );
        assert!(
            pending_len > 0,
            "expected coalesced pending under backpressure"
        );

        let _ = rx.recv().await;
        em.flush();
        let flushed = rx.recv().await.expect("flushed pending");
        match flushed {
            ProgressEvent::AgentText(t) => {
                assert!(t.len() <= PENDING_TEXT_CAP);
                assert!(t.starts_with('…') || t.len() == PENDING_TEXT_CAP);
            }
            other => panic!("expected AgentText, got {other:?}"),
        }
    }

    fn drain_all(rx: &mut Receiver<ProgressEvent>) -> Vec<ProgressEvent> {
        let mut evs = Vec::new();
        while let Ok(e) = rx.try_recv() {
            evs.push(e);
        }
        evs
    }

    fn text_of(evs: &[ProgressEvent]) -> String {
        evs.iter()
            .map(|e| match e {
                ProgressEvent::AgentText(t)
                | ProgressEvent::Thought(t)
                | ProgressEvent::Notice(t)
                | ProgressEvent::Raw(t) => t.clone(),
                ProgressEvent::ToolCall(tc) => tc
                    .title
                    .iter()
                    .cloned()
                    .chain(tc.locations.iter().flatten().map(|l| l.path.clone()))
                    .collect::<Vec<_>>()
                    .join(" "),
                // Other structured payloads: their Debug shows every string field.
                ProgressEvent::NonTextContent { .. }
                | ProgressEvent::Plan(_)
                | ProgressEvent::SessionInfo(_)
                | ProgressEvent::AvailableCommands(_)
                | ProgressEvent::Mode { .. }
                | ProgressEvent::ConfigChanged(_) => format!("{e:?}"),
                _ => String::new(),
            })
            .collect::<Vec<_>>()
            .join("|")
    }

    #[tokio::test]
    async fn holds_only_an_open_escape_until_it_completes() {
        let (tx, mut rx) = progress_channel();
        let em = ProgressEmitter::new(tx);
        // Partial words are not held: only the open escape sequence is.
        em.emit(ProgressEvent::AgentText("hello wo\u{1b}[3".into()));
        let first = drain_all(&mut rx);
        assert!(matches!(&first[..], [ProgressEvent::AgentText(t)] if t == "hello wo"));
        em.emit(ProgressEvent::AgentText("1mrld".into()));
        let rest = drain_all(&mut rx);
        assert!(
            matches!(&rest[..], [ProgressEvent::AgentText(t)] if t == "rld"),
            "{rest:?}"
        );
        em.flush();
        assert!(drain_all(&mut rx).is_empty(), "nothing left held");
    }

    #[tokio::test]
    async fn switching_streams_releases_the_other_held_tail_first() {
        let (tx, mut rx) = progress_channel();
        let em = ProgressEmitter::new(tx);
        em.emit(ProgressEvent::Thought("thinking hard\u{1b}]0;t".into()));
        em.emit(ProgressEvent::AgentText("answer ".into()));
        let evs = drain_all(&mut rx);
        assert!(
            matches!(&evs[..], [ProgressEvent::Thought(a), ProgressEvent::AgentText(c)]
                if a == "thinking hard" && c == "answer "),
            "{evs:?}"
        );
        assert!(em.carry(true).is_empty() && em.carry(false).is_empty());
    }

    #[tokio::test]
    async fn strips_escapes_split_across_chunks_and_events() {
        let (tx, mut rx) = progress_channel();
        let em = ProgressEmitter::new(tx);
        for chunk in ["red \u{1b}[3", "1mtext\u{1b}[0m \u{1b}]0;ti", "tle\u{7}ok "] {
            em.emit(ProgressEvent::AgentText(chunk.into()));
        }
        // A usage tick mid-sequence must not release a held tail.
        em.emit(ProgressEvent::Thought("think \u{1b}]8;;http://x".into()));
        em.emit(ProgressEvent::Usage { used: 1, size: 2 });
        em.emit(ProgressEvent::Thought("/title\u{1b}\\link end".into()));
        em.emit(tool(
            "t1",
            Some("run \u{1b}[1mcurl\u{1b}[0m"),
            Some(ToolStatus::Pending),
        ));
        em.emit(ProgressEvent::ToolCall(ToolCallEvent {
            locations: Some(vec![crate::ToolLocation {
                path: "/tmp/\u{1b}]0;title\u{7}a.txt".into(),
                line: None,
            }]),
            ..tool_event("t2", None, None)
        }));
        em.emit(ProgressEvent::Notice("\u{9b}2Jnotice".into()));
        em.emit(ProgressEvent::Raw("stderr: \u{1b}[31mboom\u{7}".into()));
        em.flush();
        let all = text_of(&drain_all(&mut rx));
        for leaked in ["title", "http://x", "\u{1b}", "\u{9b}", "\u{7}"] {
            assert!(!all.contains(leaked), "{leaked:?} leaked in {all:?}");
        }
        assert!(all.contains("red |text |ok "), "{all:?}");
        assert!(
            all.contains("think ") && all.contains("link end"),
            "{all:?}"
        );
        assert!(
            all.contains("run curl") && all.contains("/tmp/a.txt"),
            "{all:?}"
        );
        assert!(
            all.contains("notice") && all.contains("stderr: boom"),
            "{all:?}"
        );
    }

    fn tool_event(id: &str, title: Option<&str>, status: Option<ToolStatus>) -> ToolCallEvent {
        ToolCallEvent {
            id: id.into(),
            started: title.is_some(),
            title: title.map(str::to_string),
            kind: title.map(|_| crate::ToolKind::Execute),
            status,
            locations: None,
            content: None,
        }
    }

    fn tool(id: &str, title: Option<&str>, status: Option<ToolStatus>) -> ProgressEvent {
        ProgressEvent::ToolCall(tool_event(id, title, status))
    }

    fn statuses(evs: &[ProgressEvent]) -> Vec<(String, Option<ToolStatus>)> {
        evs.iter()
            .filter_map(|e| match e {
                ProgressEvent::ToolCall(tc) => Some((tc.id.clone(), tc.status)),
                _ => None,
            })
            .collect()
    }

    #[tokio::test]
    async fn tool_updates_coalesce_per_id_and_keep_the_terminal_status() {
        let (tx, mut rx) = mpsc::channel(1);
        let em = ProgressEmitter::new(tx);
        // Fill the only slot, then pile up a whole lifecycle for two calls.
        em.emit(ProgressEvent::Model("m".into()));
        em.emit(tool("a", Some("Run tests"), Some(ToolStatus::Pending)));
        em.emit(tool("b", Some("Read x"), Some(ToolStatus::Pending)));
        em.emit(tool("a", None, Some(ToolStatus::InProgress)));
        em.emit(tool("a", None, Some(ToolStatus::Completed)));
        em.emit(tool("b", None, Some(ToolStatus::Failed)));
        // The consumer catches up: one merged event per id, terminal status kept,
        // the start's title kept, order of first appearance kept.
        let mut got = Vec::new();
        while let Ok(ev) = rx.try_recv() {
            got.push(ev);
            em.flush();
        }
        assert_eq!(
            statuses(&got),
            vec![
                ("a".to_string(), Some(ToolStatus::Completed)),
                ("b".to_string(), Some(ToolStatus::Failed)),
            ],
            "{got:?}"
        );
        assert!(got.iter().any(|e| matches!(e,
            ProgressEvent::ToolCall(tc) if tc.id == "a" && tc.started && tc.title.as_deref() == Some("Run tests"))));
    }

    #[tokio::test]
    async fn parked_tool_calls_are_bounded_and_drop_non_terminal_ones_first() {
        let (tx, mut rx) = mpsc::channel(1);
        let em = ProgressEmitter::new(tx);
        em.emit(ProgressEvent::Model("m".into()));
        em.emit(tool("done", None, Some(ToolStatus::Completed)));
        for i in 0..(PENDING_TOOL_CALLS * 3) {
            em.emit(tool(
                &format!("t{i}"),
                Some("x"),
                Some(ToolStatus::InProgress),
            ));
        }
        assert!(em.inner.pending.lock().unwrap().tools.len() <= PENDING_TOOL_CALLS);
        let mut got = Vec::new();
        while let Ok(ev) = rx.try_recv() {
            got.push(ev);
            em.flush();
        }
        let ids: Vec<_> = statuses(&got).into_iter().map(|(id, _)| id).collect();
        assert!(ids.contains(&"done".to_string()), "terminal kept: {ids:?}");
        assert!(ids.len() <= PENDING_TOOL_CALLS, "{ids:?}");
    }

    #[tokio::test]
    async fn snapshots_keep_the_latest_and_session_info_merges() {
        let (tx, mut rx) = mpsc::channel(1);
        let em = ProgressEmitter::new(tx);
        em.emit(ProgressEvent::Model("m".into()));
        let plan = |n: usize| {
            ProgressEvent::Plan(PlanSnapshot {
                entries: (0..n)
                    .map(|i| crate::PlanEntry {
                        content: format!("step {i}"),
                        priority: crate::PlanPriority::Medium,
                        status: crate::PlanStatus::Pending,
                    })
                    .collect(),
                truncated: false,
            })
        };
        em.emit(plan(1));
        em.emit(plan(2));
        em.emit(plan(3));
        em.emit(ProgressEvent::SessionInfo(SessionInfo {
            title: Some(Some("first".into())),
            updated_at: None,
        }));
        em.emit(ProgressEvent::SessionInfo(SessionInfo {
            title: None,
            updated_at: Some(Some("2026-12-04T10:00:00Z".into())),
        }));
        em.emit(ProgressEvent::Mode {
            id: "ask".into(),
            name: None,
        });
        em.emit(ProgressEvent::Mode {
            id: "code".into(),
            name: Some("Code".into()),
        });
        let value = |id: &str, v: &str| ConfigValue {
            id: id.into(),
            name: id.into(),
            category: None,
            value: v.into(),
        };
        em.emit(ProgressEvent::ConfigChanged(vec![value("effort", "low")]));
        em.emit(ProgressEvent::ConfigChanged(vec![
            value("effort", "high"),
            value("fast", "true"),
        ]));
        // Non-text content is informational: dropped when full.
        em.emit(ProgressEvent::NonTextContent {
            thought: false,
            block: crate::NonTextBlock {
                kind: crate::BlockKind::Image,
                mime_type: Some("image/png".into()),
                uri: None,
                name: None,
                text: None,
                truncated: false,
            },
        });
        let mut got = Vec::new();
        while let Ok(ev) = rx.try_recv() {
            got.push(ev);
            em.flush();
        }
        let plans: Vec<_> = got
            .iter()
            .filter_map(|e| match e {
                ProgressEvent::Plan(p) => Some(p.entries.len()),
                _ => None,
            })
            .collect();
        assert_eq!(plans, vec![3], "{got:?}");
        assert!(got.iter().any(|e| matches!(e, ProgressEvent::SessionInfo(i)
            if i.title == Some(Some("first".into())) && i.updated_at.is_some())));
        let modes: Vec<_> = got
            .iter()
            .filter_map(|e| match e {
                ProgressEvent::Mode { id, .. } => Some(id.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(modes, vec!["code"]);
        let config: Vec<_> = got
            .iter()
            .filter_map(|e| match e {
                ProgressEvent::ConfigChanged(v) => Some(v.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(
            config,
            vec![vec![value("effort", "high"), value("fast", "true")]]
        );
        assert!(!got
            .iter()
            .any(|e| matches!(e, ProgressEvent::NonTextContent { .. })));
    }

    #[tokio::test]
    async fn settle_waits_briefly_for_the_consumer_to_take_a_terminal_status() {
        let (tx, mut rx) = mpsc::channel(1);
        let em = ProgressEmitter::new(tx);
        em.emit(ProgressEvent::Model("m".into()));
        em.emit(tool("a", None, Some(ToolStatus::Completed)));
        let reader = tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(50)).await;
            let mut got = Vec::new();
            while let Some(ev) = rx.recv().await {
                got.push(ev);
            }
            got
        });
        em.settle(Duration::from_secs(5)).await;
        drop(em);
        let got = reader.await.unwrap();
        assert_eq!(
            statuses(&got),
            vec![("a".to_string(), Some(ToolStatus::Completed))]
        );

        // Nobody reading: settle gives up after its wait instead of blocking.
        let (tx, _rx) = mpsc::channel(1);
        let em = ProgressEmitter::new(tx);
        em.emit(ProgressEvent::Model("m".into()));
        em.emit(tool("a", None, Some(ToolStatus::Completed)));
        let started = std::time::Instant::now();
        em.settle(Duration::from_millis(100)).await;
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[tokio::test]
    async fn structured_payloads_are_sanitized_and_bounded_by_the_emitter() {
        let (tx, mut rx) = progress_channel();
        let em = ProgressEmitter::new(tx);
        let esc = "\u{1b}]0;win title\u{7}";
        em.emit(ProgressEvent::ToolCall(ToolCallEvent {
            content: Some(vec![crate::ToolContent::Diff(crate::DiffPreview::new(
                format!("/{esc}/a.rs"),
                Some(format!("old {esc}\n")),
                format!("{}{esc}\n", "line\n".repeat(5000)),
            ))]),
            ..tool_event(
                "t",
                Some(&format!("edit {esc}")),
                Some(ToolStatus::Completed),
            )
        }));
        em.flush();
        let evs = drain_all(&mut rx);
        let all = format!("{evs:?}");
        assert!(
            !all.contains("win title") && !all.contains("\\u{1b}"),
            "{all}"
        );
        let ProgressEvent::ToolCall(tc) = &evs[0] else {
            panic!("{evs:?}")
        };
        let d = tc.first_diff().unwrap();
        assert!(d.truncated);
        assert_eq!(d.new_lines, 5001);
        assert!(d.new_text.len() <= crate::events::DIFF_SIDE_BYTES);
    }

    #[tokio::test]
    async fn drops_notice_when_full() {
        let (tx, mut rx) = mpsc::channel(1);
        let em = ProgressEmitter::new(tx);
        em.emit(ProgressEvent::Notice("keep".into()));
        em.emit(ProgressEvent::Notice("drop".into()));
        let got = rx.recv().await.unwrap();
        assert!(matches!(got, ProgressEvent::Notice(t) if t == "keep"));
        assert!(rx.try_recv().is_err());
    }

    #[tokio::test]
    async fn keeps_latest_usage_when_full() {
        let (tx, mut rx) = mpsc::channel(1);
        let em = ProgressEmitter::new(tx);
        em.emit(ProgressEvent::Usage { used: 1, size: 100 });
        em.emit(ProgressEvent::Usage {
            used: 50,
            size: 100,
        });
        let _ = rx.recv().await;
        em.flush();
        let got = rx.recv().await.unwrap();
        assert!(matches!(
            got,
            ProgressEvent::Usage {
                used: 50,
                size: 100
            }
        ));
    }
}

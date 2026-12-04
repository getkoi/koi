//! Bounded progress emission with text coalescing under backpressure.
//!
//! ACP notification handlers must never `await` a full channel (that would stall
//! the agent). Callers create a bounded [`mpsc`] channel of [`PROGRESS_CHANNEL_CAP`]
//! and wrap the sender in [`ProgressEmitter`]:
//!
//! - `AgentText` / `Thought`: on `try_send` Full, append into a pending buffer and
//!   flush on the next successful send (or when a non-text event forces a flush).
//!   Pending buffers themselves are hard-capped at [`PENDING_TEXT_CAP`] so a slow
//!   consumer cannot grow RAM without bound.
//! - `Notice` / `Raw`: dropped when the channel is full.
//! - `Usage`: keep only the latest if Full (side-band gauge).
//! - Other events: flush pending text first, then `try_send` (drop on Full).
//!
//! Every text-bearing event is redacted here ([`crate::redact`]), so every
//! consumer (headless, TUI, `.koi/run/` files) receives clean text. Streamed
//! `AgentText` / `Thought` chunks pass through a small per-stream *carry*: the
//! tail that might be the start of a secret, token or escape sequence split
//! across chunks is held (at most [`STREAM_HOLD_CAP`] bytes) until the next chunk,
//! a non-text event, or [`ProgressEmitter::flush`] completes it.

use crate::redact;
use crate::ProgressEvent;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::{self, Receiver, Sender};

/// Default capacity for progress channels. Bounds in-flight events under a slow consumer.
pub const PROGRESS_CHANNEL_CAP: usize = 256;

/// Hard cap on coalesced pending `AgentText` / `Thought` bytes under backpressure.
pub const PENDING_TEXT_CAP: usize = 256 * 1024;

/// Most bytes of a streamed chunk held back, unredacted, waiting for the rest of
/// a possible secret. A whitespace-free run longer than this is released as-is
/// (after redaction).
pub const STREAM_HOLD_CAP: usize = 4 * 1024;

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
    /// Raw tails of streamed text not yet redacted (see module docs).
    carry_text: Mutex<String>,
    carry_thought: Mutex<String>,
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
            }),
        }
    }

    /// Emit one progress event without blocking. See module docs for backpressure rules.
    pub fn emit(&self, ev: ProgressEvent) {
        match ev {
            ProgressEvent::AgentText(t) => self.emit_streamed(false, t),
            ProgressEvent::Thought(t) => self.emit_streamed(true, t),
            ProgressEvent::Usage { used, size } => self.emit_usage(used, size),
            ProgressEvent::Notice(n) => {
                let _ = self
                    .inner
                    .tx
                    .try_send(ProgressEvent::Notice(redact::redact(&n)));
            }
            ProgressEvent::Raw(r) => {
                let _ = self
                    .inner
                    .tx
                    .try_send(ProgressEvent::Raw(redact::redact(&r)));
            }
            other => {
                let other = match other {
                    ProgressEvent::ToolCall { name, detail } => ProgressEvent::ToolCall {
                        name: redact::redact(&name),
                        detail: redact::redact(&detail),
                    },
                    ProgressEvent::FileEdit { path } => ProgressEvent::FileEdit {
                        path: redact::redact(&path),
                    },
                    other => other,
                };
                self.flush_pending_streams(true);
                let _ = self.inner.tx.try_send(other);
            }
        }
    }

    /// Flush any coalesced text / thought / usage left in pending buffers,
    /// releasing (redacted) any held stream tail.
    pub fn flush(&self) {
        self.flush_pending_streams(true);
        if let Some((used, size)) = self.inner.pending_usage.lock().unwrap().take() {
            let _ = self.inner.tx.try_send(ProgressEvent::Usage { used, size });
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
            let cut = redact::stream_cut(&carry, STREAM_HOLD_CAP);
            if cut == 0 {
                return;
            }
            let ready = redact::redact(&carry[..cut]);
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

    /// Redact whatever the carry holds and queue it as pending text.
    fn release_carry(&self, thought: bool) {
        let held = std::mem::take(&mut *self.carry(thought));
        if held.is_empty() {
            return;
        }
        let clean = redact::redact(&held);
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

    /// Send already-redacted streamed text, coalescing into pending when full.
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
        // Side-band: flush redacted pending text, but keep held tails held so a
        // usage tick mid-token cannot split a secret.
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
                ProgressEvent::ToolCall { name, detail } => format!("{name} {detail}"),
                ProgressEvent::FileEdit { path } => path.clone(),
                _ => String::new(),
            })
            .collect::<Vec<_>>()
            .join("|")
    }

    #[tokio::test]
    async fn holds_a_partial_word_until_it_completes() {
        let (tx, mut rx) = progress_channel();
        let em = ProgressEmitter::new(tx);
        em.emit(ProgressEvent::AgentText("hello wo".into()));
        let first = drain_all(&mut rx);
        assert!(matches!(&first[..], [ProgressEvent::AgentText(t)] if t == "hello "));
        em.emit(ProgressEvent::AgentText("rld".into()));
        assert!(drain_all(&mut rx).is_empty(), "partial word stays held");
        em.flush();
        let rest = drain_all(&mut rx);
        assert!(matches!(&rest[..], [ProgressEvent::AgentText(t)] if t == "world"));
    }

    #[tokio::test]
    async fn switching_streams_releases_the_other_held_tail_first() {
        let (tx, mut rx) = progress_channel();
        let em = ProgressEmitter::new(tx);
        em.emit(ProgressEvent::Thought("thinking hard".into()));
        em.emit(ProgressEvent::AgentText("answer ".into()));
        let evs = drain_all(&mut rx);
        assert!(
            matches!(&evs[..], [ProgressEvent::Thought(a), ProgressEvent::Thought(b), ProgressEvent::AgentText(c)]
                if a == "thinking " && b == "hard" && c == "answer "),
            "{evs:?}"
        );
    }

    #[tokio::test]
    async fn redacts_tokens_and_escapes_split_across_chunks_and_events() {
        let (tx, mut rx) = progress_channel();
        let em = ProgressEmitter::new(tx);
        for chunk in [
            "token gh",
            "p_0123456789abc",
            "defghijABCDEFGHIJ \u{1b}]0;ti",
            "tle\u{7}ok ",
        ] {
            em.emit(ProgressEvent::AgentText(chunk.into()));
        }
        for chunk in ["auth Bearer ", "abcdefghijkl0123 done"] {
            em.emit(ProgressEvent::Thought(chunk.into()));
        }
        // A usage tick mid-stream must not release a held tail.
        em.emit(ProgressEvent::Thought(" sk-ant-AAAAAAAAAA".into()));
        em.emit(ProgressEvent::Usage { used: 1, size: 2 });
        em.emit(ProgressEvent::Thought("AAAAAAAAAAAAAA end".into()));
        em.emit(ProgressEvent::ToolCall {
            name: "run \u{1b}[1mcurl -H 'Authorization: Bearer abcdefghijkl0123'".into(),
            detail: "execute".into(),
        });
        em.emit(ProgressEvent::FileEdit {
            path: "/tmp/ghp_0123456789abcdefghijABCDEFGHIJ.txt".into(),
        });
        em.emit(ProgressEvent::Notice("xoxb-1234567890-abcdefghij".into()));
        em.emit(ProgressEvent::Raw(
            "stderr: \u{1b}[31mAKIAIOSFODNN7EXAMPLE".into(),
        ));
        em.flush();
        let all = text_of(&drain_all(&mut rx));
        for leaked in [
            "ghp_0123",
            "abcdefghijkl0123",
            "sk-ant-AAAA",
            "xoxb-1234",
            "AKIAIOSF",
            "title",
            "\u{1b}",
        ] {
            assert!(!all.contains(leaked), "{leaked} leaked in {all:?}");
        }
        assert!(all.contains("token |[redacted] |ok "), "{all:?}");
        assert!(all.contains("Bearer [redacted]"), "{all:?}");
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

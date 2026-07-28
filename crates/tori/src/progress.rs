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

use crate::ProgressEvent;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::{self, Receiver, Sender};

/// Default capacity for progress channels. Bounds in-flight events under a slow consumer.
pub const PROGRESS_CHANNEL_CAP: usize = 256;

/// Hard cap on coalesced pending `AgentText` / `Thought` bytes under backpressure.
pub const PENDING_TEXT_CAP: usize = 256 * 1024;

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
}

impl ProgressEmitter {
    pub fn new(tx: Sender<ProgressEvent>) -> Self {
        Self {
            inner: Arc::new(Inner {
                tx,
                pending_text: Mutex::new(String::new()),
                pending_thought: Mutex::new(String::new()),
                pending_usage: Mutex::new(None),
            }),
        }
    }

    /// Emit one progress event without blocking. See module docs for backpressure rules.
    pub fn emit(&self, ev: ProgressEvent) {
        match ev {
            ProgressEvent::AgentText(t) => self.emit_streamed(false, t),
            ProgressEvent::Thought(t) => self.emit_streamed(true, t),
            ProgressEvent::Usage { used, size } => self.emit_usage(used, size),
            ProgressEvent::Notice(_) | ProgressEvent::Raw(_) => {
                let _ = self.inner.tx.try_send(ev);
            }
            other => {
                self.flush_pending_streams();
                let _ = self.inner.tx.try_send(other);
            }
        }
    }

    /// Flush any coalesced text / thought / usage left in pending buffers.
    pub fn flush(&self) {
        self.flush_pending_streams();
        if let Some((used, size)) = self.inner.pending_usage.lock().unwrap().take() {
            let _ = self.inner.tx.try_send(ProgressEvent::Usage { used, size });
        }
    }

    fn emit_streamed(&self, thought: bool, chunk: String) {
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
        self.flush_pending_streams();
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

    fn flush_pending_streams(&self) {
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

        em.emit(ProgressEvent::AgentText("a".into()));
        // Fill: second send goes to pending (capacity 1, one already queued).
        em.emit(ProgressEvent::AgentText("b".into()));
        em.emit(ProgressEvent::AgentText("c".into()));

        let first = rx.recv().await.expect("first chunk");
        assert!(matches!(first, ProgressEvent::AgentText(t) if t == "a"));

        // Drain freed a slot; flush pushes coalesced "bc".
        em.flush();
        let second = rx.recv().await.expect("coalesced");
        assert!(matches!(second, ProgressEvent::AgentText(t) if t == "bc"));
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

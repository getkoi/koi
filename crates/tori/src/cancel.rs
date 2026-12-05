//! Caller-side cancellation of a running turn.
//!
//! Dropping the `run_turn` future still works and still kills the adapter's
//! process group at once. A [`CancelToken`] is the graceful path: Tori sends
//! ACP `session/cancel`, answers any permission request that arrives meanwhile
//! with `cancelled`, gives the agent [`CANCEL_GRACE`] to end the prompt with the
//! `cancelled` stop reason, and only then lets the SDK shut the process down
//! (ADR-0068).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Notify;

/// How long the agent gets, after `session/cancel`, to answer the prompt with
/// the `cancelled` stop reason before Tori stops waiting.
pub const CANCEL_GRACE: Duration = Duration::from_secs(5);

/// Extra time, after [`CANCEL_GRACE`], for the SDK's own shutdown (stdin EOF,
/// then `SIGTERM`, then `SIGKILL` of the process group: 1 s + 2 s). When it
/// runs out, Tori drops the connection, which kills the group immediately.
pub const SHUTDOWN_SLACK: Duration = Duration::from_secs(4);

/// A cloneable "please stop" flag for one turn. Keep one clone, put another in
/// [`crate::TurnRequest::cancel`], and call [`CancelToken::cancel`] to stop the
/// turn gracefully. Cancelling twice, or after the turn ended, is harmless.
#[derive(Debug, Clone, Default)]
pub struct CancelToken(Arc<Inner>);

#[derive(Debug, Default)]
struct Inner {
    cancelled: AtomicBool,
    notify: Notify,
}

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    /// Ask the turn to stop. Returns at once; the turn winds down on its own.
    pub fn cancel(&self) {
        self.0.cancelled.store(true, Ordering::SeqCst);
        self.0.notify.notify_waiters();
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.cancelled.load(Ordering::SeqCst)
    }

    /// Resolves once [`CancelToken::cancel`] has been called (at once if it
    /// already was).
    pub async fn cancelled(&self) {
        loop {
            let notified = self.0.notify.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if self.is_cancelled() {
                return;
            }
            notified.await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn cancelled_resolves_for_every_clone_before_and_after_cancel() {
        let token = CancelToken::new();
        let waiter = {
            let t = token.clone();
            tokio::spawn(async move { t.cancelled().await })
        };
        tokio::task::yield_now().await;
        assert!(!token.is_cancelled());
        token.cancel();
        tokio::time::timeout(Duration::from_secs(1), waiter)
            .await
            .expect("a waiting clone wakes up")
            .unwrap();
        // Already cancelled: resolves immediately; cancelling again is harmless.
        token.cancel();
        tokio::time::timeout(Duration::from_millis(100), token.clone().cancelled())
            .await
            .expect("an already-cancelled token resolves at once");
    }
}

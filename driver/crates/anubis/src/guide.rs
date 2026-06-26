//! Guides — feedforward context injected into the coder's prompt *before* it acts,
//! to raise first-pass correctness (CONTEXT.md › Guide). The counterpart to the
//! feedback thread: a guide steers before, feedback corrects after.
//!
//! Declared now so `LoopRequest.guides` and `run`'s signature are stable; the loop
//! actually injects them in P4 (this is the stub the plan calls for).

use std::path::PathBuf;

/// Caller-supplied, static for the run.
#[derive(Debug, Clone)]
pub enum Guide {
    /// Inject by reference — "read these first".
    File(PathBuf),
    /// A short inline imperative.
    Inline(String),
}

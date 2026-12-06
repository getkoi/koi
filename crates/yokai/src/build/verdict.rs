//! The loop's bound (`Budget`) and terminal result (`Verdict`).
//! CONTEXT.md › Budget, Verdict.

use super::judge::JudgeReport;
use super::sensor::SensorOutcome;

/// The bound on the loop. `None` is unbounded (ADR-0081: opt-in, the default is 3). Exhausting a finite
/// budget without convergence yields a `not-converged` verdict; the caller
/// decides what that means. `Some(0)` means run zero iterations.
#[derive(Debug, Clone)]
pub struct Budget {
    /// Maximum coder iterations before giving up, or unbounded.
    pub max_iters: Option<u32>,
}

/// What the loop returns. `converged` is never "done" — only the caller owns that
/// word (CONTEXT.md › Verdict).
#[derive(Debug, Clone)]
pub struct Verdict {
    /// All authoritative sensors green, and no unresolved blocking judge findings.
    pub converged: bool,
    /// Iterations actually run.
    pub iterations: u32,
    /// Per-sensor states from the last iteration.
    pub sensors: Vec<SensorOutcome>,
    /// The last iteration's judge findings, or `None` if no judge was configured.
    pub judge: Option<JudgeReport>,
    /// Cumulative cost (USD) summed across every coder + judge turn this run, so
    /// the caller can record what the loop spent even when it didn't converge.
    /// `None` if no turn reported a cost.
    pub cost_usd: Option<f64>,
    /// Cumulative tokens summed across every turn this run. `None` if none reported.
    pub tokens: Option<u64>,
}

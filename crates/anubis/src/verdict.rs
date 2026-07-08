//! The loop's bound (`Budget`) and terminal result (`Verdict`).
//! CONTEXT.md › Budget, Verdict.

use crate::judge::JudgeReport;
use crate::sensor::SensorOutcome;

/// The bound on the loop. Exhausting it without convergence yields a
/// `not-converged` verdict; the caller decides what that means (junji halts).
#[derive(Debug, Clone)]
pub struct Budget {
    /// Maximum coder iterations before giving up. (A token ceiling is future work.)
    pub max_iters: u32,
}

/// What anubis returns. `converged` is never "done" — only the caller owns that
/// word (CONTEXT.md › Verdict).
#[derive(Debug, Clone)]
pub struct Verdict {
    /// All authoritative sensors green. (P3 also requires no unresolved blocking
    /// judge findings.)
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

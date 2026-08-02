//! The judge — the inferential sensor (CONTEXT.md › Inferential sensor). A
//! read-only agent turn that reviews the working-tree changes against the spec
//! and emits findings.
//!
//! It is **conservative-only**: a `blocking` finding *vetoes* convergence (driving
//! another correction iteration, or a halt at budget), but it can **never grant**
//! convergence — only the computational sensors can be green, and only the caller
//! says "done". This is what keeps the driver's "never a judgment call" invariant
//! intact while still letting an LLM raise the bar.
//!
//! The judge writes nothing. It emits findings as JSON; tengu parses them here
//! and is the sole writer of FEEDBACK.md.

use serde::Deserialize;

/// Caller-supplied judge config. Optional agent / model / effort overrides for the
/// review turn; omitted fields reuse the Build (coder) request values (ADR-0038).
#[derive(Debug, Clone, Default)]
pub struct Judge {
    pub agent: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
}

/// How serious a finding is. Only `Blocking` vetoes convergence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Blocking,
    Nit,
}

/// One review finding, emitted by the judge and parsed by tengu.
#[derive(Debug, Clone, Deserialize)]
pub struct Finding {
    pub severity: Severity,
    #[serde(default)]
    pub file: Option<String>,
    #[serde(default)]
    pub line: Option<u32>,
    pub message: String,
}

/// What tengu derives from a judge turn.
#[derive(Debug, Clone, Default)]
pub struct JudgeReport {
    pub findings: Vec<Finding>,
    /// Set when the judge's output could not be parsed as findings. A malformed
    /// judge is treated as non-vetoing — the computational gate stays the
    /// authority — but the error is surfaced, never swallowed.
    pub parse_error: Option<String>,
}

impl JudgeReport {
    pub fn blocking_count(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == Severity::Blocking)
            .count()
    }

    pub fn nit_count(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == Severity::Nit)
            .count()
    }

    /// A blocking finding vetoes convergence.
    pub fn has_blocking(&self) -> bool {
        self.blocking_count() > 0
    }
}

/// Parse findings from the judge's text. Lenient: prefers a ```json block, else
/// the span from the first `[` to the last `]`. A parse failure yields an empty,
/// non-vetoing report carrying the error — a judge we cannot read must not
/// deadlock the loop, and the gate (not the judge) remains the authority.
pub(crate) fn parse_findings(text: &str) -> JudgeReport {
    let Some(json) = extract_json_array(text) else {
        return JudgeReport {
            findings: Vec::new(),
            parse_error: Some("no JSON array found in the judge's output".into()),
        };
    };
    match serde_json::from_str::<Vec<Finding>>(&json) {
        Ok(findings) => JudgeReport {
            findings,
            parse_error: None,
        },
        Err(e) => JudgeReport {
            findings: Vec::new(),
            parse_error: Some(format!("judge findings did not parse: {e}")),
        },
    }
}

/// Pull a JSON array out of free-form model text.
fn extract_json_array(text: &str) -> Option<String> {
    if let Some(start) = text.find("```json") {
        let after = &text[start + "```json".len()..];
        if let Some(end) = after.find("```") {
            return Some(after[..end].trim().to_string());
        }
    }
    let lb = text.find('[')?;
    let rb = text.rfind(']')?;
    (rb > lb).then(|| text[lb..=rb].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_fenced_json_block() {
        let t = "Findings:\n```json\n[{\"severity\":\"blocking\",\"file\":\"a.rs\",\"line\":3,\"message\":\"bug\"}]\n```\ndone";
        let r = parse_findings(t);
        assert!(r.parse_error.is_none());
        assert_eq!(r.findings.len(), 1);
        assert!(r.has_blocking());
        assert_eq!(r.findings[0].file.as_deref(), Some("a.rs"));
        assert_eq!(r.findings[0].line, Some(3));
    }

    #[test]
    fn parses_bare_array_with_narration() {
        let t = "I reviewed it. [{\"severity\":\"nit\",\"message\":\"rename x\"}] that's all";
        let r = parse_findings(t);
        assert!(r.parse_error.is_none());
        assert_eq!(r.nit_count(), 1);
        assert!(!r.has_blocking());
    }

    #[test]
    fn empty_array_means_no_findings() {
        let r = parse_findings("```json\n[]\n```");
        assert!(r.parse_error.is_none());
        assert!(r.findings.is_empty());
        assert!(!r.has_blocking());
    }

    #[test]
    fn unparseable_is_non_vetoing_but_recorded() {
        let r = parse_findings("the diff looks fine to me, ship it");
        assert!(r.parse_error.is_some());
        assert!(!r.has_blocking());
        assert!(r.findings.is_empty());
    }
}

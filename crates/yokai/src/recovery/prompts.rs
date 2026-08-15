//! Repair and triage turn prompts + parsers.

use serde::Deserialize;
use std::path::Path;

/// Substitute `{{name}}` placeholders.
pub fn fill(template: &str, vars: &[(&str, &str)]) -> String {
    let mut out = template.to_string();
    for (k, v) in vars {
        out = out.replace(&format!("{{{{{k}}}}}"), v);
    }
    out
}

/// Repair turn prompt: green gate, dirty tree — restore a clean tree.
pub fn repair(phase_id: &str, dirty: &[String]) -> String {
    let paths = if dirty.is_empty() {
        "(the working tree has uncommitted changes)".to_string()
    } else {
        dirty.join(", ")
    };
    fill(
        include_str!("../../prompts/repair.md"),
        &[("phase_id", phase_id), ("paths", &paths)],
    )
    .trim()
    .to_string()
}

/// Triage turn prompt: Build did not converge.
pub fn triage(phase_id: &str, feedback_path: &Path) -> String {
    fill(
        include_str!("../../prompts/triage.md"),
        &[
            ("phase_id", phase_id),
            ("feedback", &feedback_path.display().to_string()),
        ],
    )
    .trim()
    .to_string()
}

/// A repair turn's emitted note.
#[derive(Debug, Clone, Deserialize)]
pub struct EmittedNote {
    pub decision: String,
    pub why: String,
    #[serde(default)]
    pub pointer: Option<String>,
}

/// Parse a repair turn's emitted JSON note. `None` when nothing parses.
pub fn parse_emitted(text: &str) -> Option<EmittedNote> {
    let lb = text.find('{')?;
    let rb = text.rfind('}')?;
    if rb <= lb {
        return None;
    }
    serde_json::from_str::<EmittedNote>(&text[lb..=rb]).ok()
}

/// A triage adjudication turn's emitted decision.
#[derive(Debug, Clone, Deserialize)]
pub struct TriageDecision {
    pub grant: bool,
    pub diagnosis: String,
    #[serde(default)]
    pub guide: Option<String>,
}

/// Parse a triage turn's emitted JSON decision.
pub fn parse_triage(text: &str) -> Option<TriageDecision> {
    let lb = text.find('{')?;
    let rb = text.rfind('}')?;
    if rb <= lb {
        return None;
    }
    serde_json::from_str::<TriageDecision>(&text[lb..=rb]).ok()
}

/// What triage does this attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TriageStep {
    Grant { guide: String, diagnosis: String },
    Halt { diagnosis: String },
}

/// Decide a triage attempt conservatively. Cost ceiling overrides everything.
pub fn triage_step(ceiling: Option<&str>, decision: Option<&TriageDecision>) -> TriageStep {
    if let Some(reason) = ceiling {
        return TriageStep::Halt {
            diagnosis: reason.to_string(),
        };
    }
    match decision {
        Some(d) if d.grant => TriageStep::Grant {
            guide: d.guide.clone().unwrap_or_else(|| d.diagnosis.clone()),
            diagnosis: d.diagnosis.clone(),
        },
        Some(d) => TriageStep::Halt {
            diagnosis: d.diagnosis.clone(),
        },
        None => TriageStep::Halt {
            diagnosis: "triage could not read a decision from the recovery turn".to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repair_prompt_lists_dirty_paths() {
        let p = repair("P0", &["src/x.rs".into()]);
        assert!(p.contains("P0"));
        assert!(p.contains("src/x.rs"));
        assert!(p.contains("GREEN"));
        assert!(p.contains("clean tree") || p.contains("Regenerable"));
    }

    #[test]
    fn triage_prompt_points_at_feedback() {
        let p = triage("P3", Path::new("/tmp/FEEDBACK.md"));
        assert!(p.contains("P3"));
        assert!(p.contains("/tmp/FEEDBACK.md"));
        assert!(p.contains("TRIAGING"));
    }

    #[test]
    fn parse_emitted_reads_a_json_note_else_none() {
        let t = "Committed it. {\"decision\":\"committed src/x.rs\",\"why\":\"gate green\",\"pointer\":\"abc123\"} ok";
        let e = parse_emitted(t).expect("a note");
        assert_eq!(e.decision, "committed src/x.rs");
        assert_eq!(e.why, "gate green");
        assert_eq!(e.pointer.as_deref(), Some("abc123"));
        assert!(parse_emitted("no json here").is_none());
    }

    #[test]
    fn parse_triage_reads_grant_decline_or_none() {
        let g = parse_triage(
            "Diagnosis done. {\"grant\":true,\"diagnosis\":\"missing fixture\",\"guide\":\"add tests/data/x.json\"}",
        )
        .expect("a decision");
        assert!(g.grant);
        assert_eq!(g.guide.as_deref(), Some("add tests/data/x.json"));
        assert!(parse_triage("no json").is_none());
    }

    #[test]
    fn triage_step_is_conservative_and_the_ceiling_overrides() {
        let grant = TriageDecision {
            grant: true,
            diagnosis: "missing fixture".into(),
            guide: Some("add the fixture".into()),
        };
        assert_eq!(
            triage_step(None, Some(&grant)),
            TriageStep::Grant {
                guide: "add the fixture".into(),
                diagnosis: "missing fixture".into(),
            }
        );
        assert_eq!(
            triage_step(Some("cost ceiling reached"), Some(&grant)),
            TriageStep::Halt {
                diagnosis: "cost ceiling reached".into()
            }
        );
    }
}

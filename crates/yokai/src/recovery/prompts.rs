//! Repair, Diagnose, and Fix turn prompts + parsers (ADR-0044).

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

/// Repair turn prompt: green gate, unfinished bookkeeping.
pub fn repair(phase_id: &str, dirty: &[String], diagnosis: Option<&str>) -> String {
    let paths = if dirty.is_empty() {
        "(gate green; transcribe [done] if a commit exists and the phase is unmarked, else restore a clean tree)".to_string()
    } else {
        dirty.join(", ")
    };
    fill(
        include_str!("../../prompts/repair.md"),
        &[
            ("phase_id", phase_id),
            ("paths", &paths),
            (
                "diagnosis",
                diagnosis.unwrap_or("No prior diagnosis; classify the listed paths."),
            ),
        ],
    )
    .trim()
    .to_string()
}

/// Diagnose turn prompt: classified miss, read-only, always a next action.
pub fn diagnose(
    phase_id: &str,
    miss: &str,
    feedback_path: &Path,
    index_path: &Path,
    saves_dir: &Path,
    recent: &str,
) -> String {
    let recent = if recent.trim().is_empty() {
        "(no prior saves)"
    } else {
        recent
    };
    fill(
        include_str!("../../prompts/diagnose.md"),
        &[
            ("phase_id", phase_id),
            ("miss", miss),
            ("feedback", &feedback_path.display().to_string()),
            ("index", &index_path.display().to_string()),
            ("saves", &saves_dir.display().to_string()),
            ("recent", recent),
        ],
    )
    .trim()
    .to_string()
}

/// Fix turn prompt: run files only.
pub fn fix(phase_id: &str, diagnosis: &str) -> String {
    fill(
        include_str!("../../prompts/fix.md"),
        &[("phase_id", phase_id), ("diagnosis", diagnosis)],
    )
    .trim()
    .to_string()
}

/// A repair or fix turn's emitted note.
#[derive(Debug, Clone, Deserialize)]
pub struct EmittedNote {
    pub decision: String,
    pub why: String,
    #[serde(default)]
    pub pointer: Option<String>,
}

/// Parse a repair/fix turn's emitted JSON note. `None` when nothing parses.
pub fn parse_emitted(text: &str) -> Option<EmittedNote> {
    let lb = text.find('{')?;
    let rb = text.rfind('}')?;
    if rb <= lb {
        return None;
    }
    serde_json::from_str::<EmittedNote>(&text[lb..=rb]).ok()
}

/// Next action Diagnose may name. Never Halt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnoseNext {
    Fix,
    Repair,
    GrantBuild,
}

/// A Diagnose turn's emitted decision.
#[derive(Debug, Clone, Deserialize)]
pub struct DiagnoseDecision {
    pub next: DiagnoseNext,
    pub diagnosis: String,
    #[serde(default)]
    pub guide: Option<String>,
}

/// Parse Diagnose JSON. `None` when nothing parses.
pub fn parse_diagnose(text: &str) -> Option<DiagnoseDecision> {
    let lb = text.find('{')?;
    let rb = text.rfind('}')?;
    if rb <= lb {
        return None;
    }
    serde_json::from_str::<DiagnoseDecision>(&text[lb..=rb]).ok()
}

/// What Diagnose does this attempt. Cost ceiling overrides; unreadable → grant Build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagnoseStep {
    Fix { diagnosis: String },
    Repair { diagnosis: String },
    GrantBuild { guide: String, diagnosis: String },
    Ceiling { reason: String },
}

/// Decide the next recovery action. Diagnose cannot Halt (ADR-0044).
pub fn diagnose_step(ceiling: Option<&str>, decision: Option<&DiagnoseDecision>) -> DiagnoseStep {
    if let Some(reason) = ceiling {
        return DiagnoseStep::Ceiling {
            reason: reason.to_string(),
        };
    }
    match decision {
        Some(d) => match d.next {
            DiagnoseNext::Fix => DiagnoseStep::Fix {
                diagnosis: d.diagnosis.clone(),
            },
            DiagnoseNext::Repair => DiagnoseStep::Repair {
                diagnosis: d.diagnosis.clone(),
            },
            DiagnoseNext::GrantBuild => DiagnoseStep::GrantBuild {
                guide: d.guide.clone().unwrap_or_else(|| d.diagnosis.clone()),
                diagnosis: d.diagnosis.clone(),
            },
        },
        None => DiagnoseStep::GrantBuild {
            guide: "diagnose could not read a decision; granting another Build run".into(),
            diagnosis: "diagnose could not read a decision from the recovery turn".into(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repair_prompt_preserves_diagnosis_and_versioned_config_policy() {
        let prompt = repair(
            "P0",
            &[".koi/run/config.yml".into()],
            Some("Commit the tracked run input"),
        );
        assert!(prompt.contains("Commit the tracked run input"));
        assert!(prompt.contains("Standing overrides"));
        assert!(prompt.contains("session-reuse/"));
    }

    #[test]
    fn repair_prompt_lists_dirty_paths() {
        let p = repair("P0", &["src/x.rs".into()], None);
        assert!(p.contains("P0"));
        assert!(p.contains("src/x.rs"));
        assert!(p.contains("GREEN"));
        assert!(p.contains("clean tree") || p.contains("Regenerable"));
    }

    #[test]
    fn diagnose_prompt_points_at_feedback_and_saves() {
        let p = diagnose(
            "P3",
            "Build did not converge",
            Path::new("/tmp/FEEDBACK.md"),
            Path::new("/tmp/RECOVERY.md"),
            Path::new("/tmp/saves"),
            "",
        );
        assert!(p.contains("P3"));
        assert!(p.contains("/tmp/FEEDBACK.md"));
        assert!(p.contains("/tmp/saves"));
        assert!(p.contains("DIAGNOSING"));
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
    fn parse_diagnose_reads_next_or_none() {
        let g = parse_diagnose(
            "ok {\"next\":\"grant_build\",\"diagnosis\":\"missing fixture\",\"guide\":\"add tests/data/x.json\"}",
        )
        .expect("a decision");
        assert_eq!(g.next, DiagnoseNext::GrantBuild);
        assert_eq!(g.guide.as_deref(), Some("add tests/data/x.json"));
        assert!(parse_diagnose("no json").is_none());
    }

    #[test]
    fn diagnose_step_cannot_halt_and_the_ceiling_overrides() {
        let grant = DiagnoseDecision {
            next: DiagnoseNext::GrantBuild,
            diagnosis: "missing fixture".into(),
            guide: Some("add the fixture".into()),
        };
        assert_eq!(
            diagnose_step(None, Some(&grant)),
            DiagnoseStep::GrantBuild {
                guide: "add the fixture".into(),
                diagnosis: "missing fixture".into(),
            }
        );
        assert_eq!(
            diagnose_step(Some("cost ceiling reached"), Some(&grant)),
            DiagnoseStep::Ceiling {
                reason: "cost ceiling reached".into()
            }
        );
        assert_eq!(
            diagnose_step(None, None),
            DiagnoseStep::GrantBuild {
                guide: "diagnose could not read a decision; granting another Build run".into(),
                diagnosis: "diagnose could not read a decision from the recovery turn".into(),
            }
        );
    }
}

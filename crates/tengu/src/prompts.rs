//! Turn prompts for tengu — Plan/Seal/build-spec (junji-oriented helpers) and
//! coder/judge (method-agnostic loop prompts).

use std::path::Path;

use crate::guide::{self, Guide};

/// Substitute `{{name}}` placeholders. Unknown placeholders are left unchanged.
pub fn fill(template: &str, vars: &[(&str, &str)]) -> String {
    let mut out = template.to_string();
    for (k, v) in vars {
        out = out.replace(&format!("{{{{{k}}}}}"), v);
    }
    out
}

/// Plan-act turn prompt: HOW-WE-WORK steps 1–3 only, then stop.
pub fn plan(hww: &str, gated: bool) -> String {
    let gated = if gated {
        " 🔒 gated phases are pre-authorized for this run."
    } else {
        ""
    };
    fill(
        include_str!("../prompts/plan.md"),
        &[("hww", hww), ("gated", gated)],
    )
    .trim()
    .to_string()
}

/// Seal-act turn prompt: HOW-WE-WORK completion steps 6–7.
pub fn seal(phase_id: &str, hww: &str) -> String {
    fill(
        include_str!("../prompts/seal.md"),
        &[("id", phase_id), ("hww", hww)],
    )
    .trim()
    .to_string()
}

/// Build-act spec wrapper around a phase-plan body.
pub fn build_spec(plan_body: &str) -> String {
    fill(
        include_str!("../prompts/build-spec.md"),
        &[("plan", plan_body.trim())],
    )
    .trim()
    .to_string()
}

/// Coder turn prompt: guides, spec, feedback pointer.
pub fn coder(spec: &str, feedback_abs: &Path, guides: &[Guide]) -> String {
    let guides_block = guide::render(guides);
    let guides_block = if guides_block.is_empty() {
        String::new()
    } else {
        format!("{guides_block}\n")
    };
    fill(
        include_str!("../prompts/coder.md"),
        &[
            ("guides", &guides_block),
            ("spec", spec.trim()),
            ("feedback", &feedback_abs.display().to_string()),
        ],
    )
    .trim_end()
    .to_string()
}

/// Judge turn prompt: read-only review against the spec.
pub fn judge(spec: &str) -> String {
    fill(
        include_str!("../prompts/judge.md"),
        &[("spec", spec.trim())],
    )
    .trim()
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Guide;
    use std::path::Path;

    #[test]
    fn plan_stops_before_implement() {
        let p = plan("/hww", false);
        assert!(p.contains("PLANNING steps only"));
        assert!(p.contains("Do NOT implement"));
    }

    #[test]
    fn seal_names_the_phase() {
        let p = seal("P3", "/hww");
        assert!(p.contains("Phase P3"));
        assert!(p.contains("COMPLETION steps"));
    }

    #[test]
    fn build_spec_wraps_plan_body() {
        let p = build_spec("SPECTEXT");
        assert!(p.contains("SPECTEXT"));
        assert!(p.contains("do NOT commit"));
    }

    #[test]
    fn coder_carries_spec_and_feedback() {
        let p = coder("SPECTEXT", Path::new("/tmp/FEEDBACK.md"), &[]);
        assert!(p.contains("SPECTEXT"));
        assert!(p.contains("/tmp/FEEDBACK.md"));
        assert!(p.contains("Do NOT git commit"));
    }

    #[test]
    fn coder_prepends_guides() {
        let guides = vec![Guide::Inline("use tabs".into())];
        let p = coder("SPECTEXT", Path::new("/tmp/FEEDBACK.md"), &guides);
        assert!(p.find("use tabs").unwrap() < p.find("SPECTEXT").unwrap());
    }

    #[test]
    fn judge_is_read_only() {
        let p = judge("SPECTEXT");
        assert!(p.contains("SPECTEXT"));
        assert!(p.contains("READ-ONLY"));
        assert!(p.contains("```json"));
    }
}

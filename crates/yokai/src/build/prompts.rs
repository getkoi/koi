//! Turn prompts for Plan/Seal/build-spec and coder/judge.

use std::path::Path;

use super::guide::{self, Guide};

/// Boundary shared by every turn that edits files during unattended work.
pub(crate) const UNATTENDED: &str = include_str!("../../prompts/shared/unattended.md");
/// How a turn that records progress treats a legacy BACKLOG.md heading.
pub(crate) const LEGACY_PROGRESS: &str = include_str!("../../prompts/shared/legacy-progress.md");

/// Substitute `{{name}}` placeholders. Unknown placeholders are left unchanged.
pub fn fill(template: &str, vars: &[(&str, &str)]) -> String {
    let mut out = template.to_string();
    for (k, v) in vars {
        out = out.replace(&format!("{{{{{k}}}}}"), v);
    }
    out
}

/// Plan-act turn prompt: METHOD steps 1–3 only, then stop.
/// `file` is the exact pattern to write, e.g. `phase-00-<slug>.md` for P0.
pub fn plan(hww: &str, gated: bool, phase_id: &str, file: &str) -> String {
    let gated = if gated {
        " [gated] phases are pre-authorized for this run."
    } else {
        ""
    };
    fill(
        include_str!("../../prompts/plan.md"),
        &[
            ("hww", hww),
            ("gated", gated),
            ("id", phase_id),
            ("file", file),
        ],
    )
    .trim()
    .to_string()
}

/// Seal-act turn prompt: METHOD completion steps 6–7.
/// `gated` is true only when the phase is gated and this run pre-authorized it.
/// `feedback_abs` is where Seal records a held commit (a possible secret), so
/// recovery sends the phase back to Build (ADR-0074).
pub fn seal(phase_id: &str, hww: &str, gated: bool, feedback_abs: &Path) -> String {
    let gated = if gated {
        " This [gated] phase is pre-authorized for this run: pass --allow-gated to board move."
    } else {
        ""
    };
    fill(
        include_str!("../../prompts/seal.md"),
        &[
            ("id", phase_id),
            ("hww", hww),
            ("gated", gated),
            ("feedback", &feedback_abs.display().to_string()),
            ("unattended", UNATTENDED.trim()),
            ("legacy_progress", LEGACY_PROGRESS.trim()),
        ],
    )
    .trim()
    .to_string()
}

/// Build-act spec wrapper around a phase-plan body.
pub fn build_spec(plan_body: &str) -> String {
    fill(
        include_str!("../../prompts/build-spec.md"),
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
        include_str!("../../prompts/coder.md"),
        &[
            ("guides", &guides_block),
            ("spec", spec.trim()),
            ("feedback", &feedback_abs.display().to_string()),
            ("unattended", UNATTENDED.trim()),
        ],
    )
    .trim_end()
    .to_string()
}

/// Judge turn prompt: read-only review against the spec.
pub fn judge(spec: &str) -> String {
    fill(
        include_str!("../../prompts/judge.md"),
        &[("spec", spec.trim())],
    )
    .trim()
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::Guide;
    use super::*;
    #[test]
    fn plan_stops_before_implement() {
        let p = plan("/hww", false, "P0", "phase-00-<slug>.md");
        assert!(p.contains("PLANNING steps only"));
        assert!(p.contains("the phase plan as the turn's only change"));
        assert!(p.contains("nothing is committed"));
    }

    #[test]
    fn plan_names_p0_file_not_phase_nn() {
        let p = plan("/hww", false, "P0", "phase-00-<slug>.md");
        assert!(p.contains("**P0**"), "{p}");
        assert!(p.contains(".koi/run/phases/phase-00-<slug>.md"), "{p}");
        assert!(!p.contains("phase-NN"), "{p}");
        assert!(!p.contains("{{file}}"), "{p}");
    }

    #[test]
    fn plan_names_p12_file() {
        let p = plan("/hww", false, "P12", "phase-12-<slug>.md");
        assert!(p.contains("**P12**"), "{p}");
        assert!(p.contains(".koi/run/phases/phase-12-<slug>.md"), "{p}");
    }

    #[test]
    fn seal_names_the_phase() {
        let p = seal("P3", "/hww", false, Path::new("/tmp/FEEDBACK.md"));
        assert!(p.contains("Phase P3"));
        assert!(p.contains("COMPLETION steps"));
        assert!(
            !p.contains("{{gated}}") && !p.contains("pre-authorized"),
            "{p}"
        );
        assert!(
            seal("P3", "/hww", true, Path::new("/tmp/FEEDBACK.md")).contains("pass --allow-gated")
        );
    }

    #[test]
    fn build_spec_wraps_plan_body() {
        let p = build_spec("SPECTEXT");
        assert!(p.contains("SPECTEXT"));
        assert!(p.contains("End with the work uncommitted"));
    }

    #[test]
    fn coder_carries_spec_and_feedback() {
        let p = coder("SPECTEXT", Path::new("/tmp/FEEDBACK.md"), &[]);
        assert!(p.contains("SPECTEXT"));
        assert!(p.contains("/tmp/FEEDBACK.md"));
        assert!(p.contains("do not run `git commit`"));
        assert!(!p.contains("{{unattended}}"), "{p}");
        assert!(p.contains("stay as the human approved them"), "{p}");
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
        assert!(p.contains("CONTEXT.md › Skills"));
        assert!(p.contains("**judge**"));
        assert!(p.contains("```json"));
    }

    #[test]
    fn coder_points_at_skills_for_coder() {
        let p = coder("SPECTEXT", Path::new("/tmp/FEEDBACK.md"), &[]);
        assert!(p.contains("CONTEXT.md › Skills"));
        assert!(p.contains("**coder**"));
    }

    #[test]
    fn seal_points_at_skills_for_seal() {
        let p = seal("P3", "/hww", false, Path::new("/tmp/FEEDBACK.md"));
        assert!(p.contains("Skills"));
        assert!(p.contains("**seal**"));
        assert!(!p.contains("{{unattended}}") && !p.contains("{{legacy_progress}}"));
        assert!(p.contains("stay as the human approved them"), "{p}");
        assert!(p.contains("On a legacy BACKLOG.md"), "{p}");
    }

    #[test]
    fn judge_accounts_for_every_acceptance_item() {
        let p = judge("SPECTEXT");
        assert!(p.contains("Read every hunk of `git diff`"), "{p}");
        assert!(p.contains("every acceptance item is either met or named in a finding"));
        // Severity is defined before the output format asks for it.
        assert!(p.find("## Severity").unwrap() < p.find("## Output").unwrap());
    }

    // ── Secrets check in layers (ADR-0074) ──

    #[test]
    fn coder_checks_its_own_changes_for_credentials() {
        let p = coder("SPECTEXT", Path::new("/tmp/FEEDBACK.md"), &[]);
        assert!(p.contains("variable name"), "{p}");
        assert!(p.contains("check your OWN changes for credentials"), "{p}");
        assert!(p.contains("gitleaks git --pre-commit --redact"), "{p}");
        assert!(p.contains("git ls-files -o --exclude-standard"), "{p}");
        assert!(
            p.contains("never point it at the whole tree or the history"),
            "{p}"
        );
        assert!(p.contains("read the diff yourself"), "{p}");
    }

    #[test]
    fn judge_blocks_an_added_credential_without_its_value() {
        let p = judge("SPECTEXT");
        assert!(p.contains("line the diff ADDS"), "{p}");
        assert!(p.contains("is a \"blocking\" finding"), "{p}");
        assert!(p.contains("never its value"), "{p}");
        assert!(p.contains("run no scanner"), "{p}");
    }

    #[test]
    fn seal_checks_only_staged_changes_and_records_a_held_commit() {
        let p = seal("P3", "/hww", false, Path::new("/tmp/run/FEEDBACK.md"));
        assert!(p.contains("check ONLY the staged changes"), "{p}");
        assert!(
            p.contains("gitleaks git --pre-commit --staged --redact"),
            "{p}"
        );
        assert!(p.contains("git diff --cached"), "{p}");
        assert!(
            p.contains("Never scan the whole tree or the history"),
            "{p}"
        );
        assert!(p.contains("add it to `.gitignore`"), "{p}");
        assert!(
            p.contains("commit nothing and leave the phase not done"),
            "{p}"
        );
        assert!(p.contains("/tmp/run/FEEDBACK.md"), "{p}");
        assert!(!p.contains("{{feedback}}"), "{p}");
        assert!(p.contains("never the value"), "{p}");
        assert!(p.contains("`koi board move --outcome"), "{p}");
        // The check runs before anything is marked done.
        assert!(p.find("credentials check").unwrap() < p.find("mark it done").unwrap());
    }
}

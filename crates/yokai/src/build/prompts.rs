//! Turn prompts for Plan/Seal/build-spec and coder/judge.

use std::path::Path;

use super::guide::{self, Guide};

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
pub fn seal(phase_id: &str, hww: &str) -> String {
    fill(
        include_str!("../../prompts/seal.md"),
        &[("id", phase_id), ("hww", hww)],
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

/// Implement split turn: write `items.json` only.
pub fn split(spec: &str, items_abs: &Path, max_workers: u32, feedback_abs: &Path) -> String {
    fill(
        include_str!("../../prompts/split.md"),
        &[
            ("spec", spec.trim()),
            ("items", &items_abs.display().to_string()),
            ("max", &max_workers.to_string()),
            ("feedback", &feedback_abs.display().to_string()),
        ],
    )
    .trim()
    .to_string()
}

/// Implement worker: write one scratch only.
pub fn worker(
    spec: &str,
    id: &str,
    title: &str,
    scratch_abs: &Path,
    feedback_abs: &Path,
) -> String {
    fill(
        include_str!("../../prompts/worker.md"),
        &[
            ("spec", spec.trim()),
            ("id", id),
            ("title", title),
            ("scratch", &scratch_abs.display().to_string()),
            ("feedback", &feedback_abs.display().to_string()),
        ],
    )
    .trim()
    .to_string()
}

/// Implement merge: apply scratches to the product tree.
pub fn merge(spec: &str, feedback_abs: &Path, guides: &[Guide], scratches: &str) -> String {
    let guides_block = guide::render(guides);
    let guides_block = if guides_block.is_empty() {
        String::new()
    } else {
        format!("{guides_block}\n")
    };
    fill(
        include_str!("../../prompts/merge.md"),
        &[
            ("guides", &guides_block),
            ("spec", spec.trim()),
            ("scratches", scratches),
            ("feedback", &feedback_abs.display().to_string()),
        ],
    )
    .trim_end()
    .to_string()
}

/// Judge split: write aspect `items.json` only.
pub fn judge_split(spec: &str, items_abs: &Path, max_workers: u32, feedback_abs: &Path) -> String {
    fill(
        include_str!("../../prompts/judge-split.md"),
        &[
            ("spec", spec.trim()),
            ("items", &items_abs.display().to_string()),
            ("max", &max_workers.to_string()),
            ("feedback", &feedback_abs.display().to_string()),
        ],
    )
    .trim()
    .to_string()
}

/// Judge worker: write aspect findings under scratch.
pub fn judge_worker(
    spec: &str,
    id: &str,
    title: &str,
    scratch_abs: &Path,
    feedback_abs: &Path,
) -> String {
    fill(
        include_str!("../../prompts/judge-worker.md"),
        &[
            ("spec", spec.trim()),
            ("id", id),
            ("title", title),
            ("scratch", &scratch_abs.display().to_string()),
            ("feedback", &feedback_abs.display().to_string()),
        ],
    )
    .trim()
    .to_string()
}

/// Judge merge: one JudgeReport from aspect scratches.
pub fn judge_merge(spec: &str, scratches: &str, feedback_abs: &Path) -> String {
    fill(
        include_str!("../../prompts/judge-merge.md"),
        &[
            ("spec", spec.trim()),
            ("scratches", scratches),
            ("feedback", &feedback_abs.display().to_string()),
        ],
    )
    .trim()
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::Guide;
    use super::*;
    use std::path::Path;

    #[test]
    fn plan_stops_before_implement() {
        let p = plan("/hww", false, "P0", "phase-00-<slug>.md");
        assert!(p.contains("PLANNING steps only"));
        assert!(p.contains("Do NOT implement"));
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
        let p = seal("P3", "/hww");
        assert!(p.contains("Skills"));
        assert!(p.contains("**seal**"));
    }

    #[test]
    fn split_names_items_path_and_cap() {
        let p = split(
            "SPECTEXT",
            Path::new("/tmp/items.json"),
            8,
            Path::new("/tmp/FEEDBACK.md"),
        );
        assert!(p.contains("SPECTEXT"));
        assert!(p.contains("/tmp/items.json"));
        assert!(p.contains("8"));
        assert!(p.contains("SWARM-SPLIT-IMPLEMENT"));
        assert!(p.contains("Do NOT edit product source"));
        assert!(p.contains("/tmp/FEEDBACK.md"));
    }

    #[test]
    fn worker_forbids_product_tree_and_nested_swarm() {
        let p = worker(
            "SPECTEXT",
            "a",
            "slice a",
            Path::new("/tmp/scratch"),
            Path::new("/tmp/FEEDBACK.md"),
        );
        assert!(p.contains("SWARM-WORKER-IMPLEMENT"));
        assert!(p.contains("/tmp/scratch"));
        assert!(p.contains("Nested swarm is forbidden"));
        assert!(p.contains("Do NOT edit the product tree"));
        assert!(p.contains("/tmp/FEEDBACK.md"));
    }

    #[test]
    fn merge_is_the_product_tree_writer() {
        let p = merge("SPECTEXT", Path::new("/tmp/FEEDBACK.md"), &[], "- /tmp/a\n");
        assert!(p.contains("SWARM-MERGE-IMPLEMENT"));
        assert!(p.contains("only writer of product source"));
    }

    #[test]
    fn judge_split_is_read_only() {
        let p = judge_split(
            "SPECTEXT",
            Path::new("/tmp/j.json"),
            4,
            Path::new("/tmp/FEEDBACK.md"),
        );
        assert!(p.contains("SWARM-SPLIT-JUDGE"));
        assert!(p.contains("READ-ONLY"));
        assert!(p.contains("/tmp/FEEDBACK.md"));
    }

    #[test]
    fn judge_worker_and_merge_ask_for_findings() {
        let w = judge_worker(
            "SPECTEXT",
            "corr",
            "correctness",
            Path::new("/tmp/j"),
            Path::new("/tmp/FEEDBACK.md"),
        );
        assert!(w.contains("SWARM-WORKER-JUDGE"));
        assert!(w.contains("findings.json"));
        assert!(w.contains("/tmp/FEEDBACK.md"));
        let m = judge_merge("SPECTEXT", "- /tmp/j\n", Path::new("/tmp/FEEDBACK.md"));
        assert!(m.contains("SWARM-MERGE-JUDGE"));
        assert!(m.contains("```json"));
        assert!(m.contains("/tmp/FEEDBACK.md"));
    }
}

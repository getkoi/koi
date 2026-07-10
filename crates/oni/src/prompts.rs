//! Junji-oriented turn prompts shipped with oni for driver use.
//!
//! The harness [`crate::run`] still takes an opaque task; these builders are
//! library helpers (yokai's oni flow calls them). The standalone CLI does not.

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

/// Implement-act turn prompt: HOW-WE-WORK steps 4–7 through compact + commit.
pub fn implement(hww: &str, plan_path: &str, working_folder: &str, gated: bool) -> String {
    let gated = if gated {
        " 🔒 gated phases are pre-authorized for this run — proceed through the next phase even if it is gated, instead of stopping to ask a human."
    } else {
        ""
    };
    fill(
        include_str!("../prompts/implement.md"),
        &[
            ("hww", hww),
            ("plan", plan_path),
            ("wf", working_folder),
            ("gated", gated),
        ],
    )
    .trim()
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_carries_hww_and_stops_before_implement() {
        let p = plan("/tmp/.mugen/HOW-WE-WORK.md", false);
        assert!(p.contains("/tmp/.mugen/HOW-WE-WORK.md"));
        assert!(p.contains("PLANNING steps only"));
        assert!(p.contains("Do NOT implement"));
        assert!(!p.contains("pre-authorized"));
    }

    #[test]
    fn plan_authorizes_gated_when_allowed() {
        let p = plan("/hww", true);
        assert!(p.contains("pre-authorized"));
    }

    #[test]
    fn implement_carries_plan_and_forbids_consolidate() {
        let p = implement("/hww", "/phases/phase-00-x.md", ".mugen", false);
        assert!(p.contains("/phases/phase-00-x.md"));
        assert!(p.contains("IMPLEMENTATION and COMPLETION"));
        assert!(p.contains("Do not run `/junji consolidate`"));
        assert!(p.contains("delete `.mugen/`"));
    }
}

//! Proposal turn prompts for preparation: sensors, phase assessment, sandbox image.
//!
//! Each prompt opens with the proposal half of the shared policy
//! (`guidance::Operation::proposal`), then says what this read-only turn returns.

use crate::guidance::Operation;

/// Substitute `{{name}}` placeholders in one pass, so text inside a value is never
/// read as a placeholder. Unknown placeholders are left unchanged.
fn fill(template: &str, vars: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let known = after.find("}}").and_then(|end| {
            let name = &after[..end];
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value, end))
        });
        match known {
            Some((value, end)) => {
                out.push_str(value);
                rest = &after[end + 2..];
            }
            None => {
                out.push_str("{{");
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

pub(super) struct Assessment<'a> {
    pub context: &'a str,
    pub method: &'a str,
    pub repo: &'a str,
    pub scope: &'a str,
    pub choices: &'a str,
    pub feedback: &'a str,
}

pub(super) fn assessment(v: &Assessment<'_>) -> String {
    fill(
        include_str!("../../prompts/propose-assessment.md"),
        &[
            ("policy", Operation::Assess.proposal()),
            ("context", v.context),
            ("method", v.method),
            ("repo", v.repo),
            ("scope", v.scope),
            ("choices", v.choices),
            ("feedback", v.feedback),
        ],
    )
}

pub(super) struct Sensors<'a> {
    pub context: &'a str,
    pub method: &'a str,
    pub repo: &'a str,
    pub example: &'a str,
    pub backend: &'a str,
    pub sandbox: &'a str,
    pub image: &'a str,
    pub bar: &'a str,
    pub original: &'a str,
    pub proposal: &'a str,
    pub feedback: &'a str,
}

pub(super) fn sensors(v: &Sensors<'_>) -> String {
    fill(
        include_str!("../../prompts/propose-sensors.md"),
        &[
            ("policy", Operation::Sensors.proposal()),
            ("context", v.context),
            ("method", v.method),
            ("repo", v.repo),
            ("example", v.example),
            ("backend", v.backend),
            ("sandbox", v.sandbox),
            ("image", v.image),
            ("bar", v.bar),
            ("original", v.original),
            ("proposal", v.proposal),
            ("feedback", v.feedback),
        ],
    )
}

pub(super) struct Sandbox<'a> {
    pub context: &'a str,
    pub repo: &'a str,
    pub backend: &'a str,
    pub image: &'a str,
    pub agents: &'a str,
    pub original: &'a str,
    pub feedback: &'a str,
}

pub(super) fn sandbox(v: &Sandbox<'_>) -> String {
    fill(
        include_str!("../../prompts/propose-sandbox.md"),
        &[
            ("policy", Operation::Sandbox.proposal()),
            ("context", v.context),
            ("repo", v.repo),
            ("backend", v.backend),
            ("image", v.image),
            ("agents", v.agents),
            ("original", v.original),
            ("feedback", v.feedback),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_is_single_pass_and_keeps_unknown_placeholders() {
        let out = fill("{{a}} {{b}} {{missing}}", &[("a", "{{b}}"), ("b", "two")]);
        assert_eq!(out, "{{b}} two {{missing}}");
    }

    #[test]
    fn assessment_is_a_read_only_proposal_over_the_scope() {
        let p = assessment(&Assessment {
            context: "/repo/.koi/run/CONTEXT.md",
            method: "/repo/.koi/run/METHOD.md",
            repo: "/repo",
            scope: "SCOPE",
            choices: "CHOICES",
            feedback: "FEEDBACK {{scope}}",
        });
        assert!(p.starts_with(Operation::Assess.proposal()), "{p}");
        assert!(p.contains("read-only proposal"), "{p}");
        assert!(p.contains("exactly the unfinished phase IDs"), "{p}");
        assert!(p.contains("Scope:\nSCOPE\n"), "{p}");
        assert!(p.contains("Existing choices:\nCHOICES\n"), "{p}");
        assert!(p.contains("FEEDBACK {{scope}}"), "{p}");
        assert!(!p.contains("{{policy}}"), "{p}");
    }

    #[test]
    fn sensors_names_the_environment_and_the_response_shape() {
        let p = sensors(&Sensors {
            context: "/c",
            method: "/m",
            repo: "/repo",
            example: "EXAMPLE",
            backend: "Docker",
            sandbox: "true",
            image: "img",
            bar: "BAR",
            original: "ORIGINAL",
            proposal: "PROPOSAL",
            feedback: "FEEDBACK",
        });
        assert!(p.starts_with(Operation::Sensors.proposal()), "{p}");
        assert!(p.contains("Selected environment: Docker, sandbox=true, image=img."));
        assert!(p.contains("arrays of strings, not objects"), "{p}");
        assert!(p.contains("Response format example:\nEXAMPLE\n"), "{p}");
        assert!(p.contains("Keep genuine failing checks"), "{p}");
        assert!(!p.contains("{{"), "{p}");
    }

    #[test]
    fn sandbox_asks_for_two_string_fields() {
        let p = sandbox(&Sandbox {
            context: "/c",
            repo: "/repo",
            backend: "Apple",
            image: "img",
            agents: "[\"claude\"]",
            original: "FROM x",
            feedback: "FEEDBACK",
        });
        assert!(p.starts_with(Operation::Sandbox.proposal()), "{p}");
        assert!(p.contains("two string fields: rationale and dockerfile"));
        assert!(p.contains("Existing Dockerfile:\nFROM x\n"), "{p}");
        assert!(!p.contains("{{"), "{p}");
    }
}

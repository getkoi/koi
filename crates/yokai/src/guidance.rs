//! Policy shared byte-for-byte with the optional installed helper skill.
use clap::ValueEnum;

const SENSORS: &str = include_str!("../../../skills/yokai/references/sensors.md");
const ASSESS: &str = include_str!("../../../skills/yokai/references/assessment.md");
const SANDBOX: &str = include_str!("../../../skills/yokai/references/sandbox.md");
const TURN: &str = include_str!("../../../skills/yokai/references/turn.md");
const STEER: &str = include_str!("../../../skills/yokai/references/steer.md");
const SETUP: &str = include_str!("../../../skills/yokai/references/setup.md");

/// Opens the human review and saving procedure in a policy file. A read-only
/// proposal turn gets only the text before it.
const REVIEW_HEADING: &str = "\n## Review and approval\n";

#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum Operation {
    Sensors,
    Assess,
    Sandbox,
    Turn,
    Steer,
    /// First setup from chat: harness, settings, checks, then the run (ADR-0083).
    Setup,
}

impl Operation {
    pub(crate) fn text(self) -> &'static str {
        match self {
            Self::Sensors => SENSORS,
            Self::Assess => ASSESS,
            Self::Sandbox => SANDBOX,
            Self::Turn => TURN,
            Self::Steer => STEER,
            Self::Setup => SETUP,
        }
    }

    /// The policy for a read-only proposal turn: everything before the review
    /// procedure, which the human and Yokai carry out after the turn.
    pub(crate) fn proposal(self) -> &'static str {
        let text = self.text();
        text.find(REVIEW_HEADING)
            .map_or(text, |end| text[..end].trim_end())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yokai::supervisor::HaltCode;

    /// The steer policy is a lookup by halt code, so a code without a row leaves
    /// the steer agent with no rule for it.
    #[test]
    fn steer_policy_names_every_halt_code() {
        let steer = Operation::Steer.text();
        for code in HaltCode::ALL {
            let cell = format!("`{}`", code.as_str());
            assert!(steer.contains(&cell), "steer.md has no row for {cell}");
        }
    }

    /// The setup policy hands off to the other operations by file, and those files are not
    /// on disk when the text comes from `yokai guidance setup`.
    #[test]
    fn setup_policy_names_the_guidance_for_each_reference_it_follows() {
        let setup = Operation::Setup.text();
        for operation in ["sandbox", "sensors", "assess", "steer"] {
            let command = format!("`yokai guidance {operation}`");
            assert!(setup.contains(&command), "setup.md never names {command}");
        }
    }

    #[test]
    fn proposal_policy_stops_before_the_review_procedure() {
        for operation in [Operation::Sensors, Operation::Assess, Operation::Sandbox] {
            let full = operation.text();
            let proposal = operation.proposal();
            assert!(full.contains(REVIEW_HEADING), "{operation:?}");
            assert!(full.starts_with(proposal), "{operation:?}");
            assert!(proposal.len() < full.len(), "{operation:?}");
            assert!(!proposal.contains("Approve and"), "{operation:?}");
        }
        let sensors = Operation::Sensors.proposal();
        assert!(sensors.contains("## Script contract"));
        assert!(sensors.contains("Failure alone never justifies weakening a check"));
        assert!(!sensors.contains("gate_metadata"));
        let assess = Operation::Assess.proposal();
        assert!(assess.contains("Assess unfinished phases only"));
        assert!(!assess.contains("save"), "{assess}");
    }
}

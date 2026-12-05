//! Policy shared byte-for-byte with the optional installed helper skill.
use clap::ValueEnum;

const SENSORS: &str = include_str!("../../../skills/yokai/references/sensors.md");
const ASSESS: &str = include_str!("../../../skills/yokai/references/assessment.md");
const SANDBOX: &str = include_str!("../../../skills/yokai/references/sandbox.md");
const TURN: &str = include_str!("../../../skills/yokai/references/turn.md");

/// Opens the human review and saving procedure in a policy file. A read-only
/// proposal turn gets only the text before it.
const REVIEW_HEADING: &str = "\n## Review and approval\n";

#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum Operation {
    Sensors,
    Assess,
    Sandbox,
    Turn,
}

impl Operation {
    pub(crate) fn text(self) -> &'static str {
        match self {
            Self::Sensors => SENSORS,
            Self::Assess => ASSESS,
            Self::Sandbox => SANDBOX,
            Self::Turn => TURN,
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

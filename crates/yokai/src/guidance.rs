//! Policy shared byte-for-byte with the optional installed helper skill.
use clap::ValueEnum;

pub(crate) const SENSORS: &str = include_str!("../../../skills/yokai/references/sensors.md");
pub(crate) const ASSESS: &str = include_str!("../../../skills/yokai/references/assessment.md");
const SANDBOX: &str = include_str!("../../../skills/yokai/references/sandbox.md");
const TURN: &str = include_str!("../../../skills/yokai/references/turn.md");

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
}

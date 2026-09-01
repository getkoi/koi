//! Launch flags for this slice: inherit, bot allowlist, and agent prefs.

use clap::Parser;

#[derive(Parser, Debug, Clone, PartialEq, Eq)]
#[command(
    name = "komori",
    version,
    about = "Watch unresolved review threads and drive one turn each"
)]
pub struct Cli {
    /// Copy `agent` / `model` / `effort` from `.koi/run/config.yml`.
    #[arg(long)]
    pub inherit_koi: bool,

    /// Dispatch this bot login. Repeatable. Exact match.
    #[arg(long = "allow-bot")]
    pub allow_bot: Vec<String>,

    /// Agent to drive (claude | cursor | opencode). Overrides `--inherit-koi`.
    #[arg(long)]
    pub agent: Option<String>,

    /// Model the agent should run (opaque id). Overrides `--inherit-koi`.
    #[arg(long)]
    pub model: Option<String>,

    /// Effort/reasoning level (opaque). Overrides `--inherit-koi`.
    #[arg(long)]
    pub effort: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clap_parses_inherit_koi_and_repeated_allow_bot() {
        let cli = Cli::try_parse_from([
            "komori",
            "--inherit-koi",
            "--allow-bot",
            "cursor[bot]",
            "--allow-bot",
            "copilot-pull-request-reviewer",
            "--agent",
            "cursor",
            "--model",
            "opus",
            "--effort",
            "high",
        ])
        .unwrap();
        assert!(cli.inherit_koi);
        assert_eq!(
            cli.allow_bot,
            ["cursor[bot]", "copilot-pull-request-reviewer"]
        );
        assert_eq!(cli.agent.as_deref(), Some("cursor"));
        assert_eq!(cli.model.as_deref(), Some("opus"));
        assert_eq!(cli.effort.as_deref(), Some("high"));
    }

    #[test]
    fn clap_defaults_omit_inherit_and_prefs() {
        let cli = Cli::try_parse_from(["komori"]).unwrap();
        assert!(!cli.inherit_koi);
        assert!(cli.allow_bot.is_empty());
        assert_eq!(cli.agent, None);
        assert_eq!(cli.model, None);
        assert_eq!(cli.effort, None);
    }
}

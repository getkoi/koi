//! Launch flags: PR, watch caps, inherit, bot allowlist, and agent prefs.

use clap::{Parser, ValueEnum};
use tori::PermissionMode;

#[derive(Parser, Debug, Clone, PartialEq)]
#[command(
    name = "komori",
    version,
    about = "Watch unresolved review threads and drive one turn each"
)]
pub struct Cli {
    /// Pull request number.
    #[arg(value_name = "PR")]
    pub positional_pr: Option<u32>,

    /// Alias for the positional PR number.
    #[arg(long = "pr", value_name = "PR")]
    pub pr: Option<u32>,

    /// Stream the supervisor as lines (same machine the cockpit will view).
    #[arg(long)]
    pub headless: bool,

    /// Approve before dispatch and before publish (push + reply as one stop).
    #[arg(long)]
    pub guarded: bool,

    /// Host check after a turn, before publish. Wrapped as `bash -lc`.
    #[arg(long)]
    pub check: Option<String>,

    /// Halt the Watch before a turn once spent cost reaches this USD amount.
    #[arg(long)]
    pub max_cost: Option<f64>,

    /// Park a thread once `attempt` reaches this count (no further turn).
    #[arg(long)]
    pub max_attempts: Option<u32>,

    /// Seconds to sleep after Quiet before the next poll. Default 60.
    #[arg(long)]
    pub poll: Option<u64>,

    /// Agent tool axis (tori `PermissionMode`). Default stays `approve-all`.
    #[arg(long, value_enum)]
    pub permission: Option<PermissionArg>,

    /// Copy `agent` / `model` / `effort` from `.koi/run/config.yml`.
    #[arg(long)]
    pub inherit_koi: bool,

    /// Dispatch this bot login. Repeatable. Exact match; `*` admits any bot.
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

    /// Cockpit palette: terminal (default) / yoru / yoi / asa / hiru. Launch-only.
    #[arg(long, value_enum)]
    pub theme: Option<ThemeArg>,
}

/// Clap names for the cockpit palette. Not a `komori.yml` key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum ThemeArg {
    Terminal,
    Yoru,
    Yoi,
    Asa,
    Hiru,
}

/// Clap names for [`PermissionMode`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum PermissionArg {
    /// Auto-approve everything.
    ApproveAll,
    /// Auto-approve reads; deny writes.
    ApproveReads,
    /// Deny everything (dry run).
    DenyAll,
}

impl From<PermissionArg> for PermissionMode {
    fn from(p: PermissionArg) -> Self {
        match p {
            PermissionArg::ApproveAll => PermissionMode::ApproveAll,
            PermissionArg::ApproveReads => PermissionMode::ApproveReads,
            PermissionArg::DenyAll => PermissionMode::DenyAll,
        }
    }
}

impl Cli {
    /// Positional PR, else `--pr`. One of them must be set.
    pub fn pr_number(&self) -> Option<u32> {
        match (self.positional_pr, self.pr) {
            (Some(n), None) | (None, Some(n)) => Some(n),
            (Some(a), Some(b)) if a == b => Some(a),
            _ => None,
        }
    }

    /// Both forms set to different values.
    pub fn pr_conflict(&self) -> Option<(u32, u32)> {
        match (self.positional_pr, self.pr) {
            (Some(a), Some(b)) if a != b => Some((a, b)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clap_parses_inherit_koi_and_repeated_allow_bot() {
        let cli = Cli::try_parse_from([
            "komori",
            "51",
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
        assert_eq!(cli.pr_number(), Some(51));
    }

    #[test]
    fn clap_defaults_omit_inherit_and_prefs() {
        let cli = Cli::try_parse_from(["komori"]).unwrap();
        assert!(!cli.inherit_koi);
        assert!(cli.allow_bot.is_empty());
        assert_eq!(cli.agent, None);
        assert_eq!(cli.model, None);
        assert_eq!(cli.effort, None);
        assert!(!cli.headless);
        assert!(!cli.guarded);
        assert_eq!(cli.check, None);
        assert_eq!(cli.max_cost, None);
        assert_eq!(cli.max_attempts, None);
        assert_eq!(cli.poll, None);
        assert_eq!(cli.permission, None);
        assert_eq!(cli.theme, None);
        assert_eq!(cli.pr_number(), None);
    }

    #[test]
    fn clap_parses_theme_yoru() {
        let cli = Cli::try_parse_from(["komori", "142", "--theme", "yoru"]).unwrap();
        assert_eq!(cli.pr_number(), Some(142));
        assert_eq!(cli.theme, Some(ThemeArg::Yoru));
    }

    #[test]
    fn clap_parses_headless_watch_flags() {
        let cli = Cli::try_parse_from([
            "komori",
            "142",
            "--headless",
            "--max-cost",
            "10",
            "--max-attempts",
            "2",
            "--poll",
            "60",
            "--check",
            "true",
        ])
        .unwrap();
        assert_eq!(cli.pr_number(), Some(142));
        assert!(cli.headless);
        assert_eq!(cli.max_cost, Some(10.0));
        assert_eq!(cli.max_attempts, Some(2));
        assert_eq!(cli.poll, Some(60));
        assert_eq!(cli.check.as_deref(), Some("true"));
    }

    #[test]
    fn clap_parses_pr_flag_alias() {
        let cli = Cli::try_parse_from(["komori", "--pr", "142"]).unwrap();
        assert_eq!(cli.pr_number(), Some(142));
        assert_eq!(cli.positional_pr, None);
        assert_eq!(cli.pr, Some(142));
    }

    #[test]
    fn clap_parses_guarded_and_headless() {
        let cli = Cli::try_parse_from(["komori", "142", "--guarded", "--headless"]).unwrap();
        assert_eq!(cli.pr_number(), Some(142));
        assert!(cli.guarded);
        assert!(cli.headless);
    }

    #[test]
    fn clap_parses_permission() {
        let cli = Cli::try_parse_from(["komori", "1", "--permission", "deny-all"]).unwrap();
        assert_eq!(cli.permission, Some(PermissionArg::DenyAll));
        let mode: PermissionMode = cli.permission.unwrap().into();
        assert!(matches!(mode, PermissionMode::DenyAll));
    }
}

//! How Tori learns what to start for an agent name: the caller resolves it (ADR-0073).
//!
//! Tori holds no launch recipes, no registry and no install knowledge, and it never downloads
//! anything. The caller (yokai, from the developer's PATH or a `koi agents install` record)
//! hands Tori a [`ResolveAgent`]; Tori asks it for an [`AgentLaunch`] each time it starts an
//! adapter, checks the launch's shape, and spawns it directly (argv, no shell). A name that
//! does not resolve comes back as a [`ToriError`] of kind [`TurnErrorKind::AgentNotFound`]
//! carrying the caller's message (which names the install command).

use crate::outcome::{ToriError, TurnErrorKind};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Most arguments a launch may carry, and their size.
pub const LAUNCH_MAX_ARGS: usize = 64;
pub const LAUNCH_MAX_ARG_BYTES: usize = 4096;
/// Most extra environment entries a launch may add (on top of the inherited environment).
pub const LAUNCH_MAX_ENV: usize = 64;

/// A resolved adapter launch: an absolute program, its arguments, and environment entries to
/// add for the child (the developer's environment is still inherited untouched).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentLaunch {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
}

impl AgentLaunch {
    /// Refuse a launch Tori would not spawn: a relative or missing program, a NUL anywhere,
    /// too many or too large arguments, or a malformed environment name.
    pub fn check(&self, agent: &str) -> Result<(), ToriError> {
        let bad = |why: String| ToriError {
            kind: TurnErrorKind::StartFailed,
            message: crate::sanitize::sanitize(&format!(
                "refusing to start the adapter for `{agent}`: {why}"
            )),
            stderr_tail: Vec::new(),
            auth_methods: Vec::new(),
        };
        let program = self.program.to_string_lossy();
        if !self.program.is_absolute() || program.contains('\0') {
            return Err(bad(format!("`{program}` is not an absolute path")));
        }
        if self.args.len() > LAUNCH_MAX_ARGS
            || self
                .args
                .iter()
                .any(|a| a.len() > LAUNCH_MAX_ARG_BYTES || a.contains('\0'))
        {
            return Err(bad(
                "its arguments are too many, too long or contain NUL".into()
            ));
        }
        if self.env.len() > LAUNCH_MAX_ENV
            || self.env.iter().any(|(k, v)| {
                k.is_empty()
                    || !k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                    || v.contains('\0')
            })
        {
            return Err(bad("its environment entries are malformed".into()));
        }
        if !self.program.is_file() {
            return Err(ToriError {
                kind: TurnErrorKind::AgentNotFound,
                message: crate::sanitize::sanitize(&format!(
                    "`{program}` (the adapter for `{agent}`) no longer exists; reinstall it"
                )),
                stderr_tail: Vec::new(),
                auth_methods: Vec::new(),
            });
        }
        Ok(())
    }
}

/// Turns an agent name into a launch. Implemented by the caller; Tori only asks.
pub trait ResolveAgent: Send + Sync {
    /// The launch for `agent`, or a [`ToriError`] (usually [`TurnErrorKind::AgentNotFound`]
    /// with the install command in its message). Must not download or install anything.
    fn resolve(&self, agent: &str) -> Result<AgentLaunch, ToriError>;
}

/// A resolver with fixed launches, keyed by agent name (tests, embedding).
#[derive(Debug, Clone, Default)]
pub struct FixedLaunches(pub BTreeMap<String, AgentLaunch>);

impl ResolveAgent for FixedLaunches {
    fn resolve(&self, agent: &str) -> Result<AgentLaunch, ToriError> {
        self.0.get(agent).cloned().ok_or_else(|| ToriError {
            kind: TurnErrorKind::AgentNotFound,
            message: crate::sanitize::sanitize(&format!("no launch is configured for `{agent}`")),
            stderr_tail: Vec::new(),
            auth_methods: Vec::new(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn launch(program: &str) -> AgentLaunch {
        AgentLaunch {
            program: PathBuf::from(program),
            args: Vec::new(),
            env: BTreeMap::new(),
        }
    }

    /// Security sensor (`crates/tori/SECURITY.md`, "Only the resolved launch"): Tori
    /// spawns only an absolute program with argv; a bare name, a shell line or a NUL
    /// is refused before anything starts.
    #[test]
    fn launches_must_be_absolute_programs_with_clean_argv() {
        for program in [
            "claude",
            "sh -c id",
            "./agent",
            "npx -y evil",
            "cursor-agent acp",
        ] {
            let err = launch(program).check("x").unwrap_err();
            assert_eq!(err.kind, TurnErrorKind::StartFailed, "{program}");
        }
        let mut l = launch("/bin/echo");
        l.args = vec!["a\0b".into()];
        assert!(l.check("x").is_err());
        let mut l = launch("/bin/echo");
        l.args = vec!["x".into(); LAUNCH_MAX_ARGS + 1];
        assert!(l.check("x").is_err());
        let mut l = launch("/bin/echo");
        l.env.insert("BAD NAME".into(), "v".into());
        assert!(l.check("x").is_err());
        assert!(launch("/bin/echo").check("x").is_ok());
    }

    #[test]
    fn a_missing_program_is_agent_not_found() {
        let err = launch("/nonexistent/koi-agent").check("demo").unwrap_err();
        assert_eq!(err.kind, TurnErrorKind::AgentNotFound);
        assert!(err.message.contains("reinstall"), "{}", err.message);
    }

    #[test]
    fn fixed_launches_report_unknown_names_as_not_found() {
        let r = FixedLaunches::default();
        assert_eq!(
            r.resolve("x").unwrap_err().kind,
            TurnErrorKind::AgentNotFound
        );
    }
}

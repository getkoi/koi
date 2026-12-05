//! How yokai tells Tori what to start for an agent name (ADR-0073).
//!
//! [`RegistryResolver`] implements [`tori::ResolveAgent`] with
//! [`koi_shared::acp_agents::resolve`]: the developer's own ACP binary on `PATH` wins, else the
//! version `koi agents install` recorded, else a typed "not installed" error
//! ([`tori::TurnErrorKind::AgentNotFound`]) whose message is the exact install command. It never
//! downloads, installs or upgrades anything: a run uses what is already on disk, so the same run
//! today and tomorrow starts the same agent version.
//!
//! While yokai runs an agent from a registry install it holds a shared lease on that version, so
//! `koi agents update` / `remove` in another terminal never deletes a version in use.

use koi_shared::acp_agents::{self, Lease, NotInstalled, Resolved, Source};
use std::collections::HashMap;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use tori::{AgentLaunch, ResolveAgent, ToriError, TurnErrorKind};

/// Resolves agent names from PATH and `koi agents install` records; holds leases on the
/// registry versions it hands out for as long as it lives.
#[derive(Default)]
pub struct RegistryResolver {
    /// `None` ⇒ read `PATH` / the agents folder from the environment at each resolve.
    path: Option<OsString>,
    agents_dir: Option<PathBuf>,
    fixed: bool,
    leases: Mutex<HashMap<PathBuf, Lease>>,
}

impl RegistryResolver {
    /// Resolve against this process's `PATH` and [`acp_agents::agents_dir`].
    pub fn from_env() -> Self {
        Self::default()
    }

    /// Resolve against an explicit `PATH` value and agents folder (tests).
    pub fn with(path: Option<OsString>, agents_dir: Option<PathBuf>) -> Self {
        Self {
            path,
            agents_dir,
            fixed: true,
            leases: Mutex::default(),
        }
    }

    /// The full resolution (source, version), for doctor and preflight.
    pub fn resolution(&self, agent: &str) -> Result<Resolved, NotInstalled> {
        if self.fixed {
            acp_agents::resolve(agent, self.path.as_deref(), self.agents_dir.as_deref())
        } else {
            acp_agents::resolve_here(agent)
        }
    }

    /// How many registry versions this resolver holds a lease on.
    pub fn leases_held(&self) -> usize {
        self.leases.lock().map_or(0, |l| l.len())
    }
}

/// The typed error Tori reports for a name that does not resolve.
pub fn not_installed_error(e: &NotInstalled) -> ToriError {
    ToriError {
        kind: TurnErrorKind::AgentNotFound,
        message: e.to_string(),
        stderr_tail: Vec::new(),
        auth_methods: Vec::new(),
    }
}

impl ResolveAgent for RegistryResolver {
    fn resolve(&self, agent: &str) -> Result<AgentLaunch, ToriError> {
        let r = self
            .resolution(agent)
            .map_err(|e| not_installed_error(&e))?;
        if let (Source::Registry(record), Some(dir)) = (&r.source, self.dir()) {
            let version_dir = record.version_dir(&dir);
            if let Ok(mut leases) = self.leases.lock() {
                if let std::collections::hash_map::Entry::Vacant(slot) = leases.entry(version_dir) {
                    // Without a lease (a file system with no locks) the agent still runs, and
                    // cleanup keeps the version because it cannot lock it either.
                    if let Ok(lease) = Lease::acquire(slot.key()) {
                        slot.insert(lease);
                    }
                }
            }
        }
        Ok(AgentLaunch {
            program: r.program,
            args: r.args,
            env: r.env,
        })
    }
}

impl RegistryResolver {
    fn dir(&self) -> Option<PathBuf> {
        if self.fixed {
            self.agents_dir.clone()
        } else {
            acp_agents::agents_dir()
        }
    }
}

/// The process-wide resolver every connector, listing, handshake and probe uses (one set of
/// leases per yokai process).
pub fn resolver() -> Arc<RegistryResolver> {
    static SHARED: OnceLock<Arc<RegistryResolver>> = OnceLock::new();
    SHARED
        .get_or_init(|| Arc::new(RegistryResolver::from_env()))
        .clone()
}

/// [`resolver`] as the trait object Tori takes.
pub fn shared() -> Arc<dyn ResolveAgent> {
    resolver()
}

/// Agent names to offer in pickers: verified aliases first, then installed unverified ones.
pub fn offered() -> Vec<String> {
    acp_agents::offered(acp_agents::agents_dir().as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use koi_shared::acp_agents::{DistKind, InstallRecord, RECORD_FILE, RECORD_FORMAT};
    use std::collections::BTreeMap;
    use std::fs;

    fn exe(path: &std::path::Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }

    fn install(agents: &std::path::Path, id: &str, version: &str) {
        let dir = agents.join(id).join(format!("v_{version}"));
        exe(&dir.join("agent"));
        let r = InstallRecord {
            format: RECORD_FORMAT,
            id: id.into(),
            name: id.into(),
            version: version.into(),
            kind: DistKind::Binary,
            platform: String::new(),
            dir: format!("v_{version}"),
            command: dir.join("agent"),
            args: vec!["acp".into()],
            env: BTreeMap::from([("MARK".to_string(), "1".to_string())]),
            checksum: None,
            source: "https://example.com/a.zip".into(),
            installed_at: 0,
        };
        fs::write(
            agents.join(id).join(RECORD_FILE),
            serde_json::to_vec(&r).unwrap(),
        )
        .unwrap();
    }

    #[test]
    fn a_registry_install_resolves_with_its_args_env_and_a_lease() {
        let tmp = tempfile::tempdir().unwrap();
        install(tmp.path(), "goose", "1.61.1");
        let r = RegistryResolver::with(None, Some(tmp.path().to_path_buf()));
        let launch = r.resolve("goose").unwrap();
        assert_eq!(launch.program, tmp.path().join("goose/v_1.61.1/agent"));
        assert_eq!(launch.args, vec!["acp"]);
        assert_eq!(launch.env["MARK"], "1");
        assert_eq!(r.leases_held(), 1);
        assert!(acp_agents::in_use(&tmp.path().join("goose/v_1.61.1")));
        drop(r);
        // A child another test forks at this moment holds a copy of the lease
        // descriptor until it execs, so the lock can outlive the drop briefly.
        let dir = tmp.path().join("goose/v_1.61.1");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while acp_agents::in_use(&dir) && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(!acp_agents::in_use(&dir));
    }

    #[test]
    fn a_path_binary_wins_and_takes_no_lease() {
        let tmp = tempfile::tempdir().unwrap();
        install(tmp.path(), "cursor", "2026.12.02");
        exe(&tmp.path().join("bin/cursor-agent"));
        let r = RegistryResolver::with(
            Some(tmp.path().join("bin").into_os_string()),
            Some(tmp.path().to_path_buf()),
        );
        let launch = r.resolve("cursor").unwrap();
        assert_eq!(launch.program, tmp.path().join("bin/cursor-agent"));
        assert_eq!(launch.args, vec!["acp"]);
        assert_eq!(r.leases_held(), 0);
    }

    /// Migration (ADR-0073): an agent that is neither on PATH nor installed is a typed
    /// AgentNotFound whose message is the one command to run — never a download.
    #[test]
    fn not_installed_is_agent_not_found_with_the_install_command() {
        let tmp = tempfile::tempdir().unwrap();
        let r = RegistryResolver::with(None, Some(tmp.path().to_path_buf()));
        let err = r.resolve("claude").unwrap_err();
        assert_eq!(err.kind, TurnErrorKind::AgentNotFound);
        assert!(
            err.message.contains("koi agents install claude"),
            "{}",
            err.message
        );
        let err = r.resolve("codex").unwrap_err();
        assert!(err.message.contains("koi agents install codex"));
        let err = r.resolve("not an agent").unwrap_err();
        assert_eq!(err.kind, TurnErrorKind::AgentNotFound);
        // Nothing was created in the agents folder.
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 0);
    }
}

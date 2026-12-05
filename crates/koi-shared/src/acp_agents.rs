//! Which ACP agent a name means, where it is installed, and how to launch it (ADR-0073).
//!
//! koi installs agents from the public ACP registry ([`crate::registry`]) with
//! `koi agents install`; yokai launches them through Tori. This module is the part both share,
//! and it never touches the network:
//!
//! - **Aliases.** The names projects already use (`claude`, `codex`, `cursor`, `opencode`) and
//!   `antigravity` map to registry ids; a raw registry id is accepted too. The aliased agents
//!   are the *verified* ones (koi tests them); any other registry id is *unverified*.
//! - **Install records.** `koi agents install` writes `<agents dir>/<id>/installed.json` after a
//!   verified install into `<agents dir>/<id>/v_<version>/`. A version directory without a
//!   record is not installed.
//! - **Resolution.** [`resolve`]: the developer's own binary on `PATH` wins; else the recorded
//!   install; else [`NotInstalled`], which names the exact install command. Never a download,
//!   never an unpinned `npx`.
//! - **Leases.** A process running an agent holds a shared lock on `v_<version>.lease`; cleanup
//!   only deletes a version it can lock exclusively.

use crate::registry::{self, Registry};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

/// Overrides where agents are installed (tests, throwaway installs).
pub const AGENTS_DIR_ENV: &str = "KOI_AGENTS_DIR";
/// The install record inside `<agents dir>/<id>/`.
pub const RECORD_FILE: &str = "installed.json";
/// Prefix of a version directory (`v_1.2.3`).
pub const VERSION_DIR_PREFIX: &str = "v_";
/// Suffix of a version's lease file (`v_1.2.3.lease`).
pub const LEASE_SUFFIX: &str = ".lease";
/// The cached registry inside koi's cache folder.
pub const REGISTRY_CACHE_FILE: &str = "acp-registry.json";
/// Record format written by this koi.
pub const RECORD_FORMAT: u32 = 1;
/// Largest install record read.
const MAX_RECORD_BYTES: u64 = 64 * 1024;

/// A name koi knows: the alias, its registry id, and the developer's own ACP binaries that win
/// over a registry install when they are on PATH.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Alias {
    pub alias: &'static str,
    pub registry_id: &'static str,
    pub display: &'static str,
    /// `(program, args)`: the first one found on PATH launches the agent.
    pub path_programs: &'static [(&'static str, &'static [&'static str])],
    /// The registry publishes no trustworthy checksum for this agent, so
    /// `koi agents install` refuses it: it runs from the developer's own CLI only.
    pub path_only: bool,
}

/// The verified agents, in the order koi offers them. Their PATH programs keep the launch that
/// existed before the registry: `claude-agent-acp` / `codex-acp` (the developer-installed ACP
/// adapters), `cursor-agent acp` and `opencode acp` (the developer's own CLIs and logins).
/// Antigravity has no developer CLI that serves ACP: it comes from the registry only.
pub const ALIASES: [Alias; 5] = [
    Alias {
        alias: "claude",
        registry_id: "claude-acp",
        display: "Claude Agent",
        path_programs: &[("claude-agent-acp", &[])],
        path_only: false,
    },
    Alias {
        alias: "cursor",
        registry_id: "cursor",
        display: "Cursor",
        path_programs: &[("cursor-agent", &["acp"])],
        path_only: true,
    },
    Alias {
        alias: "opencode",
        registry_id: "opencode",
        display: "OpenCode",
        path_programs: &[("opencode", &["acp"])],
        path_only: false,
    },
    Alias {
        alias: "codex",
        registry_id: "codex-acp",
        display: "Codex",
        path_programs: &[("codex-acp", &[])],
        path_only: false,
    },
    Alias {
        alias: "antigravity",
        registry_id: "antigravity-acp",
        display: "Google Antigravity",
        path_programs: &[],
        path_only: false,
    },
];

/// What a requested name means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Known {
    /// The name the user wrote (`claude`, `claude-acp`, `goose`).
    pub requested: String,
    /// The registry id (`claude-acp`, `goose`).
    pub id: String,
    /// The alias entry, for verified agents.
    pub alias: Option<&'static Alias>,
}

impl Known {
    /// Verified agents are the aliased ones: koi tests them.
    pub fn verified(&self) -> bool {
        self.alias.is_some()
    }
    /// The short name to show and to put in commands: the alias when there is one.
    pub fn short(&self) -> &str {
        self.alias.map_or(self.id.as_str(), |a| a.alias)
    }
}

/// Interpret a name: an alias, an aliased agent's registry id, or another registry id. Anything
/// else (spaces, shell characters, upper case, paths) is not a name.
pub fn lookup(name: &str) -> Option<Known> {
    if let Some(a) = ALIASES
        .iter()
        .find(|a| a.alias == name || a.registry_id == name)
    {
        return Some(Known {
            requested: name.to_string(),
            id: a.registry_id.to_string(),
            alias: Some(a),
        });
    }
    registry::valid_id(name).then(|| Known {
        requested: name.to_string(),
        id: name.to_string(),
        alias: None,
    })
}

/// The command that installs `name`.
pub fn install_command(name: &str) -> String {
    let short = lookup(name).map_or_else(|| name.to_string(), |k| k.short().to_string());
    format!("koi agents install {short}")
}

/// Where agents are installed: `$KOI_AGENTS_DIR`, else `$XDG_DATA_HOME/koi/agents`, else
/// `~/.local/share/koi/agents`. Not `~/.koi`: a home directory that is a git repository would
/// mix it with the repository's `.koi/` project home.
pub fn agents_dir() -> Option<PathBuf> {
    let var = |n: &str| std::env::var_os(n).filter(|v| !v.is_empty());
    if let Some(dir) = var(AGENTS_DIR_ENV) {
        return Some(PathBuf::from(dir));
    }
    if let Some(dir) = var("XDG_DATA_HOME") {
        return Some(PathBuf::from(dir).join("koi/agents"));
    }
    Some(PathBuf::from(var("HOME")?).join(".local/share/koi/agents"))
}

/// The cached registry file (`<koi cache>/acp-registry.json`).
pub fn registry_cache_path() -> Option<PathBuf> {
    crate::notify::cache_dir().map(|d| d.join(REGISTRY_CACHE_FILE))
}

/// The cached registry, if one was fetched before. Never touches the network.
pub fn cached_registry() -> Option<Registry> {
    let path = registry_cache_path()?;
    read_registry_file(&path)
}

/// Read and parse a registry file, bounded by [`registry::MAX_REGISTRY_BYTES`].
pub fn read_registry_file(path: &Path) -> Option<Registry> {
    let meta = fs::metadata(path).ok()?;
    if meta.len() > registry::MAX_REGISTRY_BYTES as u64 {
        return None;
    }
    registry::parse(&fs::read(path).ok()?).ok()
}

/// How an installed agent was distributed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DistKind {
    Binary,
    Npx,
    Uvx,
}

impl DistKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Binary => "binary",
            Self::Npx => "npx",
            Self::Uvx => "uvx",
        }
    }
}

/// The checksum an install was verified against, and where it came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Checksum {
    /// `sha256` (archives) or `sha512` (npm's integrity).
    pub algorithm: String,
    /// Lowercase hex (sha256) or the npm integrity string (`sha512-…`).
    pub value: String,
    /// `registry`, `github-release-digest`, `npm-registry`, `pypi` (uv-verified).
    pub source: String,
}

/// What `koi agents install` recorded. Written last, so a version directory without one is not
/// installed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallRecord {
    pub format: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    pub kind: DistKind,
    /// Registry platform key for binaries (`darwin-aarch64`); empty for packages.
    #[serde(default)]
    pub platform: String,
    /// The version directory's name (`v_1.2.3`), inside `<agents dir>/<id>/`.
    pub dir: String,
    /// Absolute path of the program to launch, inside the version directory.
    pub command: PathBuf,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    /// The verified checksum. `None` only for uvx installs, which uv verifies against PyPI.
    pub checksum: Option<Checksum>,
    /// Where it was downloaded from (archive URL or package spec).
    pub source: String,
    /// Seconds since the Unix epoch.
    pub installed_at: u64,
}

impl InstallRecord {
    /// The version directory this record points at.
    pub fn version_dir(&self, agents_dir: &Path) -> PathBuf {
        agents_dir.join(&self.id).join(&self.dir)
    }
}

/// The directory holding one agent's versions.
pub fn agent_dir(agents_dir: &Path, id: &str) -> PathBuf {
    agents_dir.join(id)
}

/// The version directory name for `version`.
pub fn version_dir_name(version: &str) -> String {
    format!("{VERSION_DIR_PREFIX}{version}")
}

/// Read `<agents dir>/<id>/installed.json` and check it still describes a usable install: same
/// id, a version directory of the right name, and a command that exists inside it (after
/// resolving symlinks). A record that fails these checks is reported as broken, not trusted.
pub fn read_record(agents_dir: &Path, id: &str) -> Result<Option<InstallRecord>, String> {
    if !registry::valid_id(id) {
        return Err(format!("{id:?} is not a registry id"));
    }
    let path = agent_dir(agents_dir, id).join(RECORD_FILE);
    let meta = match fs::metadata(&path) {
        Ok(m) => m,
        Err(_) => return Ok(None),
    };
    if meta.len() > MAX_RECORD_BYTES {
        return Err(format!("{} is too large", path.display()));
    }
    let record: InstallRecord = fs::read(&path)
        .map_err(|e| e.to_string())
        .and_then(|b| serde_json::from_slice(&b).map_err(|e| e.to_string()))
        .map_err(|e| format!("{} is unreadable ({e})", path.display()))?;
    check_record(agents_dir, id, &record)?;
    Ok(Some(record))
}

fn check_record(agents_dir: &Path, id: &str, r: &InstallRecord) -> Result<(), String> {
    if r.id != id || r.dir != version_dir_name(&r.version) || !registry::valid_version(&r.version) {
        return Err(format!(
            "the install record for {id} does not match its folder"
        ));
    }
    let dir = r
        .version_dir(agents_dir)
        .canonicalize()
        .map_err(|_| format!("{id} {}: its install folder is missing", r.version))?;
    let cmd = r
        .command
        .canonicalize()
        .map_err(|_| format!("{id} {}: {} is missing", r.version, r.command.display()))?;
    if !r.command.is_absolute() || !cmd.starts_with(&dir) || !cmd.is_file() {
        return Err(format!(
            "{id} {}: the recorded command is not a file inside its install folder",
            r.version
        ));
    }
    Ok(())
}

/// Every installed agent (valid records only), sorted by id.
pub fn installed(agents_dir: &Path) -> Vec<InstallRecord> {
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(agents_dir) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if registry::valid_id(&name) {
                if let Ok(Some(r)) = read_record(agents_dir, &name) {
                    out.push(r);
                }
            }
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

/// Where a resolved agent comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// The developer's own binary, found on PATH.
    Path,
    /// A `koi agents install` record.
    Registry(Box<InstallRecord>),
}

/// A launch command for an agent: absolute program, arguments, extra environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    pub known: Known,
    pub source: Source,
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
}

impl Resolved {
    /// `PATH`, or `registry <version>`.
    pub fn origin(&self) -> String {
        match &self.source {
            Source::Path => "PATH".into(),
            Source::Registry(r) => format!("registry install {}", r.version),
        }
    }
}

/// Why a name did not resolve. Its `Display` is the message to show, with the exact command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotInstalled {
    /// Not an alias and not a registry id.
    UnknownName(String),
    /// Nothing on PATH and no install record.
    Missing(Known),
    /// A record exists but no longer points at a usable install.
    Broken(Known, String),
    /// No agents folder (no `HOME`).
    NoAgentsDir(Known),
}

impl std::fmt::Display for NotInstalled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownName(n) => write!(
                f,
                "`{n}` is not an agent name: use claude, codex, cursor, opencode, antigravity, \
                 or an id from `koi agents list`"
            ),
            Self::Missing(k) => {
                let on_path = k
                    .alias
                    .map(|a| {
                        a.path_programs
                            .iter()
                            .map(|(p, _)| format!("`{p}`"))
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                let path = if on_path.is_empty() {
                    String::new()
                } else {
                    format!("no {} on PATH and ", on_path.join(" or "))
                };
                if let Some(a) = k.alias.filter(|a| a.path_only) {
                    return write!(
                        f,
                        "`{}` is not installed (no {} on PATH); install the {} CLI and log in. \
                         koi cannot install it: the registry publishes no checksum for it",
                        k.requested,
                        on_path.join(" or "),
                        a.display
                    );
                }
                write!(
                    f,
                    "`{}` is not installed ({path}no registry install); run `{}`",
                    k.requested,
                    install_command(&k.requested)
                )
            }
            Self::Broken(k, why) => write!(
                f,
                "`{}` has a broken install ({why}); run `{}` again",
                k.requested,
                install_command(&k.requested)
            ),
            Self::NoAgentsDir(k) => write!(
                f,
                "`{}` is not on PATH and HOME is not set, so koi has no agents folder",
                k.requested
            ),
        }
    }
}

impl std::error::Error for NotInstalled {}

/// Resolve `name` to a launch command, with no network and no install:
/// 1. the developer's own ACP binary on `path` (verified agents only), else
/// 2. the registry install recorded under `agents_dir`, else
/// 3. [`NotInstalled`], whose message names the install command.
pub fn resolve(
    name: &str,
    path: Option<&OsStr>,
    agents_dir: Option<&Path>,
) -> Result<Resolved, NotInstalled> {
    let known = lookup(name).ok_or_else(|| NotInstalled::UnknownName(name.to_string()))?;
    if let Some(alias) = known.alias {
        for (program, args) in alias.path_programs {
            if let Some(found) = crate::agents::which(program, path) {
                return Ok(Resolved {
                    known,
                    source: Source::Path,
                    program: found,
                    args: args.iter().map(|a| a.to_string()).collect(),
                    env: BTreeMap::new(),
                });
            }
        }
    }
    let Some(dir) = agents_dir else {
        return Err(NotInstalled::NoAgentsDir(known));
    };
    match read_record(dir, &known.id) {
        Ok(Some(r)) => Ok(Resolved {
            program: r.command.clone(),
            args: r.args.clone(),
            env: r.env.clone(),
            known,
            source: Source::Registry(Box::new(r)),
        }),
        Ok(None) => Err(NotInstalled::Missing(known)),
        Err(why) => Err(NotInstalled::Broken(known, why)),
    }
}

/// [`resolve`] against this process's `PATH` and [`agents_dir`].
pub fn resolve_here(name: &str) -> Result<Resolved, NotInstalled> {
    resolve(
        name,
        std::env::var_os("PATH").as_deref(),
        agents_dir().as_deref(),
    )
}

/// Agent names to offer in pickers: the verified aliases first (in [`ALIASES`] order), then the
/// unverified registry agents installed under `agents_dir`.
pub fn offered(agents_dir: Option<&Path>) -> Vec<String> {
    let mut out: Vec<String> = ALIASES.iter().map(|a| a.alias.to_string()).collect();
    if let Some(dir) = agents_dir {
        for r in installed(dir) {
            if lookup(&r.id).is_some_and(|k| !k.verified()) {
                out.push(r.id);
            }
        }
    }
    out
}

/// A newer version in `registry` than the one installed, if any.
pub fn update_available<'a>(registry: &'a Registry, record: &InstallRecord) -> Option<&'a str> {
    registry
        .get(&record.id)
        .map(|a| a.version.as_str())
        .filter(|v| registry::is_newer(v, &record.version))
}

/// The lease file of a version directory (`<id>/v_1.2.3.lease`).
pub fn lease_path(version_dir: &Path) -> PathBuf {
    let mut name = version_dir
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    name.push(LEASE_SUFFIX);
    version_dir.with_file_name(name)
}

/// A shared lock on a version's lease file, held while an agent may run from it. Cleanup never
/// removes a version whose lease it cannot lock exclusively. Dropping it releases the lock.
#[derive(Debug)]
pub struct Lease {
    _file: fs::File,
    pub path: PathBuf,
}

impl Lease {
    /// Take a shared lease on `version_dir`. Fails when the file cannot be created or the file
    /// system does not support locks; the agent still runs then, and cleanup keeps the version
    /// because it cannot lock it either.
    pub fn acquire(version_dir: &Path) -> std::io::Result<Self> {
        let path = lease_path(version_dir);
        let file = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)?;
        file.lock_shared()?;
        Ok(Self { _file: file, path })
    }
}

/// Whether some process holds a lease on `version_dir` (a failed lock counts as "in use").
pub fn in_use(version_dir: &Path) -> bool {
    let path = lease_path(version_dir);
    let Ok(file) = fs::OpenOptions::new().write(true).open(&path) else {
        return false;
    };
    match file.try_lock() {
        Ok(()) => {
            let _ = file.unlock();
            false
        }
        Err(_) => true,
    }
}

/// A date for an install timestamp (`2026-12-04`), UTC.
pub fn date(unix_secs: u64) -> String {
    let days = (unix_secs / 86_400) as i64;
    // Civil-from-days (Howard Hinnant), proleptic Gregorian.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    fn exe(path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }

    pub(crate) fn record(agents: &Path, id: &str, version: &str, program: &str) -> InstallRecord {
        let dir = agents.join(id).join(version_dir_name(version));
        let command = dir.join(program);
        exe(&command);
        let r = InstallRecord {
            format: RECORD_FORMAT,
            id: id.into(),
            name: id.into(),
            version: version.into(),
            kind: DistKind::Binary,
            platform: "darwin-aarch64".into(),
            dir: version_dir_name(version),
            command,
            args: vec!["acp".into()],
            env: BTreeMap::new(),
            checksum: Some(Checksum {
                algorithm: "sha256".into(),
                value: "a".repeat(64),
                source: "registry".into(),
            }),
            source: "https://example.com/a.zip".into(),
            installed_at: 0,
        };
        fs::write(
            agents.join(id).join(RECORD_FILE),
            serde_json::to_vec(&r).unwrap(),
        )
        .unwrap();
        r
    }

    #[test]
    fn aliases_and_registry_ids_resolve_and_nothing_else_does() {
        assert_eq!(lookup("claude").unwrap().id, "claude-acp");
        assert_eq!(lookup("claude-acp").unwrap().short(), "claude");
        assert_eq!(lookup("codex").unwrap().id, "codex-acp");
        assert_eq!(lookup("antigravity").unwrap().id, "antigravity-acp");
        assert!(lookup("cursor").unwrap().verified());
        let goose = lookup("goose").unwrap();
        assert!(!goose.verified());
        assert_eq!(goose.short(), "goose");
        // Security sensor (`crates/tori/SECURITY.md`, "Only the resolved launch"): a
        // name is looked up, never spliced into a command.
        for bad in [
            "",
            "claude ",
            "Claude",
            "claude; touch /tmp/koi-pwned",
            "claude && id",
            "$(id)",
            "`id`",
            "cursor-agent acp",
            "opencode acp --port 1",
            "npx -y evil-package",
            "../bin/sh",
            "/bin/sh",
        ] {
            assert!(lookup(bad).is_none(), "{bad:?} must not be an agent name");
            assert!(matches!(
                resolve(bad, None, None),
                Err(NotInstalled::UnknownName(_))
            ));
        }
    }

    #[test]
    fn a_path_binary_wins_over_a_registry_install() {
        let tmp = tempfile::tempdir().unwrap();
        let bin = tmp.path().join("bin");
        let agents = tmp.path().join("agents");
        record(&agents, "opencode", "2.4.4", "opencode");
        let path = OsString::from(bin.as_os_str());

        let r = resolve("opencode", Some(&path), Some(&agents)).unwrap();
        assert!(matches!(r.source, Source::Registry(_)));

        exe(&bin.join("opencode"));
        let r = resolve("opencode", Some(&path), Some(&agents)).unwrap();
        assert_eq!(r.source, Source::Path);
        assert_eq!(r.program, bin.join("opencode"));
        assert_eq!(r.args, vec!["acp"]);

        // claude's PATH program is the developer-installed adapter, as before the registry.
        exe(&bin.join("claude-agent-acp"));
        let r = resolve("claude", Some(&path), Some(&agents)).unwrap();
        assert_eq!(r.program, bin.join("claude-agent-acp"));
        assert!(r.args.is_empty());
        // The developer's `claude` CLI is not an ACP server: it never counts.
        let only_cli = tmp.path().join("cli");
        exe(&only_cli.join("claude"));
        let err = resolve(
            "claude",
            Some(&OsString::from(only_cli.as_os_str())),
            Some(&agents),
        )
        .unwrap_err();
        assert!(matches!(err, NotInstalled::Missing(_)));
    }

    #[test]
    fn not_installed_names_the_install_command() {
        let tmp = tempfile::tempdir().unwrap();
        let err = resolve("claude", None, Some(tmp.path())).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("koi agents install claude"), "{msg}");
        assert!(msg.contains("claude-agent-acp"), "{msg}");
        let err = resolve("claude-acp", None, Some(tmp.path())).unwrap_err();
        assert!(err.to_string().contains("koi agents install claude"));
        let err = resolve("goose", None, Some(tmp.path())).unwrap_err();
        assert!(err.to_string().contains("koi agents install goose"));
        let err = resolve("antigravity", None, Some(tmp.path())).unwrap_err();
        assert!(err.to_string().contains("koi agents install antigravity"));
        // Cursor has no checksum in the registry: the hint is its own CLI, not a
        // command that would refuse.
        let msg = resolve("cursor", None, Some(tmp.path()))
            .unwrap_err()
            .to_string();
        assert!(msg.contains("cursor-agent"), "{msg}");
        assert!(!msg.contains("koi agents install"), "{msg}");
    }

    #[test]
    fn a_record_pointing_outside_its_folder_is_broken_not_trusted() {
        let tmp = tempfile::tempdir().unwrap();
        let agents = tmp.path().join("agents");
        let mut r = record(&agents, "goose", "1.0.0", "goose");
        let outside = tmp.path().join("evil");
        exe(&outside);
        r.command = outside;
        fs::write(
            agents.join("goose").join(RECORD_FILE),
            serde_json::to_vec(&r).unwrap(),
        )
        .unwrap();
        let err = resolve("goose", None, Some(&agents)).unwrap_err();
        assert!(matches!(err, NotInstalled::Broken(..)), "{err}");
        assert!(installed(&agents).is_empty());

        // A version folder without a record is not installed.
        let tmp2 = tempfile::tempdir().unwrap();
        exe(&tmp2.path().join("goose/v_1.0.0/goose"));
        assert!(matches!(
            resolve("goose", None, Some(tmp2.path())),
            Err(NotInstalled::Missing(_))
        ));
    }

    #[test]
    fn offered_lists_verified_first_then_installed_unverified() {
        let tmp = tempfile::tempdir().unwrap();
        record(tmp.path(), "goose", "1.0.0", "goose");
        record(tmp.path(), "opencode", "2.4.4", "opencode");
        assert_eq!(
            offered(Some(tmp.path())),
            vec![
                "claude",
                "cursor",
                "opencode",
                "codex",
                "antigravity",
                "goose"
            ]
        );
    }

    #[test]
    fn a_held_lease_marks_the_version_in_use() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("goose/v_1.0.0");
        fs::create_dir_all(&dir).unwrap();
        assert!(!in_use(&dir));
        let lease = Lease::acquire(&dir).unwrap();
        assert!(in_use(&dir));
        drop(lease);
        // A child forked by another test holds a copy of the descriptor until
        // it execs, so the lock can outlive the drop for a moment.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while in_use(&dir) && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(!in_use(&dir));
    }

    #[test]
    fn update_available_compares_with_the_cached_registry() {
        let tmp = tempfile::tempdir().unwrap();
        let reg = registry::parse(include_bytes!("../tests/fixtures/registry.json")).unwrap();
        let old = record(tmp.path(), "opencode", "2.4.3", "opencode");
        assert_eq!(update_available(&reg, &old), Some("2.4.4"));
        let current = record(tmp.path(), "opencode", "2.4.4", "opencode");
        assert_eq!(update_available(&reg, &current), None);
    }

    #[test]
    fn dates_render_in_utc() {
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(date(1_796_256_000), "2026-12-03");
    }
}

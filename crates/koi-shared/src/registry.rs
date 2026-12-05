//! The public ACP agent registry (<https://cdn.agentclientprotocol.com/registry/v1/latest/registry.json>):
//! parsing and defensive validation, no network.
//!
//! The registry is remote input. Everything here is bounded and checked before anything else
//! looks at it: sizes and counts are capped, ids, versions, URLs, commands, arguments, package
//! specs and environment names must have the shapes the registry's own schema
//! (`agent.schema.json`) allows, and anything else is skipped with a reason instead of trusted.
//! Fetching (koi), installing (koi) and launching (yokai → Tori) all start from a [`Registry`]
//! built here. Field names follow the registry's `FORMAT.md`: `distribution.binary` keyed by
//! platform (`darwin-aarch64`, …) with `archive`, optional `sha256`, `cmd`, `args`, `env`; and
//! `distribution.npx` / `distribution.uvx` with `package`, `args`, `env`.

use serde::Deserialize;
use std::collections::BTreeMap;

/// Where the registry lives (the same file Zed reads).
pub const REGISTRY_URL: &str =
    "https://cdn.agentclientprotocol.com/registry/v1/latest/registry.json";

/// Largest registry document accepted (the real one is ~75 KiB).
pub const MAX_REGISTRY_BYTES: usize = 4 * 1024 * 1024;
/// Most agents read from one document; the rest are ignored.
pub const MAX_AGENTS: usize = 1024;
/// Longest id, version, name and description kept.
pub const MAX_ID_LEN: usize = 64;
pub const MAX_VERSION_LEN: usize = 64;
pub const MAX_NAME_LEN: usize = 128;
pub const MAX_DESCRIPTION_LEN: usize = 512;
/// Longest URL accepted.
pub const MAX_URL_LEN: usize = 2048;
/// Most arguments and environment entries per distribution, and their sizes.
pub const MAX_ARGS: usize = 32;
pub const MAX_ARG_LEN: usize = 1024;
pub const MAX_ENV: usize = 32;
pub const MAX_ENV_VALUE_LEN: usize = 4096;
/// Longest declared command path.
pub const MAX_CMD_LEN: usize = 256;

/// The platform keys the registry schema allows.
pub const PLATFORMS: [&str; 8] = [
    "darwin-aarch64",
    "darwin-x86_64",
    "linux-aarch64",
    "linux-aarch64-musl",
    "linux-x86_64",
    "linux-x86_64-musl",
    "windows-aarch64",
    "windows-x86_64",
];

/// A parsed, validated registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registry {
    /// The document's own format version (`1.0.0` today).
    pub version: String,
    pub agents: Vec<RegistryAgent>,
    /// Entries that were dropped, with why (`id` or position, reason).
    pub skipped: Vec<(String, String)>,
}

impl Registry {
    /// The agent with this registry id.
    pub fn get(&self, id: &str) -> Option<&RegistryAgent> {
        self.agents.iter().find(|a| a.id == id)
    }
}

/// One agent entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryAgent {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub repository: Option<String>,
    pub website: Option<String>,
    pub license: Option<String>,
    pub distribution: Distribution,
}

/// How an agent is distributed. At least one of the three is present.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Distribution {
    /// Per-platform archives, keyed by [`PLATFORMS`] entries.
    pub binary: BTreeMap<String, BinaryTarget>,
    pub npx: Option<PackageDist>,
    pub uvx: Option<PackageDist>,
    /// Targets or packages dropped by validation, with why.
    pub dropped: Vec<String>,
}

/// One platform's archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinaryTarget {
    /// HTTPS URL of the archive (`.zip`, `.tar.gz`, `.tgz`, `.tar.bz2`, `.tbz2`, or a raw binary).
    pub archive: String,
    /// Lowercase hex SHA-256 of the archive, when the registry publishes one.
    pub sha256: Option<String>,
    /// The command inside the extracted archive (`./bin/agent`): relative, no `..`.
    pub cmd: String,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
}

/// An npm (`npx`) or PyPI (`uvx`) package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageDist {
    /// The package name, without a version (`@scope/name` or `name`).
    pub name: String,
    /// The exact version to install: the one in the spec, else the agent's version.
    pub version: String,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct RawRegistry {
    version: String,
    agents: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
struct RawAgent {
    id: String,
    name: String,
    version: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    repository: Option<String>,
    #[serde(default)]
    website: Option<String>,
    #[serde(default)]
    license: Option<String>,
    distribution: RawDistribution,
}

#[derive(Deserialize)]
struct RawDistribution {
    #[serde(default)]
    binary: Option<BTreeMap<String, serde_json::Value>>,
    #[serde(default)]
    npx: Option<serde_json::Value>,
    #[serde(default)]
    uvx: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct RawTarget {
    archive: String,
    #[serde(default)]
    sha256: Option<String>,
    cmd: String,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    env: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct RawPackage {
    package: String,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    env: BTreeMap<String, String>,
}

/// Parse and validate a registry document. Fails only when the document itself is unusable
/// (too big, not JSON, wrong top-level shape); bad entries are skipped with a reason.
pub fn parse(bytes: &[u8]) -> Result<Registry, String> {
    if bytes.len() > MAX_REGISTRY_BYTES {
        return Err(format!(
            "the registry is {} bytes, over the {MAX_REGISTRY_BYTES}-byte limit",
            bytes.len()
        ));
    }
    let raw: RawRegistry = serde_json::from_slice(bytes)
        .map_err(|e| format!("the registry is not a valid registry document: {e}"))?;
    if raw.version.len() > MAX_VERSION_LEN || has_control(&raw.version) {
        return Err("the registry's format version is malformed".into());
    }
    let mut agents: Vec<RegistryAgent> = Vec::new();
    let mut skipped = Vec::new();
    for (i, value) in raw.agents.into_iter().enumerate() {
        if i >= MAX_AGENTS {
            skipped.push((format!("#{i}"), format!("more than {MAX_AGENTS} agents")));
            continue;
        }
        let label = value
            .get("id")
            .and_then(|v| v.as_str())
            .filter(|id| valid_id(id))
            .map_or_else(|| format!("#{i}"), str::to_string);
        match serde_json::from_value::<RawAgent>(value)
            .map_err(|e| e.to_string())
            .and_then(validate_agent)
        {
            Ok(agent) if agents.iter().any(|a| a.id == agent.id) => {
                skipped.push((label, "duplicate id".into()));
            }
            Ok(agent) => agents.push(agent),
            Err(reason) => skipped.push((label, reason)),
        }
    }
    Ok(Registry {
        version: raw.version,
        agents,
        skipped,
    })
}

/// A registry id: lowercase letters, digits and hyphens, starting with a letter (the schema's
/// pattern), at most [`MAX_ID_LEN`] bytes.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_LEN
        && id.as_bytes()[0].is_ascii_lowercase()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// A version: dot-separated numeric core (`1.2.3`, `2026.12.02`) with an optional
/// `-prerelease` of letters, digits, dots and hyphens. No build metadata, no ranges.
pub fn valid_version(v: &str) -> bool {
    if v.is_empty() || v.len() > MAX_VERSION_LEN {
        return false;
    }
    let (core, pre) = match v.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (v, None),
    };
    let parts: Vec<&str> = core.split('.').collect();
    (2..=4).contains(&parts.len())
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.len() <= 12 && p.bytes().all(|b| b.is_ascii_digit()))
        && pre.is_none_or(|p| {
            !p.is_empty()
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        })
}

/// Whether `candidate` is newer than `installed`, comparing the numeric core part by part, then
/// a release over a prerelease. Unparseable versions compare as "newer" only when they differ.
pub fn is_newer(candidate: &str, installed: &str) -> bool {
    fn key(v: &str) -> Option<(Vec<u64>, Option<&str>)> {
        let (core, pre) = match v.split_once('-') {
            Some((c, p)) => (c, Some(p)),
            None => (v, None),
        };
        let nums = core
            .split('.')
            .map(|p| p.parse::<u64>().ok())
            .collect::<Option<Vec<_>>>()?;
        Some((nums, pre))
    }
    match (key(candidate), key(installed)) {
        (Some((a, ap)), Some((b, bp))) => {
            let len = a.len().max(b.len());
            for i in 0..len {
                let (x, y) = (
                    a.get(i).copied().unwrap_or(0),
                    b.get(i).copied().unwrap_or(0),
                );
                if x != y {
                    return x > y;
                }
            }
            match (ap, bp) {
                (None, Some(_)) => true,
                (Some(x), Some(y)) => x > y,
                _ => false,
            }
        }
        _ => candidate != installed,
    }
}

fn has_control(s: &str) -> bool {
    s.chars().any(char::is_control)
}

/// One line of display text: controls dropped, cut to `max` bytes on a char boundary.
fn display_text(s: &str, max: usize) -> String {
    let mut out: String = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    if out.len() > max {
        let mut end = max;
        while !out.is_char_boundary(end) {
            end -= 1;
        }
        out.truncate(end);
        out.push('…');
    }
    out.trim().to_string()
}

/// An `https://` URL with no whitespace or control characters, at most [`MAX_URL_LEN`].
pub fn valid_https_url(url: &str) -> bool {
    url.len() <= MAX_URL_LEN
        && url
            .strip_prefix("https://")
            .is_some_and(|rest| !rest.is_empty() && !rest.starts_with('/'))
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

fn optional_url(url: Option<String>) -> Option<String> {
    url.filter(|u| valid_https_url(u))
}

fn validate_agent(raw: RawAgent) -> Result<RegistryAgent, String> {
    if !valid_id(&raw.id) {
        return Err("malformed id".into());
    }
    if !valid_version(&raw.version) {
        return Err(format!(
            "malformed version {:?}",
            display_text(&raw.version, 32)
        ));
    }
    let name = display_text(&raw.name, MAX_NAME_LEN);
    if name.is_empty() {
        return Err("empty name".into());
    }
    let mut dist = Distribution::default();
    for (platform, value) in raw.distribution.binary.unwrap_or_default() {
        if !PLATFORMS.contains(&platform.as_str()) {
            dist.dropped.push(format!(
                "binary target {:?}: unknown platform",
                display_text(&platform, 32)
            ));
            continue;
        }
        match serde_json::from_value::<RawTarget>(value)
            .map_err(|e| e.to_string())
            .and_then(validate_target)
        {
            Ok(target) => {
                dist.binary.insert(platform, target);
            }
            Err(reason) => dist
                .dropped
                .push(format!("binary target {platform}: {reason}")),
        }
    }
    for (kind, value) in [("npx", raw.distribution.npx), ("uvx", raw.distribution.uvx)] {
        let Some(value) = value else { continue };
        match serde_json::from_value::<RawPackage>(value)
            .map_err(|e| e.to_string())
            .and_then(|p| validate_package(kind, p, &raw.version))
        {
            Ok(p) if kind == "npx" => dist.npx = Some(p),
            Ok(p) => dist.uvx = Some(p),
            Err(reason) => dist.dropped.push(format!("{kind}: {reason}")),
        }
    }
    if dist.binary.is_empty() && dist.npx.is_none() && dist.uvx.is_none() {
        return Err(if dist.dropped.is_empty() {
            "no distribution".into()
        } else {
            format!("no usable distribution ({})", dist.dropped.join("; "))
        });
    }
    Ok(RegistryAgent {
        id: raw.id,
        name,
        version: raw.version,
        description: display_text(
            raw.description.as_deref().unwrap_or(""),
            MAX_DESCRIPTION_LEN,
        ),
        repository: optional_url(raw.repository),
        website: optional_url(raw.website),
        license: raw.license.map(|l| display_text(&l, 64)),
        distribution: dist,
    })
}

fn validate_target(raw: RawTarget) -> Result<BinaryTarget, String> {
    if !valid_https_url(&raw.archive) {
        return Err("archive is not an https URL".into());
    }
    let sha256 = match raw.sha256 {
        Some(h) if h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()) => {
            Some(h.to_ascii_lowercase())
        }
        Some(_) => return Err("sha256 is not 64 hex characters".into()),
        None => None,
    };
    validate_cmd(&raw.cmd)?;
    validate_args(&raw.args)?;
    validate_env(&raw.env)?;
    Ok(BinaryTarget {
        archive: raw.archive,
        sha256,
        cmd: raw.cmd,
        args: raw.args,
        env: raw.env,
    })
}

/// The declared command must be a relative path inside the archive: no absolute path, no
/// drive, no `..`, no NUL, at most [`MAX_CMD_LEN`]. `./` (or `.\`) prefixes are allowed.
pub fn validate_cmd(cmd: &str) -> Result<(), String> {
    if cmd.is_empty() || cmd.len() > MAX_CMD_LEN || has_control(cmd) {
        return Err("cmd is empty, too long or has control characters".into());
    }
    if cmd.starts_with('/') || cmd.starts_with('\\') || cmd.contains(':') {
        return Err(format!("cmd {cmd:?} is not a relative path"));
    }
    let parts = cmd_components(cmd);
    if parts.is_empty() || parts.contains(&"..") {
        return Err(format!("cmd {cmd:?} leaves the archive"));
    }
    Ok(())
}

/// The path components of a declared command (`./a\b` → `["a", "b"]`), without `.`.
pub fn cmd_components(cmd: &str) -> Vec<&str> {
    cmd.split(['/', '\\'])
        .filter(|p| !p.is_empty() && *p != ".")
        .collect()
}

fn validate_args(args: &[String]) -> Result<(), String> {
    if args.len() > MAX_ARGS {
        return Err(format!("more than {MAX_ARGS} args"));
    }
    if args
        .iter()
        .any(|a| a.len() > MAX_ARG_LEN || a.contains('\0'))
    {
        return Err("an arg is too long or has a NUL".into());
    }
    Ok(())
}

/// Environment names an agent entry may never set: they would change what runs or how it
/// loads (the loader, the search path, the interpreter's startup code), not configure it.
pub fn forbidden_env(name: &str) -> bool {
    const EXACT: [&str; 11] = [
        "PATH",
        "HOME",
        "SHELL",
        "NODE_OPTIONS",
        "NODE_PATH",
        "PYTHONPATH",
        "PYTHONSTARTUP",
        "PYTHONHOME",
        "RUBYOPT",
        "PERL5OPT",
        "BASH_ENV",
    ];
    let upper = name.to_ascii_uppercase();
    EXACT.contains(&upper.as_str())
        || upper.starts_with("LD_")
        || upper.starts_with("DYLD_")
        || upper == "ENV"
}

fn validate_env(env: &BTreeMap<String, String>) -> Result<(), String> {
    if env.len() > MAX_ENV {
        return Err(format!("more than {MAX_ENV} env entries"));
    }
    for (k, v) in env {
        let shaped = !k.is_empty()
            && k.len() <= 128
            && (k.as_bytes()[0].is_ascii_alphabetic() || k.as_bytes()[0] == b'_')
            && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
        if !shaped {
            return Err(format!("env name {:?} is malformed", display_text(k, 32)));
        }
        if forbidden_env(k) {
            return Err(format!("env sets {k}, which an agent entry may not change"));
        }
        if v.len() > MAX_ENV_VALUE_LEN || v.contains('\0') {
            return Err(format!("env {k} value is too long or has a NUL"));
        }
    }
    Ok(())
}

/// Split and check a package spec. npm: `name@version` or `@scope/name@version`; PyPI:
/// `name==version` or `name@version`. The name may not start with `-` (it would read as an
/// option), may not be a path, URL or git spec, and the version must be exact
/// ([`valid_version`]): no ranges, tags or `latest`. A spec without a version takes the agent's.
fn validate_package(
    kind: &str,
    raw: RawPackage,
    agent_version: &str,
) -> Result<PackageDist, String> {
    let spec = raw.package.trim();
    if spec.is_empty() || spec.len() > 256 || has_control(spec) {
        return Err("package spec is empty, too long or has control characters".into());
    }
    let (name, version) = if kind == "uvx" {
        match spec.split_once("==").or_else(|| spec.split_once('@')) {
            Some((n, v)) => (n, v),
            None => (spec, agent_version),
        }
    } else {
        let at = if let Some(rest) = spec.strip_prefix('@') {
            rest.find('@').map(|i| i + 1)
        } else {
            spec.find('@')
        };
        match at {
            Some(i) => (&spec[..i], &spec[i + 1..]),
            None => (spec, agent_version),
        }
    };
    let name_ok = if kind == "uvx" {
        !name.is_empty()
            && name.len() <= 128
            && name.as_bytes()[0].is_ascii_alphanumeric()
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    } else {
        let (scope, base) = match name.strip_prefix('@') {
            Some(rest) => match rest.split_once('/') {
                Some((s, b)) => (Some(s), b),
                None => return Err(format!("package {name:?} is not an npm name")),
            },
            None => (None, name),
        };
        let part = |p: &str| {
            !p.is_empty()
                && p.len() <= 214
                && (p.as_bytes()[0].is_ascii_lowercase() || p.as_bytes()[0].is_ascii_digit())
                && p.bytes().all(|b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')
                })
        };
        scope.is_none_or(part) && part(base)
    };
    if !name_ok {
        return Err(format!(
            "package {name:?} is not a plain {kind} package name"
        ));
    }
    if !valid_version(version) {
        return Err(format!(
            "package {name:?} has no exact version ({:?}); refusing a floating install",
            display_text(version, 32)
        ));
    }
    validate_args(&raw.args)?;
    validate_env(&raw.env)?;
    Ok(PackageDist {
        name: name.to_string(),
        version: version.to_string(),
        args: raw.args,
        env: raw.env,
    })
}

/// The registry platform keys for the machine koi runs on, best match first; empty when the
/// platform has no registry key. On Linux a musl host gets only the `-musl` key (the registry's
/// rule: never fall back to a glibc build there).
pub fn current_platforms() -> Vec<&'static str> {
    let arch = match std::env::consts::ARCH {
        "aarch64" => "aarch64",
        "x86_64" => "x86_64",
        _ => return Vec::new(),
    };
    match (std::env::consts::OS, arch) {
        ("macos", "aarch64") => vec!["darwin-aarch64"],
        ("macos", _) => vec!["darwin-x86_64"],
        ("linux", a) => {
            let musl = std::fs::read_dir("/lib")
                .map(|d| {
                    d.flatten()
                        .any(|e| e.file_name().to_string_lossy().starts_with("ld-musl-"))
                })
                .unwrap_or(false);
            match (a, musl) {
                ("aarch64", true) => vec!["linux-aarch64-musl"],
                ("aarch64", false) => vec!["linux-aarch64"],
                (_, true) => vec!["linux-x86_64-musl"],
                (_, false) => vec!["linux-x86_64"],
            }
        }
        ("windows", "aarch64") => vec!["windows-aarch64"],
        ("windows", _) => vec!["windows-x86_64"],
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../tests/fixtures/registry.json");

    #[test]
    fn the_saved_registry_parses_with_the_verified_agents() {
        let reg = parse(FIXTURE.as_bytes()).unwrap();
        assert_eq!(reg.version, "1.0.0");
        assert!(reg.skipped.is_empty(), "{:?}", reg.skipped);

        let claude = reg.get("claude-acp").unwrap();
        assert_eq!(claude.version, "0.114.0");
        let mac = &claude.distribution.binary["darwin-aarch64"];
        assert!(mac
            .archive
            .starts_with("https://github.com/agentclientprotocol/"));
        assert_eq!(mac.cmd, "./claude-agent-acp");
        assert_eq!(mac.sha256.as_deref().map(str::len), Some(64));
        let npx = claude.distribution.npx.as_ref().unwrap();
        assert_eq!(
            (npx.name.as_str(), npx.version.as_str()),
            ("@agentclientprotocol/claude-agent-acp", "0.114.0")
        );

        let codex = reg.get("codex-acp").unwrap();
        assert!(codex.distribution.binary.is_empty());
        assert_eq!(
            codex.distribution.npx.as_ref().unwrap().name,
            "@agentclientprotocol/codex-acp"
        );

        // Cursor publishes no checksum for its archives.
        let cursor = reg.get("cursor").unwrap();
        assert_eq!(cursor.version, "2026.12.02");
        let t = &cursor.distribution.binary["darwin-aarch64"];
        assert!(t.sha256.is_none());
        assert_eq!(t.args, vec!["acp"]);
        assert_eq!(cmd_components(&t.cmd), vec!["dist-package", "cursor-agent"]);

        let opencode = reg.get("opencode").unwrap();
        assert_eq!(
            opencode.distribution.binary["linux-x86_64"].args,
            vec!["acp"]
        );

        let agy = reg.get("antigravity-acp").unwrap();
        assert_eq!(agy.name, "Google Antigravity");
        assert_eq!(
            agy.distribution.binary["linux-x86_64"].args,
            vec!["--uid=".to_string()]
        );

        let fast = reg.get("fast-agent").unwrap();
        let uvx = fast.distribution.uvx.as_ref().unwrap();
        assert_eq!(
            (uvx.name.as_str(), uvx.version.as_str()),
            ("fast-agent-acp", "0.10.66")
        );

        let muse = reg.get("muse-code").unwrap();
        assert_eq!(
            muse.distribution.binary["darwin-aarch64"].env["MUSE_EXPERIMENTAL_ACP"],
            "on"
        );
    }

    fn doc(agent: serde_json::Value) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({"version": "1.0.0", "agents": [agent]})).unwrap()
    }

    fn agent_with(dist: serde_json::Value) -> serde_json::Value {
        serde_json::json!({
            "id": "demo", "name": "Demo", "version": "1.2.3",
            "description": "d", "distribution": dist
        })
    }

    fn target(over: serde_json::Value) -> serde_json::Value {
        let mut t = serde_json::json!({
            "archive": "https://example.com/demo.tar.gz", "cmd": "./demo",
            "sha256": "a".repeat(64)
        });
        for (k, v) in over.as_object().unwrap() {
            t[k] = v.clone();
        }
        t
    }

    #[test]
    fn hostile_entries_are_skipped_or_their_targets_dropped() {
        let bad_targets = [
            serde_json::json!({"archive": "http://example.com/demo.tar.gz"}),
            serde_json::json!({"archive": "file:///etc/passwd"}),
            serde_json::json!({"cmd": "/bin/sh"}),
            serde_json::json!({"cmd": "../../bin/sh"}),
            serde_json::json!({"cmd": "./a/../../x"}),
            serde_json::json!({"cmd": "C:\\evil.exe"}),
            serde_json::json!({"sha256": "nothex"}),
            serde_json::json!({"env": {"LD_PRELOAD": "/tmp/x.so"}}),
            serde_json::json!({"env": {"DYLD_INSERT_LIBRARIES": "/tmp/x"}}),
            serde_json::json!({"env": {"PATH": "/tmp"}}),
            serde_json::json!({"env": {"BAD NAME": "x"}}),
            serde_json::json!({"args": vec!["x"; MAX_ARGS + 1]}),
        ];
        for over in bad_targets {
            let reg = parse(&doc(agent_with(
                serde_json::json!({"binary": {"darwin-aarch64": target(over.clone())}}),
            )))
            .unwrap();
            assert!(
                reg.agents.is_empty(),
                "{over} should leave no usable target"
            );
            assert_eq!(reg.skipped.len(), 1);
        }
        // One bad target does not sink the agent.
        let reg = parse(&doc(agent_with(serde_json::json!({"binary": {
            "darwin-aarch64": target(serde_json::json!({"cmd": "/bin/sh"})),
            "linux-x86_64": target(serde_json::json!({})),
            "plan9-mips": target(serde_json::json!({})),
        }}))))
        .unwrap();
        let a = &reg.agents[0];
        assert_eq!(
            a.distribution.binary.keys().collect::<Vec<_>>(),
            vec!["linux-x86_64"]
        );
        assert_eq!(a.distribution.dropped.len(), 2);
    }

    #[test]
    fn package_specs_must_be_plain_names_with_exact_versions() {
        let ok = |dist: serde_json::Value| parse(&doc(agent_with(dist))).unwrap().agents.len() == 1;
        assert!(ok(
            serde_json::json!({"npx": {"package": "@scope/pkg@1.2.3"}})
        ));
        assert!(ok(
            serde_json::json!({"npx": {"package": "pkg@1.2.3-beta.1"}})
        ));
        // A spec without a version takes the agent's version.
        let reg = parse(&doc(agent_with(
            serde_json::json!({"npx": {"package": "pkg"}}),
        )))
        .unwrap();
        assert_eq!(
            reg.agents[0].distribution.npx.as_ref().unwrap().version,
            "1.2.3"
        );
        for bad in [
            "pkg@latest",
            "pkg@^1.2.3",
            "pkg@1.x",
            "-y",
            "--registry=https://evil",
            "git+https://github.com/x/y",
            "../local",
            "/abs/path",
            "https://evil/pkg.tgz",
            "Pkg@1.2.3",
            "@scope@1.2.3",
        ] {
            assert!(
                !ok(serde_json::json!({"npx": {"package": bad}})),
                "{bad} must be refused"
            );
        }
        assert!(ok(
            serde_json::json!({"uvx": {"package": "fast-agent-acp==0.10.66"}})
        ));
        assert!(!ok(
            serde_json::json!({"uvx": {"package": "fast-agent-acp>=0.10"}})
        ));
    }

    #[test]
    fn the_document_itself_is_bounded_and_shaped() {
        assert!(parse(&vec![b' '; MAX_REGISTRY_BYTES + 1]).is_err());
        assert!(parse(b"not json").is_err());
        assert!(parse(b"{\"agents\": 3}").is_err());
        let reg = parse(&doc(
            serde_json::json!({"id": "UPPER", "name": "x", "version": "1.0.0",
            "distribution": {"npx": {"package": "a@1.0.0"}}}),
        ))
        .unwrap();
        assert!(reg.agents.is_empty());
        let reg = parse(&doc(
            serde_json::json!({"id": "ok", "name": "x", "version": "latest",
            "distribution": {"npx": {"package": "a@1.0.0"}}}),
        ))
        .unwrap();
        assert!(reg.agents.is_empty());
    }

    #[test]
    fn versions_compare_numerically() {
        assert!(is_newer("0.115.0", "0.114.0"));
        assert!(is_newer("0.114.10", "0.114.9"));
        assert!(!is_newer("0.114.0", "0.114.0"));
        assert!(!is_newer("0.113.0", "0.114.0"));
        assert!(is_newer("2026.12.02", "2026.11.30"));
        assert!(is_newer("1.9.0", "1.9.0-preview.3"));
        assert!(!is_newer("1.9.0-preview.3", "1.9.0"));
    }
}

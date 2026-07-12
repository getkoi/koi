//! Sandbox toolchain catalog and pin parsing (ADR-0021).

use anyhow::{bail, Result};
use std::fmt;

/// Current Node.js LTS major baked into init defaults (bump when the catalog moves).
pub const NODE_DEFAULT_VERSION: &str = "22";

/// Rust default channel (Rust has no LTS).
pub const RUST_DEFAULT_VERSION: &str = "stable";

/// One always-pinned toolchain entry (`rust@stable`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolPin {
    pub id: String,
    pub version: String,
}

impl ToolPin {
    pub fn new(id: impl Into<String>, version: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            version: version.into(),
        }
    }

    /// Wire form written to config and in-VM markers.
    pub fn as_spec(&self) -> String {
        format!("{}@{}", self.id, self.version)
    }

    /// Docker kit directory / share name: `yokai-toolchain-<id>`.
    pub fn kit_name(&self) -> String {
        kit_name_for_id(&self.id)
    }
}

impl fmt::Display for ToolPin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_spec())
    }
}

/// Catalog row shown in `mugen init` and validated at resolve.
#[derive(Debug, Clone, Copy)]
pub struct CatalogEntry {
    pub id: &'static str,
    pub default_version: &'static str,
    pub label: &'static str,
}

/// v1 catalog: rust + node.
pub const CATALOG: &[CatalogEntry] = &[
    CatalogEntry {
        id: "rust",
        default_version: RUST_DEFAULT_VERSION,
        label: "Rust (rustup + cargo)",
    },
    CatalogEntry {
        id: "node",
        default_version: NODE_DEFAULT_VERSION,
        label: "Node.js (fnm)",
    },
];

pub fn kit_name_for_id(id: &str) -> String {
    format!("yokai-toolchain-{id}")
}

pub fn catalog_entry(id: &str) -> Option<&'static CatalogEntry> {
    CATALOG.iter().find(|e| e.id == id)
}

pub fn default_pin_for_id(id: &str) -> Option<ToolPin> {
    catalog_entry(id).map(|e| ToolPin::new(e.id, e.default_version))
}

/// Parse `id@version`. Missing `@` or empty either side fails closed.
pub fn parse_tool_pin(spec: &str) -> Result<ToolPin> {
    let spec = spec.trim();
    let Some((id, version)) = spec.split_once('@') else {
        bail!(
            "sandbox.tools entry `{spec}` must be pinned as id@version \
             (e.g. rust@stable, node@{NODE_DEFAULT_VERSION})"
        );
    };
    let id = id.trim();
    let version = version.trim();
    if id.is_empty() || version.is_empty() {
        bail!("sandbox.tools entry `{spec}` needs a non-empty id and version around `@`");
    }
    if catalog_entry(id).is_none() {
        let known: Vec<&str> = CATALOG.iter().map(|e| e.id).collect();
        bail!(
            "unknown toolchain `{id}` — known: {} (or use .mugen/sandbox-setup.sh)",
            known.join(", ")
        );
    }
    Ok(ToolPin::new(id, version))
}

/// Parse a list of `@` strings from config.
pub fn parse_tool_pins(specs: &[String]) -> Result<Vec<ToolPin>> {
    let mut out = Vec::with_capacity(specs.len());
    let mut seen = std::collections::HashSet::new();
    for s in specs {
        let pin = parse_tool_pin(s)?;
        if !seen.insert(pin.id.clone()) {
            bail!("sandbox.tools lists toolchain `{}` more than once", pin.id);
        }
        out.push(pin);
    }
    Ok(out)
}

/// Shell that selects the pinned version after the toolchain kit is present.
pub fn pin_shell_command(pin: &ToolPin) -> Result<String> {
    match pin.id.as_str() {
        "rust" => Ok(format!(
            "set -euo pipefail; \
             . \"$HOME/.cargo/env\" 2>/dev/null || true; \
             export PATH=\"$HOME/.cargo/bin:$PATH\"; \
             rustup default {v}; \
             rustup component add rustfmt clippy 2>/dev/null || true; \
             cargo --version",
            v = shell_single_quote(&pin.version)
        )),
        "node" => Ok(format!(
            "set -euo pipefail; \
             export PATH=\"$HOME/.local/share/fnm:$PATH\"; \
             eval \"$(fnm env)\"; \
             fnm install {v}; \
             fnm default {v}; \
             node --version",
            v = shell_single_quote(&pin.version)
        )),
        other => bail!("no pin command for toolchain `{other}`"),
    }
}

/// Probe command for `doctor --probe` (exit 0 ⇒ present).
pub fn probe_shell_command(pin: &ToolPin) -> Result<String> {
    match pin.id.as_str() {
        "rust" => Ok("set -euo pipefail; \
             . \"$HOME/.cargo/env\" 2>/dev/null || true; \
             export PATH=\"$HOME/.cargo/bin:$PATH\"; \
             cargo --version; \
             rustc --version"
            .to_string()),
        "node" => Ok(format!(
            "set -euo pipefail; \
             export PATH=\"$HOME/.local/share/fnm:$PATH\"; \
             eval \"$(fnm env)\" 2>/dev/null || true; \
             node --version; \
             test \"$(node -p \"process.versions.node.split('.')[0]\")\" = '{major}'",
            major = node_major(&pin.version)
        )),
        other => bail!("no probe command for toolchain `{other}`"),
    }
}

fn node_major(version: &str) -> &str {
    version.split('.').next().unwrap_or(version)
}

fn shell_single_quote(s: &str) -> String {
    // Wrap for safe embedding in single-quoted shell fragments.
    format!("'{}'", s.replace('\'', "'\"'\"'"))
}

/// In-VM paths for applied pins and setup-script stamp (ADR-0021).
pub const IN_VM_MUGEN_DIR: &str = "/home/agent/.local/share/mugen";
pub const IN_VM_TOOLCHAINS_MARKER: &str = "/home/agent/.local/share/mugen/toolchains.txt";
pub const IN_VM_SETUP_MARKER: &str = "/home/agent/.local/share/mugen/sandbox-setup.done";
pub const IN_VM_KIT_STAMP_DIR: &str = "/home/agent/.local/share/mugen/kits";

pub fn kit_stamp_path(id: &str) -> String {
    format!("{IN_VM_KIT_STAMP_DIR}/{}", kit_name_for_id(id))
}

pub const SETUP_SCRIPT_NAME: &str = "sandbox-setup.sh";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_pinned_ok() {
        let p = parse_tool_pin("rust@stable").unwrap();
        assert_eq!(p.id, "rust");
        assert_eq!(p.version, "stable");
        assert_eq!(p.as_spec(), "rust@stable");
        assert_eq!(p.kit_name(), "yokai-toolchain-rust");
    }

    #[test]
    fn parse_requires_at() {
        assert!(parse_tool_pin("rust").is_err());
        assert!(parse_tool_pin("@stable").is_err());
        assert!(parse_tool_pin("rust@").is_err());
    }

    #[test]
    fn parse_rejects_unknown() {
        assert!(parse_tool_pin("zig@0.13").is_err());
    }

    #[test]
    fn parse_list_rejects_dupes() {
        assert!(parse_tool_pins(&["rust@stable".into(), "rust@1.83".into()]).is_err());
    }

    #[test]
    fn pin_commands_exist_for_catalog() {
        for e in CATALOG {
            let pin = ToolPin::new(e.id, e.default_version);
            assert!(pin_shell_command(&pin).is_ok());
            assert!(probe_shell_command(&pin).is_ok());
        }
    }
}

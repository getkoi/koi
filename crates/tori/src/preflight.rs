//! Connector-owned preflight. The knowledge of *which* ACP adapter each agent
//! needs — and the only honest auth check, a live round-trip — lives here, beside
//! the adapter recipes. The `doctor` CLI (in junji) renders these into its
//! checklist; it owns presentation, this owns the facts.

use crate::{progress_channel, AgentConnector, NativeAcpConnector, PermissionMode, TurnRequest};
use std::path::Path;

/// The PATH tool an agent's ACP adapter needs to launch — its name, how to probe
/// its version, and what to say if it's missing. `None` ⇒ the agent has no
/// adapter recipe yet (unsupported; only claude, cursor, opencode, and pi do —
/// ADR-0003).
pub struct AdapterTool {
    pub program: &'static str,
    pub version_args: &'static [&'static str],
    pub install_hint: &'static str,
}

/// claude → Node (runs `@agentclientprotocol/claude-agent-acp`); cursor →
/// `cursor-agent`; opencode → `opencode` (both serve ACP natively, no Node);
/// pi → `pi` (the coding agent; the connector drives `pi-acp` / `npx pi-acp`,
/// which spawns `pi --mode rpc`). Mirrors the recipes in [`crate::native_acp`]'s
/// `agent_command`.
pub fn adapter_tool(agent: &str) -> Option<AdapterTool> {
    match agent {
        "claude" => Some(AdapterTool {
            program: "node",
            version_args: &["--version"],
            install_hint: "not found — install Node.js 18+ (the Claude ACP adapter runs on it)",
        }),
        "cursor" => Some(AdapterTool {
            program: "cursor-agent",
            version_args: &["--version"],
            install_hint:
                "not found — install Cursor's CLI (the connector drives `cursor-agent acp`)",
        }),
        "opencode" => Some(AdapterTool {
            program: "opencode",
            version_args: &["--version"],
            install_hint:
                "not found — install OpenCode (the connector drives `opencode acp`; https://opencode.ai/docs/)",
        }),
        "pi" => Some(AdapterTool {
            program: "pi",
            version_args: &["--version"],
            install_hint:
                "not found — install Pi (`npm install -g --ignore-scripts @earendil-works/pi-coding-agent`; Node 20+). The connector drives `pi-acp` (https://github.com/svkozak/pi-acp); https://pi.dev/docs/latest",
        }),
        _ => None,
    }
}

/// Outcome of a live auth round-trip: one tiny capped turn through the real
/// connector. The only honest auth check, since credentials live inside the
/// agent's adapter, not anywhere we can read.
pub struct AuthProbe {
    /// The agent ran a turn and reported no error.
    pub responded: bool,
    /// The agent ran but reported an error (usually a login/credential problem).
    pub agent_error: bool,
    /// Reported cost of the probe turn, if the agent emitted `usage_update`.
    pub cost_usd: Option<f64>,
    /// The turn could not run at all (e.g. adapter failed to launch).
    pub error: Option<String>,
}

/// Run one trivial capped turn (`"reply READY"`, approve-all) to prove auth
/// end-to-end. Costs a fraction of a cent.
pub async fn auth_probe(agent: &str, repo: &Path) -> AuthProbe {
    let connector = NativeAcpConnector;
    let (tx, mut rx) = progress_channel();
    // Drain events so the bounded channel cannot retain a full turn in RAM.
    let drain = tokio::spawn(async move { while rx.recv().await.is_some() {} });
    let req = TurnRequest {
        repo: repo.to_path_buf(),
        agent: agent.to_string(),
        model: None,
        effort: None,
        session_options: Default::default(),
        timeout: Some(std::time::Duration::from_secs(120)),
        prompt: "Reply with the single word READY and do nothing else.".to_string(),
        // A probe only reads/replies; approving all keeps it from stalling.
        permission: PermissionMode::ApproveAll,
        live_session_path: None,
        resume_session_id: None,
    };
    let result = connector.run_turn(req, tx).await;
    let _ = drain.await;
    match result {
        Ok(s) if !s.is_error => AuthProbe {
            responded: true,
            agent_error: false,
            cost_usd: s.cost_usd,
            error: None,
        },
        Ok(_) => AuthProbe {
            responded: false,
            agent_error: true,
            cost_usd: None,
            error: None,
        },
        Err(e) => AuthProbe {
            responded: false,
            agent_error: false,
            cost_usd: None,
            error: Some(e.to_string()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::adapter_tool;

    #[test]
    fn adapter_tool_returns_opencode_acp_cli() {
        let tool = adapter_tool("opencode").expect("OpenCode has a native ACP recipe");

        assert_eq!(
            (tool.program, tool.version_args),
            ("opencode", &["--version"][..])
        );
    }

    #[test]
    fn adapter_tool_returns_pi_cli() {
        let tool = adapter_tool("pi").expect("Pi has an ACP adapter recipe");

        assert_eq!(
            (tool.program, tool.version_args),
            ("pi", &["--version"][..])
        );
    }
}

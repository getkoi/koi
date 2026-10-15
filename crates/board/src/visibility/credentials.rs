//! Host OS credential storage. Repository files never contain tokens.
use anyhow::{bail, Context, Result};
use serde_json::Value;
use std::time::Duration;
use tokio::{io::AsyncWriteExt, process::Command};

#[derive(Clone)]
pub struct Credentials {
    pub identity: String,
}
impl Credentials {
    pub fn new(identity: impl Into<String>) -> Self {
        Self {
            identity: identity.into(),
        }
    }
    pub async fn get(&self) -> Result<Value> {
        let mut cmd = if cfg!(target_os = "macos") {
            let mut c = Command::new("security");
            c.args([
                "find-generic-password",
                "-a",
                &self.identity,
                "-s",
                "koi-jira-mcp",
                "-w",
            ]);
            c
        } else {
            let mut c = Command::new("secret-tool");
            c.args([
                "lookup",
                "application",
                "koi-jira-mcp",
                "profile",
                &self.identity,
            ]);
            c
        };
        cmd.kill_on_drop(true);
        let out = tokio::time::timeout(Duration::from_secs(15), cmd.output())
            .await
            .context("credential store timed out")??;
        if !out.status.success() {
            bail!("Jira sign-in required: run visibility login on the host (Linux requires unlocked Secret Service and secret-tool)");
        }
        serde_json::from_slice(&out.stdout).context("invalid stored Jira credentials")
    }
    pub async fn put(&self, value: &Value) -> Result<()> {
        let data = serde_json::to_string(value)?;
        let mut cmd = if cfg!(target_os = "macos") {
            let mut c = Command::new("security");
            c.args([
                "add-generic-password",
                "-U",
                "-a",
                &self.identity,
                "-s",
                "koi-jira-mcp",
                "-w",
                &data,
            ]);
            c
        } else {
            let mut c = Command::new("secret-tool");
            c.args([
                "store",
                "--label",
                "Koi Jira MCP",
                "application",
                "koi-jira-mcp",
                "profile",
                &self.identity,
            ]);
            c.stdin(std::process::Stdio::piped());
            c
        };
        cmd.kill_on_drop(true)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        let job = async {
            let mut child = cmd
                .spawn()
                .context("OS credential store unavailable; no plaintext fallback")?;
            if let Some(mut stdin) = child.stdin.take() {
                stdin.write_all(data.as_bytes()).await?;
            }
            if !child.wait().await?.success() {
                bail!("credential store rejected sign-in; no plaintext fallback");
            }
            Ok(())
        };
        tokio::time::timeout(Duration::from_secs(15), job)
            .await
            .context("credential store timed out")?
    }
}

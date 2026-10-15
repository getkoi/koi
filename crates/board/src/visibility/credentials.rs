//! Host OS credential storage. Repository files never contain tokens.
#[cfg(not(target_os = "macos"))]
use anyhow::bail;
use anyhow::{Context, Result};
use serde_json::Value;
#[cfg(not(target_os = "macos"))]
use std::time::Duration;
#[cfg(not(target_os = "macos"))]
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
        #[cfg(target_os = "macos")]
        {
            let identity = self.identity.clone();
            let data = tokio::task::spawn_blocking(move || {
                security_framework::passwords::get_generic_password("koi-jira-mcp", &identity)
            })
            .await?
            .context(
                "Jira credentials unavailable; unlock Keychain or run visibility login on the host",
            )?;
            serde_json::from_slice(&data).context("invalid stored Jira credentials")
        }
        #[cfg(not(target_os = "macos"))]
        {
            let mut c = Command::new("secret-tool");
            c.args([
                "lookup",
                "application",
                "koi-jira-mcp",
                "profile",
                &self.identity,
            ]);
            c.kill_on_drop(true);
            let out = tokio::time::timeout(Duration::from_secs(15), c.output())
                .await
                .context("credential store timed out")??;
            if !out.status.success() {
                bail!("Jira sign-in required: run visibility login on the host (Linux requires unlocked Secret Service and secret-tool)");
            }
            serde_json::from_slice(&out.stdout).context("invalid stored Jira credentials")
        }
    }
    pub async fn put(&self, value: &Value) -> Result<()> {
        let data = serde_json::to_string(value)?;
        #[cfg(target_os = "macos")]
        {
            let identity = self.identity.clone();
            // Native Keychain access keeps the secret out of process arguments.
            tokio::task::spawn_blocking(move || {
                security_framework::passwords::set_generic_password(
                    "koi-jira-mcp",
                    &identity,
                    data.as_bytes(),
                )
            })
            .await?
            .context("Keychain rejected sign-in; no plaintext fallback")?;
            Ok(())
        }
        #[cfg(not(target_os = "macos"))]
        {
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
            c.kill_on_drop(true)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null());
            let job = async {
                let mut child = c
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
}

//! Host OS credential storage. Repository files never contain tokens.
#[cfg(not(target_os = "macos"))]
use anyhow::bail;
use anyhow::{Context, Result};
use serde_json::Value;
#[cfg(not(target_os = "macos"))]
use std::time::Duration;
use std::{collections::BTreeMap, future::Future, sync::OnceLock};
use tokio::sync::Mutex;
#[cfg(not(target_os = "macos"))]
use tokio::{io::AsyncWriteExt, process::Command};

#[derive(Default)]
struct CredentialCache(BTreeMap<String, Value>);
impl CredentialCache {
    async fn get_or_load(
        &mut self,
        identity: &str,
        load: impl Future<Output = Result<Value>>,
    ) -> Result<Value> {
        if let Some(value) = self.0.get(identity) {
            return Ok(value.clone());
        }
        let value = load.await?;
        self.0.insert(identity.into(), value.clone());
        Ok(value)
    }
}

fn cache() -> &'static Mutex<CredentialCache> {
    // Watch and Yokai reconnect between syncs. Keep the approved read for this
    // process only, and serialize initial loads so concurrent syncs do not prompt twice.
    static CACHE: OnceLock<Mutex<CredentialCache>> = OnceLock::new();
    CACHE.get_or_init(Mutex::default)
}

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
        cache()
            .lock()
            .await
            .get_or_load(&self.identity, self.load())
            .await
    }
    async fn load(&self) -> Result<Value> {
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
        let mut cache = cache().lock().await;
        self.save(value).await?;
        cache.0.insert(self.identity.clone(), value.clone());
        Ok(())
    }
    async fn save(&self, value: &Value) -> Result<()> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    async fn reconnects_reuse_approved_credentials_and_do_not_mix_profiles() {
        let mut cache = CredentialCache::default();
        let first = json!({"api_token":"first"});
        cache
            .get_or_load("one", async { Ok(first.clone()) })
            .await
            .unwrap();
        let loaded = cache
            .get_or_load("one", async { anyhow::bail!("unexpected OS read") })
            .await
            .unwrap();
        assert_eq!(loaded, first);
        assert!(cache
            .get_or_load("two", async { anyhow::bail!("denied") })
            .await
            .is_err());
        assert!(!cache.0.contains_key("two"));
        let second = json!({"api_token":"second"});
        assert_eq!(
            cache
                .get_or_load("two", async { Ok(second.clone()) })
                .await
                .unwrap(),
            second
        );
    }
}

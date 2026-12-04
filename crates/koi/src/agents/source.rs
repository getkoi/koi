//! Fetching for `koi agents`: the registry document (with an on-disk cache and a TTL) and the
//! GitHub release digest used when the registry publishes no sha256 (ADR-0073).
//!
//! Every URL must be `https://` ([`koi_shared::registry::valid_https_url`]); the HTTP client is
//! the `curl` koi already uses for the skills archive ([`crate::skills::curl`]), bounded in size
//! and time and HTTPS-only across redirects. A fetched document is validated before it replaces
//! the cache, so a bad download never erases a good cache. When the network is down, the cache
//! is used (and said so).

use crate::skills::Limits;
use anyhow::{bail, ensure, Context, Result};
use koi_shared::registry::{self, Registry};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// How long a cached registry is fresh enough for `koi agents list`.
pub const CACHE_TTL: Duration = Duration::from_secs(6 * 60 * 60);
/// Bounds for the registry document and the GitHub release metadata.
pub const DOCUMENT_LIMITS: Limits = Limits {
    max_bytes: registry::MAX_REGISTRY_BYTES as u64,
    max_secs: 30,
};
/// Bounds for one agent archive.
pub const ARCHIVE_LIMITS: Limits = Limits {
    max_bytes: 1024 * 1024 * 1024,
    max_secs: 15 * 60,
};

/// Downloads a URL to a file. Production: [`Curl`]; tests: a local fake.
pub trait Http {
    fn get(&self, url: &str, dest: &Path, limits: Limits) -> Result<()>;
}

/// The production client: `curl`, HTTPS-only.
pub struct Curl;

impl Http for Curl {
    fn get(&self, url: &str, dest: &Path, limits: Limits) -> Result<()> {
        crate::skills::curl(url, dest, Some(limits))
    }
}

/// Refuse anything but an `https://` URL before any request is made.
pub fn require_https(url: &str) -> Result<()> {
    ensure!(
        registry::valid_https_url(url),
        "refusing {url}: koi downloads agents over https only"
    );
    Ok(())
}

/// Download `url` into `dest` (HTTPS only, bounded), checking the size on disk too.
pub fn download(http: &dyn Http, url: &str, dest: &Path, limits: Limits) -> Result<()> {
    require_https(url)?;
    http.get(url, dest, limits)
        .with_context(|| format!("downloading {url}"))?;
    let size = fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
    ensure!(
        size <= limits.max_bytes,
        "{url} is {size} bytes, over the {}-byte limit",
        limits.max_bytes
    );
    Ok(())
}

/// When to go online for the registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Freshness {
    /// Use a cache younger than [`CACHE_TTL`]; else fetch (list).
    Cached,
    /// Always fetch; fall back to the cache only when offline (install, update, `--refresh`).
    Fresh,
}

/// Where the registry came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    Network,
    /// The cache, with its age, and why the network was not used (None: still fresh).
    Cache(Duration, Option<String>),
}

/// The registry, from the network or the cache at `cache`.
pub fn load(
    http: &dyn Http,
    url: &str,
    cache: Option<&Path>,
    freshness: Freshness,
) -> Result<(Registry, Origin)> {
    let age = cache.and_then(cache_age);
    if freshness == Freshness::Cached {
        if let (Some(path), Some(a)) = (cache, age) {
            if a < CACHE_TTL {
                if let Some(reg) = koi_shared::acp_agents::read_registry_file(path) {
                    return Ok((reg, Origin::Cache(a, None)));
                }
            }
        }
    }
    match fetch(http, url, cache) {
        Ok(reg) => Ok((reg, Origin::Network)),
        Err(e) => {
            let cached = cache.and_then(koi_shared::acp_agents::read_registry_file);
            match (cached, age) {
                (Some(reg), Some(a)) => Ok((reg, Origin::Cache(a, Some(format!("{e:#}"))))),
                _ => Err(e.context("the ACP registry is unreachable and there is no cached copy")),
            }
        }
    }
}

fn cache_age(path: &Path) -> Option<Duration> {
    let modified = fs::metadata(path).ok()?.modified().ok()?;
    SystemTime::now().duration_since(modified).ok()
}

fn fetch(http: &dyn Http, url: &str, cache: Option<&Path>) -> Result<Registry> {
    let staging = tempfile::tempdir()?;
    let file = staging.path().join("registry.json");
    download(http, url, &file, DOCUMENT_LIMITS)?;
    let bytes = fs::read(&file)?;
    let reg = registry::parse(&bytes).map_err(|e| anyhow::anyhow!("{url}: {e}"))?;
    if let Some(path) = cache {
        // Only a document that parsed replaces the cache; written atomically.
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
            let tmp = dir.join(format!(".acp-registry.{}.tmp", std::process::id()));
            fs::write(&tmp, &bytes)?;
            fs::rename(&tmp, path)?;
        }
    }
    Ok(reg)
}

/// `https://github.com/<owner>/<repo>/releases/download/<tag>/<asset>` → its parts.
pub fn github_release_asset(url: &str) -> Option<(String, String, String)> {
    let rest = url.strip_prefix("https://github.com/")?;
    let rest = rest.split(['?', '#']).next()?;
    let parts: Vec<&str> = rest.split('/').collect();
    if parts.len() != 6 || parts[2] != "releases" || parts[3] != "download" {
        return None;
    }
    let ok = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'%' | b'+'))
    };
    if !parts.iter().all(|p| ok(p)) {
        return None;
    }
    let decode = |s: &str| s.replace("%2B", "+").replace("%2b", "+");
    Some((
        format!("{}/{}", parts[0], parts[1]),
        decode(parts[4]),
        decode(parts[5]),
    ))
}

/// The sha256 GitHub computed for a release asset (`assets[].digest`, `sha256:<hex>`), read from
/// the release's API document over HTTPS. `None` when the URL is not a GitHub release asset or
/// GitHub has no digest for it. This is the same fallback Zed uses; koi, unlike Zed, refuses
/// the install when neither the registry nor GitHub has a checksum.
pub fn github_digest(http: &dyn Http, archive_url: &str) -> Result<Option<String>> {
    let Some((repo, tag, asset)) = github_release_asset(archive_url) else {
        return Ok(None);
    };
    let api = format!("https://api.github.com/repos/{repo}/releases/tags/{tag}");
    let staging = tempfile::tempdir()?;
    let file = staging.path().join("release.json");
    download(http, &api, &file, DOCUMENT_LIMITS)?;
    let doc: serde_json::Value =
        serde_json::from_slice(&fs::read(&file)?).with_context(|| format!("{api} is not JSON"))?;
    let Some(assets) = doc.get("assets").and_then(|a| a.as_array()) else {
        bail!("{api} has no assets list");
    };
    let digest = assets
        .iter()
        .find(|a| a.get("name").and_then(|n| n.as_str()) == Some(asset.as_str()))
        .and_then(|a| a.get("digest"))
        .and_then(|d| d.as_str())
        .and_then(|d| d.strip_prefix("sha256:"))
        .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(str::to_ascii_lowercase);
    Ok(digest)
}

/// The registry cache path, or an error when there is no cache folder.
pub fn cache_path() -> Option<PathBuf> {
    koi_shared::acp_agents::registry_cache_path()
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;

    /// A local stand-in for the network: URL → bytes; anything else fails like an outage.
    #[derive(Default)]
    pub struct FakeHttp {
        pub files: Mutex<HashMap<String, Vec<u8>>>,
        pub requests: Mutex<Vec<String>>,
        /// Fail every request after writing this many bytes (an interrupted download).
        pub cut_after: Mutex<Option<usize>>,
    }

    impl FakeHttp {
        pub fn with(files: &[(&str, Vec<u8>)]) -> Self {
            let f = Self::default();
            for (u, b) in files {
                f.files.lock().unwrap().insert(u.to_string(), b.clone());
            }
            f
        }
        pub fn requests(&self) -> Vec<String> {
            self.requests.lock().unwrap().clone()
        }
    }

    impl Http for FakeHttp {
        fn get(&self, url: &str, dest: &Path, limits: Limits) -> Result<()> {
            assert!(
                url.starts_with("https://"),
                "a non-https request reached the client"
            );
            self.requests.lock().unwrap().push(url.to_string());
            let Some(bytes) = self.files.lock().unwrap().get(url).cloned() else {
                bail!("could not resolve host (offline)");
            };
            if let Some(n) = *self.cut_after.lock().unwrap() {
                fs::write(dest, &bytes[..n.min(bytes.len())])?;
                bail!("connection reset");
            }
            ensure!(bytes.len() as u64 <= limits.max_bytes, "too big");
            fs::write(dest, bytes)?;
            Ok(())
        }
    }

    const FIXTURE: &[u8] = include_bytes!("../../../koi-shared/tests/fixtures/registry.json");

    #[test]
    fn non_https_urls_are_refused_before_any_request() {
        let http = FakeHttp::default();
        let tmp = tempfile::tempdir().unwrap();
        for url in [
            "http://example.com/r.json",
            "file:///etc/passwd",
            "ftp://x/y",
            "https:///x",
        ] {
            assert!(download(&http, url, &tmp.path().join("x"), DOCUMENT_LIMITS).is_err());
        }
        assert!(http.requests().is_empty());
    }

    #[test]
    fn offline_falls_back_to_the_cache_and_says_so() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = tmp.path().join("acp-registry.json");
        let url = "https://registry.test/registry.json";
        let online = FakeHttp::with(&[(url, FIXTURE.to_vec())]);
        let (reg, origin) = load(&online, url, Some(&cache), Freshness::Fresh).unwrap();
        assert_eq!(origin, Origin::Network);
        assert!(reg.get("opencode").is_some());
        assert!(cache.is_file());

        let offline = FakeHttp::default();
        let (reg, origin) = load(&offline, url, Some(&cache), Freshness::Fresh).unwrap();
        assert!(matches!(origin, Origin::Cache(_, Some(_))), "{origin:?}");
        assert!(reg.get("claude-acp").is_some());

        // A fresh cache serves `list` without a request.
        let (_, origin) = load(&offline, url, Some(&cache), Freshness::Cached).unwrap();
        assert!(matches!(origin, Origin::Cache(_, None)));
        assert_eq!(offline.requests().len(), 1);

        // No cache and no network: a clear error.
        let err = load(
            &offline,
            url,
            Some(&tmp.path().join("none.json")),
            Freshness::Fresh,
        )
        .unwrap_err();
        assert!(format!("{err:#}").contains("no cached copy"));
    }

    #[test]
    fn a_bad_document_never_replaces_a_good_cache() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = tmp.path().join("acp-registry.json");
        fs::write(&cache, FIXTURE).unwrap();
        let url = "https://registry.test/registry.json";
        let http = FakeHttp::with(&[(url, b"<html>captive portal</html>".to_vec())]);
        let (reg, origin) = load(&http, url, Some(&cache), Freshness::Fresh).unwrap();
        assert!(matches!(origin, Origin::Cache(..)));
        assert!(reg.get("cursor").is_some());
        assert_eq!(fs::read(&cache).unwrap(), FIXTURE);
    }

    #[test]
    fn github_release_digests_are_read_from_the_release_api() {
        let url = "https://github.com/acme/agent/releases/download/v1.0.0/agent-darwin-arm64.zip";
        assert_eq!(
            github_release_asset(url),
            Some((
                "acme/agent".into(),
                "v1.0.0".into(),
                "agent-darwin-arm64.zip".into()
            ))
        );
        assert_eq!(github_release_asset("https://example.com/agent.zip"), None);
        assert_eq!(
            github_release_asset("https://github.com/a/b/releases/download/v1/../../x"),
            None
        );
        let api = "https://api.github.com/repos/acme/agent/releases/tags/v1.0.0";
        let hex = "B".repeat(64);
        let doc = serde_json::json!({"assets": [
            {"name": "other.zip", "digest": format!("sha256:{}", "c".repeat(64))},
            {"name": "agent-darwin-arm64.zip", "digest": format!("sha256:{hex}")}
        ]});
        let http = FakeHttp::with(&[(api, serde_json::to_vec(&doc).unwrap())]);
        assert_eq!(github_digest(&http, url).unwrap(), Some("b".repeat(64)));
        let no_digest = serde_json::json!({"assets": [{"name": "agent-darwin-arm64.zip"}]});
        let http = FakeHttp::with(&[(api, serde_json::to_vec(&no_digest).unwrap())]);
        assert_eq!(github_digest(&http, url).unwrap(), None);
        assert_eq!(
            github_digest(&FakeHttp::default(), "https://example.com/a.zip").unwrap(),
            None
        );
    }
}

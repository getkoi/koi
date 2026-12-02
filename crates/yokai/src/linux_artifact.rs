//! Linux `yokai` for sandbox VMs (ADR-0064). The sandbox launcher copies a static Linux
//! ELF into the VM. This module finds one, in order:
//!
//! 1. `YOKAI_LINUX_BINARY` — an explicit path (dev builds, air-gapped mirrors);
//! 2. a cached release asset for this binary's own version
//!    (`<data>/bin/yokai-linux-<arch>-v<version>`);
//! 3. the matching musl asset downloaded from the GitHub Release `v<version>`,
//!    checked against its published `.sha256` and unpacked into the data dir;
//! 4. a local build at `<data>/bin/yokai-linux-<arch>` (written by
//!    `scripts/build-linux-artifacts.sh`), used only when no release exists or the
//!    download fails.
//!
//! Network access goes through [`Fetcher`] so tests never touch the network.

use anyhow::{bail, Context, Result};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Explicit path to a Linux `yokai` ELF; wins over every other source.
pub const OVERRIDE_ENV: &str = "YOKAI_LINUX_BINARY";

/// Where release assets are published.
pub const RELEASE_BASE_URL: &str = "https://github.com/getkoi/koi/releases/download";

/// Version of this binary; the downloaded ELF must match it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Rust musl target for a VM architecture. Sandbox VMs run the host's architecture
/// (Apple silicon → aarch64, Intel → x86_64), so callers pass `std::env::consts::ARCH`.
pub fn musl_target(arch: &str) -> Result<&'static str> {
    match arch {
        "aarch64" | "arm64" => Ok("aarch64-unknown-linux-musl"),
        "x86_64" | "amd64" => Ok("x86_64-unknown-linux-musl"),
        other => bail!(
            "no Linux yokai release for architecture `{other}` — build one with \
             scripts/build-linux-artifacts.sh and set {OVERRIDE_ENV}"
        ),
    }
}

/// Normalized architecture label used in local file names.
fn arch_label(arch: &str) -> &str {
    match arch {
        "arm64" => "aarch64",
        "amd64" => "x86_64",
        other => other,
    }
}

pub fn asset_name(target: &str) -> String {
    format!("yokai-{target}.tar.xz")
}

pub fn asset_url(version: &str, target: &str) -> String {
    format!("{RELEASE_BASE_URL}/v{version}/{}", asset_name(target))
}

/// Why a fetch failed: a missing release is expected for dev builds.
#[derive(Debug)]
pub enum FetchError {
    NotFound,
    Other(String),
}

impl std::fmt::Display for FetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FetchError::NotFound => write!(f, "not found (HTTP 404)"),
            FetchError::Other(s) => write!(f, "{s}"),
        }
    }
}

/// Downloads `url` to `dest`.
pub trait Fetcher {
    fn fetch(&self, url: &str, dest: &Path) -> std::result::Result<(), FetchError>;
}

/// Production fetcher: `curl`, HTTPS only, following GitHub's redirect to its CDN.
pub struct CurlFetcher;

impl Fetcher for CurlFetcher {
    fn fetch(&self, url: &str, dest: &Path) -> std::result::Result<(), FetchError> {
        let out = Command::new("curl")
            .args([
                "--proto",
                "=https",
                "--tlsv1.2",
                "-sSL",
                "--retry",
                "2",
                "-w",
                "%{http_code}",
                "-o",
            ])
            .arg(dest)
            .arg(url)
            .output()
            .map_err(|e| FetchError::Other(format!("could not run curl: {e}")))?;
        let code = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if code == "404" {
            return Err(FetchError::NotFound);
        }
        if !out.status.success() || code != "200" {
            let stderr = String::from_utf8_lossy(&out.stderr);
            return Err(FetchError::Other(format!(
                "curl {url} failed (HTTP {code}): {}",
                stderr.trim()
            )));
        }
        Ok(())
    }
}

/// Where the Linux ELF came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    Override(PathBuf),
    Cached(PathBuf),
    Downloaded(PathBuf),
    LocalBuild(PathBuf),
}

impl Source {
    pub fn path(&self) -> &Path {
        match self {
            Source::Override(p) | Source::Cached(p) | Source::Downloaded(p) => p,
            Source::LocalBuild(p) => p,
        }
    }
}

/// Inputs for resolving the Linux ELF; [`Resolver::from_env`] fills them for real runs.
pub struct Resolver {
    pub bin_dir: PathBuf,
    pub version: String,
    pub arch: String,
    pub override_path: Option<PathBuf>,
}

impl Resolver {
    pub fn from_env(bin_dir: PathBuf) -> Self {
        Self {
            bin_dir,
            version: VERSION.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            override_path: std::env::var_os(OVERRIDE_ENV)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from),
        }
    }

    /// Cached release asset for this version.
    pub fn cached_path(&self) -> PathBuf {
        self.bin_dir.join(format!(
            "yokai-linux-{}-v{}",
            arch_label(&self.arch),
            self.version
        ))
    }

    /// Local build written by `scripts/build-linux-artifacts.sh`.
    pub fn local_build_path(&self) -> PathBuf {
        self.bin_dir
            .join(format!("yokai-linux-{}", arch_label(&self.arch)))
    }

    /// What would be used without touching the network (for `yokai doctor`).
    /// `Ok(None)` means the next sandbox launch downloads the release asset.
    pub fn local(&self) -> Result<Option<Source>> {
        if let Some(p) = &self.override_path {
            if !p.is_file() {
                bail!("{OVERRIDE_ENV}={} is not a file", p.display());
            }
            return Ok(Some(Source::Override(p.clone())));
        }
        let cached = self.cached_path();
        if cached.is_file() {
            return Ok(Some(Source::Cached(cached)));
        }
        Ok(None)
    }

    /// Find or download the Linux ELF.
    pub fn resolve(&self, fetcher: &dyn Fetcher) -> Result<Source> {
        if let Some(found) = self.local()? {
            return Ok(found);
        }
        let target = musl_target(&self.arch)?;
        let url = asset_url(&self.version, target);
        let download = self.download(fetcher, target, &url);
        match download {
            Ok(path) => Ok(Source::Downloaded(path)),
            Err(err) => {
                let local = self.local_build_path();
                if local.is_file() {
                    eprintln!(
                        "yokai: using local Linux build {} ({err:#})",
                        local.display()
                    );
                    return Ok(Source::LocalBuild(local));
                }
                Err(err)
            }
        }
    }

    fn download(&self, fetcher: &dyn Fetcher, target: &str, url: &str) -> Result<PathBuf> {
        std::fs::create_dir_all(&self.bin_dir)
            .with_context(|| format!("creating {}", self.bin_dir.display()))?;
        let work = tempfile::Builder::new()
            .prefix(".yokai-download-")
            .tempdir_in(&self.bin_dir)
            .with_context(|| format!("creating a temp dir in {}", self.bin_dir.display()))?;
        let archive = work.path().join(asset_name(target));
        let checksum = work.path().join(format!("{}.sha256", asset_name(target)));

        eprintln!(
            "yokai: downloading Linux yokai v{} from {url} …",
            self.version
        );
        match fetcher.fetch(url, &archive) {
            Ok(()) => {}
            Err(FetchError::NotFound) => bail!(
                "no release asset at {url} — this yokai (v{version}) looks like an unreleased \
                 dev build. Build the Linux binary with `bash scripts/build-linux-artifacts.sh` \
                 from a koi checkout (writes {local}), or set {OVERRIDE_ENV}=/path/to/linux/yokai. \
                 `yokai --host` runs without the sandbox.",
                version = self.version,
                local = self.local_build_path().display(),
            ),
            Err(FetchError::Other(e)) => bail!(
                "could not download {url}: {e} — check your network, or set \
                 {OVERRIDE_ENV}=/path/to/linux/yokai. `yokai --host` runs without the sandbox."
            ),
        }
        let checksum_url = format!("{url}.sha256");
        fetcher
            .fetch(&checksum_url, &checksum)
            .map_err(|e| anyhow::anyhow!("could not download {checksum_url}: {e}"))?;

        let expected = parse_sha256(&std::fs::read_to_string(&checksum)?)
            .with_context(|| format!("reading {checksum_url}"))?;
        let actual = sha256_file(&archive)?;
        if actual != expected {
            bail!(
                "checksum mismatch for {url}: expected {expected}, got {actual} — \
                 refusing to use it"
            );
        }

        let unpack = work.path().join("unpack");
        std::fs::create_dir_all(&unpack)?;
        let status = Command::new("tar")
            .arg("-xJf")
            .arg(&archive)
            .arg("-C")
            .arg(&unpack)
            .status()
            .context("running tar (needs xz support)")?;
        if !status.success() {
            bail!(
                "could not unpack {} — tar needs xz support (install xz-utils on Linux)",
                archive.display()
            );
        }
        let elf = unpack.join(format!("yokai-{target}")).join("yokai");
        if !elf.is_file() {
            bail!("{} has no yokai-{target}/yokai", asset_name(target));
        }
        let dest = self.cached_path();
        let staged = work.path().join("yokai");
        std::fs::copy(&elf, &staged)?;
        make_executable(&staged)?;
        std::fs::rename(&staged, &dest)
            .with_context(|| format!("installing {}", dest.display()))?;
        eprintln!("yokai: verified sha256 and installed {}", dest.display());
        Ok(dest)
    }
}

/// First token of a `.sha256` file (`<hex>  <name>` or bare `<hex>`).
pub fn parse_sha256(text: &str) -> Result<String> {
    let token = text.split_whitespace().next().unwrap_or("").to_lowercase();
    if token.len() != 64 || !token.chars().all(|c| c.is_ascii_hexdigit()) {
        bail!("not a sha256 checksum: {:?}", text.trim());
    }
    Ok(token)
}

fn sha256_file(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    Ok(format!("{:x}", Sha256::digest(&bytes)))
}

#[cfg(unix)]
fn make_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    Ok(())
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    /// Serves canned bytes per URL; anything else is a 404.
    struct FakeFetcher {
        files: HashMap<String, Vec<u8>>,
        calls: RefCell<Vec<String>>,
        offline: bool,
    }

    impl FakeFetcher {
        fn new(files: Vec<(String, Vec<u8>)>) -> Self {
            Self {
                files: files.into_iter().collect(),
                calls: RefCell::new(Vec::new()),
                offline: false,
            }
        }
    }

    impl Fetcher for FakeFetcher {
        fn fetch(&self, url: &str, dest: &Path) -> std::result::Result<(), FetchError> {
            self.calls.borrow_mut().push(url.to_string());
            if self.offline {
                return Err(FetchError::Other("offline".into()));
            }
            match self.files.get(url) {
                Some(bytes) => {
                    std::fs::write(dest, bytes).unwrap();
                    Ok(())
                }
                None => Err(FetchError::NotFound),
            }
        }
    }

    fn resolver(dir: &Path, arch: &str) -> Resolver {
        Resolver {
            bin_dir: dir.join("bin"),
            version: "1.2.3".into(),
            arch: arch.into(),
            override_path: None,
        }
    }

    /// Build `yokai-<target>.tar.xz` the way dist lays it out; None if tar lacks xz.
    fn release_archive(dir: &Path, target: &str, elf: &[u8]) -> Option<Vec<u8>> {
        let root = dir.join("src");
        let inner = root.join(format!("yokai-{target}"));
        std::fs::create_dir_all(&inner).unwrap();
        std::fs::write(inner.join("yokai"), elf).unwrap();
        std::fs::write(inner.join("README.md"), "readme").unwrap();
        let out = dir.join("archive.tar.xz");
        let ok = Command::new("tar")
            .arg("-cJf")
            .arg(&out)
            .arg("-C")
            .arg(&root)
            .arg(format!("yokai-{target}"))
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        ok.then(|| std::fs::read(&out).unwrap())
    }

    fn sha_line(bytes: &[u8], name: &str) -> Vec<u8> {
        format!("{:x}  {name}\n", Sha256::digest(bytes)).into_bytes()
    }

    #[test]
    fn host_arch_maps_to_musl_target() {
        assert_eq!(
            musl_target("aarch64").unwrap(),
            "aarch64-unknown-linux-musl"
        );
        assert_eq!(musl_target("arm64").unwrap(), "aarch64-unknown-linux-musl");
        assert_eq!(musl_target("x86_64").unwrap(), "x86_64-unknown-linux-musl");
        assert!(musl_target("riscv64").is_err());
        assert_eq!(
            asset_url("1.0.0", "x86_64-unknown-linux-musl"),
            "https://github.com/getkoi/koi/releases/download/v1.0.0/yokai-x86_64-unknown-linux-musl.tar.xz"
        );
    }

    #[test]
    fn prerelease_versions_name_their_own_tag_and_cache() {
        // 1.0 ships as 1.0.0-alpha.N / -beta.N / -rc.N first (RELEASE.md); the tag,
        // the asset URL and the cache file carry the full prerelease string.
        assert_eq!(
            asset_url("1.0.0-alpha.1", "aarch64-unknown-linux-musl"),
            "https://github.com/getkoi/koi/releases/download/v1.0.0-alpha.1/yokai-aarch64-unknown-linux-musl.tar.xz"
        );
        let r = Resolver {
            bin_dir: PathBuf::from("/data/bin"),
            version: "1.0.0-rc.2".into(),
            arch: "arm64".into(),
            override_path: None,
        };
        assert_eq!(
            r.cached_path(),
            PathBuf::from("/data/bin/yokai-linux-aarch64-v1.0.0-rc.2")
        );
    }

    #[test]
    fn downloads_a_prerelease_asset_from_its_tag() {
        let dir = tempfile::tempdir().unwrap();
        let target = "x86_64-unknown-linux-musl";
        let Some(archive) = release_archive(dir.path(), target, b"\x7fELF-alpha") else {
            eprintln!("skipping: tar cannot create .tar.xz here");
            return;
        };
        let url = asset_url("1.0.0-alpha.1", target);
        let sha = sha_line(&archive, &asset_name(target));
        let fetcher =
            FakeFetcher::new(vec![(url.clone(), archive), (format!("{url}.sha256"), sha)]);
        let r = Resolver {
            version: "1.0.0-alpha.1".into(),
            ..resolver(dir.path(), "x86_64")
        };
        let got = r.resolve(&fetcher).unwrap();
        assert!(got.path().ends_with("yokai-linux-x86_64-v1.0.0-alpha.1"));
        assert_eq!(fetcher.calls.borrow()[0], url);
    }

    #[test]
    fn parses_dist_checksum_files() {
        let hex = "a".repeat(64);
        assert_eq!(
            parse_sha256(&format!("{hex}  yokai.tar.xz\n")).unwrap(),
            hex
        );
        assert_eq!(
            parse_sha256(&format!("{}\n", hex.to_uppercase())).unwrap(),
            hex
        );
        assert!(parse_sha256("nope").is_err());
    }

    #[test]
    fn downloads_verifies_and_caches_the_release_asset() {
        let dir = tempfile::tempdir().unwrap();
        let target = "aarch64-unknown-linux-musl";
        let Some(archive) = release_archive(dir.path(), target, b"\x7fELF-linux") else {
            eprintln!("skipping: tar cannot create .tar.xz here");
            return;
        };
        let url = asset_url("1.2.3", target);
        let sha = sha_line(&archive, &asset_name(target));
        let fetcher =
            FakeFetcher::new(vec![(url.clone(), archive), (format!("{url}.sha256"), sha)]);
        let r = resolver(dir.path(), "aarch64");

        let got = r.resolve(&fetcher).unwrap();
        assert_eq!(got, Source::Downloaded(r.cached_path()));
        assert_eq!(std::fs::read(got.path()).unwrap(), b"\x7fELF-linux");
        assert!(r.cached_path().ends_with("yokai-linux-aarch64-v1.2.3"));

        // Second launch reuses the cache without the network.
        let again = r.resolve(&fetcher).unwrap();
        assert_eq!(again, Source::Cached(r.cached_path()));
        assert_eq!(fetcher.calls.borrow().len(), 2);
    }

    #[test]
    fn checksum_mismatch_is_refused_and_nothing_is_cached() {
        let dir = tempfile::tempdir().unwrap();
        let target = "x86_64-unknown-linux-musl";
        let url = asset_url("1.2.3", target);
        let fetcher = FakeFetcher::new(vec![
            (url.clone(), b"tampered".to_vec()),
            (format!("{url}.sha256"), sha_line(b"original", "x")),
        ]);
        let r = resolver(dir.path(), "x86_64");
        let err = r.resolve(&fetcher).unwrap_err().to_string();
        assert!(err.contains("checksum mismatch"), "{err}");
        assert!(!r.cached_path().exists());
    }

    #[test]
    fn dev_build_without_release_gets_actionable_error() {
        let dir = tempfile::tempdir().unwrap();
        let r = resolver(dir.path(), "aarch64");
        let err = r
            .resolve(&FakeFetcher::new(vec![]))
            .unwrap_err()
            .to_string();
        assert!(err.contains("dev build"), "{err}");
        assert!(err.contains("build-linux-artifacts.sh"), "{err}");
        assert!(err.contains(OVERRIDE_ENV), "{err}");
    }

    #[test]
    fn local_build_is_the_fallback_when_no_release_exists() {
        let dir = tempfile::tempdir().unwrap();
        let r = resolver(dir.path(), "x86_64");
        std::fs::create_dir_all(&r.bin_dir).unwrap();
        std::fs::write(r.local_build_path(), b"local").unwrap();
        let mut offline = FakeFetcher::new(vec![]);
        offline.offline = true;
        assert_eq!(
            r.resolve(&offline).unwrap(),
            Source::LocalBuild(r.local_build_path())
        );
    }

    #[test]
    fn override_wins_without_touching_the_network() {
        let dir = tempfile::tempdir().unwrap();
        let elf = dir.path().join("my-yokai");
        std::fs::write(&elf, b"dev").unwrap();
        let mut r = resolver(dir.path(), "aarch64");
        r.override_path = Some(elf.clone());
        let fetcher = FakeFetcher::new(vec![]);
        assert_eq!(r.resolve(&fetcher).unwrap(), Source::Override(elf));
        assert!(fetcher.calls.borrow().is_empty());

        r.override_path = Some(dir.path().join("missing"));
        assert!(r.resolve(&fetcher).is_err());
    }
}

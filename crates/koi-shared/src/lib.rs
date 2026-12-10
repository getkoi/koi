//! Code koi and yokai share outside the board: agent skill detection, release asset URLs, the
//! daily release notice, the ACP agent registry (parsing, aliases, install records and
//! launch resolution; no network), and the tryout record both binaries read at startup.

pub mod acp_agents;
pub mod agents;
pub mod notify;
pub mod registry;
pub mod tryout;

/// The GitHub repository every koi release comes from.
pub const REPO: &str = "getkoi/koi";

/// Download URL of a release asset for `version` (without the leading `v`).
pub fn release_asset_url(version: &str, asset: &str) -> String {
    format!("https://github.com/{REPO}/releases/download/v{version}/{asset}")
}

/// The skills archive each release publishes next to the binaries.
pub const SKILLS_ARCHIVE: &str = "koi-skills.tar.gz";

/// Names the skills archive `koi setup` copies from, a path or URL, in place of the release's.
pub const SKILLS_ARCHIVE_ENV: &str = "KOI_SKILLS_ARCHIVE";

#[cfg(test)]
mod tests {
    #[test]
    fn asset_urls_pin_the_version() {
        assert_eq!(
            super::release_asset_url("1.0.0-alpha.2", super::SKILLS_ARCHIVE),
            "https://github.com/getkoi/koi/releases/download/v1.0.0-alpha.2/koi-skills.tar.gz"
        );
    }
}

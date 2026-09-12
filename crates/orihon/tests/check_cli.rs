use std::fs;
use std::process::Command;

use chrono::Utc;
use orihon::artifact::{
    ArtifactArchetype, ArtifactId, ArtifactMetadata, ArtifactTheme, BundlePaths,
};
use orihon::catalog::CatalogManifest;
use orihon::preflight::validate_path;
use tempfile::TempDir;

const VALID_PROPOSAL: &str = r#"<ArtifactHeader title="Review state" kind="proposal" />

<Summary>Store review feedback as append-only JSONL.</Summary>

<Decision id="review-storage" question="Where should state live?" status="open">
The filesystem remains authoritative.
</Decision>

<Question id="storage-choice" prompt="Use JSONL?" why="Batches remain inspectable.">
  <Choice id="jsonl" value="yes">Use JSONL</Choice>
</Question>
"#;

#[test]
fn check_json_returns_structured_diagnostics_and_failure() {
    let project = artifact_bundle("<Summary>{dangerous()}</Summary>");
    let output = Command::new(env!("CARGO_BIN_EXE_orihon"))
        .args([
            "check",
            project.path().to_str().expect("UTF-8 path"),
            "--format",
            "json",
        ])
        .output()
        .expect("run orihon check");

    let diagnostics: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("JSON diagnostics");

    assert!(!output.status.success());
    assert_eq!(diagnostics[0]["rule"], "orihon/no-expression");
}

#[test]
fn check_accepts_a_valid_artifact_bundle() {
    let project = artifact_bundle(VALID_PROPOSAL);
    let output = Command::new(env!("CARGO_BIN_EXE_orihon"))
        .args(["check", project.path().to_str().expect("UTF-8 path")])
        .output()
        .expect("run orihon check");

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[cfg(unix)]
#[test]
fn check_rejects_an_asset_symlink_that_escapes_the_bundle() {
    use std::os::unix::fs::symlink;

    let project = artifact_bundle(&format!(
        "{VALID_PROPOSAL}\n![escaped](assets/escaped.png)\n"
    ));
    let outside = project.path().join("outside.png");
    fs::write(&outside, "not an image").expect("outside fixture");
    symlink(&outside, project.path().join("assets").join("escaped.png")).expect("asset symlink");
    let catalog = CatalogManifest::from_embedded().expect("generated catalog");

    let diagnostics = validate_path(project.path(), &catalog).expect("bundle preflight");

    assert!(diagnostics
        .iter()
        .any(|diagnostic| diagnostic.rule == "orihon/local-asset"));
}

fn artifact_bundle(source: &str) -> TempDir {
    let directory = TempDir::new().expect("temporary artifact");
    let paths = BundlePaths::new(directory.path());
    fs::create_dir(&paths.assets).expect("assets directory");
    fs::write(&paths.source, source).expect("artifact source");
    fs::write(&paths.feedback, "").expect("feedback log");
    let metadata = ArtifactMetadata {
        format: "orihon.artifact/v1".into(),
        id: ArtifactId::parse("check-fixture").expect("valid id"),
        title: "Check fixture".into(),
        archetype: ArtifactArchetype::Proposal,
        catalog_version: 1,
        created_at: Utc::now(),
        theme: ArtifactTheme::Dotto,
    };
    fs::write(
        &paths.metadata,
        serde_json::to_vec_pretty(&metadata).expect("metadata JSON"),
    )
    .expect("artifact metadata");
    directory
}

use std::fs;

use orihon::artifact::{
    apply_ignore, create_artifact, import_asset, init_project, preview_ignore, promote_artifact,
    ArtifactArchetype, ArtifactId, BundlePaths, DRAFTS_RELATIVE_PATH, DRAFT_IGNORE_RULE,
};
use orihon::catalog::CatalogManifest;
use orihon::preflight::validate_path;
use tempfile::TempDir;

#[test]
fn init_creates_the_draft_workspace_without_overwriting_content() {
    let project = TempDir::new().expect("temporary project");

    let first = init_project(project.path()).expect("initialize Orihon");
    let second = init_project(project.path()).expect("repeat initialization");

    assert!(first.created);
    assert!(!second.created);
    assert!(project.path().join(DRAFTS_RELATIVE_PATH).is_dir());
}

#[test]
fn new_creates_a_complete_valid_bundle() {
    let project = TempDir::new().expect("temporary project");
    init_project(project.path()).expect("initialize Orihon");
    let id = ArtifactId::parse("storage-plan").expect("valid id");

    let paths = create_artifact(
        project.path(),
        &id,
        ArtifactArchetype::PlanReview,
        "Storage migration plan",
    )
    .expect("create artifact");
    let catalog = CatalogManifest::from_embedded().expect("catalog");

    assert!(paths.metadata.is_file());
    assert!(paths.source.is_file());
    assert!(paths.feedback.is_file());
    assert!(paths.assets.is_dir());
    assert!(validate_path(&paths.root, &catalog)
        .expect("preflight")
        .is_empty());
}

#[test]
fn new_never_overwrites_an_existing_bundle() {
    let project = TempDir::new().expect("temporary project");
    init_project(project.path()).expect("initialize Orihon");
    let id = ArtifactId::parse("existing").expect("valid id");
    create_artifact(project.path(), &id, ArtifactArchetype::Proposal, "Existing")
        .expect("first artifact");

    let error = create_artifact(
        project.path(),
        &id,
        ArtifactArchetype::Proposal,
        "Replacement",
    )
    .expect_err("overwrite must fail");

    assert!(error.to_string().contains("already exists"));
}

#[test]
fn import_copies_only_the_named_file_into_assets() {
    let project = TempDir::new().expect("temporary project");
    init_project(project.path()).expect("initialize Orihon");
    let id = ArtifactId::parse("asset-test").expect("valid id");
    let bundle = create_artifact(
        project.path(),
        &id,
        ArtifactArchetype::Proposal,
        "Asset test",
    )
    .expect("artifact");
    let source = project.path().join("diagram.svg");
    fs::write(&source, "<svg />").expect("source asset");

    let imported = import_asset(&bundle, &source).expect("import asset");

    assert_eq!(imported, bundle.assets.join("diagram.svg"));
    assert_eq!(fs::read_to_string(imported).expect("asset"), "<svg />");
    assert!(source.is_file());
}

#[test]
fn import_never_overwrites_an_existing_asset() {
    let project = TempDir::new().expect("temporary project");
    init_project(project.path()).expect("initialize Orihon");
    let id = ArtifactId::parse("asset-collision").expect("valid id");
    let bundle = create_artifact(
        project.path(),
        &id,
        ArtifactArchetype::Proposal,
        "Asset collision",
    )
    .expect("artifact");
    let source = project.path().join("diagram.svg");
    fs::write(&source, "first").expect("source asset");
    import_asset(&bundle, &source).expect("first import");
    fs::write(&source, "replacement").expect("changed source");

    let error = import_asset(&bundle, &source).expect_err("overwrite must fail");

    assert!(error.to_string().contains("already exists"));
    assert_eq!(
        fs::read_to_string(bundle.assets.join("diagram.svg")).expect("asset"),
        "first"
    );
}

#[test]
fn promotion_moves_the_complete_bundle_to_the_selected_destination() {
    let project = TempDir::new().expect("temporary project");
    init_project(project.path()).expect("initialize Orihon");
    let id = ArtifactId::parse("durable").expect("valid id");
    let bundle = create_artifact(project.path(), &id, ArtifactArchetype::Proposal, "Durable")
        .expect("artifact");
    let destination = project.path().join("docs").join("reviews");

    let promoted = promote_artifact(&bundle, &destination).expect("promote artifact");

    assert_eq!(promoted, destination.join("durable"));
    assert!(!bundle.root.exists());
    assert!(BundlePaths::new(promoted).feedback.is_file());
}

#[test]
fn promotion_never_overwrites_a_selected_destination() {
    let project = TempDir::new().expect("temporary project");
    init_project(project.path()).expect("initialize Orihon");
    let id = ArtifactId::parse("durable").expect("valid id");
    let bundle = create_artifact(project.path(), &id, ArtifactArchetype::Proposal, "Durable")
        .expect("artifact");
    let parent = project.path().join("docs");
    fs::create_dir_all(parent.join("durable")).expect("existing destination");
    fs::write(parent.join("durable/keep.txt"), "keep").expect("existing content");

    let error = promote_artifact(&bundle, &parent).expect_err("overwrite must fail");

    assert!(error.to_string().contains("already exists"));
    assert_eq!(
        fs::read_to_string(parent.join("durable/keep.txt")).expect("content"),
        "keep"
    );
    assert!(bundle.root.exists());
}

#[test]
fn ignore_previews_and_applies_the_exact_draft_rule() {
    let project = TempDir::new().expect("temporary project");
    fs::write(project.path().join(".gitignore"), "target/\n").expect("gitignore");

    let preview = preview_ignore(project.path()).expect("preview");
    apply_ignore(&preview).expect("apply");

    assert_eq!(preview.added_line.as_deref(), Some(DRAFT_IGNORE_RULE));
    assert_eq!(
        fs::read_to_string(project.path().join(".gitignore")).expect("gitignore"),
        format!("target/\n{DRAFT_IGNORE_RULE}\n")
    );
}

#[test]
fn every_guided_archetype_starts_as_a_valid_artifact() {
    let catalog = CatalogManifest::from_embedded().expect("catalog");
    for (name, archetype) in [
        ("proposal-test", ArtifactArchetype::Proposal),
        ("question-test", ArtifactArchetype::QuestionDeepDive),
        ("plan-test", ArtifactArchetype::PlanReview),
        ("walkthrough-test", ArtifactArchetype::PrWalkthrough),
        ("research-test", ArtifactArchetype::ResearchBrief),
        ("freeform-test", ArtifactArchetype::Freeform),
    ] {
        let project = TempDir::new().expect("temporary project");
        init_project(project.path()).expect("initialize Orihon");
        let id = ArtifactId::parse(name).expect("valid id");
        let bundle = create_artifact(project.path(), &id, archetype, "Guided artifact")
            .expect("create archetype");
        let diagnostics = validate_path(&bundle.root, &catalog).expect("preflight");

        assert!(diagnostics.is_empty(), "{name}: {diagnostics:#?}");
    }
}

#[test]
fn title_characters_are_escaped_without_changing_metadata() {
    let project = TempDir::new().expect("temporary project");
    init_project(project.path()).expect("initialize Orihon");
    let id = ArtifactId::parse("quoted-title").expect("valid id");
    let bundle = create_artifact(
        project.path(),
        &id,
        ArtifactArchetype::Proposal,
        "Use \"A & B\"",
    )
    .expect("create artifact");
    let metadata: serde_json::Value =
        serde_json::from_slice(&fs::read(&bundle.metadata).expect("metadata"))
            .expect("metadata JSON");
    let catalog = CatalogManifest::from_embedded().expect("catalog");

    assert_eq!(metadata["title"], "Use \"A & B\"");
    assert!(validate_path(&bundle.root, &catalog)
        .expect("preflight")
        .is_empty());
}

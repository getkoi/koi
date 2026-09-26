use std::path::Path;

use chrono::{TimeZone, Utc};
use orihon::artifact::{
    ArtifactArchetype, ArtifactId, ArtifactMetadata, ArtifactTheme, BundlePaths, SourceRevision,
};
use orihon::catalog::CatalogManifest;
use orihon::diagnostic::Diagnostic;
use orihon::feedback::{
    BatchSubmitted, CommentOrigin, FeedbackEvent, FeedbackItem, SourceSpan, Target, TextQuote,
};
use orihon::fixtures::load_fixture_index;
use uuid::Uuid;

#[test]
fn artifact_id_accepts_contract_shape() {
    let id = ArtifactId::parse("state-storage").expect("valid artifact id");

    assert_eq!(id.as_str(), "state-storage");
}

#[test]
fn artifact_id_rejects_uppercase() {
    let error = ArtifactId::parse("State-Storage").expect_err("uppercase must fail");

    assert_eq!(
        error.to_string(),
        "artifact id must match [a-z][a-z0-9-]{1,62}"
    );
}

#[test]
fn bundle_paths_match_the_stable_layout() {
    let paths = BundlePaths::new("/tmp/state-storage");

    assert_eq!(
        paths,
        BundlePaths {
            root: Path::new("/tmp/state-storage").into(),
            metadata: Path::new("/tmp/state-storage/artifact.json").into(),
            source: Path::new("/tmp/state-storage/artifact.mdx").into(),
            feedback: Path::new("/tmp/state-storage/feedback.jsonl").into(),
            assets: Path::new("/tmp/state-storage/assets").into(),
        }
    );
}

#[test]
fn artifact_metadata_serializes_the_v1_identity_record() {
    let metadata = ArtifactMetadata {
        format: "orihon.artifact/v1".into(),
        id: ArtifactId::parse("state-storage").expect("valid id"),
        title: "Where should review state live?".into(),
        archetype: ArtifactArchetype::Proposal,
        catalog_version: 1,
        created_at: Utc
            .with_ymd_and_hms(2026, 9, 5, 20, 0, 0)
            .single()
            .expect("valid timestamp"),
        theme: ArtifactTheme::Dotto,
    };

    let value = serde_json::to_value(metadata).expect("serializable metadata");

    assert_eq!(value["format"], "orihon.artifact/v1");
    assert_eq!(value["archetype"], "proposal");
    assert_eq!(value["theme"], "dotto");
}

#[test]
fn artifact_metadata_rejects_retired_koi_theme() {
    let error = serde_json::from_value::<ArtifactMetadata>(serde_json::json!({
        "format": "orihon.artifact/v1",
        "id": "state-storage",
        "title": "Where should review state live?",
        "archetype": "proposal",
        "catalog_version": 1,
        "created_at": "2026-09-05T20:00:00Z",
        "theme": "koi"
    }))
    .expect_err("retired koi theme must fail");

    assert!(
        error.to_string().contains("dotto"),
        "error should name the replacement theme: {error}"
    );
}

#[test]
fn source_revision_hashes_exact_source_bytes() {
    let revision = SourceRevision::from_bytes(b"# Exact bytes\n");

    assert_eq!(
        revision.as_str(),
        "sha256:f20b8fad5d2eb6fd71573fd61b41bf9c2abcc8c108aa49ca367a21a848b5af4c"
    );
}

#[test]
fn diagnostic_serializes_agent_repair_coordinates() {
    let diagnostic = Diagnostic::new(
        "artifact.mdx",
        12,
        4,
        "orihon/no-expression",
        "JavaScript expressions are not allowed",
    );

    let value = serde_json::to_value(diagnostic).expect("serializable diagnostic");

    assert_eq!(
        value,
        serde_json::json!({
            "path": "artifact.mdx",
            "line": 12,
            "column": 4,
            "rule": "orihon/no-expression",
            "message": "JavaScript expressions are not allowed"
        })
    );
}

#[test]
fn submitted_batch_serializes_as_one_jsonl_object() {
    let event = FeedbackEvent::BatchSubmitted(BatchSubmitted {
        seq: 7,
        at: Utc
            .with_ymd_and_hms(2026, 9, 5, 20, 3, 11)
            .single()
            .expect("valid timestamp"),
        artifact_id: ArtifactId::parse("state-storage").expect("valid id"),
        batch_id: Uuid::parse_str("018e8df6-7d2f-7bcc-9db8-0d7b1a8a1a12").expect("valid uuid"),
        items: vec![FeedbackItem::Comment {
            feedback_id: Uuid::parse_str("018e8df6-7d2f-7bcc-9db8-0d7b1a8a1a13")
                .expect("valid uuid"),
            body: "The recovery path needs a failure case.".into(),
            target: Target {
                component_id: "recovery".into(),
                source_span: Some(SourceSpan {
                    start: 421,
                    end: 612,
                    line: 24,
                    column: 1,
                }),
                text_quote: Some(TextQuote {
                    exact: "A JSONL event log keeps batches inspectable.".into(),
                    prefix: "The recommendation is simple. ".into(),
                    suffix: " It also supports incremental reads.".into(),
                }),
                origin: None,
                revision: SourceRevision::from_bytes(b"source"),
            },
        }],
    });

    let line = event.to_json_line().expect("serializable event");

    assert!(line.ends_with('\n'));
    assert_eq!(line.matches('\n').count(), 1);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(line.trim()).expect("valid JSON")["type"],
        "batch_submitted"
    );
}

#[test]
fn element_origin_round_trips_on_a_historical_target() {
    let target = Target {
        component_id: "storage".into(),
        source_span: None,
        text_quote: Some(TextQuote {
            exact: "Where should state live?".into(),
            prefix: String::new(),
            suffix: String::new(),
        }),
        origin: Some(CommentOrigin::Element),
        revision: SourceRevision::from_bytes(b"source"),
    };

    let json = serde_json::to_value(&target).expect("serializable target");
    assert_eq!(json["origin"], "element");

    let restored: Target = serde_json::from_value(json).expect("deserializable target");
    assert_eq!(restored.origin, Some(CommentOrigin::Element));

    let missing: Target = serde_json::from_str(
        r#"{"component_id":"storage","revision":"sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}"#,
    )
    .expect("origin is optional");
    assert_eq!(missing.origin, None);
}

#[test]
fn generated_catalog_matches_the_rust_contract() {
    let manifest = CatalogManifest::from_embedded().expect("valid generated catalog");

    assert_eq!(manifest.format, "orihon.catalog/v1");
    assert_eq!(manifest.version, 1);
    assert_eq!(manifest.components.len(), 30);
}

#[test]
fn shared_fixture_index_is_machine_readable() {
    let index = load_fixture_index(Path::new("tests/fixtures")).expect("fixture index");

    assert_eq!(index.format, "orihon.fixtures/v1");
    assert_eq!(index.cases.len(), 19);
}

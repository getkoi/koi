use std::fs;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use axum::body::{to_bytes, Body};
use axum::http::{header, Request, StatusCode};
use futures_util::StreamExt;
use orihon::artifact::{
    create_artifact, init_project, ArtifactArchetype, ArtifactId, SourceRevision,
};
use orihon::embedded::EmbeddedReader;
use orihon::server::{
    app, bind_loopback, create_descriptor, descriptor_path, RuntimeDescriptor, ServerState,
};
use tempfile::TempDir;
use tower::ServiceExt;
use uuid::Uuid;

#[test]
fn released_reader_assets_are_embedded() {
    let index = EmbeddedReader::get("index.html").expect("embedded index");

    assert!(!index.data.is_empty());
}

#[tokio::test]
async fn health_identifies_the_exact_server_process() {
    let fixture = server_fixture();
    let response = app(fixture.state.clone())
        .oneshot(
            Request::builder()
                .uri("/v1/health")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    let body = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body");
    let health: serde_json::Value = serde_json::from_slice(&body).expect("health JSON");

    assert_eq!(health["instance_id"], fixture.state.instance_id.to_string());
    assert_eq!(health["pid"], std::process::id());
}

#[tokio::test]
async fn source_endpoint_returns_exact_bytes_and_revision() {
    let fixture = server_fixture();
    let response = app(fixture.state.clone())
        .oneshot(
            Request::builder()
                .uri("/v1/artifacts/server-test/source")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    let revision = response
        .headers()
        .get("x-orihon-revision")
        .expect("revision")
        .to_str()
        .expect("header text")
        .to_owned();
    let body = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body");

    assert_eq!(
        body.as_ref(),
        fs::read(&fixture.state.bundle.source).expect("source")
    );
    assert_eq!(revision, SourceRevision::from_bytes(&body).as_str());
}

#[tokio::test]
async fn reader_hashed_assets_are_served_from_the_embed() {
    let fixture = server_fixture();
    let js = EmbeddedReader::iter()
        .find(|path| path.starts_with("assets/") && path.ends_with(".js"))
        .expect("embedded javascript");
    let css = EmbeddedReader::iter()
        .find(|path| path.starts_with("assets/") && path.ends_with(".css"))
        .expect("embedded stylesheet");
    let router = app(fixture.state);

    let script = router
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/{js}"))
                .body(Body::empty())
                .expect("js request"),
        )
        .await
        .expect("js response");
    let stylesheet = router
        .oneshot(
            Request::builder()
                .uri(format!("/{css}"))
                .body(Body::empty())
                .expect("css request"),
        )
        .await
        .expect("css response");

    assert_eq!(script.status(), StatusCode::OK);
    assert!(script
        .headers()
        .get(header::CONTENT_TYPE)
        .expect("js type")
        .to_str()
        .expect("js type text")
        .contains("javascript"));
    assert_eq!(stylesheet.status(), StatusCode::OK);
    assert!(stylesheet
        .headers()
        .get(header::CONTENT_TYPE)
        .expect("css type")
        .to_str()
        .expect("css type text")
        .contains("css"));
}

#[tokio::test]
async fn favicon_is_served_for_browser_default_and_linked_icon() {
    let fixture = server_fixture();
    let router = app(fixture.state);
    let ico = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/favicon.ico")
                .body(Body::empty())
                .expect("ico request"),
        )
        .await
        .expect("ico response");
    let svg = router
        .oneshot(
            Request::builder()
                .uri("/favicon.svg")
                .body(Body::empty())
                .expect("svg request"),
        )
        .await
        .expect("svg response");

    assert_eq!(ico.status(), StatusCode::OK);
    assert_eq!(svg.status(), StatusCode::OK);
}

#[tokio::test]
async fn bundle_local_assets_are_served_without_path_escape() {
    let fixture = server_fixture();
    fs::write(fixture.state.bundle.assets.join("diagram.svg"), "<svg />").expect("asset");
    let router = app(fixture.state);
    let asset = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/assets/diagram.svg")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("asset response");
    let escape = router
        .oneshot(
            Request::builder()
                .uri("/assets/../artifact.mdx")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("escape response");

    assert_eq!(asset.status(), StatusCode::OK);
    assert_eq!(escape.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn browser_requests_from_other_origins_are_rejected() {
    let fixture = server_fixture();
    let response = app(fixture.state)
        .oneshot(
            Request::builder()
                .uri("/v1/health")
                .header(header::ORIGIN, "https://example.com")
                .header(header::HOST, "127.0.0.1:1234")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");

    assert_eq!(response.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn submitted_drafts_become_one_atomic_feedback_event() {
    let fixture = server_fixture();
    let response = app(fixture.state.clone())
        .oneshot(batch_request())
        .await
        .expect("response");

    let lines = fs::read_to_string(&fixture.state.bundle.feedback)
        .expect("feedback")
        .lines()
        .count();

    assert_eq!(response.status(), StatusCode::CREATED);
    assert_eq!(lines, 1);
}

#[tokio::test]
async fn resolving_a_comment_appends_a_comment_resolved_event() {
    let fixture = server_fixture();
    let router = app(fixture.state.clone());
    let submitted = router
        .clone()
        .oneshot(batch_request())
        .await
        .expect("batch");
    let body = to_bytes(submitted.into_body(), usize::MAX)
        .await
        .expect("body");
    let event: serde_json::Value = serde_json::from_slice(&body).expect("batch JSON");
    let feedback_id = event["items"][0]["feedback_id"]
        .as_str()
        .expect("feedback id")
        .to_owned();

    let response = router
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/artifacts/server-test/resolutions")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({ "feedback_id": feedback_id }).to_string(),
                ))
                .expect("resolve request"),
        )
        .await
        .expect("response");
    let resolved = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("resolved body");
    let value: serde_json::Value = serde_json::from_slice(&resolved).expect("resolved JSON");

    assert_eq!(value["type"], "comment_resolved");
    assert_eq!(value["feedback_id"], feedback_id);
    assert_eq!(
        fs::read_to_string(&fixture.state.bundle.feedback)
            .expect("feedback")
            .lines()
            .count(),
        2
    );
}

#[tokio::test]
async fn sse_resume_starts_after_the_last_feedback_sequence() {
    let fixture = server_fixture();
    let router = app(fixture.state.clone());
    router
        .clone()
        .oneshot(batch_request())
        .await
        .expect("first batch");
    router
        .clone()
        .oneshot(batch_request())
        .await
        .expect("second batch");
    let response = router
        .oneshot(
            Request::builder()
                .uri("/v1/artifacts/server-test/events")
                .header("last-event-id", "1")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("SSE response");
    let mut stream = response.into_body().into_data_stream();
    let frame = tokio::time::timeout(std::time::Duration::from_secs(1), stream.next())
        .await
        .expect("SSE frame")
        .expect("stream item")
        .expect("frame bytes");
    let text = String::from_utf8_lossy(&frame);

    assert!(text.contains("id: 2"), "{text}");
    assert!(text.contains("event: feedback_submitted"), "{text}");
}

#[test]
fn descriptor_creation_is_atomic_and_never_overwrites() {
    let runtime = TempDir::new().expect("runtime");
    let project = TempDir::new().expect("project");
    let id = ArtifactId::parse("server-test").expect("id");
    let path = descriptor_path(runtime.path(), project.path(), &id).expect("descriptor path");
    let descriptor = RuntimeDescriptor {
        artifact_id: id,
        pid: 42,
        port: 51837,
        instance_id: Uuid::now_v7(),
        source_revision: SourceRevision::from_bytes(b"source"),
    };

    create_descriptor(&path, &descriptor).expect("first descriptor");
    let error = create_descriptor(&path, &descriptor).expect_err("overwrite must fail");

    assert!(error.to_string().contains("already exists"));
}

#[tokio::test]
async fn loopback_bind_is_localhost_only() {
    let (ipv4, ipv6) = bind_loopback().await.expect("loopback bind");
    let ipv4_addr = ipv4.local_addr().expect("ipv4 address");
    assert_eq!(ipv4_addr.ip(), IpAddr::V4(Ipv4Addr::LOCALHOST));
    if let Some(ipv6) = ipv6 {
        let ipv6_addr = ipv6.local_addr().expect("ipv6 address");
        assert_eq!(ipv6_addr.ip(), IpAddr::V6(Ipv6Addr::LOCALHOST));
        assert_eq!(ipv6_addr.port(), ipv4_addr.port());
    }
}

#[test]
fn concurrent_descriptor_creation_has_one_winner() {
    let runtime = TempDir::new().expect("runtime");
    let project = TempDir::new().expect("project");
    let id = ArtifactId::parse("server-test").expect("id");
    let path = descriptor_path(runtime.path(), project.path(), &id).expect("descriptor path");
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let attempts = [41, 42].map(|pid| {
        let path = path.clone();
        let id = id.clone();
        let barrier = barrier.clone();
        std::thread::spawn(move || {
            let descriptor = RuntimeDescriptor {
                artifact_id: id,
                pid,
                port: 51837,
                instance_id: Uuid::now_v7(),
                source_revision: SourceRevision::from_bytes(b"source"),
            };
            barrier.wait();
            create_descriptor(&path, &descriptor)
        })
    });
    let wins = attempts
        .into_iter()
        .map(|attempt| attempt.join().expect("descriptor thread"))
        .filter(Result::is_ok)
        .count();

    // Advisory locking is deliberately absent; atomic creation selects one writer,
    // while open still retains the accepted race between stale cleanup and process start.
    assert_eq!(wins, 1);
}

struct ServerFixture {
    _project: TempDir,
    state: ServerState,
}

fn server_fixture() -> ServerFixture {
    let project = TempDir::new().expect("project");
    init_project(project.path()).expect("init");
    let id = ArtifactId::parse("server-test").expect("id");
    let bundle = create_artifact(
        project.path(),
        &id,
        ArtifactArchetype::Proposal,
        "Server test",
    )
    .expect("artifact");
    let state = ServerState::new(bundle, id, Uuid::now_v7()).expect("server state");
    ServerFixture {
        _project: project,
        state,
    }
}

fn batch_request() -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri("/v1/artifacts/server-test/batches")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            serde_json::json!({
                "items": [
                    {
                        "kind": "comment",
                        "body": "Clarify this risk.",
                        "target": {
                            "component_id": "server-test-decision",
                            "revision": "sha256:0000000000000000000000000000000000000000000000000000000000000000"
                        }
                    },
                    {
                        "kind": "response",
                        "question_id": "server-test-question",
                        "value": "continue"
                    }
                ]
            })
            .to_string(),
        ))
        .expect("batch request")
}

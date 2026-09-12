//! Loopback-only reader service and runtime descriptor lifecycle.

use std::convert::Infallible;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::extract::{Path as AxumPath, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, Request, StatusCode, Uri};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use directories::ProjectDirs;
use futures_util::{stream, StreamExt};
use notify::{RecursiveMode, Watcher};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;
use tokio::sync::{broadcast, Mutex, Notify, RwLock};
use tokio_stream::wrappers::BroadcastStream;
use uuid::Uuid;

use crate::artifact::{draft_bundle, ArtifactId, BundlePaths, SourceRevision};
use crate::catalog::CatalogManifest;
use crate::embedded::EmbeddedReader;
use crate::feedback::{DraftFeedbackItem, FeedbackEvent, FeedbackStore};
use crate::preflight::validate_path;

/// Process discovery record stored outside the worktree.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeDescriptor {
    /// Artifact served by the process.
    pub artifact_id: ArtifactId,
    /// Operating-system process ID.
    pub pid: u32,
    /// Loopback port.
    pub port: u16,
    /// Random identity that prevents PID-reuse confusion.
    pub instance_id: Uuid,
    /// Source revision at descriptor creation.
    pub source_revision: SourceRevision,
}

/// Immutable service state for one artifact.
#[derive(Clone, Debug)]
pub struct ServerState {
    /// Complete artifact bundle.
    pub bundle: BundlePaths,
    /// Artifact identity.
    pub artifact_id: ArtifactId,
    /// Random server-process identity.
    pub instance_id: Uuid,
    shutdown: Arc<Notify>,
    feedback: Arc<Mutex<FeedbackStore>>,
    events: broadcast::Sender<LiveEvent>,
    source: Arc<RwLock<SourceSnapshot>>,
    diagnostics: Arc<RwLock<Vec<crate::diagnostic::Diagnostic>>>,
}

#[derive(Clone, Debug)]
struct SourceSnapshot {
    bytes: Vec<u8>,
    revision: SourceRevision,
}

impl ServerState {
    /// Creates state for one server process.
    ///
    /// # Errors
    ///
    /// Returns a feedback error when the existing JSONL log is invalid.
    pub fn new(
        bundle: BundlePaths,
        artifact_id: ArtifactId,
        instance_id: Uuid,
    ) -> Result<Self, ServerError> {
        let feedback = FeedbackStore::open(&bundle.feedback)?;
        let bytes = fs::read(&bundle.source)?;
        let source = SourceSnapshot {
            revision: SourceRevision::from_bytes(&bytes),
            bytes,
        };
        let (events, _) = broadcast::channel(128);
        Ok(Self {
            bundle,
            artifact_id,
            instance_id,
            shutdown: Arc::new(Notify::new()),
            feedback: Arc::new(Mutex::new(feedback)),
            events,
            source: Arc::new(RwLock::new(source)),
            diagnostics: Arc::new(RwLock::new(Vec::new())),
        })
    }

    fn shutdown_notifier(&self) -> Arc<Notify> {
        self.shutdown.clone()
    }
}

#[derive(Clone, Debug)]
struct LiveEvent {
    id: String,
    event_type: &'static str,
    data: String,
}

#[derive(Deserialize, Serialize)]
struct Health {
    artifact_id: ArtifactId,
    pid: u32,
    instance_id: Uuid,
}

/// Builds the loopback application router.
pub fn app(state: ServerState) -> Router {
    Router::new()
        .route("/v1/health", get(health))
        .route("/v1/stop", post(stop))
        .route("/v1/artifacts/{id}/source", get(source))
        .route("/v1/artifacts/{id}/diagnostics", get(diagnostics))
        .route("/v1/artifacts/{id}/feedback", get(feedback))
        .route("/v1/artifacts/{id}/batches", post(submit_batch))
        .route("/v1/artifacts/{id}/replies", post(submit_reply))
        .route("/v1/artifacts/{id}/resolutions", post(resolve_comment))
        .route("/v1/artifacts/{id}/events", get(events))
        .route("/assets/{*path}", get(bundle_asset))
        .fallback(get(static_asset))
        .layer(middleware::from_fn(security_headers))
        .layer(middleware::from_fn(reject_cross_origin))
        .with_state(state)
}

async fn security_headers(request: Request<Body>, next: Next) -> Response {
    let mut response = next.run(request).await;
    response.headers_mut().insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; font-src 'self'; img-src 'self' data:; connect-src 'self'; frame-ancestors 'none'",
        ),
    );
    response.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

#[derive(Deserialize)]
struct Since {
    #[serde(default)]
    since: u64,
}

#[derive(Deserialize)]
struct BatchRequest {
    items: Vec<DraftFeedbackItem>,
}

#[derive(Deserialize)]
struct ReplyRequest {
    comment_id: Uuid,
    body: String,
}

#[derive(Deserialize)]
struct ResolveRequest {
    feedback_id: Uuid,
}

async fn feedback(
    State(state): State<ServerState>,
    AxumPath(id): AxumPath<String>,
    Query(query): Query<Since>,
) -> Response {
    if id != state.artifact_id.as_str() {
        return StatusCode::NOT_FOUND.into_response();
    }
    Json(state.feedback.lock().await.events_since(query.since)).into_response()
}

async fn submit_batch(
    State(state): State<ServerState>,
    AxumPath(id): AxumPath<String>,
    Json(request): Json<BatchRequest>,
) -> Response {
    if id != state.artifact_id.as_str() {
        return StatusCode::NOT_FOUND.into_response();
    }
    if let Err(message) = validate_drafts(&request.items) {
        return (StatusCode::BAD_REQUEST, message).into_response();
    }
    let event = match state
        .feedback
        .lock()
        .await
        .submit_batch(state.artifact_id.clone(), request.items)
    {
        Ok(event) => event,
        Err(error) => {
            return (StatusCode::BAD_REQUEST, error.to_string()).into_response();
        }
    };
    if let Ok(live) = feedback_live_event(&event) {
        let _ = state.events.send(live);
    }
    (StatusCode::CREATED, Json(event)).into_response()
}

async fn submit_reply(
    State(state): State<ServerState>,
    AxumPath(id): AxumPath<String>,
    Json(request): Json<ReplyRequest>,
) -> Response {
    if id != state.artifact_id.as_str() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let event = match state.feedback.lock().await.reply_to_comment(
        state.artifact_id.clone(),
        request.comment_id,
        request.body,
    ) {
        Ok(event) => event,
        Err(error) => {
            return (StatusCode::BAD_REQUEST, error.to_string()).into_response();
        }
    };
    if let Ok(live) = feedback_live_event(&event) {
        let _ = state.events.send(live);
    }
    (StatusCode::CREATED, Json(event)).into_response()
}

async fn resolve_comment(
    State(state): State<ServerState>,
    AxumPath(id): AxumPath<String>,
    Json(request): Json<ResolveRequest>,
) -> Response {
    if id != state.artifact_id.as_str() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let event = match state
        .feedback
        .lock()
        .await
        .resolve_comment(state.artifact_id.clone(), request.feedback_id)
    {
        Ok(event) => event,
        Err(error) => {
            return (StatusCode::BAD_REQUEST, error.to_string()).into_response();
        }
    };
    if let Ok(live) = feedback_live_event(&event) {
        let _ = state.events.send(live);
    }
    (StatusCode::CREATED, Json(event)).into_response()
}

async fn events(
    State(state): State<ServerState>,
    AxumPath(id): AxumPath<String>,
    headers: HeaderMap,
) -> Response {
    if id != state.artifact_id.as_str() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let cursor = headers
        .get("last-event-id")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0);
    let history = state
        .feedback
        .lock()
        .await
        .events_since(cursor)
        .into_iter()
        .filter_map(|event| feedback_live_event(&event).ok())
        .map(Ok::<_, Infallible>);
    let live = BroadcastStream::new(state.events.subscribe())
        .filter_map(|event| async move { event.ok().map(Ok::<_, Infallible>) });
    let stream = stream::iter(history).chain(live).map(|event| {
        event.map(|event| {
            Event::default()
                .id(event.id)
                .event(event.event_type)
                .data(event.data)
        })
    });
    Sse::new(stream)
        .keep_alive(KeepAlive::new().interval(Duration::from_secs(10)))
        .into_response()
}

fn validate_drafts(items: &[DraftFeedbackItem]) -> Result<(), &'static str> {
    if items.is_empty() {
        return Err("feedback batch must contain at least one item");
    }
    for item in items {
        match item {
            DraftFeedbackItem::Comment { body, target } => {
                if body.trim().is_empty() || target.component_id.trim().is_empty() {
                    return Err("comments require a body and component target");
                }
                if target
                    .source_span
                    .as_ref()
                    .is_some_and(|span| span.start > span.end || span.line == 0 || span.column == 0)
                {
                    return Err("comment source spans are invalid");
                }
                if target
                    .text_quote
                    .as_ref()
                    .is_some_and(|quote| quote.exact.is_empty())
                {
                    return Err("selected-text comments require an exact quote");
                }
            }
            DraftFeedbackItem::Response { question_id, .. } => {
                if question_id.trim().is_empty() {
                    return Err("responses require a question ID");
                }
            }
        }
    }
    Ok(())
}

fn feedback_live_event(event: &FeedbackEvent) -> Result<LiveEvent, serde_json::Error> {
    Ok(LiveEvent {
        id: event.seq().to_string(),
        event_type: match event {
            FeedbackEvent::AgentReplied(_) => "agent_replied",
            FeedbackEvent::CommentResolved(_) => "comment_resolved",
            _ => "feedback_submitted",
        },
        data: serde_json::to_string(event)?,
    })
}

async fn stop(State(state): State<ServerState>) -> StatusCode {
    let _ = state.events.send(LiveEvent {
        id: "stop".to_owned(),
        event_type: "server_stopping",
        data: "{}".to_owned(),
    });
    state.shutdown.notify_waiters();
    StatusCode::ACCEPTED
}

async fn health(State(state): State<ServerState>) -> Json<Health> {
    Json(Health {
        artifact_id: state.artifact_id,
        pid: std::process::id(),
        instance_id: state.instance_id,
    })
}

async fn source(State(state): State<ServerState>, AxumPath(id): AxumPath<String>) -> Response {
    if id != state.artifact_id.as_str() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let snapshot = state.source.read().await;
    let mut response = Response::new(Body::from(snapshot.bytes.clone()));
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/mdx; charset=utf-8"),
    );
    if let Ok(value) = HeaderValue::from_str(snapshot.revision.as_str()) {
        response.headers_mut().insert("x-orihon-revision", value);
    }
    response
}

async fn diagnostics(State(state): State<ServerState>, AxumPath(id): AxumPath<String>) -> Response {
    if id != state.artifact_id.as_str() {
        return StatusCode::NOT_FOUND.into_response();
    }
    Json(state.diagnostics.read().await.clone()).into_response()
}

async fn static_asset(uri: Uri) -> Response {
    let requested = uri.path().trim_start_matches('/');
    let path = if requested.is_empty() {
        "index.html"
    } else if requested == "favicon.ico" {
        "favicon.svg"
    } else {
        requested
    };
    if let Some(response) = embedded_file(path) {
        return response;
    }
    if Path::new(path).extension().is_none() {
        if let Some(response) = embedded_file("index.html") {
            return response;
        }
    }
    StatusCode::NOT_FOUND.into_response()
}

fn embedded_file(path: &str) -> Option<Response> {
    let asset = EmbeddedReader::get(path)?;
    let content_type = mime_guess::from_path(path).first_or_octet_stream();
    Some(
        (
            [(header::CONTENT_TYPE, content_type.as_ref())],
            asset.data.into_owned(),
        )
            .into_response(),
    )
}

async fn bundle_asset(
    State(state): State<ServerState>,
    AxumPath(path): AxumPath<String>,
) -> Response {
    // Vite emits hashed JS/CSS under /assets/; artifact files share that prefix.
    // Serve the embedded reader file when present so the shell can load.
    if let Some(response) = embedded_file(&format!("assets/{path}")) {
        return response;
    }
    let relative = Path::new(&path);
    if relative.is_absolute()
        || !relative
            .components()
            .all(|component| matches!(component, std::path::Component::Normal(_)))
    {
        return StatusCode::NOT_FOUND.into_response();
    }
    let Ok(root) = state.bundle.assets.canonicalize() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let candidate = state.bundle.assets.join(relative);
    let Ok(canonical) = candidate.canonicalize() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if !canonical.starts_with(root) {
        return StatusCode::NOT_FOUND.into_response();
    }
    match fs::read(&canonical) {
        Ok(bytes) => (
            [(
                header::CONTENT_TYPE,
                mime_guess::from_path(&canonical)
                    .first_or_octet_stream()
                    .as_ref(),
            )],
            bytes,
        )
            .into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn reject_cross_origin(request: Request<Body>, next: Next) -> Response {
    if let Some(origin) = request.headers().get(header::ORIGIN) {
        let host = request
            .headers()
            .get(header::HOST)
            .and_then(|value| value.to_str().ok());
        let allowed = origin
            .to_str()
            .ok()
            .zip(host)
            .is_some_and(|(origin, host)| origin == format!("http://{host}"));
        if !allowed {
            return StatusCode::FORBIDDEN.into_response();
        }
    }
    next.run(request).await
}

/// Resolves the process-state directory.
///
/// `ORIHON_RUNTIME_DIR` is an explicit test and controlled-environment override.
///
/// # Errors
///
/// Returns [`ServerError`] when no platform cache directory is available.
pub fn runtime_directory() -> Result<PathBuf, ServerError> {
    if let Some(path) = env::var_os("ORIHON_RUNTIME_DIR") {
        return Ok(PathBuf::from(path));
    }
    ProjectDirs::from("dev", "koi", "orihon")
        .map(|directories| directories.cache_dir().join("runtime"))
        .ok_or(ServerError::NoRuntimeDirectory)
}

/// Builds the collision-resistant descriptor path for a canonical project and artifact.
///
/// # Errors
///
/// Returns [`ServerError`] if the project path cannot be canonicalized.
pub fn descriptor_path(
    runtime: &Path,
    project: &Path,
    artifact_id: &ArtifactId,
) -> Result<PathBuf, ServerError> {
    let canonical = project.canonicalize()?;
    let digest = hex::encode(Sha256::digest(canonical.to_string_lossy().as_bytes()));
    Ok(runtime.join(format!("{digest}-{}.json", artifact_id.as_str())))
}

/// Atomically creates a complete descriptor without replacing an existing one.
///
/// # Errors
///
/// Returns [`ServerError`] for serialization, I/O, or an existing descriptor.
pub fn create_descriptor(path: &Path, descriptor: &RuntimeDescriptor) -> Result<(), ServerError> {
    let parent = path
        .parent()
        .ok_or_else(|| ServerError::InvalidDescriptorPath(path.into()))?;
    fs::create_dir_all(parent)?;
    let temporary = parent.join(format!(".{}.tmp", descriptor.instance_id));
    let bytes = serde_json::to_vec_pretty(descriptor)?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    let write_result = file.write_all(&bytes).and_then(|()| file.sync_all());
    if let Err(error) = write_result {
        drop(file);
        let _ = fs::remove_file(&temporary);
        return Err(error.into());
    }
    drop(file);
    let link_result = fs::hard_link(&temporary, path);
    let _ = fs::remove_file(&temporary);
    link_result.map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            ServerError::DescriptorExists(path.into())
        } else {
            ServerError::Io(error)
        }
    })
}

/// Reads a complete runtime descriptor.
///
/// # Errors
///
/// Returns [`ServerError`] for I/O or invalid JSON.
pub fn read_descriptor(path: &Path) -> Result<RuntimeDescriptor, ServerError> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}

/// Removes a descriptor only when it still belongs to the expected process instance.
///
/// # Errors
///
/// Returns [`ServerError`] if an existing descriptor cannot be read or removed.
pub fn remove_descriptor_if_instance(path: &Path, instance_id: Uuid) -> Result<bool, ServerError> {
    let descriptor = match read_descriptor(path) {
        Ok(descriptor) => descriptor,
        Err(ServerError::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(false);
        }
        Err(error) => return Err(error),
    };
    if descriptor.instance_id != instance_id {
        return Ok(false);
    }
    fs::remove_file(path)?;
    Ok(true)
}

fn update_descriptor_revision(
    path: &Path,
    instance_id: Uuid,
    revision: SourceRevision,
) -> Result<(), ServerError> {
    let mut descriptor = read_descriptor(path)?;
    if descriptor.instance_id != instance_id {
        return Ok(());
    }
    descriptor.source_revision = revision;
    let parent = path
        .parent()
        .ok_or_else(|| ServerError::InvalidDescriptorPath(path.into()))?;
    let temporary = parent.join(format!(".{instance_id}.update"));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    let result = file
        .write_all(&serde_json::to_vec_pretty(&descriptor)?)
        .and_then(|()| file.sync_all());
    if let Err(error) = result {
        drop(file);
        let _ = fs::remove_file(&temporary);
        return Err(error.into());
    }
    drop(file);
    fs::rename(&temporary, path)?;
    Ok(())
}

fn watch_bundle(
    state: ServerState,
    catalog: CatalogManifest,
    descriptor_path: PathBuf,
) -> Result<tokio::task::JoinHandle<()>, ServerError> {
    let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        let _ = sender.send(event);
    })?;
    watcher.watch(&state.bundle.source, RecursiveMode::NonRecursive)?;
    watcher.watch(&state.bundle.assets, RecursiveMode::Recursive)?;

    Ok(tokio::spawn(async move {
        let _watcher = watcher;
        while let Some(event) = receiver.recv().await {
            if event.is_err() {
                continue;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
            while receiver.try_recv().is_ok() {}

            let diagnostics = match validate_path(&state.bundle.root, &catalog) {
                Ok(diagnostics) => diagnostics,
                Err(error) => vec![crate::diagnostic::Diagnostic::new(
                    state.bundle.source.display().to_string(),
                    1,
                    1,
                    "orihon/source-read",
                    error.to_string(),
                )],
            };
            if !diagnostics.is_empty() {
                *state.diagnostics.write().await = diagnostics;
                continue;
            }
            state.diagnostics.write().await.clear();
            let Ok(bytes) = fs::read(&state.bundle.source) else {
                continue;
            };
            let revision = SourceRevision::from_bytes(&bytes);
            {
                let mut snapshot = state.source.write().await;
                if snapshot.revision != revision {
                    *snapshot = SourceSnapshot {
                        bytes,
                        revision: revision.clone(),
                    };
                }
            }
            let _ =
                update_descriptor_revision(&descriptor_path, state.instance_id, revision.clone());
            let data = serde_json::json!({
                "artifact_id": state.artifact_id,
                "revision": revision,
            })
            .to_string();
            let _ = state.events.send(LiveEvent {
                id: format!("revision:{}", revision.as_str()),
                event_type: "revision_changed",
                data,
            });
        }
    }))
}

/// Result of opening or reusing an artifact server.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OpenResult {
    /// Local reader URL.
    pub url: String,
    /// Whether an already healthy process was reused.
    pub reused: bool,
}

/// Runs one artifact server until explicit stop or process interruption.
///
/// # Errors
///
/// Returns [`ServerError`] when preflight, binding, descriptor creation, or serving fails.
pub async fn serve_artifact(repo: &Path, artifact_id: &ArtifactId) -> Result<(), ServerError> {
    let repo = repo.canonicalize()?;
    let bundle = draft_bundle(&repo, artifact_id);
    let catalog = CatalogManifest::from_embedded()
        .map_err(|error| ServerError::Preflight(error.to_string()))?;
    let diagnostics = validate_path(&bundle.root, &catalog)
        .map_err(|error| ServerError::Preflight(error.to_string()))?;
    if !diagnostics.is_empty() {
        return Err(ServerError::Preflight(format!(
            "artifact has {} validation diagnostic(s)",
            diagnostics.len()
        )));
    }

    let (ipv4, ipv6) = bind_loopback().await?;
    let port = ipv4.local_addr()?.port();
    let instance_id = Uuid::now_v7();
    let source = fs::read(&bundle.source)?;
    let runtime = runtime_directory()?;
    let path = descriptor_path(&runtime, &repo, artifact_id)?;
    let descriptor = RuntimeDescriptor {
        artifact_id: artifact_id.clone(),
        pid: std::process::id(),
        port,
        instance_id,
        source_revision: SourceRevision::from_bytes(&source),
    };
    create_descriptor(&path, &descriptor)?;

    let state = ServerState::new(bundle, artifact_id.clone(), instance_id)?;
    let watcher = watch_bundle(state.clone(), catalog, path.clone())?;
    let result = serve_loopback(ipv4, ipv6, state).await;
    watcher.abort();
    let _ = remove_descriptor_if_instance(&path, instance_id);
    result.map_err(ServerError::Io)
}

/// Binds IPv4 loopback and, when the OS allows it, IPv6 loopback on the same port.
///
/// Never binds a non-loopback address.
pub async fn bind_loopback(
) -> std::io::Result<(tokio::net::TcpListener, Option<tokio::net::TcpListener>)> {
    let ipv4 = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let port = ipv4.local_addr()?.port();
    let ipv6 = tokio::net::TcpListener::bind((Ipv6Addr::LOCALHOST, port))
        .await
        .ok();
    Ok((ipv4, ipv6))
}

async fn serve_loopback(
    ipv4: tokio::net::TcpListener,
    ipv6: Option<tokio::net::TcpListener>,
    state: ServerState,
) -> std::io::Result<()> {
    let shutdown = state.shutdown_notifier();
    let ipv4_server = axum::serve(ipv4, app(state.clone())).with_graceful_shutdown({
        let shutdown = shutdown.clone();
        async move {
            shutdown.notified().await;
        }
    });
    match ipv6 {
        Some(ipv6) => {
            let ipv6_server = axum::serve(ipv6, app(state)).with_graceful_shutdown({
                let shutdown = shutdown.clone();
                async move {
                    shutdown.notified().await;
                }
            });
            tokio::select! {
                result = ipv4_server => result,
                result = ipv6_server => result,
            }
        }
        None => ipv4_server.await,
    }
}

/// Starts a background server or reuses the exact healthy descriptor instance.
///
/// # Errors
///
/// Returns [`ServerError`] when the process cannot start or become healthy.
pub async fn open_artifact(
    repo: &Path,
    artifact_id: &ArtifactId,
) -> Result<OpenResult, ServerError> {
    let repo = repo.canonicalize()?;
    let runtime = runtime_directory()?;
    let path = descriptor_path(&runtime, &repo, artifact_id)?;
    if let Some(result) = reusable_descriptor(&path, artifact_id).await? {
        return Ok(result);
    }

    if path.exists() {
        fs::remove_file(&path)?;
    }
    let bundle = draft_bundle(&repo, artifact_id);
    let catalog = CatalogManifest::from_embedded()
        .map_err(|error| ServerError::Preflight(error.to_string()))?;
    let diagnostics = validate_path(&bundle.root, &catalog)
        .map_err(|error| ServerError::Preflight(error.to_string()))?;
    if !diagnostics.is_empty() {
        return Err(ServerError::Preflight(format!(
            "artifact has {} validation diagnostic(s); run `orihon check {}`",
            diagnostics.len(),
            bundle.root.display()
        )));
    }
    let executable = env::current_exe()?;
    Command::new(executable)
        .arg("--repo")
        .arg(&repo)
        .arg("serve")
        .arg(artifact_id.as_str())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;

    for _ in 0..50 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        if let Some(mut result) = reusable_descriptor(&path, artifact_id).await? {
            result.reused = false;
            return Ok(result);
        }
    }
    Err(ServerError::StartupTimeout)
}

/// Requests graceful stop and removes stale runtime state when no matching server exists.
///
/// # Errors
///
/// Returns [`ServerError`] for descriptor or HTTP failures.
pub async fn stop_artifact(repo: &Path, artifact_id: &ArtifactId) -> Result<bool, ServerError> {
    let repo = repo.canonicalize()?;
    let path = descriptor_path(&runtime_directory()?, &repo, artifact_id)?;
    let descriptor = match read_descriptor(&path) {
        Ok(descriptor) => descriptor,
        Err(ServerError::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(false);
        }
        Err(_) => {
            let _ = fs::remove_file(path);
            return Ok(false);
        }
    };
    if !descriptor_matches(&descriptor, artifact_id).await {
        let _ = remove_descriptor_if_instance(&path, descriptor.instance_id);
        return Ok(false);
    }

    let client = reqwest::Client::new();
    client
        .post(format!("http://127.0.0.1:{}/v1/stop", descriptor.port))
        .send()
        .await?
        .error_for_status()?;
    for _ in 0..30 {
        if !path.exists() {
            return Ok(true);
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let _ = remove_descriptor_if_instance(&path, descriptor.instance_id);
    Ok(true)
}

/// Returns the exact healthy descriptor for an already-open artifact.
///
/// # Errors
///
/// Returns [`ServerError`] when no matching healthy process is available.
pub async fn running_descriptor(
    repo: &Path,
    artifact_id: &ArtifactId,
) -> Result<RuntimeDescriptor, ServerError> {
    let repo = repo.canonicalize()?;
    let path = descriptor_path(&runtime_directory()?, &repo, artifact_id)?;
    match read_descriptor(&path) {
        Ok(descriptor) if descriptor_matches(&descriptor, artifact_id).await => Ok(descriptor),
        Ok(_) => Err(ServerError::NotRunning),
        Err(ServerError::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
            Err(ServerError::NotRunning)
        }
        Err(error) => Err(error),
    }
}

async fn reusable_descriptor(
    path: &Path,
    artifact_id: &ArtifactId,
) -> Result<Option<OpenResult>, ServerError> {
    let descriptor = match read_descriptor(path) {
        Ok(descriptor) => descriptor,
        Err(ServerError::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(None);
        }
        Err(_) => return Ok(None),
    };
    if !descriptor_matches(&descriptor, artifact_id).await {
        return Ok(None);
    }
    Ok(Some(OpenResult {
        url: format!(
            "http://127.0.0.1:{}/?artifact={}",
            descriptor.port,
            artifact_id.as_str()
        ),
        reused: true,
    }))
}

async fn descriptor_matches(descriptor: &RuntimeDescriptor, artifact_id: &ArtifactId) -> bool {
    if &descriptor.artifact_id != artifact_id {
        return false;
    }
    let response = reqwest::Client::new()
        .get(format!("http://127.0.0.1:{}/v1/health", descriptor.port))
        .timeout(Duration::from_millis(500))
        .send()
        .await;
    let Ok(response) = response else {
        return false;
    };
    let Ok(health) = response.json::<Health>().await else {
        return false;
    };
    health.instance_id == descriptor.instance_id
        && health.pid == descriptor.pid
        && health.artifact_id == descriptor.artifact_id
}

/// Reader service and descriptor failure.
#[derive(Debug, Error)]
pub enum ServerError {
    /// A filesystem or socket operation failed.
    #[error("Orihon server I/O failed: {0}")]
    Io(#[from] std::io::Error),
    /// Runtime descriptor JSON is malformed.
    #[error("runtime descriptor is invalid: {0}")]
    Json(#[from] serde_json::Error),
    /// The platform has no suitable per-user cache path.
    #[error("could not determine a per-user runtime directory")]
    NoRuntimeDirectory,
    /// The descriptor has no parent directory.
    #[error("invalid runtime descriptor path: {}", .0.display())]
    InvalidDescriptorPath(PathBuf),
    /// Another process won atomic descriptor creation.
    #[error("runtime descriptor already exists: {}", .0.display())]
    DescriptorExists(PathBuf),
    /// Artifact preflight failed before binding.
    #[error("artifact cannot be served: {0}")]
    Preflight(String),
    /// HTTP health or stop request failed.
    #[error("local reader request failed: {0}")]
    Http(#[from] reqwest::Error),
    /// Feedback log initialization or append failed.
    #[error("feedback service failed: {0}")]
    Feedback(#[from] crate::feedback::FeedbackError),
    /// Filesystem watcher initialization failed.
    #[error("artifact file watcher failed: {0}")]
    Watch(#[from] notify::Error),
    /// A spawned server did not become healthy in the bounded startup window.
    #[error("Orihon server did not become healthy within 5 seconds")]
    StartupTimeout,
    /// No exact healthy process is available for the artifact.
    #[error("artifact is not open")]
    NotRunning,
}

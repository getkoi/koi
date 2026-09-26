use std::fs;

use orihon::artifact::{ArtifactId, SourceRevision};
use orihon::feedback::{
    DraftFeedbackItem, FeedbackEvent, FeedbackItem, FeedbackStore, SourceSpan, Target,
};
use tempfile::TempDir;

#[test]
fn submitting_multiple_drafts_appends_exactly_one_jsonl_event() {
    let directory = TempDir::new().expect("temp");
    let path = directory.path().join("feedback.jsonl");
    fs::write(&path, "").expect("log");
    let mut store = FeedbackStore::open(&path).expect("store");
    let artifact_id = ArtifactId::parse("feedback-test").expect("id");
    let drafts = vec![
        DraftFeedbackItem::Comment {
            body: "Clarify the failure mode.".into(),
            target: Target {
                component_id: "risk".into(),
                source_span: Some(SourceSpan {
                    start: 10,
                    end: 20,
                    line: 2,
                    column: 1,
                }),
                text_quote: None,
                origin: None,
                revision: SourceRevision::from_bytes(b"source"),
            },
        },
        DraftFeedbackItem::Response {
            question_id: "approve".into(),
            value: serde_json::json!(true),
        },
    ];

    let event = store
        .submit_batch(artifact_id.clone(), drafts)
        .expect("submit batch");
    let lines = fs::read_to_string(path)
        .expect("log")
        .lines()
        .map(str::to_owned)
        .collect::<Vec<_>>();

    assert_eq!(lines.len(), 1);
    assert!(matches!(
        event,
        FeedbackEvent::BatchSubmitted(ref batch) if batch.items.len() == 2
    ));
}

#[test]
fn reopening_the_store_continues_monotonic_sequence_numbers() {
    let directory = TempDir::new().expect("temp");
    let path = directory.path().join("feedback.jsonl");
    fs::write(&path, "").expect("log");
    let id = ArtifactId::parse("feedback-test").expect("id");
    let mut store = FeedbackStore::open(&path).expect("store");
    store
        .submit_batch(id.clone(), response())
        .expect("first batch");
    drop(store);

    let mut reopened = FeedbackStore::open(&path).expect("reopen");
    let event = reopened.submit_batch(id, response()).expect("second batch");

    assert_eq!(event.seq(), 2);
}

#[test]
fn reading_since_returns_only_submitted_batches_after_the_cursor() {
    let directory = TempDir::new().expect("temp");
    let path = directory.path().join("feedback.jsonl");
    fs::write(&path, "").expect("log");
    let id = ArtifactId::parse("feedback-test").expect("id");
    let mut store = FeedbackStore::open(&path).expect("store");
    store
        .submit_batch(id.clone(), response())
        .expect("first batch");
    store.submit_batch(id, response()).expect("second batch");

    let events = store.events_since(1);

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].seq(), 2);
}

#[test]
fn agent_reply_appends_a_threaded_event() {
    let directory = TempDir::new().expect("temp");
    let path = directory.path().join("feedback.jsonl");
    fs::write(&path, "").expect("log");
    let id = ArtifactId::parse("feedback-test").expect("id");
    let mut store = FeedbackStore::open(&path).expect("store");
    let event = store
        .submit_batch(
            id.clone(),
            vec![DraftFeedbackItem::Comment {
                body: "Clarify the failure mode.".into(),
                target: Target {
                    component_id: "risk".into(),
                    source_span: None,
                    text_quote: None,
                    origin: None,
                    revision: SourceRevision::from_bytes(b"source"),
                },
            }],
        )
        .expect("submit");
    let FeedbackEvent::BatchSubmitted(batch) = event else {
        panic!("batch");
    };
    let FeedbackItem::Comment { feedback_id, .. } = batch.items[0] else {
        panic!("comment");
    };

    let reply = store
        .reply_to_comment(id, feedback_id, "The failure is a stale PID.".into())
        .expect("reply");

    assert!(matches!(
        reply,
        FeedbackEvent::AgentReplied(ref item) if item.comment_id == feedback_id
    ));
}

#[test]
fn resolving_a_comment_appends_one_event_and_is_idempotent() {
    let directory = TempDir::new().expect("temp");
    let path = directory.path().join("feedback.jsonl");
    fs::write(&path, "").expect("log");
    let id = ArtifactId::parse("feedback-test").expect("id");
    let mut store = FeedbackStore::open(&path).expect("store");
    let event = store
        .submit_batch(
            id.clone(),
            vec![DraftFeedbackItem::Comment {
                body: "Clarify the failure mode.".into(),
                target: Target {
                    component_id: "risk".into(),
                    source_span: None,
                    text_quote: None,
                    origin: None,
                    revision: SourceRevision::from_bytes(b"source"),
                },
            }],
        )
        .expect("submit");
    let FeedbackEvent::BatchSubmitted(batch) = event else {
        panic!("batch");
    };
    let FeedbackItem::Comment { feedback_id, .. } = batch.items[0] else {
        panic!("comment");
    };

    let resolved = store
        .resolve_comment(id.clone(), feedback_id)
        .expect("resolve");
    let again = store.resolve_comment(id, feedback_id).expect("idempotent");

    assert!(matches!(
        resolved,
        FeedbackEvent::CommentResolved(ref item) if item.feedback_id == feedback_id
    ));
    assert_eq!(resolved.seq(), again.seq());
    assert_eq!(
        fs::read_to_string(path)
            .expect("log")
            .lines()
            .filter(|line| !line.is_empty())
            .count(),
        2
    );
}

fn response() -> Vec<DraftFeedbackItem> {
    vec![DraftFeedbackItem::Response {
        question_id: "choice".into(),
        value: serde_json::json!("jsonl"),
    }]
}

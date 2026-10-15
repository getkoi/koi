use koi_board::{
    board::{self, Board},
    domain::PhaseStatus,
    operations,
    proposal::{self, Input},
};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
fn input(value: Value) -> Input {
    serde_json::from_value(value).unwrap()
}
fn read(wf: &Path) -> Board {
    board::read(&board::path(wf)).unwrap()
}
fn existing(wf: &Path, text: &str) -> Board {
    let b = board::from_markdown(text).unwrap();
    board::atomic_write(&board::path(wf), &serde_json::to_vec(&b).unwrap()).unwrap();
    b
}
fn new_draft(count: usize) -> Input {
    input(
        json!({"cards":(0..count).map(|i|json!({"label":format!("draft-{i}"),"title":format!("Slice {i}"),"description":format!("Scope {i}"),"depends_on":if i==0{vec![]}else{vec![format!("draft-{}",i-1)]},"gated":i==2})).collect::<Vec<_>>() }),
    )
}
#[test]
fn revising_nine_slices_into_four_creates_no_execution_history_until_acceptance() {
    let dir = tempfile::tempdir().unwrap();
    let wf = dir.path().join(".koi/run");
    let initial = operations::init(&wf, "Review the split").unwrap();
    let (first, old) = proposal::propose(&wf, initial.revision, new_draft(9)).unwrap();
    let (four, saved) = proposal::propose(&wf, first.revision, new_draft(4)).unwrap();
    assert!(four.active().unwrap().cards.is_empty());
    assert!(!four.active().unwrap().extra.contains_key("retired_cards"));
    assert!(board::next(&wf)
        .unwrap_err()
        .to_string()
        .contains("awaits acceptance"));
    assert!(proposal::accept(&wf, four.revision, &old.id).is_err());
    let rendered = proposal::show(&wf).unwrap();
    assert!(rendered.contains("NEW [draft-3]"));
    assert!(!rendered.contains("NEW [draft-4]"));
    let accepted = proposal::accept(&wf, four.revision, &saved.id).unwrap();
    let e = accepted.active().unwrap();
    assert_eq!(
        e.cards
            .iter()
            .map(|c| c.phase_id.as_str())
            .collect::<Vec<_>>(),
        vec!["P0", "P1", "P2", "P3"]
    );
    assert_eq!(e.cards[3].depends_on, vec!["P2"]);
    assert!(e.cards[2].gated);
    assert!(e.cards.iter().all(|c| c.status == PhaseStatus::Todo));
    assert!(e.pending_proposal.is_none());
    assert_eq!(e.next_action, "/junji next");
    assert!(!proposal::path(&wf).exists());
    assert!(!e.extra.contains_key("retired_cards"));
    let markdown = std::fs::read_to_string(wf.join("BACKLOG.md")).unwrap();
    assert!(markdown.contains("[gated] [todo] P2"));
    assert!(!markdown.contains("draft-"));
}
#[test]
fn inflight_work_finishes_but_review_blocks_new_stages_and_requires_fresh_acceptance() {
    let dir = tempfile::tempdir().unwrap();
    let wf = dir.path();
    let b = existing(wf, "### [building] P0 - Running\n### [todo] P1 - Waiting\n");
    let candidate = input(
        json!({"cards":[{"existing":"P0"},{"existing":"P1"},{"label":"later","title":"Later","description":"New scope"}]}),
    );
    let (pending, saved) = proposal::propose(wf, b.revision, candidate.clone()).unwrap();
    assert_eq!(board::next(wf).unwrap().unwrap().id, "P0");
    assert!(operations::status(wf, pending.revision, "P1", PhaseStatus::Planning).is_err());
    assert!(board::set_status(wf, "P1", PhaseStatus::Building).is_err());
    assert!(board::update(wf, pending.revision, |b| operations::apply(
        b,
        &json!({"cards":[{"phase_id":"P1","status":"done"}]})
    ))
    .is_err());
    assert!(proposal::accept(wf, pending.revision, &saved.id).is_err());
    let sealed = operations::status(wf, pending.revision, "P0", PhaseStatus::Sealing).unwrap();
    let done = operations::status(wf, sealed.revision, "P0", PhaseStatus::Done).unwrap();
    assert_eq!(done.active().unwrap().next_action, "/junji refine");
    assert!(board::next(wf)
        .unwrap_err()
        .to_string()
        .contains("awaits acceptance"));
    assert!(proposal::accept(wf, pending.revision, &saved.id).is_err());
    assert!(proposal::accept(wf, done.revision, &saved.id)
        .unwrap_err()
        .to_string()
        .contains("board changed during review"));
    assert!(proposal::show(wf).unwrap().contains("STALE"));
    let (refreshed, new) = proposal::propose(wf, done.revision, candidate).unwrap();
    let b = proposal::accept(wf, refreshed.revision, &new.id).unwrap();
    assert_eq!(b.active().unwrap().cards[0].status, PhaseStatus::Done);
    assert_eq!(board::next(wf).unwrap().unwrap().id, "P1");
}
#[test]
fn accepted_merges_preserve_original_cards_unknown_fields_and_retired_numbering() {
    let dir = tempfile::tempdir().unwrap();
    let wf = dir.path();
    let mut b=existing(wf,"### [done] P0 - Landed\n### [swarm] [high] [todo] P1 - Motion tokens\nOriginal full scope\n");
    b.extra.insert("custom".into(), json!({"preserve":true}));
    b.active_mut().unwrap().cards[0].outcome = Some("Already shipped".into());
    b.active_mut().unwrap().cards[1].plan = Some(".koi/run/phases/phase-01-motion.md".into());
    b.active_mut().unwrap().cards[1]
        .extra
        .insert("owner".into(), json!("user"));
    let original = serde_json::to_value(&b.active().unwrap().cards[1]).unwrap();
    let mut retired = original.clone();
    retired["id"] = json!("old-P9");
    retired["phase_id"] = json!("P9");
    b.active_mut().unwrap().extra.insert(
        "retired_cards".into(),
        json!([{"card":retired,"reason":"Previously merged"}]),
    );
    board::atomic_write(&board::path(wf), &serde_json::to_vec(&b).unwrap()).unwrap();
    let candidate = input(
        json!({"cards":[{"existing":"P0"},{"label":"combined","title":"Combined tokens","description":"Motion and colors","depends_on":["P0"]}],"retire":[{"phase_id":"P1","reason":"Motion scope merged into combined tokens"}]}),
    );
    let (pending, saved) = proposal::propose(wf, b.revision, candidate).unwrap();
    assert_eq!(
        serde_json::to_value(&pending.active().unwrap().cards[1]).unwrap(),
        original
    );
    let accepted = proposal::accept(wf, pending.revision, &saved.id).unwrap();
    let effort = accepted.active().unwrap();
    assert_eq!(effort.cards[1].phase_id, "P10");
    assert_eq!(effort.extra["retired_cards"][1]["card"], original);
    assert_eq!(effort.cards[0].outcome.as_deref(), Some("Already shipped"));
    assert_eq!(accepted.extra["custom"], json!({"preserve":true}));
}
#[test]
fn corrections_keep_identity_but_started_history_and_silent_removals_are_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let wf = dir.path();
    let b = existing(
        wf,
        "### [done] P0 - Completed\n### [todo] P1 - Wordng\nScope\n",
    );
    for candidate in [
        json!({"cards":[{"existing":"P0"}]}),
        json!({"cards":[{"existing":"P1"}],"retire":[{"phase_id":"P0","reason":"Erase history"}]}),
        json!({"cards":[{"existing":"P0","correction":{"title":"Rewritten","reason":"Rewrite"}},{"existing":"P1"}]}),
    ] {
        assert!(input(candidate).validate(&b).is_err());
    }
    let candidate = input(
        json!({"cards":[{"existing":"P0"},{"existing":"P1","correction":{"title":"Wording","reason":"Correct spelling without changing scope"}}]}),
    );
    let (pending, saved) = proposal::propose(wf, b.revision, candidate).unwrap();
    let accepted = proposal::accept(wf, pending.revision, &saved.id).unwrap();
    assert_eq!(
        accepted.active().unwrap().cards[1].id,
        b.active().unwrap().cards[1].id
    );
    assert!(!accepted
        .active()
        .unwrap()
        .extra
        .contains_key("retired_cards"));
}
#[test]
fn changed_drafts_cannot_be_accepted_and_missing_drafts_can_be_discarded() {
    let dir = tempfile::tempdir().unwrap();
    let wf = dir.path();
    let b = operations::init(wf, "Review").unwrap();
    let (pending, saved) = proposal::propose(wf, b.revision, new_draft(2)).unwrap();
    let mut tampered = serde_json::to_value(&saved).unwrap();
    tampered["proposal"]["cards"][0]["title"] = json!("Unreviewed replacement");
    std::fs::write(proposal::path(wf), tampered.to_string()).unwrap();
    assert!(proposal::accept(wf, pending.revision, &saved.id)
        .unwrap_err()
        .to_string()
        .contains("content changed"));
    std::fs::remove_file(proposal::path(wf)).unwrap();
    let discarded = proposal::discard(wf, pending.revision, &saved.id).unwrap();
    assert!(discarded.active().unwrap().pending_proposal.is_none());
    assert_eq!(
        discarded.active().unwrap().next_action,
        b.active().unwrap().next_action
    );
    assert!(discarded.active().unwrap().cards.is_empty());
    assert!(board::next(wf).is_err());
}
#[test]
fn low_level_updates_cannot_bypass_pending_review_or_weaken_inflight_commit_checks() {
    let dir = tempfile::tempdir().unwrap();
    let wf = dir.path();
    let b = existing(
        wf,
        "### [building] P0 - Running\nOriginal scope\n### [todo] P1 - Waiting\n",
    );
    let draft = input(json!({"cards":[{"existing":"P0"},{"existing":"P1"}]}));
    let (pending, _) = proposal::propose(wf, b.revision, draft).unwrap();
    assert!(proposal::review_metadata_only(&b, &pending).unwrap());
    for patch in [
        json!({"order":["P1","P0"]}),
        json!({"cards":[{"phase_id":"P1","description":"Replaced scope"}]}),
        json!({"cards":[{"phase_id":"P2","title":"Bypass review"}]}),
    ] {
        assert!(board::update(wf, pending.revision, |b| operations::apply(b, &patch)).is_err());
    }
    let mut scope_change = pending.clone();
    scope_change.active_mut().unwrap().cards[0].description = "Uncommitted scope".into();
    assert!(!proposal::review_metadata_only(&b, &scope_change).unwrap());
    assert_eq!(read(wf).revision, pending.revision);
}
#[test]
fn malformed_proposals_and_cycles_never_change_the_accepted_board() {
    let dir = tempfile::tempdir().unwrap();
    let wf = dir.path();
    let b = operations::init(wf, "Validation").unwrap();
    for value in [
        json!({"cards":[{"label":"P0","title":"Premature ID","description":""}]}),
        json!({"cards":[{"label":"a","title":"A","description":"","depends_on":["b"]},{"label":"b","title":"B","description":"","depends_on":["a"]}]}),
        json!({"cards":[{"label":"a","title":"A","description":"","depends_on":["missing"]}]}),
    ] {
        assert!(proposal::propose(wf, b.revision, input(value)).is_err());
        assert_eq!(read(wf).revision, b.revision);
        assert!(!proposal::path(wf).exists());
    }
    assert!(serde_json::from_value::<Input>(
        json!({"cards":[{"label":"a","title":"A","description":"","status":"done"}]})
    )
    .is_err());
}
#[test]
fn show_proposal_is_read_only_and_legacy_boards_remain_accepted() {
    let dir = tempfile::tempdir().unwrap();
    let missing: PathBuf = dir.path().join("missing/run");
    assert!(proposal::show(&missing).is_err());
    assert!(!missing.parent().unwrap().exists());
    let b = existing(dir.path(), "### [todo] P0 - Existing accepted work\n");
    assert!(b.active().unwrap().pending_proposal.is_none());
    assert_eq!(board::next(dir.path()).unwrap().unwrap().id, "P0");
}

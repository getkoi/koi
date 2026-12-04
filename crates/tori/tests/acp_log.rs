//! Sensor (ADR-0072): a secret planted in the process environment, and token
//! shapes, never reach the opt-in ACP log — in a sent or received JSON-RPC
//! message, as an object key, spelled with JSON escapes, in a line too long to
//! parse, or on the adapter's stderr; neither whole nor half.
//!
//! Its own test binary (one process, one test) so the environment is set before
//! the redactor reads it once.

use tori::acp_log::Direction;
use tori::AcpLog;

const SECRET: &str = "koi-planted-AcpLog-Secret-4be19d07";

#[test]
fn planted_secrets_never_reach_the_acp_log() {
    // Edition 2021: `set_var` is safe. Set before anything calls `redact`.
    std::env::set_var("KOI_TEST_ACP_LOG_PASSWORD", SECRET);
    let ghp = format!("ghp_{}", "Q1w2E3r4".repeat(5));
    let bearer = "Bearer eyJhbGciOiJIUzI1NiJ9.payload.sig";

    let dir = std::env::temp_dir().join(format!("tori-acplog-secret-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("acp.jsonl");
    let log = AcpLog::create(&path, &[]).unwrap();
    let t = log.turn("turn", "cursor", Some("coder"));

    // `k` is `k`: the env value spelled with a JSON escape.
    let escaped = SECRET.replacen('k', "\\u006b", 1);
    t.record(
        Direction::Sent,
        &format!(
            r#"{{"jsonrpc":"2.0","id":"2","method":"session/prompt","params":{{"prompt":[{{"type":"text","text":"key {SECRET} and {ghp}"}}],"{SECRET}":"{escaped}"}}}}"#
        ),
    );
    t.record(
        Direction::Received,
        &format!(
            r#"{{"jsonrpc":"2.0","method":"session/update","params":{{"update":{{"content":[{{"type":"diff","path":"x","oldText":"API_KEY={SECRET}","newText":"Authorization: {bearer}"}}]}}}}}}"#
        ),
    );
    // Too long to parse: redacted as text, then cut.
    t.record(
        Direction::Received,
        &format!(
            r#"{{"jsonrpc":"2.0","method":"session/update","params":{{"text":"{SECRET} {} {ghp}"}}}}"#,
            "pad ".repeat(100_000)
        ),
    );
    // Not JSON at all.
    t.record(Direction::Received, &format!("garbage {SECRET} {ghp}"));
    t.record(
        Direction::Stderr,
        &format!("adapter: token={SECRET} \u{1b}]0;{ghp}\u{7} {bearer}"),
    );
    t.end(serde_json::json!({ "note": SECRET }));
    log.finish();

    let text = std::fs::read_to_string(&path).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    for (what, needle) in [
        ("env secret", SECRET),
        ("half the env secret", &SECRET[SECRET.len() / 2..]),
        ("github token", &ghp[4..]),
        ("bearer token", "eyJhbGciOiJIUzI1NiJ9"),
        ("escape sequence", "\u{1b}"),
    ] {
        assert!(
            !text.contains(needle),
            "the ACP log leaked the {what}:\n{text}"
        );
    }
    // Every record is one JSON object on one line; the redaction marker shows.
    let lines: Vec<serde_json::Value> = text
        .lines()
        .map(|l| serde_json::from_str(l).expect("one JSON object per line"))
        .collect();
    assert!(lines.iter().filter(|l| l["dir"] == "received").count() >= 3);
    assert!(text.contains(tori::redact::REDACTED));
}

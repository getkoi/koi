# Tori security checklist

Every item names the sensor that proves it. Run the whole set with
`script -q /dev/null cargo test --locked --workspace` (CI does). A single test runs
with `cargo test -p <crate> <test_name>`. Paths are from the repo root.

## 1. Retains nothing

- [ ] Only `crates/tori/src/live_session.rs` writes files (no `fs::write`,
  `File::create`, `OpenOptions`, rename, copy, mkdir or chmod elsewhere in
  product code). Sensor: `cargo test -p tori --test architecture tori_writes_files_only_in_live_session`.
- [ ] The handle holds ids only and is owner-only. Sensors:
  `live_session::tests::write_read_round_trip`, `live_session::tests::handle_is_owner_only`.
- [ ] The handle is dropped after a turn without error. Sensor:
  `live_session::tests::keep_file_when_turn_errors`.
- [ ] The handles never land in a commit: yokai's managed `.gitignore` block lists
  `.koi/run/live-session.json*` and `.koi/run/session-reuse/**/live.json*`, and
  older blocks gain them on the next setup save. Sensor:
  `cargo test -p yokai gitignore_block_keeps_session_handles_out_of_commits`.

## 2. Everything emitted is redacted

- [ ] A secret planted in the env never reaches any `ProgressEvent`, split across
  chunks at every offset. Sensor: `cargo test -p tori --test redaction`.
- [ ] Token shapes and escapes split across chunks and events are masked. Sensors:
  `progress::tests::redacts_tokens_and_escapes_split_across_chunks_and_events`,
  `redact::tests::split_chunks_never_leak_a_secret_or_escape`,
  `redact::tests::masks_token_shapes`, `redact::tests::masks_env_secret_values_only_by_name_and_length`.
- [ ] The stderr tail is redacted. Sensor:
  `native_acp::tests::stderr_tail_is_bounded_by_lines_and_bytes_and_redacted`.
- [ ] Error strings: `TurnSummary.error` and the typed `ToriError` (message and
  stderr tail) from `list_models` / `list_session_options` /
  `preflight::handshake` call `crate::redact::redact` (read `run_acp_turn`,
  `finish_listing` and `resolve_agent_command` in `native_acp.rs`). A new
  text-bearing `ProgressEvent` field or error path goes through `redact` and is
  added to `crates/tori/tests/redaction.rs`.
- [ ] Login methods from `initialize` are redacted and a terminal method's `env`
  is never exposed. Sensor: `native_acp::tests::auth_methods_are_neutral_redacted_and_drop_env`.
- [ ] `.koi/run/` writers redact: `FEEDBACK.md` (`build::feedback::tests::section_redacts_tokens_and_escape_sequences`),
  `saves/*.md` and `RECOVERY.md` (`recovery::save::tests::saves_and_index_are_redacted`).
  `ledger.jsonl`, `sessions.jsonl` and `session-reuse/` hold ids and numbers only;
  a new free-text field there needs `tori::redact` and a test.
- [ ] Headless stdout and stderr are redacted, agent events through Tori's real
  emitter and logs/halts through `render_event`. Sensor:
  `cargo test -p yokai --bin yokai headless_output_never_prints_a_planted_secret`.

## 3. No network

- [ ] No HTTP, WebSocket or socket API in Tori product code. Sensor:
  `cargo test -p tori --test architecture tori_has_no_network_client`.
- [ ] No new dependency that could carry one (see 10).

## 4. No trace subscriber

- [ ] No crate under `crates/` depends on or calls a `tracing` subscriber.
  Sensor: `cargo test -p tori --test architecture no_crate_installs_a_tracing_subscriber`.

## 5. No user-facing permission

- [ ] Exactly two internal postures. Sensor:
  `cargo test -p tori --test architecture permission_postures_are_the_two_internal_ones`.
- [ ] `--permission` stays gone and an old `permission:` key loads with a warning.
  Sensors: `cargo test -p yokai --bin yokai permission_flag_is_gone`,
  `config::tests::removed_permission_key_loads_with_a_one_line_warning_and_is_dropped_on_save`.
- [ ] Write roles `ApproveAll`, read-only roles `ApproveReads`. Sensors:
  judge — `acts::tests::write_roles_approve_all_and_the_judge_approves_reads`;
  diagnose — `supervisor::tests::diagnose_grants_one_steered_rerun_then_advances`;
  preparation — `preparation::sensors::tests::explicit_revision_is_read_only_and_keeps_coverage_gaps_reviewable`,
  `preparation::flow::tests::missing_sensors_generate_automatically_but_wait_for_command_approval`;
  posture logic — `native_acp::tests::approve_all_selects_allow`,
  `native_acp::tests::approve_reads_allows_read_denies_edit`,
  `native_acp::tests::approve_reads_keeps_fetch_and_search`.
- [ ] The autonomy notice is shown in the wizard, the preparation review,
  `yokai doctor` and both READMEs. Sensor:
  `cargo test -p yokai --test security autonomy_notice_stays_where_adr_0066_put_it`.

## 6. Env inherited, never filtered or logged

- [ ] No `env_clear` / `env_remove`; only `redact.rs` reads env; no `println!`,
  `eprintln!` or `dbg!` in Tori product code. Sensor:
  `cargo test -p tori --test architecture tori_neither_filters_nor_logs_the_environment`.

## 7. No shell

- [ ] No shell program or `-c` in Tori string literals. Sensor:
  `cargo test -p tori --test architecture tori_spawns_without_a_shell`.
- [ ] Unknown or shell-shaped agent names are rejected, never spliced. Sensors:
  `native_acp::tests::agent_command_rejects_names_outside_the_recipes`,
  `native_acp::tests::agent_command_rejects_gemini`.

## 8. Bounded buffers

- [ ] Stderr capture: latest 200 lines × 512 bytes. Sensor:
  `native_acp::tests::stderr_capture_is_bounded_and_keeps_the_latest_lines`.
- [ ] Progress channel, pending text and stream hold caps. Sensors:
  `cargo test -p tori --test architecture progress_buffers_are_bounded`,
  `progress::tests::pending_text_stays_within_cap_under_backpressure`,
  `redact::tests::stream_cut_holds_partial_words_bearer_and_escapes`.
- [ ] Known unbounded: the SDK's line reader and queues (`crates/tori/SECURITY.md`,
  "Transport"). A new buffer Tori holds gets a cap and a test.
- [ ] Stopping a turn is bounded: after `session/cancel` the agent gets
  `CANCEL_GRACE`, the SDK `SHUTDOWN_SLACK`, then the process group is killed; a
  dropped `run_turn` future kills it at once. Sensors:
  `native_acp::tests::fake::an_agent_ignoring_cancel_is_killed_after_the_grace`,
  `native_acp::tests::fake::dropping_the_turn_still_kills_the_agent_at_once`,
  `native_acp::tests::fake::timeout_takes_the_graceful_path`.
- [ ] Once a cancel is in flight, permission requests are answered `cancelled`,
  whatever the posture. Sensor:
  `native_acp::tests::fake::permission_requests_during_a_cancel_are_answered_cancelled`.

## 9. Stable ACP v1

- [ ] `agent-client-protocol` enables only `process`, no `unstable*`, in Tori or
  any workspace crate. Sensors:
  `cargo test -p tori --test architecture acp_sdk_enables_no_unstable_feature`,
  `cargo test -p tori --test architecture no_workspace_crate_enables_unstable_acp_features`.
- [ ] `initialize` is protocol v1 with no client capability (`fs/*`, `terminal/*`,
  elicitation off); `clientInfo` (name `tori`, crate version) is identification,
  not a capability. Sensor: `native_acp::tests::initialize_advertises_no_client_capability`.
- [ ] An agent answering another protocol version is refused before any session.
  Sensors: `native_acp::tests::protocol_version_other_than_v1_is_refused`,
  `native_acp::tests::sdk_version_refusals_are_typed_as_unsupported_protocol`,
  `native_acp::tests::fake::unsupported_protocol_version_fails_before_any_session`.
- [ ] Tori never calls `authenticate` (or `logout`) for the agent. Sensor:
  `cargo test -p tori --test architecture tori_never_authenticates_for_the_agent`.

## 10. Dependencies

- [ ] Tori's direct dependencies match the allow-list. Sensor:
  `cargo test -p tori --test architecture tori_dependencies_match_the_allow_list`.
  Changing the list needs a justification in the change description.
- [ ] Advisories, licenses and sources: `cargo deny check` (CI job `deny`).

## 11. Reattach keyed on agent + role

- [ ] Sensors: `live_session::tests::resume_id_clears_on_role_mismatch`,
  `live_session::tests::resume_id_clears_on_agent_mismatch`,
  `live_session::tests::pre_role_file_reads_but_never_matches`,
  `tests::bind_live_session_ignores_same_agent_other_role` (crates/tori/src/lib.rs).
- [ ] A session that may be reattached is never closed (ADR-0068): `session/close`
  only after `end_turn` with no retained session, or for listings. Sensors:
  `native_acp::tests::sessions_close_only_when_nobody_will_reattach_them`,
  `native_acp::tests::fake::a_finished_turn_closes_its_session_only_when_advertised_and_not_retained`,
  `native_acp::tests::fake::caller_cancel_sends_session_cancel_and_ends_cancelled`.

## Always

- [ ] `cargo fmt --check`
- [ ] `cargo clippy --locked --workspace --all-targets -- -D warnings`
- [ ] `script -q /dev/null cargo test --locked --workspace`
- [ ] `cargo deny check`

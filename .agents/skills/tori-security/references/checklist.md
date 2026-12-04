# Tori security checklist

Every item names the sensor that proves it. Run the whole set with
`script -q /dev/null cargo test --locked --workspace` (CI does). A single test runs
with `cargo test -p <crate> <test_name>`. Paths are from the repo root.

## 1. Retains nothing

- [ ] Only `crates/tori/src/live_session.rs` writes files freely, and
  `crates/tori/src/acp_log.rs` may only open a new owner-only file (`OpenOptions`
  with `create_new(true)` and `mode(0o600)`; no append, truncate, `fs::write`,
  rename, copy, mkdir or chmod). Nothing else in product code writes. Sensor:
  `cargo test -p tori --test architecture tori_writes_files_only_in_live_session_and_the_acp_log`.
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
  chunks at every offset, nor in any string field of a structured variant (tool
  call, diff, plan, session info, commands, mode, config, non-text block) — whole
  or half. Sensor: `cargo test -p tori --test redaction` (asserts all 7 structured
  variants were checked; a new variant or field is planted there).
- [ ] The mapper's output is redacted for every new `session/update` field.
  Sensors: `native_acp::tests::new_fields_are_redacted_by_the_emitter`,
  `progress::tests::structured_payloads_are_redacted_and_bounded_by_the_emitter`,
  `events::tests::clip_redacts_before_cutting_so_a_token_never_leaks_half`.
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
  `ledger.jsonl` and `session-reuse/` hold ids and numbers only; a new free-text
  field there needs `tori::redact` and a test. `sessions.jsonl`'s free-text fields
  (`title`, `stop_reason`, ADR-0070) are redacted and bounded. Sensor:
  `cargo test -p yokai --lib sessions::tests::the_session_title_and_stop_reason_are_redacted_on_disk`.
- [ ] Headless stdout and stderr are redacted, agent events through Tori's real
  emitter, then `HeadlessView` (tool-call, plan, title, mode, command lines and
  the cancelled rows printed at turn end) and logs/halts through `render_event`;
  every structured line prints in that test, so the check sees it. Sensor:
  `cargo test -p yokai --bin yokai headless_output_never_prints_a_planted_secret`.
  A new headless line goes through `redact_rendered` and into that test.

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
- [ ] Unknown or shell-shaped agent names are rejected, never spliced; only
  aliases and registry ids resolve. Sensor:
  `cargo test -p koi-shared acp_agents::tests::aliases_and_registry_ids_resolve_and_nothing_else_does`.
- [ ] A launch is an absolute program with bounded, NUL-free argv and env, and the
  connector starts exactly what was resolved. Sensors:
  `launch::tests::launches_must_be_absolute_programs_with_clean_argv`,
  `native_acp::tests::fake::the_connector_starts_the_resolved_launch_with_its_env`,
  `native_acp::tests::fake::an_unresolved_agent_fails_the_turn_as_not_found`.

## 8. Bounded buffers

- [ ] Stderr capture: latest 200 lines × 512 bytes. Sensor:
  `native_acp::tests::stderr_capture_is_bounded_and_keeps_the_latest_lines`.
- [ ] Progress channel, pending text and stream hold caps. Sensors:
  `cargo test -p tori --test architecture progress_buffers_are_bounded`,
  `progress::tests::pending_text_stays_within_cap_under_backpressure`,
  `redact::tests::stream_cut_holds_partial_words_bearer_and_escapes`.
- [ ] Every field read from the agent is capped (diff 8 KiB / 200 lines per side,
  tool text, resource excerpt, one-line fields, item and entry counts, 32 KiB per
  tool-call event), and binary content is never copied. Sensors:
  `cargo test -p tori --test architecture progress_buffers_are_bounded` (compile-time
  caps), `native_acp::tests::oversized_diff_is_truncated_and_flagged`,
  `native_acp::tests::many_content_items_are_counted_not_carried`,
  `native_acp::tests::plan_entries_are_capped`,
  `native_acp::tests::non_text_message_blocks_are_signalled_without_their_data`,
  `events::tests::content_budget_counts_what_it_leaves_out`.
- [ ] Backpressure never blocks the agent and loses no terminal tool-call status
  while avoidable: tool calls merge by id (at most `PENDING_TOOL_CALLS`, non-terminal
  dropped first), snapshots keep the latest, non-text blocks drop; the end-of-turn
  `settle` wait is bounded. Sensors:
  `progress::tests::tool_updates_coalesce_per_id_and_keep_the_terminal_status`,
  `progress::tests::parked_tool_calls_are_bounded_and_drop_non_terminal_ones_first`,
  `progress::tests::snapshots_keep_the_latest_and_session_info_merges`,
  `progress::tests::settle_waits_briefly_for_the_consumer_to_take_a_terminal_status`.
- [ ] Known unbounded: the SDK's line reader and queues (`crates/tori/SECURITY.md`,
  "Transport"). A new buffer Tori holds gets a cap and a test.
- [ ] Stopping a turn is bounded: after `session/cancel` the agent gets
  `CANCEL_GRACE`, the SDK `SHUTDOWN_SLACK`, then the process group is killed; a
  dropped `run_turn` future kills it at once. Sensors:
  `native_acp::tests::fake::an_agent_ignoring_cancel_is_killed_after_the_grace`,
  `native_acp::tests::fake::dropping_the_turn_still_kills_the_agent_at_once`,
  `native_acp::tests::fake::timeout_takes_the_graceful_path`.
- [ ] yokai's stops are bounded too (ADR-0071): every abort path goes through an
  `AbortHandle` and `CancellableConnector`; a graceful stop waits at most
  `abort::STOP_BOUND`, a second abort drops the work at once. Sensors:
  `cargo test -p yokai --lib abort::`,
  `supervisor::tests::abort_with_a_live_turn_sends_cancel_and_parks_cleanly`,
  `supervisor::tests::a_second_abort_kills_an_agent_that_ignores_cancel`,
  `supervisor::tests::quit_with_a_live_turn_stops_it_gracefully_and_a_second_quit_forces`,
  `cargo test -p yokai --bin yokai closed_stdout_cancels_a_live_turn_before_dropping_the_run`,
  `cargo test -p yokai --bin yokai cancel_stops_a_live_agent_turn_gracefully_and_a_second_cancel_forces`.
- [ ] The cockpit's structured-event state is bounded (`progress_line::TOOL_ROWS`,
  `PLAN_ROWS`, `DIFF_PREVIEW_LINES` × `LINE_CHARS`) inside the stream budget.
  Sensors: `progress_line::tests::rows_are_bounded_and_finished_ones_go_first`,
  `progress_line::tests::the_diff_preview_is_bounded_and_says_when_it_is_cut`,
  `tui::tests::many_tool_calls_stay_within_the_stream_budget`.
- [ ] A notice never overtakes held agent text (a held tail is flushed first, so
  "session closed" cannot print before the text it follows). Sensor:
  `progress::tests::a_notice_never_overtakes_held_agent_text`.
- [ ] Once a cancel is in flight, permission requests are answered `cancelled`,
  whatever the posture. Sensor:
  `native_acp::tests::fake::permission_requests_during_a_cancel_are_answered_cancelled`.

## 9. Stable ACP v1

- [ ] `agent-client-protocol` enables only `process`, no `unstable*`, in Tori or
  any workspace crate. Sensors:
  `cargo test -p tori --test architecture acp_sdk_enables_no_unstable_feature`,
  `cargo test -p tori --test architecture no_workspace_crate_enables_unstable_acp_features`.
- [ ] `initialize` is protocol v1 with no client capability (`fs/*`, `terminal/*`,
  elicitation off; nor `plan`, `session.notices`, compaction or `subagents`);
  `clientInfo` (name `tori`, crate version) is identification, not a capability.
  Sensor: `native_acp::tests::initialize_advertises_no_client_capability`.
- [ ] Capability-gated updates an agent sends anyway (`plan_update`, `plan_removed`,
  `notice`, compaction, subagent messages) and replay-only `user_message_chunk`
  produce no event; `terminal` tool content is skipped. Sensors:
  `native_acp::tests::gated_and_replay_only_updates_are_ignored_safely`,
  `native_acp::tests::terminal_and_unknown_tool_content_are_ignored_safely`.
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

## 12. The opt-in ACP log (ADR-0072)

- [ ] Off by default: Tori never opens an `AcpLog` nor keeps one in a global; a
  turn without one writes nothing; yokai installs no wrapper without the flag.
  Sensors: `cargo test -p tori --test architecture only_the_caller_opens_an_acp_log`,
  `native_acp::tests::fake::without_a_log_a_turn_records_nothing`,
  `cargo test -p yokai --lib acp_log::tests::without_the_flag_no_turn_carries_a_log`,
  `cargo test -p yokai --bin yokai acp_log_is_off_unless_the_flag_is_given`.
- [ ] Launch-only: no environment variable on `--acp-log`, and no settings file,
  wizard or preparation step mentions it. Sensors:
  `cargo test -p yokai --bin yokai acp_log_is_off_unless_the_flag_is_given`,
  `cargo test -p yokai --test security the_acp_log_is_never_a_persisted_setting`.
- [ ] Refused where it cannot apply (guidance, migrate, internal re-entries) and
  in sandbox mode, with a clear message; never forwarded into a sandbox. Sensor:
  `cargo test -p yokai --bin yokai acp_log_is_refused_where_it_cannot_apply`.
- [ ] Redacted before it is queued: a secret planted in the env and token shapes
  never appear, whole or half, in sent/received/stderr lines, object keys, JSON
  escapes, over-long lines or meta details. Sensors:
  `cargo test -p tori --test acp_log`,
  `acp_log::tests::json_escapes_cannot_smuggle_a_token_past_redaction`,
  `native_acp::tests::fake::a_logged_turn_records_sent_and_received_lines_redacted`.
- [ ] Bounded and never blocking: message cap with marker, file cap with
  `cap_reached`, queue bounded in lines and bytes, drops counted and reported.
  Sensors: `acp_log::tests::a_long_message_is_cut_with_a_marker_and_its_size`,
  `acp_log::tests::the_file_stops_at_its_cap_and_says_so`,
  `acp_log::tests::a_full_queue_drops_lines_counts_them_and_never_blocks`,
  `acp_log::tests::the_queue_is_bounded_in_bytes_too`,
  `cargo test -p tori --test architecture progress_buffers_are_bounded` (compile-time caps).
- [ ] Whole lines across parallel turns. Sensor:
  `acp_log::tests::parallel_turns_keep_every_line_whole`.
- [ ] File safety: `0600`; a path inside the repository, `.koi/` or the working
  folder (also through `..` or a symlinked folder) is refused; a symlink or file
  at the target is refused, never followed, appended to or replaced; a missing
  folder is not created. Sensors: `acp_log::tests::the_file_is_owner_only`,
  `acp_log::tests::a_path_inside_a_refused_folder_is_rejected_and_nothing_is_written`,
  `acp_log::tests::a_symlink_through_the_folder_does_not_escape_the_refusal`,
  `acp_log::tests::a_symlink_at_the_target_is_refused_not_followed`,
  `acp_log::tests::an_existing_file_is_never_clobbered_or_appended_to`,
  `cargo test -p yokai --lib acp_log::tests::the_log_never_lands_where_it_could_be_committed`.
- [ ] End to end with the fake agent: a turn produces sent and received lines
  with agent, role, turn and session; stderr is kept; handshakes and listings get
  their own scopes. Sensors: `native_acp::tests::fake::a_logged_turn_records_sent_and_received_lines_redacted`,
  `native_acp::tests::fake::a_logged_turn_keeps_the_adapter_stderr`,
  `native_acp::tests::fake::handshakes_and_listings_are_logged_as_their_own_scopes`.
- [ ] The warning is one line and names the file; the cockpit shows the chip.
  Sensors: `cargo test -p yokai --lib acp_log::tests::the_warning_names_the_file_and_what_it_holds`,
  `tui::tests::the_plan_is_one_checklist_kept_at_the_live_end_and_the_title_heads_the_pane`.

## 13. Agents from the ACP registry (ADR-0073)

- [ ] Tori has no install, download, archive, checksum or registry code, and
  names no package manager or URL. Sensors:
  `cargo test -p tori --test architecture tori_has_no_install_or_registry_code`,
  `cargo test -p tori --test architecture tori_dependencies_match_the_allow_list`.
- [ ] A run never installs: the run-time path (`koi-shared` `acp_agents.rs`,
  `registry.rs`, yokai `agent_launch.rs`) spawns nothing and writes only the
  lease; yokai never calls koi's installer or a package manager; only
  `koi agents` reaches `install::execute`. Sensor:
  `cargo test -p tori --test architecture no_agent_install_happens_during_a_run`.
- [ ] No `npx -y` / `--yes` with an unpinned package in the workspace. Sensor:
  `cargo test -p tori --test architecture no_unpinned_npx_yes_in_the_workspace`.
- [ ] Resolution order PATH → install record → typed not-installed with the
  install command; a broken record is not trusted. Sensors:
  `acp_agents::tests::a_path_binary_wins_over_a_registry_install`,
  `acp_agents::tests::not_installed_names_the_install_command`,
  `acp_agents::tests::a_record_pointing_outside_its_folder_is_broken_not_trusted`,
  `agent_launch::tests::not_installed_is_agent_not_found_with_the_install_command`,
  `launch::tests::a_missing_program_is_agent_not_found`.
- [ ] Checksums fail closed: registry sha256, else the GitHub release digest,
  else refused before any download; a mismatch leaves nothing. Sensors:
  `install::tests::a_good_checksum_installs_records_and_resolves`,
  `install::tests::a_wrong_checksum_is_rejected_and_leaves_nothing`,
  `install::tests::a_missing_checksum_is_refused_before_downloading`,
  `install::tests::a_github_release_without_registry_sha_uses_the_release_digest`,
  `source::tests::github_release_digests_are_read_from_the_release_api`.
- [ ] npm agents are pinned, scripts off, integrity recorded; `uvx` refused.
  Sensors: `install::tests::an_npm_agent_installs_pinned_with_scripts_off_and_its_integrity_recorded`,
  `install::tests::uvx_agents_are_refused_with_the_reason`,
  `registry::tests::package_specs_must_be_plain_names_with_exact_versions`.
- [ ] Only HTTPS; installer formats refused; hostile archives (`..`, absolute,
  links, devices, duplicates) refused and leave nothing. Sensors:
  `install::tests::non_https_archives_never_reach_the_network`,
  `source::tests::non_https_urls_are_refused_before_any_request`,
  `archive::tests::formats_come_from_the_url_path_and_installers_are_refused`,
  `archive::tests::hostile_tar_entries_are_refused`,
  `archive::tests::hostile_zip_entries_are_refused`,
  `archive::tests::duplicate_entries_never_overwrite`,
  `install::tests::hostile_archives_are_refused_and_leave_nothing`,
  `install::tests::a_declared_command_missing_from_the_archive_is_refused`.
- [ ] The registry document is validated before it is cached; hostile entries are
  skipped; offline falls back to the cache. Sensors:
  `registry::tests::hostile_entries_are_skipped_or_their_targets_dropped`,
  `registry::tests::the_document_itself_is_bounded_and_shaped`,
  `source::tests::a_bad_document_never_replaces_a_good_cache`,
  `source::tests::offline_falls_back_to_the_cache_and_says_so`.
- [ ] Atomic, explicit updates; a version in use is never deleted. Sensors:
  `install::tests::an_interrupted_install_leaves_no_half_installed_version`,
  `install::tests::update_is_explicit_recorded_and_keeps_a_version_in_use`,
  `install::tests::remove_forgets_the_record_and_keeps_a_version_in_use`,
  `acp_agents::tests::a_held_lease_marks_the_version_in_use`,
  `agent_launch::tests::a_registry_install_resolves_with_its_args_env_and_a_lease`.

## Always

- [ ] `cargo fmt --check`
- [ ] `cargo clippy --locked --workspace --all-targets -- -D warnings`
- [ ] `script -q /dev/null cargo test --locked --workspace`
- [ ] `cargo deny check`

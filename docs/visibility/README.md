# Execution board and optional Jira publication

`.koi/board.json` is the execution source of truth. Each card is one phase, grouped by effort.
Descriptions, dependencies, gates, current execution stage, Next action and carry-forward live
there. `.koi/run/BACKLOG.md` is a generated read-only summary. Detailed phase plans and outcomes
remain Markdown specifications linked from cards.

Junji uses the standalone `junji-board` Rust binary. Install it from a Koi checkout with
`./install.sh --board-only`, or install both tools with `./install.sh`. No Yokai installation,
Python runtime or network connection is required for local board operations. Yokai links the same
`koi-board` library and exposes identical operations through `yokai board`; there is one validator
and mutation implementation. The binary handles storage and synchronization; Junji owns the method.

```sh
junji-board show
junji-board apply --revision 4 --input patch.json
junji-board status P0 building --revision 5
```

An apply patch may contain `effort` (`title`, `next_action`, `carry_forward`), `cards` (partial
updates keyed by `phase_id`), and `order` (every current phase ID exactly once). New cards receive
stable identities and todo status. Preserve phase IDs referenced by effort YAML. Stale revisions,
duplicate IDs, cycles and multiple in-flight cards are rejected before writing. Rendering failures
leave the saved board authoritative; `render` repairs the summary without advancing progress.

Unstarted cards can be merged/withdrawn using `remove` entries with `phase_id` and a reason.
Their identities and original content are retained as retired cards and cannot be reused. Existing
remote issues receive a withdrawal comment; they are not deleted or force-transitioned.

## Existing efforts

Run `yokai migrate` explicitly, or use the standalone helper's `migrate` operation. Migration retains
`BACKLOG.md.legacy` byte-for-byte, including user prose and legacy tags, and keeps the original
Markdown on the imported effort. Conflicting boards, backups and legacy sources require explicit
reconciliation. Startup never imports a legacy summary or writes defaults automatically.

Completed efforts survive consolidation. Record outcomes and archived phase-plan commit identities,
then archive the effort with `consolidate --revision N --deliverable docs/spec.md` before removing
only `.koi/run/`. A later begin creates a new effort without resetting project history.

## Optional Jira connection

```sh
yokai visibility setup
yokai visibility sync
yokai visibility status
```

Interactive setup uses browser OAuth, selects the accessible site and existing board, discovers
issue types and required fields, and reviews the hierarchy and actual status mapping. Choose an
issue with subtasks or an epic with tasks. The effort maps to the parent; cards map to children.
Several remote statuses may be equivalent to one local state. Active and done transitions obey
reviewed source statuses; unexpected human workflow edits require review. Blocking and halt
conditions are comments, not automatic workflow transitions.

Setup saves configuration only after review; sync creates the complete initial hierarchy after
refine. New cards are subsequently published automatically under that parent. This does not
authorize implementing them or bypassing human gates. A done claim is provisional until the method's
verification/commit contract succeeds; the publisher requires a matching verification receipt.

Profiles live in `.koi/adapters/jira.json`. Bindings, pending operations and delivery receipts live
in `.koi/visibility/`. Credentials live in macOS Keychain or Linux Secret Service (`secret-tool`),
never in repository files or the sandbox. A headless process can reuse existing credentials; it
never starts sign-in. Browser sign-in may require a pre-registered OAuth client if dynamic
registration is unavailable (`yokai visibility login --client-id ID`).

Yokai runs one native host-side publisher while either local or sandboxed execution runs. A final bounded
sync attempts completion delivery before exit. Pending publication never changes the engineering
verdict. `sync` explicitly retries pending/review operations; uncertain issue creation is searched
by its stable marker before any repeat, and remains pending if delivery cannot be established.

Advanced connection discovery and reviewed JSON profiles are available through `visibility discover`
and `visibility review --input profile.json`. Explicit imports use `visibility import --input
selection.json`, where the input is `{"issue_keys":["APP-123"]}`; imports create local todo cards
and do not authorize execution. Imported remote edits never silently change local scope.

Standalone Junji uses `junji-board visibility` without requiring Yokai. After its
green bar and required commit/clean-tree checks it records `verified --phase P0 --commit SHA`, then
runs `junji-board visibility sync`. During Yokai execution, agent turns do not publish: the supervisor owns verification receipts.

## Validation

```sh
cargo test --workspace
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
```

For uncertain creation, `yokai visibility resolve --input resolution.json` can bind an explicitly
selected existing issue or authorize retry after checking Jira. The resolution names `phase_id`
(null for the parent) and either `issue_key` or `confirm_absent: true`; it requires interactive
review. A fixed registered OAuth callback can use login's `--redirect-port PORT` option.

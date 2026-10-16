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

## Propose, review and accept the backlog

`begin` creates an empty effort. `refine` and `iterate` first save a proposal, then wait for the
user to accept the exact split. Proposals use temporary labels rather than permanent phase IDs:

```json
{
  "cards": [
    {"label":"foundation","title":"Foundation","description":"Shared tokens"},
    {"label":"surface","title":"Surface","description":"Use the tokens","depends_on":["foundation"],"gated":true}
  ]
}
```

```sh
junji-board propose --revision 1 --input draft.json
junji-board show-proposal
junji-board accept-proposal --revision 2 --proposal PROPOSAL_ID
# Or retain the accepted board:
junji-board discard-proposal --revision 2 --proposal PROPOSAL_ID
```

`propose` writes `.koi/run/BACKLOG.proposed.json`, binds its exact content and review ID to an effort
marker, and renders the proposed order, full descriptions, dependencies, gates and retirements.
Repeated proposals allocate no card IDs and create no retirement history. Acceptance checks the
reviewed revision/content, assigns the next unused phase IDs, resolves temporary dependencies and
updates the accepted board atomically. It regenerates `BACKLOG.md` and points to `/junji next`.

A proposal lists the complete final card order. Keep accepted cards with `{"existing":"P0"}`.
New entries use `label`, `title`, `description`, optional `depends_on` and `gated`. Dependencies
reference either existing phase IDs or temporary labels. Replacements require a `retire` list of
`{"phase_id":"P1","reason":"Merged into foundation"}` entries; omitted accepted cards are rejected.
Retired cards retain their full original content, and their IDs are never reused. Wording-only
corrections use an existing entry's `correction` object with a reason and optional title/description.
Existing todo entries may explicitly revise dependencies/gates. Started/completed cards stay intact.

Pending review lets an in-flight phase finish, then pauses execution before another card starts.
Neither executor nor Jira consumes proposed cards. A board change during review invalidates
acceptance: inspect it, refresh with `propose --revision CURRENT --input .koi/run/BACKLOG.proposed.json`,
and obtain acceptance again. Discard uses the current board revision and proposal ID, preserves
accepted cards, and restores the previous next action. Acceptance/discard removes the draft file.
An empty, unaccepted effort cannot run or report completion. Existing boards remain accepted.

Normal `apply` patches support execution stages, plan/outcome links, blocking facts and effort
metadata. They reject new cards, scope edits, removals, reordering and dependency/gate changes; those
require a proposal. Send minimal progress patches, not full card snapshots. Pending review also
rejects starting a todo card. Preserve unrelated fields and effort YAML. Stale updates fail
closed; rendering failures leave the board authoritative and `render` repairs its summary.

## Existing efforts

Run `yokai migrate` explicitly, or use the standalone helper's `migrate` operation. Migration retains
`BACKLOG.md.legacy` byte-for-byte, including user prose and legacy tags, and keeps the original
Markdown on the imported effort. Conflicting boards, backups and legacy sources require explicit
reconciliation. Startup never imports a legacy summary or writes defaults automatically.

Completed efforts survive consolidation. Record outcomes and archived phase-plan commit identities,
then archive the effort with `consolidate --revision N --deliverable docs/spec.md` before removing
only `.koi/run/`. A later begin creates a new effort without resetting project history.

## Optional Jira connection

Use the existing Junji skill:

```text
/junji connect https://example.atlassian.net/jira/software/projects/APP/boards/2
```

Or ask your agent to connect the project to that board. You supply the URL, authenticate securely
when needed, and approve one readable summary. The agent discovers the project, Reporter, required
fields and workflows through Jira MCP tools, recommends the hierarchy, and asks only about
unresolved business choices. You do not author profile JSON or look up technical IDs.

A dedicated publishing agent uses its host's official Atlassian Jira MCP connection with OAuth.
Koi does not implement login, read Keychain/Secret Service, store or refresh tokens, or proxy MCP.
Complete any required OAuth consent through the host's connection UI, never by pasting a token.
API-token fallback and Koi's former login command are not part of this workflow. Previously stored
credentials remain untouched.

The reviewed connection pins the publishing agent host, named MCP server and optional model.
Coding agents and model tiers do not override them. For new preparation without a known requesting
host, defaults are `claude` and `atlassian`; the skill should use the requesting host when known.
Optional `--agent`, `--mcp-server` and `--model` are preparation tools, not an engineer checklist.
Publication cannot override them: change the connection through a new prepare/review.
Legacy profiles without a saved MCP server require explicit reconnect, preserving issues and bindings.

ACP does not guarantee host MCP inheritance or OAuth reuse. If the named server is unavailable,
publication remains pending without switching hosts or copying credentials. Headless publication
never opens a login browser, installs an adapter or falls back to an API token. Local work continues.

The runtime retains acceptance, verified completion, exact local approval, issue bindings and
receipts. The trusted host and publishing agent control individual remote tool calls. Readbacks
are agent-reported evidence whose structure and scope Koi checks, not an independent transport audit.
Bare narration cannot mark delivery successful; missing evidence and uncertain creates require
reconciliation. This deliberately removes per-call interception by Koi's old proxy.

The internal `prepare`, `review` and `sync` commands remain skill tooling. Preparation reads the
remote configuration without writes, then presents one summary. Review verifies exact board and
profile hashes and repeats discovery reads through the selected host. Changed reported metadata
requires renewed approval. Saving creates no issues; sync requests authorized publication afterward.

Several remote statuses may be equivalent to one local state. Active and done transitions obey
reviewed source statuses; unexpected human workflow edits require review. Blocking, retirement and
halt conditions are comments, not automatic workflow transitions. The agent selects Jira tools and arguments within the reviewed scope. Enforcement of individual
remote writes belongs to the trusted host and agent, not a runtime proxy.

Setup saves configuration only after review; sync creates the complete initial hierarchy after
refine. Accepted new cards are subsequently published automatically under that parent. This does not
authorize implementing them or bypassing human gates. A done claim is provisional until the method's
verification/commit contract succeeds; the publisher requires a matching verification receipt.

Profiles live in `.koi/adapters/jira.json`. Bindings, pending operations and delivery receipts live
in `.koi/visibility/`. Only nonsecret host/server identifiers belong there. The agent host owns its
OAuth token storage and refresh. Koi never accesses that storage, including legacy Koi credentials.

Yokai runs one host-side publishing agent at a time while either local or sandboxed execution runs.
Each operation has a bounded agent turn. Shutdown cancels an active turn and releases its local lease
before a final bounded sync attempts completion delivery. Pending publication never changes the engineering
verdict. `sync` explicitly retries pending/review operations; uncertain issue creation is searched
by its stable marker before any repeat, and remains pending if delivery cannot be established.

Hand-authored profiles are not an approval shortcut: review requires an agent-generated preparation. Explicit imports use `visibility import --input
selection.json`, where the input is `{"issue_keys":["APP-123"]}`; imports create local todo cards
and do not authorize execution. Imported remote edits never silently change local scope.

Standalone Junji uses `junji-board visibility` without requiring Yokai. After its
green bar and required commit/clean-tree checks it records `verified --phase P0 --commit SHA`, then
runs `junji-board visibility sync`, which delegates to the separate host publisher. During Yokai
execution, coding turns do not publish or create proof receipts: the supervisor owns verified local
progress and invokes the host publisher separately.

## Validation

```sh
cargo test --workspace
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
```

For uncertain creation, `yokai visibility resolve --input resolution.json` can bind an explicitly
selected existing issue or authorize retry after checking Jira. The resolution names `phase_id`
(null for the parent) and either `issue_key` or `confirm_absent: true`; it requires interactive
review.

The retired credential/proxy source files are not registered in the crate or reachable through its
commands. They remain on disk only as historical source; this workflow never reads old OS credentials.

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

A dedicated host-side agent performs discovery and publication. It receives a scoped MCP connection
through ACP, not raw Jira credentials. Coding agents do not receive that connection. The shared
runtime still owns accepted-work authorization, verified completion, issue bindings and delivery
receipts. Agent narration alone never proves a remote operation succeeded.

The internal `prepare`, `review` and `sync` commands remain available to skills and automation.
`prepare --board-url URL` performs read-only agent discovery. Named `questions` can be answered in a
request containing `board_url` and `answers`. The skill presents the resulting summary and uses
`review --input PREPARATION --approve APPROVAL_HASH` only after explicit user approval.

Review verifies the exact preparation, board revision and previous configuration, then replays the
successful read-only discovery calls. Changed metadata requires a refreshed proposal and approval;
review does not ask another model to reproduce the same recommendation. Neither preparation nor
saving creates issues. `sync` invokes the host publishing agent within the approved scope.

Optional `--agent` and `--model` overrides select the host agent for preparation or an explicit sync.
A reviewed profile retains its publisher choice; standalone defaults to the Claude ACP adapter when
none is saved. Yokai uses its configured preferred preparation candidate without changing that
standalone choice. The host agent must already be installed and authenticated. Headless publication
never installs an agent or starts authentication.

Several remote statuses may be equivalent to one local state. Active and done transitions obey
reviewed source statuses; unexpected human workflow edits require review. Blocking, retirement and
halt conditions are comments, not automatic workflow transitions. The agent selects the Jira tools
and arguments, while the scoped host transport enforces the destination and permitted mutations.

Personal scoped API tokens are also supported through the same MCP endpoint. An organization
admin must first enable **Allow API token authentication** in the Rovo MCP server's Authentication
settings. Choose **Create API token with scopes** for **MCP v2**, with only `read:jira:agent-interface`,
`write:jira:agent-interface` and `search:jira:agent-interface` scopes, then run:

```sh
junji-board visibility login --auth-method api-token \
  --site https://example.atlassian.net --cloud-id YOUR_CLOUD_UUID
```

The same options work with `yokai visibility`. Login prompts for your account email and the token
with input hidden. Never put the token in a command argument, chat, repository file or shell history.
The client checks MCP access and searches the selected site's issues before replacing stored credentials.
API tokens require an explicit cloud UUID; setup/discovery reuse that site instead of enumerating
OAuth grants, and tool calls are restricted to that cloud. Renew expired/revoked tokens with the
same login command. OAuth remains the default; `visibility login --auth-method oauth` switches back.
An explicit authentication method on `setup` starts a new login; otherwise it reuses stored credentials.
See [Atlassian's API-token guide](https://developer.atlassian.com/cloud/rovo-mcp/guides/configuring-authentication-via-api-token/).

Setup saves configuration only after review; sync creates the complete initial hierarchy after
refine. Accepted new cards are subsequently published automatically under that parent. This does not
authorize implementing them or bypassing human gates. A done claim is provisional until the method's
verification/commit contract succeeds; the publisher requires a matching verification receipt.

Profiles live in `.koi/adapters/jira.json`. Bindings, pending operations and delivery receipts live
in `.koi/visibility/`. Credentials live in macOS Keychain or Linux Secret Service (`secret-tool`),
never in repository files or the sandbox. The scoped MCP transport reuses its credential read for that process; successful login/refresh
replaces that in-memory copy. Raw credentials never appear in ACP server configuration or prompts. macOS may
ask again when you run a newly rebuilt binary or approved access only once. A headless process can reuse existing credentials; it
never starts sign-in. Browser sign-in may require a pre-registered OAuth client if dynamic
registration is unavailable (`yokai visibility login --client-id ID`).

Sign-in requests Jira read/write/search permissions and the advertised `offline_access` scope
for refresh tokens, with explicit consent. Dynamic registration declares a public native client
with its loopback callback and the same scopes used in the authorization request.
If Atlassian displays `invalid_request` after you click
Accept, authorization has not returned to the local callback and no credential has been saved.
Start a fresh `junji-board visibility login` (or `yokai visibility login`) and keep that terminal
running, then rerun setup. Reopening an old sign-in tab does not restart the listener.
If a fresh attempt fails at the same point, record Atlassian's error/request ID for support.
An organization administrator can check the
[MCP domain settings](https://support.atlassian.com/security-and-access-policies/docs/available-atlassian-mcp-server-domains/)
for the loopback redirect; a specific domain/consent block is covered by
[Atlassian's troubleshooting guide](https://support.atlassian.com/rovo/kb/fix-oauth-consent-block-for-atlassian-rovo-mcp-server-in-atlassian-cloud/).
The generic `invalid_request` page alone does not establish a domain-policy failure.

Yokai runs one host-side publishing agent at a time while either local or sandboxed execution runs.
Each operation has a bounded agent turn. Shutdown revokes an active turn and releases its local lease
before a final bounded sync attempts completion delivery. Pending publication never changes the engineering
verdict. `sync` explicitly retries pending/review operations; uncertain issue creation is searched
by its stable marker before any repeat, and remains pending if delivery cannot be established.

Advanced tool-catalog diagnostics remain available through `visibility discover`. Hand-authored
profiles are not an approval shortcut: review requires an agent-generated preparation. Explicit imports use `visibility import --input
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
review. A fixed registered OAuth callback can use login's `--redirect-port PORT` option.

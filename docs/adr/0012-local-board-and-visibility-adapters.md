# Mandatory local execution board and optional visibility adapters

Status: accepted. Changes the execution
storage contract described in framework ADR-0006/0007.

The durable, service-independent board in the project home is mandatory for Junji and Yokai.
External integrations are opt-in. Junji owns the board format and execution semantics; Yokai
implements that repository-file contract without requiring installed method skills. Both update
the local board without requiring an external connection. Adapters translate its cards and states
into external services and own their connection configuration, authentication, remote mappings
and sync state.
This keeps the shared method/driver contract independent of Jira or any other provider.

External work enters through explicit imports. After import, the local board is authoritative;
conflicting remote edits are surfaced for review rather than automatically changing local work.
An external completed status never constitutes verified engineering completion. The local board
is authoritative for work descriptions, phase order, dependencies, human gates and progress.
BACKLOG.md remains as a generated, read-only summary for browsing in GitHub and text editors.
Junji and Yokai never use that summary as execution input; editing it does not revise the board.

Normal board mutations use validated update operations that check revisions, preserve unrelated
fields and regenerate the summary. Standalone Junji has board tooling independent of Yokai;
the driver links the same Rust `koi-board` library without installed skill dependencies. The
standalone `junji-board` binary exposes validated board and optional adapter operations. It does
not initialize driver settings or make method decisions. Both binaries share one model, validator,
legacy importer and publication engine; projects contain data and Markdown, not copied runtimes.

A board card is an executable phase, grouped by effort. This replaces the earlier design's
separate deliverable cards and many-to-many phase mapping with one local execution model.

Detailed phase plans and their outcomes remain linked Markdown artifacts. The board holds card
descriptions and execution state, while the existing Build loop continues to use the phase plan
as its specification. Phase-plan Markdown does not mirror authoritative execution status.

The adapter-facing card lifecycle is fixed: todo, active, done, and blocked. It is derived from
local execution state, which retains planning, building and sealing stages for safe resumption.
Blocked denotes an explicitly declared dependency or decision; a failed execution attempt alone
does not establish it.
Adapters discover the connected board's current columns and workflow rather than assume standard
names. Each local state has one reviewed remote target, while several remote statuses may be
recognized as equivalent to that local state. Available transitions must be respected;
phase-specific remote transitions are outside the initial mapping model.

In v1, each card has at most one external destination. A local board may contain cards connected
to different services, with each adapter maintaining its own mapping and sync state.

Jira is the first adapter shipped. The board model and adapter boundary remain service-independent;
GitHub and Todoist adapters are later additions.

Work may originate in a run without pre-existing Jira issues. The Jira adapter creates the remote
hierarchy from the local board, supporting either one parent issue with subtasks or one epic with
tasks. The hierarchy mode is selected for the effort; Jira issue types and parent relationships
are the adapter's translation responsibility rather than the local board's vocabulary.

The effort maps to the remote parent issue or epic, and executable cards map to its subtasks or tasks.

The complete remote hierarchy is published after review of the board produced by Junji refine,
before execution begins. Later execution publishes progress against those work items.

The durable project board lives at `.koi/board.json` and groups cards by effort. Completed efforts
remain on that board after consolidation; each effort has its own remote parent issue or epic.

Opting an effort into publishing authorizes automatic creation of remote children for cards
discovered later during execution. These cards use the effort's existing parent and reviewed
adapter configuration; they do not require another board review merely to be published.
Publishing newly discovered work does not authorize its implementation or bypass human gates.

Backlog decomposition has a proposal/acceptance boundary. Begin creates an empty effort; refine and
iterate save a separate `.koi/run/BACKLOG.proposed.json` using temporary labels and wait for acceptance.
Only acceptance assigns durable card/phase identities or retires replaced accepted work. The accepted
board remains authoritative during review. A pending marker pauses execution at the next phase
boundary; an in-flight phase can finish. Drafts never publish. Acceptance checks the reviewed content
and board revision; intervening changes require a refreshed review. Discard restores the prior next
action without changing accepted cards. Existing boards remain accepted by default.

Accepted scope splits/merges explicitly retire replaced unstarted cards with accurate reasons and
complete original content, then allocate fresh identities. Wording-only corrections keep identity.
Started/completed history and external bindings remain intact. PLAN retains strategy/rationale, and
BACKLOG.md remains the read-only view of accepted work rather than a draft authoring surface.

The Jira adapter supports browser OAuth by default and an explicitly selected scoped personal
API token when the organization enables that authentication method. Both use the same MCP
transport and host OS credential store. API-token login verifies read access before replacing
credentials and pins tool calls to an explicit cloud ID because these tokens are not site-bound.
Authentication never changes the reviewed publication destination or authorizes execution.

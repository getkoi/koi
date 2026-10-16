# Board and visibility

Shared vocabulary for the local execution board and optional visibility integrations across the
Junji method, Yokai driver and external work services.

## Language

**Board**:
The mandatory, durable local collection of executable cards shared by Junji and Yokai, grouped by
effort. It is authoritative for execution, including work originating locally or explicitly imported.
_Avoid_: Jira board (when referring to the local board)

**Backlog proposal**:
A reviewable candidate split or reshape of work. It has temporary labels, no executable card
identities, and cannot be executed or published before acceptance.

**Backlog acceptance**:
The user's agreement to the exact proposed split. It creates executable cards and preserves the
history of accepted work that is replaced.

**Card**:
One coherent, independently verifiable execution phase on the local board, with its work
description, position, dependencies, human gates and progress.
_Avoid_: issue (unless referring to an external service's work item)

**Effort group**:
The collection of cards belonging to one engineering effort on the project board. It retains that
effort's identity after consolidation and, when publishing is enabled, corresponds to one external
parent work item.

**Card state**:
A card's visibility state, derived from execution: todo, active, done, or blocked. Blocked means
an explicitly declared dependency or decision prevents progress, rather than merely a failed
execution attempt.
_Avoid_: phase status, remote status

**Execution stage**:
The current act within an active card: planning, building, or sealing. It identifies where
execution resumes and remains distinct from the adapter-facing card state.

**Status mapping**:
The reviewed correspondence between local card states and a connected board's workflow statuses.
A local state has one remote target and may recognize several remote statuses as equivalent.

**Adapter**:
The connection between a local board and an external work service, translating work and progress
between their respective models.
_Avoid_: connector (reserved for the agent-facing ACP port)

**Publishing agent**:
The agent that translates authorized local work and verified progress into operations on an external
work service. It does not decide whether local work was accepted or successfully completed.

**Publication authorization**:
The user's approval of a destination and publication scope. It may cover later accepted work without
also authorizing that work's execution or bypassing its human gates.

**Delivery receipt**:
The durable record of an external publication attempt and its reported readback outcome. An uncertain outcome
requires reconciliation rather than assuming success or repeating a potentially completed creation.

**Connection preparation**:
A reviewable proposal for where and how an effort will be published, including its remote hierarchy,
required defaults and status mapping. Preparation does not authorize publication.

**Import**:
An explicit selection of external work brought into the local board. Subsequent external edits
do not automatically revise the imported local work.

**Sync conflict**:
A difference between local intent and an external edit that requires review before reconciliation.
An external completion does not establish verified local completion.

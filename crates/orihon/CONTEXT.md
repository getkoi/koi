# orihon — context

Domain glossary for the independent local artifact authoring and review module.

## Language

**Artifact**:
A self-contained directory containing `artifact.json`, constrained `artifact.mdx`,
append-only `feedback.jsonl`, and `assets/`.
_Avoid_: page, dashboard, chat response

**Draft**:
An artifact below `.koi/orihon/artifacts/drafts/`. Disposable and optionally ignored,
but never silently deleted or replaced.
_Avoid_: temporary file, run artifact

**Design language**:
The visual package an artifact records in `artifact.json` `theme`. Built-in value is `dotto`. The reader paints overlay B / light paper; hours are out of chrome.
_Avoid_: koi (as a theme name), dark mode

**Reader**:
The embedded local React surface that parses author source without evaluating it and
collects human review drafts.
_Avoid_: editor, hosted app

**Catalog**:
The closed TypeScript-authored set of semantic components and literal props accepted by
preflight and the reader.
_Avoid_: component library, project extensions

**Submitted batch**:
One deliberate reader action that appends exactly one complete `batch_submitted` event.
Browser drafts are not submitted feedback.
_Avoid_: autosave, individual comment write

**Source revision**:
The `sha256:` digest of exact `artifact.mdx` bytes at the time source or feedback is
referenced.
_Avoid_: version number, mutable metadata

**Historical target**:
The immutable component ID, source span, quote context, optional `origin`
(`selection` or `element`), and source revision recorded by a comment.
_Avoid_: current anchor

**Presentation anchor**:
The reader's derived current location for a historical target. It may resolve by
component or quote, or be visibly stale; it never rewrites history.
_Avoid_: updated target

**Agent reply**:
An `agent_replied` event on the artifact's JSONL, written by `orihon reply`.
It answers a submitted comment in-thread.
_Avoid_: chat answer, separate conversation file

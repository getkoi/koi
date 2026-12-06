# One source per rule in the skill

## Status

Accepted. Amends [0004](0004-chat-contract-and-document-types.md) (no always-on summaries in
`SKILL.md`) and [0015](0015-plan-and-board-formats.md) (the board is the skill's native vocabulary).

## Context

A review of the skill as text an agent reads on every run found the same meaning stated in several
places, and the primary path described indirectly:

- Verbs and METHOD spoke the legacy `BACKLOG.md` vocabulary. New runs, which use `BOARD.json`,
  depended on a translation table the agent had to apply to every sentence. Three verbs even
  required `BACKLOG.md` to exist and stopped on a new run.
- `next.md` and `METHOD.template.md` both carried the seven steps and had started to differ.
- The rule for editing `.koi/run/CONTEXT.md` was restated in seven files, next to 23 quoted copies
  of template spans kept in sync by a test.
- `SKILL.md` repeated `references/chat.md` and `references/docs.md` as summaries.

## Decision

1. **The board is native.** Verbs and METHOD say board, card, `status`, `nextAction` and
   `koi board move`. The legacy format is disclosed: `references/legacy-backlog.md` maps board terms
   onto `BACKLOG.md`, behind one pointer in `SKILL.md`. METHOD keeps one legacy paragraph, because a
   driver reads it without the skill installed.
2. **METHOD owns the seven steps.** `next.md` tells the window to read the run's `METHOD.md` and
   keeps only what belongs to the verb: its option and the notes a skill-loaded window needs.
3. **One edit rule for CONTEXT.** `references/docs.md` states it (read the file, replace a span
   copied from that read); verbs point at it. Verbs no longer quote template spans, so the read is
   the only source of the old text.
4. **Pointers, not summaries.** `SKILL.md` points at `references/chat.md` and `references/docs.md`
   and keeps one line of each. Option parsing rules live once, in `SKILL.md › Dispatch`.
5. **Steps end on a checkable "Done when"** where the bound was vague.

## Consequences

- Existing runs keep their copied METHOD, which stays authoritative; the new template reaches new
  runs only.
- `tests/junji/package.test.cjs` no longer checks quoted spans. It checks that the edit rule exists
  in `references/docs.md`, that the verbs point at it, and that no verb quotes a template span.
- The method glossary and `diagrams.md` are repository docs and live in `docs/junji/`.

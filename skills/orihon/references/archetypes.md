# Guided archetypes

## proposal

Use for a recommendation with alternatives and trade-offs. Required visible structure:
`ArtifactHeader`, `Summary`, `Decision`, and `Question`. Compose options with
`layout="columns"` when they should be compared side by side. Mark at most one
`recommended` option. Use `Tradeoff kind="pro"` / `kind="con"` instead of stacking
identical cards.

## question-deep-dive

Use when one technical question needs evidence before the reader can answer. Required:
`ArtifactHeader`, `Summary`, `Section`, and `Question`. Lead with a short answer, then
numbered or disclosed steps, `Tabs` for equivalent excerpts, and a `Glossary` for
terms the section depends on.

## plan-review

Use for an ordered implementation plan awaiting correction or approval. Required:
`ArtifactHeader`, `Summary`, `Timeline`, and `Question`. Give each `Step` a `when` and
`owner` when known. Record leftovers as `OpenQuestion`, not as another timeline step.

## pr-walkthrough

Use to explain a bounded code change and ask for review direction. Required:
`ArtifactHeader`, `Summary`, `Diff`, and `Question`. Wrap the important hunks in
`FileCard` with an `attention` level so reviewers can skip safe files.

## research-brief

Use for a bounded investigation whose claims need traceable support. Required:
`ArtifactHeader`, `Summary`, `Evidence`, and `Question`. Keep sources beside claims.
Use `Stat` for counts that would otherwise hide in a paragraph.

## freeform

Use only when the guided shapes do not fit. It still uses the closed catalog and must
set `ArtifactHeader.readerGoal`. Required: `ArtifactHeader` and `Summary`.

For every archetype, the first fold must show what needs attention, the short answer,
and what the reader should do. Supporting argument and labeled detail follow.

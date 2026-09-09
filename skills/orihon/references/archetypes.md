# Guided archetypes

## proposal

Use for a recommendation with alternatives and trade-offs. Required visible structure:
`ArtifactHeader`, `Summary`, `Decision`, and `Question`.

## question-deep-dive

Use when one technical question needs evidence before the reader can answer. Required:
`ArtifactHeader`, `Summary`, `Section`, and `Question`.

## plan-review

Use for an ordered implementation plan awaiting correction or approval. Required:
`ArtifactHeader`, `Summary`, `Timeline`, and `Question`.

## pr-walkthrough

Use to explain a bounded code change and ask for review direction. Required:
`ArtifactHeader`, `Summary`, `Diff`, and `Question`.

## research-brief

Use for a bounded investigation whose claims need traceable support. Required:
`ArtifactHeader`, `Summary`, `Evidence`, and `Question`.

## freeform

Use only when the guided shapes do not fit. It still uses the closed catalog and must
set `ArtifactHeader.readerGoal`. Required: `ArtifactHeader` and `Summary`.

For every archetype, the first fold must show what needs attention, the short answer,
and what the reader should do. Supporting argument and labeled detail follow.

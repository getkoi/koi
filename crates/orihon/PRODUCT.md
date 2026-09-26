# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

**The human reviewer.** A developer (or other project owner) has an agent-authored
document that does not fit in chat: a proposal, plan review, research brief, PR
walkthrough, or similar. They open the local Orihon reader to understand that
artifact and send one honest feedback batch.

The coding agent that writes constrained MDX and later acts on submitted JSONL is
a collaborator in the loop, not the primary user of the reader UI.

## Product Purpose

**orihon** is koi's local reading and review surface for agent-authored documents.
An agent writes a self-contained artifact (constrained MDX + identity + assets +
append-only feedback). A person reads it in an embedded React reader on loopback
and submits review. The next session reads that batch from disk.

It exists because long reasoning in a chat window is a bad review surface: the
window is disposable, comments vanish, and the agent still claims the work is
done. Orihon keeps the document and the review with the files.

Success is a reviewer finishing a read, sending one complete batch, and a later
agent session acting on that log — not on remembered chat.

Orihon is independent: it is not a junji verb and yokai does not invoke it.

## Positioning

A neighboring hosted docs app, Notion page, or chat canvas cannot copy this
honestly: **the filesystem is the review surface.** Source is a closed semantic
catalog; the browser parses it and never evaluates author JavaScript. Comments
are not real until Send batch. Historical targets are immutable. The server
binds loopback only. There are no accounts, no remote listeners, and no silent
overwrite of an existing bundle.

## Operating Context

Typical loop, from the project under review:

1. `orihon init` (and `orihon ignore` only after the user confirms the diff).
2. Explicit helper invocation (`/orihon` plus an archetype), which writes a
   draft, runs `orihon check` until it passes, and `orihon open`s the reader.
3. The reviewer comments in the browser; Send batch appends one `batch_submitted`
   event to `feedback.jsonl`.
4. The agent reads `orihon feedback`, replies with `orihon reply` when a comment
   asks for an answer, revises `artifact.mdx`, and lets the reader reload.
5. `orihon promote` only after the user picks a durable destination. `orihon stop`
   is explicit shutdown.

Drafts live under `.koi/orihon/artifacts/drafts/`. That project-home path survives
junji `consolidate`. Runtime descriptors live in per-user cache, not in the
bundle. Source builds of the reader need Node >= 20.19 and pnpm; released
binaries embed the reader.

This crate lives in the koi monorepo. Root `PRODUCT.md` / `DESIGN.md` describe
the koi marketing site and **dotto**. They are not Orihon's product record or
visual authority. The reader's visual world is **overlay B / light paper**,
recorded in [`DESIGN.md`](DESIGN.md). Hours (yoru / yoi / asa / hiru) are out of
reader chrome. Keyboard-complete review includes Comment mode (Ctrl/⌘I) and Zen
(Ctrl/⌘Z), ignored inside fields.

## Capabilities and Constraints

Confirmed:

- Artifact bundle: `artifact.json`, `artifact.mdx`, `feedback.jsonl`, `assets/`.
- Closed catalog (TypeScript source of truth; Rust embeds `generated/catalog.json`).
- Preflight (`orihon check`) and the reader share acceptance fixtures; neither
  path compiles or evaluates author MDX.
- Rejected in source: imports, expressions, raw HTML, `className`, `style`,
  remote embeds, unknown components.
- Loopback-only Axum (`127.0.0.1` and `::1`). One process per artifact; reuse by
  health check; no idle timeout and no takeover flag in v1.
- Server is the only `feedback.jsonl` writer. Browser drafts are not feedback.
- Historical comment targets are immutable; the reader derives a presentation
  anchor or marks stale.
- Promotion moves the complete bundle and never overwrites an existing path.
- Built-in `artifact.json` `theme` value today is `dotto`. The reader paints
  overlay B / light paper and does not remap hours. `koi` is a rejected theme
  name. A later `data-theme` token map attaches without forking layout. The
  catalog contract stays.

Undecided (do not invent):

- Whether promotion-as-kept-document is a primary success metric (it is a
  supported action, not the job this record optimizes for).
- Outline as a third column at wide width, duplicate Send, and a dedicated
  mobile review rail.

Terminology: use [`CONTEXT.md`](CONTEXT.md) — artifact, draft, reader, catalog,
submitted batch, source revision, historical target, presentation anchor, agent
reply. Do not call the reader an editor or a hosted app.

## Brand Commitments

- Product name **orihon** (Orihon in sentence case when grammar needs it).
  Umbrella product is **koi**. Do not present Orihon as a junji phase or a yokai
  feature.
- Voice: quieter and utilitarian than the koi landing world. Exact, local,
  filesystem-plain. No landing-page mythology in the reader chrome. Aphorism is
  allowed only when it names a real rule (e.g. drafts are not feedback).
- Personality inherited only as *exacting* and *hand-crafted* in the instrument
  sense — not as pixel-art spectacle, hour-cycle marketing, or The Sentinel /
  Kitsune cast. Those belong to other koi surfaces.
- No requirement to look like `site/` or to follow root `DESIGN.md`.

## Evidence on Hand

Real product copy and contracts (do not fabricate testimonials, usage numbers,
or hosted-app claims):

- [`site/src/content/docs/orihon.mdx`](../../site/src/content/docs/orihon.mdx)
- [`CONTEXT.md`](CONTEXT.md), [`docs/architecture.md`](docs/architecture.md),
  [`docs/adr/`](docs/adr/)
- [`skills/orihon/SKILL.md`](../../skills/orihon/SKILL.md)
- Working reader under `reader/` (incumbent UI is evidence of behavior, not of
  the visual world to keep)

Absent: published case studies, customer quotes, benchmarks, pricing.

## Product Principles

1. **Disk is the review.** Chat is a disposable cache. Submitted JSONL and
   `artifact.mdx` are what the next window may trust.
2. **One deliberate send.** Browser marks are drafts until Send batch. One send,
   one complete event.
3. **Closed and unevaluated.** Author source is a catalog, not a program. Safety
   is the product, not a footnote.
4. **Stay on this machine.** Loopback, no accounts, no remote listeners.
5. **Preserve the bundle.** Identity, source, assets, and history move together.
   Never silently delete, overwrite, or split them.

## Accessibility & Inclusion

The reader already includes an axe scan in tests. No Orihon-specific legal
standard was set in this interview. Until one is, treat keyboard-complete review
(read, select, comment, send) as a product requirement, not decoration.

# State map (Playwright, 2026-09-19)

Captured from `http://127.0.0.1:8765/reader-directions.html` (desktop 1280×900 unless noted). Prototype: `crates/orihon/.impeccable/mocks/direction/reader-directions.html`.

| File | Interaction | What it shows |
|---|---|---|
| `01-desktop-first-viewport.png` | Load | Chrome, summary, TOC, review rail, statusline |
| `02-chrome.png` | — | Wordmark, artifact id, Send 1 draft |
| `03-statusline.png` | Idle | Comment Ctrl+I, Zen Ctrl+Z |
| `04-toc-expanded.png` | — | Course spine, numbers, kinds, tick on 01 |
| `05-summary.png` | — | Short answer, stats, chips |
| `06-rail.png` | — | Draft / submitted / stale / agent reply |
| `07-toc-collapsed.png` | Click “On this page” | Current title + 1 / 7 |
| `08-toc-current-walk.png` | Click TOC 05 | Fill + tick on Walk the change |
| `09-file-attention.png` | Scroll #walk | Open FileCard + diff |
| `10-file-safe-collapsed.png` | — | Compact safe row |
| `11-decision.png` | — | Question full width, badge below, options |
| `12-notes.png` | — | Shared `.note` shell (risk high/medium, open question) |
| `13-question-idle.png` | — | Choice / Also / revision / Approve |
| `14-file-safe-open.png` | Click safe summary | 13px body |
| `15-question-choice-approved.png` | Click Yes, Approve | Selected row + primary Approve |
| `16-mockup.png` | — | Tight empty-comments mockup |
| `17-tokens.png` | Scroll footer | Live token audit squares |
| `18-comment-hover.png` | Comment on, hover h2 | Outline + Comment tag |
| `19-comment-statusline.png` | Comment on | “hover a block, or select text” |
| `20-composer-from-hover.png` | Click hovered block | Composer quote from the block |
| `21-composer-from-selection.png` | Select prose | Composer quote from the selection |
| `22-zen-on.png` | Ctrl/click Zen | Rail hidden, reading column only |
| `23-zen-statusline.png` | Zen on | Status “Reading” |
| `24-callouts.png` | — | Section + note/warning/decision Callouts |
| `25-checks.png` | — | FileTree, diagram, code tabs |
| `26-timeline-glossary.png` | — | Glossary, Details, mockup |
| `27-after-send.png` | Click Send | Batch submitted |
| `28-statusline-sent.png` | After Send | “On disk. No drafts.” |
| `29-walk-timeline.png` | — | FileCards + Timeline |
| `30-code-tab-ts.png` | Click parse.ts tab | Second tab panel |
| `31-mobile-first.png` | 390×844 | Stacked chrome / article |
| `32-mobile-toc.png` | 390×844 | Kinds hidden, titles wrap |
| `33-mobile-question.png` | 390×844 | Option rows |
| `34-mobile-rail.png` | 390×844 | Rail under article |
| `35-mobile-statusline.png` | 390×844 | Comment + Zen |

Earlier process stills (not canonical) live in `../session-stills/`.

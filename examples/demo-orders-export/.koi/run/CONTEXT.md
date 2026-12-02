# Weekly orders export — context

## What this is

Export every sales order in a selected date range as a CSV, whichever page of the orders list is open.

## Language

**Orders page**:
The paged list of sales orders, filtered by the date the order was placed.
_Avoid_: report, dashboard

**Export**:
The CSV file of all orders in the selected date range.
_Avoid_: download, dump

## Locked decisions

- **Scope:** export the selected date range only; a scheduled weekly email is out of scope.
- **Dependencies:** Node 18+ standard library only; no CSV package.
- **Integration boundary:** `src/export.js` reads orders only through `listOrders` in `src/orders.js`.

## Skills

**Must:** none

**Available:** none

**By role:** none

## Toolchain

- **Build:** not needed
- **Test:** `npm test` (runs `node --test`)
- **Lint:** not found

## Verification bar (load-bearing — this is how "done" is decided)

- **Repo gates:** `npm test` exits 0.
- **Commit hygiene:** Conventional Commits, one commit per phase.

## File map

- **Change:** `src/export.js` (new), `test/export.test.js` (new).
- **Leave untouched:** `src/orders.js`.
- **Fixtures:** the four orders in `src/orders.js`.

## Deliverable spec model

- **Format:** narrative default (no house style found).
- **Section outline:**
  1. `What the export does` — the range, the columns, the quoting rule.
  2. `How it was verified` — the tests that pin it.
- **Location:** `docs/`
- **Filename:** `orders-export.md`

## Standing overrides

- **Branch:** the current branch.
- **Push policy:** commit locally, never push.

## Code style & commits

ES modules, two-space indent, Conventional Commits.

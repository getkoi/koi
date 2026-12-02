# Weekly orders export — plan

> The filesystem is the durable memory. The context window is a disposable cache.

## Problem / request

The finance team copies each week's sales orders into a spreadsheet by hand. They want one CSV with
every order in the selected week, whichever page of the orders list is open.

## Chosen approach

A small `src/export.js` module: gather every page of `listOrders` for the range, turn the orders into
CSV, and hand the orders page a file name and body for its download button.

## Reasoning & alternatives

Reading every page through `listOrders` keeps the date filter in one place. A CSV library would be
more than this needs: the only tricky rule is quoting a field that contains a comma.

## Key decisions

- **Scope:** the selected date range only — scheduling a weekly email can wait.
- **No dependencies:** the standard library is enough for three columns and a quoting rule.

## Success criteria

The team filters a week, downloads the file and opens it in their spreadsheet with every order present.

## Open questions

None.

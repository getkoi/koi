# Dotto ships as a shared CSS package

- **Status**: Accepted
- **Date**: 2026-09-11

## Context

The site and the Orihon reader both need the same hour tokens and open-box primitive
styles. Dotto lived only under `site/src/dotto/`, so Orihon copied hexes into a private
`--orihon-*` sheet and painted catalog blocks as generic cards. A third-party design
language cannot plug in if the contract is a site folder.

## Decision

Dotto’s tokens and CSS primitives live in the `@getkoi/dotto` package at
`packages/dotto/`. The site and Orihon both consume that package. React wrappers stay
with each consumer. Slot names stay unprefixed. Font files stay with each consumer;
the package names `--font-sans`, `--font-display`, and `--font-mono` only.

## Consequences

Site chrome and Orihon building blocks paint the same open-box contract. Extracting a
custom design language means implementing that contract, not forking Orihon’s catalog
renderer. The site must install the local package. Font faces are no longer declared
inside Dotto tokens.

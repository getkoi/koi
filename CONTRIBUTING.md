# Contributing to koi

Thanks for helping. This one repository holds all of koi ([ADR-0014](docs/adr/0014-one-repository.md)):
the Junji method skill (`skills/junji/`, including its Node board script), the Yokai runtime
(`crates/yokai/`), the shared ACP connector (`crates/tori/`), the optional `/yokai` helper skill
(`skills/yokai/`), the decision records (`docs/adr/`) and the website (`site/`). Everything is
released together under one version; see [RELEASE.md](RELEASE.md).

Terminology starts at [CONTEXT-MAP.md](CONTEXT-MAP.md). [AGENTS.md](AGENTS.md) describes the repo
layout and conventions in more detail.

## Build and test

You need a recent stable Rust toolchain (the workspace uses dependencies that require Rust 1.85 or
newer). From the repository root:

```bash
cargo build --locked
cargo test --locked
cargo fmt --all --check
cargo clippy --all-targets --all-features --locked -- -D warnings
```

Check the Junji skill package (CI runs the same test on Node 18 and 22) whenever you touch
`skills/junji/`:

```bash
node --test tests/junji/*.test.cjs
```

`skills/junji/scripts/` ships to users: keep those scripts CommonJS, dependency-free and working on
Node 18. The board tool is not one of them: it is `koi board` (`crates/koi`, backed by
`crates/koi-board`, which Yokai shares), tested in `crates/koi/tests/board.rs`.

`./install.sh` release-builds and installs the `koi` and `yokai` binaries into `~/.cargo/bin`.
To try `koi setup` against your working tree, build the skills archive and point at it:
`bash scripts/package-skills.sh /tmp/koi-skills.tar.gz && koi setup --skills-archive /tmp/koi-skills.tar.gz`
(use a temporary `HOME` to keep your real agent folders untouched).
`bash scripts/link-skills.sh` symlinks the local skills into `~/.claude/skills` for manual testing.

To run a branch as your koi, use `koi try` ([ADR-0021](docs/adr/0021-koi-try.md)). It builds koi
and yokai from a branch, a tag, a commit or a pull request number, and your installed `koi` and
`yokai` run that build, with that ref's skills, until you end it:

```bash
koi try my-branch      # inside a checkout: that checkout's branch, pushed or not
koi try 164            # a pull request, from GitHub
koi try                # what is active
koi try --off          # back to the installed release and its skills
```

Only committed work is built. `koi setup` during a tryout installs that ref's skills, not a
release's. The installed release is never replaced, so `koi try --off` works
even when the build does not. `koi update` refuses while a tryout is active.

### Site

The website lives in `site/` (TanStack Start, React and Nitro on Node.js 24 with pnpm 12). From `site/`:

```bash
pnpm install --frozen-lockfile
pnpm run check
pnpm test
pnpm run build
```

Run `pnpm run validate:recipes` if you touched sensor recipes. Visual changes follow
[`site/DESIGN.md`](site/DESIGN.md) and the root [`PRODUCT.md`](PRODUCT.md).

## Commit messages

Use [Conventional Commits](https://www.conventionalcommits.org/). This is required:
release-please reads the commit history to choose the next version and write the changelog.

```text
feat(yokai): add --until to the run loop
fix(tori): retry when the agent closes the stream early
docs: explain sandbox templates
chore: bump dependencies
```

- Types: `feat`, `fix`, `docs`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`.
- Scope is optional; use the crate or area (`yokai`, `tori`, `junji`, `skill`, `site`, `adr`).
- Mark breaking changes with `!` (`feat(yokai)!: ...`) or a `BREAKING CHANGE:` footer.
- Give the PR title the same form: when a PR is squash-merged, its title becomes the commit.

## Pull requests

1. Fork the repository (or create a branch if you have write access) from `main`.
2. Keep each PR focused on one change. Add or update tests for behavior changes.
3. Run the checks above that cover what you changed before pushing.
4. Open the PR against `main` and fill in the template. Link related issues.
5. A maintainer reviews it. Address feedback with new commits that also follow the convention.

For large or behavior-changing work, open an issue first so we can agree on the approach.

## Decisions are ADRs

Decisions that change behavior are recorded as Architecture Decision Records, numbered
sequentially (`NNNN-short-title.md`), with a short status line and the decision in plain prose:

- Yokai driver behavior: `crates/yokai/docs/adr/`.
- The shared skill and driver on-disk convention (`.koi/`): `docs/adr/`.
- Junji method packaging: `docs/adr/junji/`.
- Site design: `site/` (see `site/DESIGN.md`).

When a decision replaces or narrows an earlier one, say so in the new ADR ("Amends ADR-0007")
instead of rewriting history in the old record.

## Reporting security issues

Do not open a public issue for vulnerabilities. See [SECURITY.md](SECURITY.md).

## License

By contributing, you agree that your contributions are licensed under the [MIT License](LICENSE).

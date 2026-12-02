# Contributing to the koi site

Thanks for helping. This is the koi website and documentation (Next.js 16, React 19, Bun).

- Install with `bun install`, run with `bun run dev`.
- Before pushing, run `bun run check`, `bun run test` and, if you touched sensor recipes,
  `bun run validate:recipes`. `bun run build` must succeed.
- Docs prose lives in `src/content/docs/` (MDX). Visual changes follow the root `PRODUCT.md` and
  the **dotto** design system in `src/dotto/`.
- Use [Conventional Commits](https://www.conventionalcommits.org/) (`docs: ...`, `fix(site): ...`).
- Open pull requests against `main`. Product or method questions belong in
  [getkoi/koi](https://github.com/getkoi/koi) or [getkoi/junji](https://github.com/getkoi/junji).

The full contributor guide is in
[getkoi/koi's CONTRIBUTING.md](https://github.com/getkoi/koi/blob/main/CONTRIBUTING.md).
By contributing, you agree that your contributions are licensed under the [MIT License](LICENSE).

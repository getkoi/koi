# Product

## Register

brand

## Users

**Developers evaluating Koi, deciding whether to adopt it.** Senior and staff engineers and
tinkerers who run long, high-stakes efforts through coding agents: ports, migrations, large
refactors, greenfield builds. They arrive skeptical. They have watched agents claim finished work
that was not finished and lose the plot after compaction. In the first thirty seconds they judge
whether this is a serious instrument or another autonomous-agent toy. The landing page must answer
*what Koi is* and *why it exists* in that time: a small set of tools that plug into the project and
harness they already use, not a new harness they must adopt. Names (Junji, Yokai) and workflows
come after. Their context: a GitHub link, a browser tab, a terminal one keystroke away. The job is
a bet: *"can I trust this to drive a project I actually care about?"*

Secondary readers: practitioners already running Yokai, engineers at VTEX who use Koi daily, and
peers in the AI-engineering community. The site rewards them too, but it is tuned for the
first-time evaluator. It is written for Brazilian Portuguese and US English readers alike.

## Product purpose

Koi exists because long agent-driven work dies in the context window. The window fills. Compact,
handoff and summarize drop the plot, and the agent still claims the work is done. Koi is a small
set of tools that plug into the project and harness you already use. Together they carry that
work across sessions; each piece also works alone. Its thesis: **the filesystem is durable memory;
the context window is a disposable cache.** A big effort becomes an ordered list of small,
independently verifiable phases, and every phase is verified *on disk* (a passing gate and a real
commit), never trusted from the agent's own report.

- **Junji** is the standalone method skill. It writes the plan, decisions, verification commands
  and phase board under `.koi/run/`. Its first run ends with `/junji next`; its board commands are
  `koi board status|move`. Install: `koi setup` (or `npx skills add getkoi/koi --skill junji`, or in
  Claude Code `/plugin marketplace add getkoi/koi` then `/plugin install junji@getkoi`).
- **koi** is the installer CLI: the `koi-installer.sh` one-liner from the GitHub Release, then
  `koi setup` (skills and yokai at one version), `koi doctor`, and `koi update`.
- **Yokai** is the optional driver CLI. It runs prepared phases through a configured coding agent
  (Plan → Build → Seal, plus recovery) and checks each outcome in the repository. Install:
  `koi setup` installs it from the same release (update with `koi update`).
- **Tori**, the ACP client inside Yokai, is an implementation detail and never a first-screen name.

The user keeps the calls that need a human: the plan, the grilling, gated phases, sensors.

## The public site

The site lives in [`site/`](site/) (TanStack Start, Bun); [`site/PRODUCT.md`](site/PRODUCT.md) is its short brief. Portuguese
is at the root and English under `/en`. Every page exists in both languages with the same topic ID.

- **Landing.** Introduces the method through one example: the actual `.koi/run/` folder and the
  files the next agent reads. One first-run prompt to copy.
- **Documentation** (`/docs`). The handbook for Koi, Junji and Yokai, with the twelve Junji verbs
  as printed cards. Getting started is its First run topic (`/docs/koi/quickstart`); the old
  `/guia` and `/en/getting-started` addresses redirect there.
- **Recipes** (`/receitas`, `/en/recipes`). Copyable sensor and sandbox recipes.
- **Stories** (`/historias`, `/en/stories`). The author's field notes, with their illustrations.
- **Author** (`/autor`, `/en/author`). Who builds Koi.
- **Pricing** (`/preco`, `/en/pricing`). Free forever, no paywall; the only place that invites
  sponsorship.

Machine-readable editions (`/llms.txt`, `/llms-pt.txt`, full-text files, per-page Markdown) are
built from the same sources as the pages. Success is a skeptical evaluator leaving convinced Koi
is rigorous enough to bet a real project on, and reaching for the `koi-installer.sh` one-liner and
`koi setup`. Not sign-ups or a mailing list: earned technical trust, and the
install.

## Brand personality

**Three words: exacting, quiet, hand-made.**

Koi looks like a printed engineering handbook: paper and ink, square edges, hairline rules, and
monochrome Japanese ink prints (the koi, the verb cards, the story plates). The craft is in the
typesetting and the prints, not in effects. A surface this carefully set implies a tool built with
the same discipline. The visual system is specified in
[DESIGN.md](DESIGN.md) and, in full, in the site's own `DESIGN.md`.

**Voice and tone.** Brief, declarative sentences. State what happens, then show it. Use monospace
for anything the reader types or reads on disk. Confident without hype. Japanese motifs come
through the prints and the 鯉 seal, not through clichés in the copy.

**Emotional goal.** Quiet trust: *"this was built by someone who cares about correctness as much
as I do."*

## Anti-references

Explicitly not:

- **Generic SaaS template**: gradient hero, three identical feature cards, big hero metrics, a tiny
  tracked eyebrow above every section.
- **AI-generated sameness**: the safe, average, templated look.
- **Enterprise corporate**: stock photos of people, buzzwords, logo walls, blue-and-grey neutrality.
- **Cutesy startup**: emoji, rounded blobs, mascots for their own sake.
- **Over-animated marketing**: scroll-jacking, parallax, every section on the same fade-in.
- **Hacker-terminal kitsch**: green-on-black, glitch effects, fake consoles.

## Design principles

1. **Show the rigor, don't assert it.** The core claim is *verify on disk; never trust the
   self-report.* The site practises it: it shows the real `.koi/` files, a gate, a commit per
   phase, instead of the word "trustworthy".
2. **Craft is the proof.** For a skeptical engineer, a carefully set, distinctive surface is
   evidence that the tool is careful too.
3. **One idea at a time.** Junji runs one phase to completion, then stops. The site explains one
   concept per screen and per section, never a feature dump.
4. **Earn every element.** No decorative filler. Each element helps the reader carry a change
   across sessions, or it goes.
5. **Both languages are first-class.** A change to one language ships with the other.

## Accessibility and inclusion

**Target: WCAG 2.1 AA.**

- Body text meets 4.5:1 and large text 3:1 in both colour schemes, including over the landing's
  translucent panels.
- Full keyboard navigation with a visible focus ring, a skip link, semantic landmarks, and alt text
  on meaningful images.
- Every animation has a `prefers-reduced-motion: reduce` alternative; no motion carries required
  information.
- Colour never carries meaning alone.

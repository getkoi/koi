# Product

## Register

brand

## Users

**Developers evaluating koi, deciding whether to adopt it.** Senior/staff engineers and
tinkerers who run long, high-stakes efforts through coding agents: ports, migrations, large
refactors, greenfield builds. They arrive skeptical. They have watched agents lie about finished
work and lose the plot after compaction. They are judging, in the first thirty seconds, whether this
is a serious instrument or another autonomous-agent toy. `/` must answer *what koi is* and *why it
exists* in those thirty seconds: a small set of tools that plug into the project and harness they
already use, not a new harness they must adopt. Names (junji, yokai) and workflows come after.
Their context: a GitHub link, a browser tab, a terminal one keystroke away. The job to be done is a
bet: *"can I trust this to drive a project I actually care about?"* The landing page has to earn
the yes.

Secondary readers: practitioners already running the driver, and peers in the AI-engineering
community who share what impresses them. The page should reward them too, but it is tuned for the
first-time evaluator.

## Product Purpose

**koi** exists because long agent-driven work dies in the window. The window fills. Compact,
handoff, and summarize drop the plot, and the agent still claims the work is done. **koi** is a
small set of tools that plug into the project and harness you already use. Together they run
that work. Each piece also works alone. It is not a new harness. "Framework" is what the
pieces do together, not a product you must adopt whole. Its thesis: **the filesystem is durable
memory; the context window is a disposable cache**. A big effort becomes an ordered list of small,
independently-verifiable phases, and every phase is verified *on disk* (a passing gate + a real
commit), never trusted from the agent's self-report.

The product home (`/`) answers what and why first. The hero names the job. The lede says what koi
is (plug-in tools, plot on disk). Names enter only when they act in the sample campaign: the
**junji** method skill writes execution position in `.koi/board.json` and documents under `.koi/run/`, the user's coding agent
implements a phase, and the **yokai** driver CLI runs and verifies repeated phases (Plan → Build →
Seal, plus recovery). The user keeps the calls that need a human (plan, grill, gated, sensors).
The **tori** ACP port is an implementation detail of yokai, not a first-fold name.

### Landing narrative

The three landings are one story in three chapters. The evaluator is the hero; koi is the guide.
PAS / StoryBrand supply *beats* (job, wound, thesis, plan, how you enter, install). They do not
supply SaaS furniture: no trust bars, feature cards, social proof, FAQ, urgency, or power-word CTAs.

- **`/` (chapter 1).** Hero names the promise: *your project should outlive the window*. The page
  follows one production API port from Node to Rust through a persistent campaign pond. The goal
  becomes `.koi/` files and four independently verified phase stones. A context window fills
  mid-phase; a sensor later rejects one confident done claim; a fresh session reads disk, fixes the
  mismatch, and produces the proving commit. The finished pond becomes the assembled system map.
  Adoption offers two clear entry points. Junji is a free standalone skill; its first run ends with
  `/junji next` and needs no driver installation or sensor files. Optional Yokai installation leads to
  `yokai setup`: choose a runtime, review proposed sensors, check readiness, and offer to start.
  Runtime preferences can precede a plan; bare `yokai` keeps the fast path for execution. tori remains
  an implementation footnote.
- **`/junji` (chapter 2).** How the memory is written. The folder is the handoff: the next window
  reads `.koi/`; compact, summarize, and chat-handoff are already done. A new agent, a new day, or a
  crash picks up the same position. Does not retell compaction. Does not steal yokai's wound.
- **`/yokai` (chapter 3).** Sitting through `/junji next`, phase after phase, is too manual. yokai
  runs that loop through your agent (ACP, bring-your-own), checks disk, honors human gates by default, and optionally runs in a
  sandbox. Explicit `--allow-gated` applies only to that invocation. Does not retell chapter 1 or junji's verbs.
- **`/recipes` (workshop utility).** Not a fourth chapter. It is the practical shelf reached when a
  user needs project-home artifacts: one atomic sensor at a time, or a matched `yokai.yml` sandbox mapping and
  `Dockerfile.sandbox` pair. It optimizes for finding, copying, and smoke-running a known recipe;
  sensor and sandbox concepts remain documented in the reading room.
- **`/blog` (field notes).** Editorial working patterns that sit beside the reading room rather than
  extending the product narrative. Posts may introduce useful metaphors, but they must preserve the
  method and driver contracts, link back to canonical documentation, and distinguish editorial
  vocabulary from runtime terms.

Names (junji, yokai) appear when the plan does, not in the `/` hero. ACP may appear as one clause in
composition; tori is not a first-fold name. Do not name smaller-context models as a benefit.

This surface is the **koi product home** (`/`), the **junji method landing** (`/junji`), the short
yokai brand page at `/yokai`, the `/docs` reading room, and `/blog` field notes. All live in `site/`
under one icon-rail shell and the two pastel hours (yoru / hiru). Technical explainers
are authored as MDX under [`site/src/content/docs/`](site/src/content/docs/), the sole source for
user-facing docs prose. Editorial posts live under
[`site/src/content/blog/`](site/src/content/blog/).
Success is a skeptical evaluator leaving convinced koi is rigorous enough to bet a real project on,
and reaching for `npx skills add getkoi/junji` or `./install.sh`. Not sign-ups, not a mailing list:
earned technical trust, and the install.

## Brand Personality

**Three words: esoteric · exacting · hand-crafted.**

koi is a rigorous instrument dressed in a deliberately mythic, crafted skin: now on eye-comfortable
pastel hours. The product name is **koi**; the sequential method it exports is **junji** (順次,
*in sequence, one after another*); its driver CLI is *yokai*; its copy is
aphoristic and terse (*"Windows are disposable. The folder is forever."*). The mythic cast splits
by surface: the circling **koi** are the **koi** product mark on `/`; **The Sentinel** (armored
samurai) is **junji**'s mark on `/junji`;
**The Kitsune** (three-quarter kitsune mask) is yokai's mark (TUI intro, cockpit header, `/yokai`);
docs use a closed pixel book. The koi
represent the product umbrella without turning koi into another character in the cast.
Nothing is hyped; everything is stated plainly and precisely, then proven.

**Signature aesthetic: a Japanese pixel-art game world.**
The landing page is art-directed like a lovingly-made pixel-art Japanese game: atmospheric, composed,
alive, clearly placed by hand rather than generated: on koi's two pastel hours (yoru / hiru)
mixed from sakura, lacquer, and iron seeds. This is not retro-8-bit kitsch or a
gimmick; it is the *craft* register of pixel art, used as the vehicle for a serious developer tool.
The medium is the argument: a surface this meticulously built implies a tool built with the same
discipline. The specific pixel-art sub-lane, palette, and type are pinned in DESIGN.md; strategically,
it must stay legible, purposeful, comfortable, and unmistakably crafted.

**Voice & tone:** Use lowercase `koi` for the product and `junji` for the method. Write brief, declarative lines. Use monospace for technical content. Keep the voice confident without hype. Carry Japanese and mythic motifs through type and imagery rather than clichés.

**Emotional goal:** quiet awe resolving into trust: *"this was built by someone who cares about
correctness as much as I do."* Intrigue first (the world pulls you in), conviction second (the
mechanics prove themselves).

## Anti-references

Explicitly NOT:

- **Generic SaaS template**: gradient hero, three identical feature cards, big hero-metric numbers,
  tiny tracked eyebrow above every section.
- **AI-generated slop**: the instantly-"which AI made this?" look; safe, average, templated.
- **Enterprise-corporate**: stock photos of people, buzzwords, logo/"trusted by" walls, blue-and-gray
  neutrality.
- **Cutesy startup**: emoji-heavy, rounded blobs, mascots, playful-for-its-own-sake.
- **Over-animated / flashy marketing**: motion for its own sake; scroll-jacking; every section on the
  same fade-in reflex.

And within the pixel-art direction specifically: never lazy/kitsch 8-bit clip-art, never a pixel
filter slapped over stock UI, never illegible pixel type in body copy.

## Design Principles

1. **Show the rigor, don't assert it.** koi's core claim is *"verify on disk: never trust the
   self-report."* The page must practice that: demonstrate the real mechanics (the `.koi/` folder
   filling, a gate going green, one commit per phase) instead of headlining the word "trustworthy."
   Proof over adjectives.
2. **Craft is the proof.** For a skeptical engineer, a meticulously hand-built, distinctive surface is
   itself evidence the tool is meticulous. The beauty and hand-placed care of the pixel-art world
   argues the same discipline the junji method applies to a phase. The medium carries the message.
3. **Esoteric atmosphere, single-read clarity.** The kanji, mythology, and pixel art can create intrigue. The central idea must be clear on first read: the filesystem stores durable memory, while the context window is a disposable cache.
4. **One idea per fold, deliberate pacing.** Mirror the tool: junji runs one phase to completion, then
   stops. The page reveals one concept per screen in a long, composed scroll: never a feature dump.
5. **Earn every element.** Nothing on the page that isn't doing work, echoing *"only `next` writes
   code; everything before it is cheap, redoable method artifacts."* No decorative filler, no slop, no element
   that can't justify its place.

## Accessibility & Inclusion

**Target: WCAG 2.1 AA.**

- Body text must meet 4.5:1 contrast; large or bold text must meet 3:1. Enforce these thresholds over textured and pixel backgrounds too.
  Keep body copy in a legible typeface; reserve any pixel/display face for headings and accents, and
  only where it stays readable.
- Full keyboard navigation with visible focus states; correct semantic structure and landmarks; alt
  text on all meaningful imagery (written in-voice).
- Every animation ships a `prefers-reduced-motion: reduce` alternative (crossfade or instant); no
  motion that conveys required information on its own.
- Never rely on color alone to carry meaning (state, status, emphasis).

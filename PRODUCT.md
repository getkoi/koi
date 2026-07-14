# Product

## Register

brand

## Users

**Developers evaluating mugen — deciding whether to adopt it.** Senior/staff engineers and
tinkerers who run long, high-stakes efforts through coding agents: ports, migrations, large
refactors, greenfield builds. They arrive skeptical — they have watched agents lie about finished
work and lose the plot after compaction. They are judging, in the first thirty seconds, whether this
is a serious instrument or another autonomous-agent toy. Their context: a GitHub link, a browser tab,
a terminal one keystroke away. The job to be done is a bet — *"can I trust this to drive a project I
actually care about?"* The landing page has to earn the yes.

Secondary readers: practitioners already running the driver, and peers in the AI-engineering
community who share what impresses them. The page should reward them too, but it is tuned for the
first-time evaluator.

## Product Purpose

**mugen** drives long, multi-session engineering projects across disposable context windows. Its
thesis: **the filesystem is durable memory; the context window is a disposable cache** — so a big
effort becomes an ordered list of small, independently-verifiable phases, and every phase is verified
*on disk* (a passing gate + a real commit), never trusted from the agent's self-report.

mugen ships the **junji** method (skill + `.mugen/` working folder), the **yokai** driver CLI, the
**oni** one-turn and **tengu** self-correction implementation harnesses, and the **tori** ACP port.

This surface is the **junji landing** (`/`), the short yokai brand page at `/yokai`, the interactive
tengu guide at `/tengu`, and the `/docs` reading room — all live in `site/` under one icon-rail shell
and the four pastel hours (yoru / yoi / asa / hiru). Technical explainers remain markdown in the repo
(`docs/USAGE.md`, `skills/junji/GUIDE.md`, `crates/tengu/GUIDE.md`); the docs site renders those files
as the single source of truth.
Success is a skeptical evaluator leaving convinced mugen is rigorous enough to bet a real
project on, and reaching for `npx skills add matheusps/mugen` or `./install.sh`. Not sign-ups,
not a mailing list — earned technical trust, and the install.

## Brand Personality

**Three words: esoteric · exacting · hand-crafted.**

mugen is a rigorous instrument dressed in a deliberately mythic, crafted skin — now on eye-comfortable
pastel hours. The product name is **mugen**; the sequential method it exports is **junji** (順次 —
*in sequence, one after another*); its implementation harnesses are *oni* (the direct, one-turn path)
and *tengu* (天, the protective judge who weighs the work); its driver CLI is *yokai*; its copy is
aphoristic and terse (*"Windows are disposable. The folder is forever."*). The mythic cast splits
by surface: **The Sentinel** (armored samurai) is **junji**'s mark on the landing (`/`);
**The Kitsune** (three-quarter kitsune mask) is yokai's mark (TUI intro, cockpit header, `/yokai`);
**tengu** gets a tengu mask (forthcoming — pixel `T` until then); docs use a pixel `D`. Product
umbrella remains **mugen** (footer / install copy), not a character of its own.
Nothing is hyped; everything is stated plainly and precisely, then proven.

**Signature aesthetic — the defining creative choice: a beautiful Japanese pixel-art game world.**
The landing page is art-directed like a lovingly-made pixel-art Japanese game — atmospheric, composed,
alive, clearly placed by hand rather than generated — on soft Catppuccin-inspired pastels with a
sakura-mauve accent (four hours: yoru / yoi / asa / hiru). This is not retro-8-bit kitsch or a
gimmick; it is the *craft* register of pixel art, used as the vehicle for a serious developer tool.
The medium is the argument: a surface this meticulously built implies a tool built with the same
discipline. The specific pixel-art sub-lane, palette, and type are pinned in DESIGN.md; strategically,
it must stay legible, purposeful, comfortable, and unmistakably crafted.

**Voice & tone:** lowercase `mugen` for the product; lowercase `junji` for the method; declarative,
aphoristic one-liners; monospace used as genuine technical texture (legitimate here — this *is* a
dev tool — never as costume); confident without hype; the occasional mythic/Japanese motif carried by
type and imagery, never by cliché.

**Emotional goal:** quiet awe resolving into trust — *"this was built by someone who cares about
correctness as much as I do."* Intrigue first (the world pulls you in), conviction second (the
mechanics prove themselves).

## Anti-references

Explicitly NOT:

- **Generic SaaS template** — gradient hero, three identical feature cards, big hero-metric numbers,
  tiny tracked eyebrow above every section.
- **AI-generated slop** — the instantly-"which AI made this?" look; safe, average, templated.
- **Enterprise-corporate** — stock photos of people, buzzwords, logo/"trusted by" walls, blue-and-gray
  neutrality.
- **Cutesy startup** — emoji-heavy, rounded blobs, mascots, playful-for-its-own-sake.
- **Over-animated / flashy marketing** — motion for its own sake; scroll-jacking; every section on the
  same fade-in reflex.

And within the pixel-art direction specifically: never lazy/kitsch 8-bit clip-art, never a pixel
filter slapped over stock UI, never illegible pixel type in body copy.

## Design Principles

1. **Show the rigor, don't assert it.** mugen's core claim is *"verify on disk — never trust the
   self-report."* The page must practice that: demonstrate the real mechanics (the `.mugen/` folder
   filling, a gate going green, one commit per phase) instead of headlining the word "trustworthy."
   Proof over adjectives.
2. **Craft is the proof.** For a skeptical engineer, a meticulously hand-built, distinctive surface is
   itself evidence the tool is meticulous. The beauty and hand-placed care of the pixel-art world
   argues the same discipline the junji method applies to a phase. The medium carries the message.
3. **Esoteric atmosphere, single-read clarity.** The kanji / mythology / pixel-art texture creates
   intrigue and memorability, but the one idea — *filesystem is durable memory, the window is a
   disposable cache* — must land on first read. Mystery in the mood; clarity in the message.
4. **One idea per fold, deliberate pacing.** Mirror the tool: junji runs one phase to completion, then
   stops. The page reveals one concept per screen in a long, composed scroll — never a feature dump.
5. **Earn every element.** Nothing on the page that isn't doing work, echoing *"only `next` writes
   code; everything before it is cheap, redoable markdown."* No decorative filler, no slop, no element
   that can't justify its place.

## Accessibility & Inclusion

**Target: WCAG 2.1 AA.**

- Body text ≥ 4.5:1 contrast; large/bold text ≥ 3:1 — enforced even over textured/pixel backgrounds.
  Keep body copy in a legible typeface; reserve any pixel/display face for headings and accents, and
  only where it stays readable.
- Full keyboard navigation with visible focus states; correct semantic structure and landmarks; alt
  text on all meaningful imagery (written in-voice).
- Every animation ships a `prefers-reduced-motion: reduce` alternative (crossfade or instant); no
  motion that conveys required information on its own.
- Never rely on color alone to carry meaning (state, status, emphasis).

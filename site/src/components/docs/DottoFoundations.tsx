import {
  BoxIcon,
  CheckIcon,
  ChevronLeftIcon,
  ChevronRightIcon,
  CloseIcon,
  FoxIcon,
  GateIcon,
  HashIcon,
  LanternIcon,
  LeafIcon,
  MenuIcon,
  PagesIcon,
  RobotMark,
} from "../../icons/docs/pixels";
import "@/styles/dotto-foundations.css";

const surfaces = [
  ["void", "page"],
  ["obsidian", "panel"],
  ["charcoal", "raised"],
  ["steel", "hover lift"],
  ["ash", "never copy"],
  ["fog", "secondary text"],
  ["bone", "body"],
] as const;

const accents = [
  ["accent", "action"],
  ["accent-core", "bloom"],
  ["blood", "halt"],
  ["jade", "seal / ok"],
  ["amber", "build / warn"],
  ["blossom", "atmosphere"],
] as const;

const roles = [
  ["plan", "plan act"],
  ["tool", "tool call"],
  ["file", "file edit"],
  ["judge", "judge"],
] as const;

const typeFaces = [
  {
    name: "Geist Pixel Square",
    token: "--font-display",
    use: "Titles, kickers, wordmarks. Kanji falls back to DotGothic16.",
    sampleClass: "pixel text-[clamp(1.6rem,4vw,2.4rem)] leading-none text-bone",
    sample: "dotto",
  },
  {
    name: "Geist",
    token: "--font-sans",
    use: "Body. 17px / 1.7 / -0.01em. AA on bone or fog over void.",
    sampleClass: "text-[1.0625rem] leading-[1.7] tracking-[-0.01em] text-bone",
    sample: "The filesystem is durable memory. The window is a disposable cache.",
  },
  {
    name: "Geist Mono",
    token: "--font-mono",
    use: "Labels, code, kickers. 0.8125rem / 1.5 / 0.02em.",
    sampleClass: "font-mono text-[0.8125rem] leading-normal tracking-[0.02em] text-fog",
    sample: "koi doctor --probe",
  },
];

const space = [4, 8, 12, 16, 24, 32, 48, 64];

export default function DottoFoundations() {
  return (
    <section className="found" aria-labelledby="found-h">
      <h2 className="pixel m-0 text-xl text-bone" id="found-h">
        Foundations
      </h2>
      <p className="found__lede">
        Tokens the rest of the kit is built on. Cycle the hour in the rail — these swatches remap live.
      </p>
      <p className="found__jump">
        <a href="#found-color">Color</a>
        <a href="#found-layout">Layout</a>
        <a href="#found-type">Typography</a>
        <a href="#found-elevation">Elevation</a>
        <a href="#found-motion">Motion</a>
        <a href="#found-icons">Iconography</a>
      </p>

      <h3 className="pixel found__h" id="found-color">
        Color
      </h3>
      <p className="found__note">
        Accessibility: body is bone or fog on void. Interactive chrome is <code>--btn-line</code> (3:1 vs
        page and fill; bone on hiru). Ash is never copy. Jade and amber are status, never a button tone.
      </p>
      <p className="found__note">
        Semantic: <code>--accent</code> is action, <code>--blood</code> is halt, hours remap the same
        names. Hours are yoru (night) and hiru (day courtyard). Pairings live in
        <code>palette.ts</code> / <code>tokens.json</code>.
      </p>
      <p className="found__note">
        Do not use ash as text. Do not put jade or amber on a button. Do not invent extra hours.
      </p>
      <div className="found__grid">
        {surfaces.map(([token, role]) => (
          <div className="found__swatch" key={token}>
            <i style={{ background: `var(--${token})` }} />
            <code>--{token}</code>
            <span>{role}</span>
          </div>
        ))}
      </div>
      <div className="found__grid">
        {accents.map(([token, role]) => (
          <div className="found__swatch" key={token}>
            <i style={{ background: `var(--${token})` }} />
            <code>--{token}</code>
            <span>{role}</span>
          </div>
        ))}
      </div>
      <div className="found__grid">
        {roles.map(([token, role]) => (
          <div className="found__swatch" key={token}>
            <i style={{ background: `var(--${token})` }} />
            <code>--{token}</code>
            <span>{role}</span>
          </div>
        ))}
      </div>

      <h3 className="pixel found__h" id="found-layout">
        Layout
      </h3>
      <p className="found__note">
        Units: 4px base. Scale {space.join(" / ")}. Grid: one centered column, <code>--maxw: 1120px</code>,
        inline pad <code>--pad</code> (clamp 20–28px), icon rail on the left. Not a 12-column board.
      </p>
      <p className="found__note">
        Breakpoints: <code>560px</code> (narrow / prev-next) and <code>960px</code> (docs + TOC).
        Spacing between sections is the scale, not the grid.
      </p>
      <div className="found__space">
        {space.map((n) => (
          <div className="found__space-item" key={n}>
            <i style={{ width: n, height: n }} />
            <code>{n}</code>
          </div>
        ))}
      </div>

      <h3 className="pixel found__h" id="found-type">
        Typography
      </h3>
      <p className="found__note">
        Display sizes clamp down on small viewports. Body stays 17px. Line length for ledes is ~56–62ch.
        Fonts load with <code>font-display: swap</code>; fallbacks are system sans / mono.
      </p>
      <div className="found__type">
        {typeFaces.map((face) => (
          <figure key={face.token}>
            <p className={face.sampleClass}>{face.sample}</p>
            <figcaption>
              <code>{face.token}</code>
              <span>
                {face.name}. {face.use}
              </span>
            </figcaption>
          </figure>
        ))}
      </div>

      <h3 className="pixel found__h" id="found-elevation">
        Elevation
      </h3>
      <p className="found__note">
        No soft gray drop-shadow. Stack by tone: void → obsidian → charcoal → steel. Chrome is the 2px
        <code>--btn-line</code> border and L-cut, not a <code>filter: drop-shadow</code> on the text.
        That filter on a translucent fill reprints every glyph 2px off. Opaque filled buttons may still
        use <code>--offset-frame</code>. Glow is sakura light (<code>--glow-accent</code>), not shade.
      </p>
      <p className="found__note">z-index: header 50, rail 60, drawer 70–71, tooltip 80.</p>
      <div className="found__elev">
        <div data-slot="panel" className="found__elev-card" style={{ background: "var(--void)" }}>
          void
        </div>
        <div data-slot="panel" className="found__elev-card" style={{ background: "var(--obsidian)" }}>
          obsidian
        </div>
        <div data-slot="panel" className="found__elev-card" style={{ background: "var(--charcoal)" }}>
          charcoal
        </div>
      </div>

      <h3 className="pixel found__h" id="found-motion">
        Motion
      </h3>
      <p className="found__note">
        Easing: <code>--ease-out</code>, <code>--ease-out-quint</code>, <code>--ease-out-expo</code>.
        Duration: instant 120ms, feedback 160ms, theme ≤180ms, state 240ms, scene 520ms. Ambient loops
        6–12s. <code>prefers-reduced-motion: reduce</code> kills ambient, notch dither, and drawer
        height transitions.
      </p>

      <h3 className="pixel found__h" id="found-icons">
        Iconography
      </h3>
      <p className="found__note">
        Style: filled pixel rects on a 16px box (12px for check / close),{" "}
        <code>shape-rendering: crispEdges</code>. Name by job (play, not triangle). Pair with mono
        labels. Reserved marks: circling koi (product), The Sentinel (junji), The Kitsune (yokai),
        closed book (docs).
      </p>
      <div className="found__icons">
        <figure>
          <RobotMark />
          <figcaption>robot</figcaption>
        </figure>
        <figure>
          <LanternIcon />
          <figcaption>lantern</figcaption>
        </figure>
        <figure>
          <PagesIcon />
          <figcaption>pages</figcaption>
        </figure>
        <figure>
          <FoxIcon />
          <figcaption>fox</figcaption>
        </figure>
        <figure>
          <GateIcon />
          <figcaption>gate</figcaption>
        </figure>
        <figure>
          <BoxIcon />
          <figcaption>box</figcaption>
        </figure>
        <figure>
          <HashIcon />
          <figcaption>hash</figcaption>
        </figure>
        <figure>
          <LeafIcon />
          <figcaption>leaf</figcaption>
        </figure>
        <figure>
          <MenuIcon />
          <figcaption>menu</figcaption>
        </figure>
        <figure>
          <ChevronLeftIcon />
          <figcaption>prev</figcaption>
        </figure>
        <figure>
          <ChevronRightIcon />
          <figcaption>next</figcaption>
        </figure>
        <figure>
          <CheckIcon />
          <figcaption>check</figcaption>
        </figure>
        <figure>
          <CloseIcon />
          <figcaption>close</figcaption>
        </figure>
      </div>
    </section>
  );
}

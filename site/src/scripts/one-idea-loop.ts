/**
 * Ambient "compaction loop" for the OneIdea fold: a disposable context window
 * works a phase, verifies, drops its artifact into .koi/run/, and dissolves;
 * the durable home keeps the commit. Every third phase the worklog compacts and
 * the cycle restarts — the folder outlives every window.
 *
 * Markup ships fully assembled (reduced-motion / no-JS end state); the loop
 * resets it to empty and choreographs via data attributes + CSS transitions.
 */

const PHASES = ["00", "01", "02"] as const;

// beat offsets within one cycle (ms)
const T_LINE_2 = 420;
const T_LINE_3 = 820;
const T_VERIFIED = 1350;
const T_CHIP = 1850;
const T_LAND = 2650;
const T_CHIP_RESET = 3300;
const T_NEXT = 4200;
const T_COMPACT_CLEAR = 900;

export function initOneIdeaLoop(): () => void {
  const stage = document.querySelector<HTMLElement>("[data-loop]");
  if (!stage) return () => {};
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) return () => {};

  const win = stage.querySelector<HTMLElement>("[data-win]");
  const title = stage.querySelector<HTMLElement>("[data-win-title]");
  const pill = stage.querySelector<HTMLElement>("[data-win-pill]");
  const lines = Array.from(stage.querySelectorAll<HTMLElement>("[data-skl]"));
  const chip = stage.querySelector<HTMLElement>("[data-chip]");
  const rows = Array.from(stage.querySelectorAll<HTMLElement>("[data-phase-row]"));
  const compact = stage.querySelector<HTMLElement>("[data-compact]");
  const home = stage.querySelector<HTMLElement>("[data-home]");
  const commits = stage.querySelector<HTMLElement>("[data-commit-n]");
  const commitsWrap = commits?.parentElement ?? null;
  if (!win || !title || !pill || !chip || !commits || !commitsWrap) return () => {};
  const loopWin = win;
  const loopTitle = title;
  const loopPill = pill;
  const loopChip = chip;
  const loopCommits = commits;
  const loopCommitsWrap = commitsWrap;

  let timers: number[] = [];
  const later = (fn: () => void, ms: number) => {
    timers.push(window.setTimeout(fn, ms));
  };

  let phaseIndex = 0;
  let commitCount = 0;

  function resetToEmpty() {
    loopWin.classList.remove("is-leaving");
    loopWin.dataset.state = "out";
    lines.forEach((line) => line.classList.remove("fill"));
    loopPill.classList.remove("ok");
    loopPill.textContent = "working…";
    rows.forEach((row) => row.classList.remove("on", "dim"));
    compact?.classList.remove("show");
    home?.classList.remove("bloom");
    commitCount = 0;
    loopCommits.textContent = "0";
  }

  function bumpCommits() {
    commitCount += 1;
    loopCommits.textContent = String(commitCount);
    loopCommitsWrap.classList.remove("bump");
    void loopCommitsWrap.offsetWidth; // restart the pop animation
    loopCommitsWrap.classList.add("bump");
  }

  function compactSequence() {
    compact?.classList.add("show");
    home?.classList.add("bloom");
    rows.forEach((row) => row.classList.add("dim"));
    later(() => {
      rows.forEach((row) => row.classList.remove("on", "dim"));
      compact?.classList.remove("show");
      home?.classList.remove("bloom");
    }, T_COMPACT_CLEAR);
  }

  function cycle() {
    const phase = PHASES[phaseIndex % PHASES.length];

    loopTitle.textContent = `temporary hand · phase ${phase}`;
    loopPill.classList.remove("ok");
    loopPill.textContent = "working…";
    loopWin.classList.remove("is-leaving");
    loopWin.dataset.state = "in";
    lines[0]?.classList.add("fill");

    later(() => lines[1]?.classList.add("fill"), T_LINE_2);
    later(() => lines[2]?.classList.add("fill"), T_LINE_3);
    later(() => {
      loopPill.classList.add("ok");
      loopPill.textContent = "✓ verified on disk";
    }, T_VERIFIED);

    later(() => {
      loopChip.textContent = `phase-${phase}.md ✓`;
      loopChip.classList.add("fly");
    }, T_CHIP);

    later(() => {
      const row = rows.find((r) => r.dataset.phaseRow === phase);
      row?.classList.add("on");
      bumpCommits();
      loopWin.classList.add("is-leaving");
      loopWin.dataset.state = "out";
      lines.forEach((line) => line.classList.remove("fill"));
    }, T_LAND);

    later(() => {
      loopChip.classList.add("noanim");
      loopChip.classList.remove("fly");
      void loopChip.offsetWidth; // snap back without transitioning
      loopChip.classList.remove("noanim");
    }, T_CHIP_RESET);

    later(() => {
      if (phaseIndex % PHASES.length === PHASES.length - 1) compactSequence();
      phaseIndex += 1;
      cycle();
    }, T_NEXT);
  }

  resetToEmpty();
  cycle();

  return () => {
    timers.forEach((id) => window.clearTimeout(id));
    timers = [];
  };
}

type Gate = "green" | "red";
type Judge = "clear" | "blocking" | "nit" | "none";

interface IterSpec {
  gate: Gate;
  judge: Judge;
}

interface Scenario {
  id: string;
  name: string;
  iters: IterSpec[];
}

interface TraceEntry {
  n: number;
  gate: Gate;
  judge: Judge;
  converged: boolean;
}

interface Trace {
  entries: TraceEntry[];
  converged: boolean;
  iterations: number;
}

const BUDGET = 3;

const SCN: Scenario[] = [
  { id: "green", name: "converges at once", iters: [{ gate: "green", judge: "clear" }] },
  {
    id: "fix",
    name: "fix, then converge",
    iters: [
      { gate: "red", judge: "clear" },
      { gate: "green", judge: "clear" },
    ],
  },
  {
    id: "veto",
    name: "judge vetoes once",
    iters: [
      { gate: "green", judge: "blocking" },
      { gate: "green", judge: "clear" },
    ],
  },
  { id: "budget", name: "budget exhausts", iters: [{ gate: "red", judge: "none" }] },
];

function trace(scn: Scenario): Trace {
  const entries: TraceEntry[] = [];
  for (let i = 0; i < BUDGET; i++) {
    const it = scn.iters[i] ?? scn.iters[scn.iters.length - 1];
    const converged = it.gate === "green" && it.judge !== "blocking";
    entries.push({ n: i + 1, gate: it.gate, judge: it.judge, converged });
    if (converged) break;
  }
  return {
    entries,
    converged: entries.length ? entries[entries.length - 1].converged : false,
    iterations: entries.length,
  };
}

function resultOf(en: TraceEntry): "pass" | "fail" | "veto" {
  return en.converged ? "pass" : en.gate === "red" ? "fail" : "veto";
}

export function initTenguSim(root: ParentNode = document): () => void {
  const chips = root.querySelector<HTMLElement>("#chips");
  const dots = root.querySelector<HTMLElement>("#dots");
  const bGate = root.querySelector<HTMLElement>("#b-gate");
  const bJudge = root.querySelector<HTMLElement>("#b-judge");
  const ic = root.querySelector<HTMLElement>("#ic");
  const feed = root.querySelector<HTMLElement>("#feed");
  const verdict = root.querySelector<HTMLElement>("#verdict");
  const stepBtn = root.querySelector<HTMLButtonElement>("#step");
  const play = root.querySelector<HTMLElement>("#play");
  const reset = root.querySelector<HTMLElement>("#reset");

  if (!chips || !dots || !bGate || !bJudge || !ic || !feed || !verdict || !stepBtn || !play || !reset) {
    return () => {};
  }

  let sci = 1;
  let tr = trace(SCN[sci]);
  let shown = 0;
  let timer: ReturnType<typeof setInterval> | null = null;

  SCN.forEach((s, k) => {
    const b = document.createElement("button");
    b.type = "button";
    b.className = "tengu-chip dither-button";
    b.textContent = s.name;
    b.setAttribute("aria-pressed", k === sci ? "true" : "false");
    b.addEventListener("click", () => {
      stop();
      sci = k;
      tr = trace(s);
      shown = 0;
      syncChips();
      render();
    });
    chips.appendChild(b);
  });

  function syncChips() {
    Array.from(chips!.children).forEach((c, k) => {
      c.setAttribute("aria-pressed", k === sci ? "true" : "false");
    });
  }

  const dotEls: HTMLElement[] = [];
  for (let d = 0; d < BUDGET; d++) {
    const el = document.createElement("div");
    el.className = "tengu-pdot";
    dots.appendChild(el);
    dotEls.push(el);
  }

  function setBadge(el: HTMLElement, k: string | null, txt: string) {
    el.textContent = txt;
    if (k) el.setAttribute("data-k", k);
    else el.removeAttribute("data-k");
  }

  function render() {
    ic!.textContent = String(shown);
    dotEls.forEach((el, k) => {
      if (k < shown) el.setAttribute("data-r", resultOf(tr.entries[k]));
      else if (k === shown && shown < tr.entries.length) el.setAttribute("data-r", "cur");
      else el.removeAttribute("data-r");
    });

    if (shown === 0) {
      setBadge(bGate!, null, "idle");
      setBadge(bJudge!, null, "idle");
    } else {
      const cur = tr.entries[shown - 1];
      setBadge(
        bGate!,
        cur.gate === "green" ? "pass" : "fail",
        cur.gate === "green" ? "exit 0 · green" : "exit 1 · red",
      );
      if (cur.judge === "none") setBadge(bJudge!, null, "not run");
      else if (cur.judge === "blocking") setBadge(bJudge!, "veto", "blocking · veto");
      else if (cur.judge === "nit") setBadge(bJudge!, null, "nit · informational");
      else setBadge(bJudge!, "pass", "no findings");
    }

    let html = '<div class="fh">FEEDBACK.md</div>';
    let any = false;
    for (let k = 0; k < shown; k++) {
      const en = tr.entries[k];
      if (en.converged) continue;
      any = true;
      html += `<div class="it"><div class="h">## Iteration ${en.n}</div>`;
      if (en.gate === "red") html += '<div class="l x">✗ gate (exit 1) — checks failed</div>';
      if (en.judge === "blocking") {
        html += '<div class="l v">judge: blocking finding — address before converging</div>';
      }
      html += "</div>";
    }
    if (!any) html += '<div class="empty">— no failures recorded yet —</div>';
    feed!.innerHTML = html;

    const done = shown === tr.entries.length && shown > 0;
    if (done) {
      verdict!.className = "tengu-verdict show " + (tr.converged ? "ok" : "no");
      verdict!.textContent = tr.converged
        ? `✓ verdict: converged in ${tr.iterations} iteration${tr.iterations > 1 ? "s" : ""}`
        : `✗ verdict: not-converged after ${tr.iterations} — junji halts, FEEDBACK.md left for a human`;
    } else {
      verdict!.className = "tengu-verdict";
    }
    stepBtn!.disabled = done;
  }

  function step() {
    if (shown < tr.entries.length) {
      shown++;
      render();
    }
  }

  function stop() {
    if (timer) {
      clearInterval(timer);
      timer = null;
      play!.innerHTML = "▶ play";
    }
  }

  stepBtn.addEventListener("click", () => {
    stop();
    step();
  });

  play.addEventListener("click", () => {
    if (timer) {
      stop();
      return;
    }
    if (shown >= tr.entries.length) {
      shown = 0;
      render();
    }
    play.innerHTML = "❚❚ pause";
    timer = setInterval(() => {
      if (shown >= tr.entries.length) stop();
      else step();
    }, 1400);
  });

  reset.addEventListener("click", () => {
    stop();
    shown = 0;
    render();
  });

  render();
  return stop;
}

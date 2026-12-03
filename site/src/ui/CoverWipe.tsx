import { useEffect, useState } from "react";
import { motion } from "motion/react";

// The ground of the cover opening (pond.css): a board of large squares under
// the title, alternately the page's colour and its opposite. The dark squares
// grow in and keep breathing, each a little out of step with its neighbours,
// so no two are the same size. When the cover opens, every square shrinks
// away from the title outward and the pond shows between them.
// Transform only: Motion hands it to the browser's own animation engine, so
// the board stays smooth while the page is busy.

const strong = [0.23, 1, 0.32, 1] as const,
  swing = [0.77, 0, 0.175, 1] as const;

type Cell = { key: number; ink: boolean; reach: number; low: number };
type Board = { columns: number; cells: Cell[] };

function boardFor(page: HTMLElement): Board {
  const width = innerWidth,
    columns = width < 672 ? 4 : width < 1280 ? 7 : 9,
    size = width / columns,
    rows = Math.ceil(innerHeight / size);
  // The squares under the title and its lead stay the page's colour: the
  // type always sits on calm ground, and the lead's veil never greys a dark
  // square as it fades in.
  const calm = ["h1", ".cover-lead"]
    .map((part) => page.querySelector(".cover-copy " + part))
    .filter((el) => el !== null)
    .map((el) => el.getBoundingClientRect());
  const cells = Array.from({ length: columns * rows }, (_, key) => {
    const column = key % columns,
      row = Math.floor(key / columns);
    const left = column * size,
      top = row * size;
    const underType = calm.some(
      (r) =>
        r.right > left &&
        r.left < left + size &&
        r.bottom > top &&
        r.top < top + size,
    );
    return {
      key,
      ink: (column + row) % 2 === 1 && !underType,
      // Cells of distance from the title, at the top left.
      reach: Math.hypot(column, row),
      // How small this square gets as it breathes: each to its own depth.
      low: 0.58 + ((column * 3 + row * 5) % 6) * 0.06,
    };
  });
  return { columns, cells };
}

export default function CoverWipe() {
  const [board, setBoard] = useState<Board>();
  const [phase, setPhase] = useState<"in" | "breathe" | "out" | "done">("in");
  useEffect(() => {
    const page = document.querySelector<HTMLElement>(".river-landing");
    if (!page || page.dataset.opened !== undefined) return setPhase("done");
    setBoard(boardFor(page));
    // From here the board stands in for the splash sheet; river-motion opens
    // the cover by setting data-opened, and pond.css then drops the sheet.
    page.dataset.wipe = "ready";
    const settle = window.setTimeout(
      () => setPhase((now) => (now === "in" ? "breathe" : now)),
      1100,
    );
    const watch = new MutationObserver(() => {
      if (page.dataset.opened === undefined) return;
      watch.disconnect();
      setPhase(page.dataset.opened === "now" ? "out" : "done");
    });
    watch.observe(page, { attributes: true, attributeFilter: ["data-opened"] });
    return () => {
      window.clearTimeout(settle);
      watch.disconnect();
    };
  }, []);
  if (!board || phase === "done") return null;
  const last = Math.max(...board.cells.map((cell) => cell.reach));
  return (
    <div
      className="cover-board"
      style={{ gridTemplateColumns: `repeat(${board.columns}, 1fr)` }}
      aria-hidden="true"
    >
      {board.cells.map(({ key, ink, reach, low }) => (
        <motion.i
          key={key}
          data-ink={ink || undefined}
          initial={{ transform: ink ? "scale(0)" : "scale(1.01)" }}
          animate={
            phase === "out"
              ? { transform: "scale(0)" }
              : !ink
                ? undefined
                : phase === "in"
                  ? { transform: "scale(1)" }
                  : { transform: ["scale(1)", `scale(${low})`, "scale(1)"] }
          }
          transition={
            phase === "out"
              ? { duration: 0.62, delay: reach * 0.075, ease: swing }
              : phase === "in"
                ? { duration: 0.7, delay: reach * 0.045, ease: strong }
                : {
                    duration: 2.2 + low,
                    delay: (reach % 4) * 0.3,
                    ease: "easeInOut",
                    repeat: Infinity,
                  }
          }
          onAnimationComplete={
            phase === "out" && reach === last
              ? () => setPhase("done")
              : undefined
          }
        />
      ))}
    </div>
  );
}

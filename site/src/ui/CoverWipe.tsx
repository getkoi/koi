import { useEffect, useState } from "react";
import { motion } from "motion/react";

// The last beat of the cover opening (pond.css): a band of large squares in
// the opposite colour sweeps the screen from the title outward. Each square
// grows until it fills its cell, the page-coloured tile behind it is dropped
// while it is covered, and the square shrinks away over the pond.
// Transform and opacity only: Motion hands them to the browser's own
// animation engine, so the sweep stays smooth while the page is busy.

const grow = 0.4,
  hold = 0.07,
  shrink = 0.46,
  // Seconds between a square and the one a cell further from the title.
  step = 0.085;
const life = grow + hold + shrink;

type Grid = { columns: number; rows: number };

function gridFor(width: number, height: number): Grid {
  const columns = width < 672 ? 4 : width < 1280 ? 7 : 9;
  return { columns, rows: Math.ceil(height / (width / columns)) };
}

export default function CoverWipe() {
  const [grid, setGrid] = useState<Grid>();
  const [sweeping, setSweeping] = useState(false);
  const [done, setDone] = useState(false);
  useEffect(() => {
    const page = document.querySelector<HTMLElement>(".river-landing");
    if (!page || page.dataset.opened !== undefined) return setDone(true);
    setGrid(gridFor(innerWidth, innerHeight));
    // From here the tiles stand in for the splash sheet; river-motion opens
    // the cover by setting data-opened, and pond.css then drops the sheet.
    page.dataset.wipe = "ready";
    const watch = new MutationObserver(() => {
      if (page.dataset.opened === undefined) return;
      watch.disconnect();
      if (page.dataset.opened === "now") setSweeping(true);
      else setDone(true);
    });
    watch.observe(page, { attributes: true, attributeFilter: ["data-opened"] });
    return () => {
      watch.disconnect();
      delete page.dataset.wipe;
    };
  }, []);
  if (!grid || done) return null;
  const { columns, rows } = grid;
  const cells = Array.from({ length: columns * rows }, (_, index) => {
    const column = index % columns,
      row = Math.floor(index / columns);
    // The sweep leaves the title, at the top left.
    return { key: index, delay: Math.hypot(column, row) * step };
  });
  const last = Math.max(...cells.map((cell) => cell.delay));
  const layout = { gridTemplateColumns: `repeat(${columns}, 1fr)` };
  return (
    <>
      <div className="cover-tiles" style={layout} aria-hidden="true">
        {cells.map(({ key, delay }) => (
          <motion.i
            key={key}
            animate={sweeping ? { opacity: 0 } : undefined}
            transition={{ duration: 0, delay: delay + grow + hold / 2 }}
          />
        ))}
      </div>
      {sweeping && (
        <div className="cover-squares" style={layout} aria-hidden="true">
          {cells.map(({ key, delay }) => (
            <motion.i
              key={key}
              initial={{ transform: "scale(0)" }}
              animate={{
                transform: [
                  "scale(0)",
                  "scale(1.02)",
                  "scale(1.02)",
                  "scale(0)",
                ],
              }}
              transition={{
                delay,
                duration: life,
                times: [0, grow / life, (grow + hold) / life, 1],
                ease: [
                  [0.23, 1, 0.32, 1],
                  "linear",
                  [0.77, 0, 0.175, 1],
                ],
              }}
              onAnimationComplete={
                delay === last ? () => setDone(true) : undefined
              }
            />
          ))}
        </div>
      )}
    </>
  );
}

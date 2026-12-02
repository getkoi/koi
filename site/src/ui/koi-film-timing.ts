import { filmGrid } from "./koi-skin-protocol";
import type { Fish } from "./swim-path";
import {
  strokePeriod,
  strokePhase,
  strokesPerPhrase,
  tailReleasePhase,
  tailReturnPhase,
} from "./swim-rhythm";

const cycle = 2 * Math.PI;
const tiles = filmGrid.columns * filmGrid.rows;
const wrap = (index: number) => ((index % tiles) + tiles) % tiles;

export function filmReleaseFrame(fish: Fish, returning = false) {
  const restingPhase = strokePhase(fish, 0, true);
  const phase = returning ? tailReturnPhase : tailReleasePhase;
  return wrap(Math.ceil(((phase - restingPhase) / cycle) * tiles));
}

// The atlas is drawn at uniform phase intervals. A real stroke changes pace,
// so retime those same tiles to the motion of the live fish and its wake.
export function filmTiming(fish: Fish) {
  const duration = strokePeriod[fish] * strokesPerPhrase * 1000;
  const restingPhase = strokePhase(fish, 0, true);
  const tileAt = (ms: number) =>
    ((strokePhase(fish, ms / 1000) - restingPhase) / cycle) * tiles;
  function keyframe(tile: number, offset: number): Keyframe {
    const i = wrap(tile);
    const col = i % filmGrid.columns;
    const row = Math.floor(i / filmGrid.columns);
    return {
      transform: `translate3d(${(-100 * col) / filmGrid.columns}%,${(-100 * row) / filmGrid.rows}%,0)`,
      easing: "steps(1, end)",
      offset,
    };
  }
  const first = Math.floor(tileAt(0));
  const releaseFrame = filmReleaseFrame(fish);
  const returnFrame = filmReleaseFrame(fish, true);
  const frames = [keyframe(first, 0)];
  const releases: { time: number; returning: boolean }[] = [];
  let previous = 0;
  for (let i = first + 1; i <= first + strokesPerPhrase * tiles; i++) {
    // The phase grows monotonically. Locate the visible tile boundary to
    // within a fraction of a millisecond, once when the fallback loads.
    let lo = previous;
    let hi = duration;
    while (hi - lo > 0.05) {
      const mid = (lo + hi) * 0.5;
      if (tileAt(mid) < i) lo = mid;
      else hi = mid;
    }
    previous = hi;
    frames.push(keyframe(i, hi / duration));
    const tile = wrap(i);
    if (tile === releaseFrame || tile === returnFrame)
      releases.push({ time: hi, returning: tile === returnFrame });
  }
  if (previous < duration) frames.push(keyframe(first, 1));
  return { frames, releases, duration };
}

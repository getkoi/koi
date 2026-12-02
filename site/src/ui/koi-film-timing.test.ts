import { expect, test } from "bun:test";
import { filmReleaseFrame, filmTiming } from "./koi-film-timing";
import filmTips from "./koi-film-tips.json";
import { createSkeleton } from "./koi-rig";
import { filmGrid } from "./koi-skin-protocol";
import {
  strokePeriod,
  strokePhase,
  strokesPerPhrase,
  tailReleasePhase,
  tailReturnPhase,
} from "./swim-rhythm";

const cycle = 2 * Math.PI;
const tiles = filmGrid.rows * filmGrid.columns;
for (const fish of ["sumi", "gin"] as const) {
  test(
    fish + " releases the wake on the displayed tail beat in every phrase",
    () => {
      const { frames, releases, duration } = filmTiming(fish);
      expect(releases.length).toBe(2 * strokesPerPhrase);
      expect(frames.at(-1)?.transform).toBe(frames[0].transform);
      const skeleton = createSkeleton(fish, { loop: true });
      const tip = new Float32Array(2);
      const dt = strokePeriod[fish] / tiles;
      for (const returning of [false, true]) {
        const tile = filmReleaseFrame(fish, returning);
        skeleton.updatePose((tile - 1) * dt, 0);
        skeleton.writeTailTip(tip);
        const prior = tip.slice();
        skeleton.updatePose(tile * dt, 0);
        skeleton.writeTailTip(tip);
        const contact = filmTips[fish][returning ? "return" : "push"];
        expect(contact.u).toBeCloseTo(tip[0], 5);
        expect(contact.v).toBeCloseTo(tip[1], 5);
        expect(contact.du).toBeCloseTo((tip[0] - prior[0]) / dt, 4);
        expect(contact.dv).toBeCloseTo((tip[1] - prior[1]) / dt, 4);
        const phaseAtRelease = returning ? tailReturnPhase : tailReleasePhase;
        const expected = `translate3d(${(-100 * (tile % filmGrid.columns)) / filmGrid.columns}%,${(-100 * Math.floor(tile / filmGrid.columns)) / filmGrid.rows}%,0)`;
        const events = releases.filter(
          (event) => event.returning === returning,
        );
        expect(events.length).toBe(strokesPerPhrase);
        for (const { time } of events) {
          const frame = frames.find((key) => key.offset === time / duration);
          expect(frame?.transform).toBe(expected);
          for (const lap of [0, 1]) {
            const phase = strokePhase(fish, (time + lap * duration) / 1000);
            const sinceKick =
              (((phase - phaseAtRelease) % cycle) + cycle) % cycle;
            expect(sinceKick).toBeLessThan(cycle / tiles);
          }
        }
      }
      expect(filmTips[fish].push.dv * filmTips[fish].return.dv).toBeLessThan(0);
    },
  );
}

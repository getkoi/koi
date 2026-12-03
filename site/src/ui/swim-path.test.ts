import { expect, test } from "vitest";
import { planSwim, spineStations, type Fish } from "./swim-path";
import {
  glideSpeed,
  strokePhase,
  strokePeriod,
  tailReleasePhase,
  wavesPerStroke,
} from "./swim-rhythm";

const pool = (x: number, y: number) => ({ x, y, width: 230, height: 100 });
const pools = {
  spring: pool(270, 90),
  bank: pool(180, 400),
  ford: pool(250, 960),
  reeds: pool(140, 1750),
  mouth: pool(250, 2850),
};
const path = (fish: Fish, seed: number) =>
  planSwim(fish, pools, 390, 200, 58, seed);
function readPose(frame: Keyframe) {
  const match = String(frame.transform).match(
    /translate3d\(([-.\d]+)px,([-.\d]+)px,0\) rotate\(([-.\d]+)deg\) scale\(([-.\d]+)\)/,
  )!;
  return match.slice(1).map(Number);
}
const yawDifference = (a: number, b: number) => {
  const d = a - b;
  return d - 360 * Math.round(d / 360);
};

test("rebuilding a course preserves its seed, new seeds choose different bends", () => {
  const sample = (seed: number) => path("sumi", seed).travel[38].transform;
  expect(sample(17)).toEqual(sample(17));
  expect(sample(17)).not.toEqual(sample(22));
});

for (const fish of ["sumi", "gin"] as const) {
  test(fish + " keeps to the cove above the floor it is given", () => {
    // On a phone the cove ends well below the bank, under the specimen.
    const floor = 760;
    for (const seed of [17, 22, 4099, 90001]) {
      const { travel } = planSwim(fish, pools, 390, 200, 58, seed, undefined, floor);
      const home = fish === "sumi" ? pools.spring : pools.bank;
      const pivotY = home.y + ((fish === "sumi" ? 0.38 : 0.393) - 0.5) * 58;
      const lowest = Math.max(...travel.map((f) => readPose(f)[1] + pivotY));
      // The fish follows the marked water with a little overshoot.
      expect(lowest).toBeLessThan(floor + 200 * 0.3);
      // Shallow water: the fish keeps nearly its full size.
      expect(Math.min(...travel.map((f) => readPose(f)[3]))).toBeGreaterThan(0.95);
    }
  });
  test(
    fish +
      " carries the same tail beat into travel after a resize and another lap",
    () => {
      const clock = { seconds: 53.7, progress: 0.46 };
      const { duration, travel } = planSwim(
        fish,
        pools,
        390,
        200,
        58,
        17,
        clock,
      );
      const seconds = duration / 1000;
      const step = seconds / (travel.length - 1);
      const origin = clock.seconds - clock.progress * seconds;
      const points = travel.map(readPose);
      const speeds: number[] = [];
      const speedPerUnit: number[] = [];
      for (let i = 1; i < points.length; i++) {
        const [x, y] = points[i],
          [lastX, lastY] = points[i - 1];
        const speed = Math.hypot(x - lastX, y - lastY) / step;
        const t = origin + i * step;
        const expected =
          (glideSpeed(fish, t + seconds - step) +
            glideSpeed(fish, t + seconds)) /
          2;
        speeds.push(speed);
        speedPerUnit.push(speed / expected);
      }
      expect(
        Math.max(...speedPerUnit) / Math.min(...speedPerUnit),
      ).toBeLessThan(1.025);
      expect(Math.max(...speeds) / Math.min(...speeds)).toBeGreaterThan(2.55);
      // Measure distance on the page, not just relative changes in speed.
      const meanSpeed =
        speeds.reduce((sum, speed) => sum + speed, 0) / speeds.length;
      const lengthsPerWave =
        (meanSpeed * strokePeriod[fish]) / (200 * wavesPerStroke);
      expect(lengthsPerWave).toBeGreaterThan(0.34);
      expect(lengthsPerWave).toBeLessThan(0.5);
    },
  );

  test(
    fish +
      " accelerates after the tail's release, then coasts longer than it loads",
    () => {
      const dt = 0.02;
      let release = 0;
      const cycle = 2 * Math.PI;
      const releaseCount = (t: number) =>
        Math.floor((strokePhase(fish, t) - tailReleasePhase) / cycle);
      while (releaseCount(release) === releaseCount(0)) release += dt;
      let peak = release,
        topSpeed = glideSpeed(fish, release);
      for (
        let t = release + dt;
        t < release + strokePeriod[fish] / 2;
        t += dt
      ) {
        const speed = glideSpeed(fish, t);
        if (speed > topSpeed) {
          topSpeed = speed;
          peak = t;
        }
      }
      expect(peak - release).toBeGreaterThan(0.15);
      expect(peak - release).toBeLessThan(0.65);
      const mid = (topSpeed + glideSpeed(fish, release - 1)) / 2;
      let load = peak,
        glide = peak;
      while (glideSpeed(fish, load) > mid) load -= dt;
      while (glideSpeed(fish, glide) > mid) glide += dt;
      expect((glide - peak) / (peak - load)).toBeGreaterThan(2);
    },
  );
  test(
    fish + " keeps swimming forward through bends and the course seam",
    () => {
      const { duration, travel, spineAngles } = path(fish, 17);
      const dt = duration / 1000 / (travel.length - 1);
      const points = travel.map(readPose);
      let minSpeed = Infinity,
        maxYaw = 0,
        maxSlip = 0,
        maxBend = 0;
      const headings = new Set<number>();
      for (let i = 1; i < points.length; i++) {
        const [x, y, yaw] = points[i],
          [x0, y0, yaw0] = points[i - 1];
        const dx = x - x0,
          dy = y - y0;
        const direction = (Math.atan2(dy, dx) * 180) / Math.PI;
        headings.add((Math.round(direction / 90) + 4) % 4);
        minSpeed = Math.min(minSpeed, Math.hypot(dx, dy) / dt);
        maxYaw = Math.max(maxYaw, Math.abs(yaw - yaw0) / dt);
        const skull = (yaw + yaw0) / 2 + (fish === "sumi" ? -163.2 : 0.8);
        maxSlip = Math.max(maxSlip, Math.abs(yawDifference(skull, direction)));
        maxBend = Math.max(
          maxBend,
          Math.abs(
            spineAngles[i * spineStations] -
              spineAngles[(i + 1) * spineStations - 1],
          ),
        );
      }
      expect(headings.size).toBe(4);
      expect(minSpeed).toBeGreaterThan(12);
      // A kink in the route turns the fish hundreds of degrees a second; the
      // tightest honest bend of the cove's rounds is a little over 25.
      expect(maxYaw).toBeLessThan(30);
      expect(maxSlip).toBeLessThan(1);
      expect(maxBend).toBeGreaterThan(0.4);
      const last = points.at(-1)!;
      expect(last.slice(0, 2)).toEqual(points[0].slice(0, 2));
      expect(Math.abs(yawDifference(last[2], points[0][2]))).toBeLessThan(0.02);
      expect(spineAngles.slice(-spineStations)).toEqual(
        spineAngles.slice(0, spineStations),
      );
    },
  );
  test(
    fish + " points its head into each turn before its trunk follows",
    () => {
      const { travel, spineAngles } = path(fish, 17);
      const points = travel.map(readPose);
      const steps = points.length - 1;
      const yaw = (frame: number, joint: number) =>
        points[frame][2] +
        (spineAngles[frame * spineStations + joint] * 180) / Math.PI;
      let left = 0,
        right = 0,
        reached = 0,
        followed = 0;
      for (let i = 0; i < steps; i++) {
        const [, , tangent, scale] = points[i];
        const snout = yaw(i, 0);
        const lead = yawDifference(snout, tangent);
        // Evaluate the entry to ordinary turns in both directions.
        if (Math.abs(lead) < 7 || Math.abs(lead) > 17) continue;
        if (lead < 0) left++;
        else right++;
        // The fish may accelerate between here and the target. Walk the
        // actual distance traveled instead of extrapolating its current speed.
        const atDistance = (lengths: number) => {
          let remaining = 200 * scale * lengths,
            frame = i;
          while (remaining > 0) {
            const next = (frame + 1) % steps;
            const segment = Math.hypot(
              points[next][0] - points[frame][0],
              points[next][1] - points[frame][1],
            );
            if (remaining <= segment * 0.5) return frame;
            remaining -= segment;
            frame = next;
          }
          return frame;
        };
        const futureTangent = points[atDistance(0.22)][2];
        const trunkNow = yaw(i, 2);
        const trunkLater = yaw(atDistance(0.4), 2);
        if (
          Math.abs(yawDifference(futureTangent, snout)) <
          Math.abs(lead) * 0.55
        )
          reached++;
        if (
          Math.abs(yawDifference(trunkLater, snout)) <
          Math.abs(yawDifference(trunkNow, snout)) * 0.6
        )
          followed++;
      }
      expect(Math.min(left, right)).toBeGreaterThan(30);
      expect(reached / (left + right)).toBeGreaterThan(0.85);
      expect(followed / (left + right)).toBeGreaterThan(0.8);
    },
  );
}

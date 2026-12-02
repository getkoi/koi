import type { Fish } from "./swim-path";

// Seconds from the start of a push to the next one.
export const strokePeriod = { sumi: 6.4, gin: 7.2 } as const;
export const tailReleasePhase = 2.3;
// The free rays sweep back through the current after the power stroke.
export const tailReturnPhase = tailReleasePhase + 1.2;
const cycle = 2 * Math.PI;
// Five unequal pushes form a complete phrase. A course can repeat after a
// whole number of phrases while the body and the released wake keep time.
export const strokesPerPhrase = 5;
export const wavesPerStroke = 3;
const tempoSway = 0.94;
const tempoAccent = 0.43;
const clockOffset = { sumi: 0.62, gin: 3.45 } as const;

export function strokePhase(fish: Fish, seconds: number, loop = false) {
  const offset = clockOffset[fish];
  const phase = (seconds * cycle) / strokePeriod[fish] + offset;
  if (loop) return phase;
  const phrase = phase / strokesPerPhrase;
  return (
    phase +
    tempoSway * Math.sin(phrase + offset) +
    tempoAccent * Math.sin(2 * phrase - offset)
  );
}

// Three travelling waves go down the body per stroke cycle. Both sides of
// each sweep displace water; the large caudal snap adds to one of them.
export function bodyWavePhase(phase: number) {
  return wavesPerStroke * phase + 0.42 * Math.sin(phase - 1.05);
}

export function strokeEffort(phase: number) {
  const wave = 0.5 + 0.5 * Math.cos(phase - 1.05);
  return wave * wave;
}

// A short loading stroke and a longer release, both tangent to the glide.
function impulse(phaseFromPeak: number, attack: number, release: number) {
  const position = phaseFromPeak + attack;
  const along = position - cycle * Math.floor(position / cycle);
  const strength =
    along < attack ? along / attack : 1 - (along - attack) / release;
  return strength > 0 ? strength * strength * (3 - 2 * strength) : 0;
}

export function tailImpulse(phase: number) {
  return impulse(phase - tailReleasePhase, 0.5, 0.7);
}

export function glideSpeed(fish: Fish, seconds: number) {
  const offset = clockOffset[fish];
  const phrase =
    ((seconds * cycle) / strokePeriod[fish] + offset) / strokesPerPhrase;
  // Derivative of the pose clock, relative to its average rate. A faster
  // sweep of the same size pushes more water and builds speed more quickly.
  const rate =
    1 +
    (tempoSway * Math.cos(phrase + offset) +
      2 * tempoAccent * Math.cos(2 * phrase - offset)) /
      strokesPerPhrase;
  const phase = strokePhase(fish, seconds);
  // The fan crosses the midline twice per wave, in opposite directions.
  // Momentum peaks just after the tip passes through the water.
  const sweep = impulse(
    2 * bodyWavePhase(phase) - Math.PI - 1.65,
    3.35,
    cycle - 3.35,
  );
  const kick = impulse(phase - tailReleasePhase - 0.34, 0.83, 2.8);
  const effort = 0.6 + 0.24 * strokeEffort(phase - 1.23);
  // During a kick the body and caudal fan are doing the same work.
  const drive = effort * sweep * (1 - 0.7 * kick) + 1.05 * kick;
  return 0.94 + rate * drive;
}

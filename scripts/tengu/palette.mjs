// Yoru palette for The Tengu mask (site-only). Same visual family as The Kitsune.
//
// Role chars → RGB. Lacquer-red face ladder + ink scroll hair on yoru neutrals.

/** @type {Record<string, { rgb: [number, number, number]; css?: string; label: string }>} */
export const ROLES = {
  ".": { rgb: [64, 72, 88], label: "OUTLINE — yoru-steel" },
  ":": { rgb: [96, 24, 36], label: "LACQUER_DARK — crease / socket shadow" },
  "=": { rgb: [160, 40, 52], label: "LACQUER_MID — cheek / forehead mid" },
  "#": { rgb: [204, 57, 71], label: "LACQUER_BRIGHT — nose ridge / highlight" },
  r: { rgb: [128, 32, 48], label: "LACQUER_DEEP — nostril / lip line" },
  b: { rgb: [12, 19, 35], label: "INK — brows, moustache, beard" },
  s: { rgb: [86, 94, 110], label: "STEEL — scroll curl highlights" },
  w: { rgb: [203, 197, 236], label: "BONE — eye slit sclera" },
  e: {
    rgb: [210, 170, 247],
    css: "var(--accent, #d2aaf7)",
    label: "ACCENT — optional hour glow on nose tip (SVG only)",
  },
};

export const VOID = [19, 26, 42]; // yoru-void

export const ROLE_CHARS = Object.keys(ROLES);

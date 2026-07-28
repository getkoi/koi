// Yoru palette for The Tengu mask (site-only). Same visual family as The Kitsune.
//
// Role chars → RGB. Lacquer-red face ladder + ink scroll hair on yoru neutrals.

/** @type {Record<string, { rgb: [number, number, number]; css?: string; label: string }>} */
export const ROLES = {
  ".": { rgb: [65, 72, 104], label: "OUTLINE — yoru-steel" },
  ":": { rgb: [96, 24, 36], label: "LACQUER_DARK — crease / socket shadow" },
  "=": { rgb: [160, 40, 52], label: "LACQUER_MID — cheek / forehead mid" },
  "#": { rgb: [204, 57, 71], label: "LACQUER_BRIGHT — nose ridge / highlight" },
  r: { rgb: [128, 32, 48], label: "LACQUER_DEEP — nostril / lip line" },
  b: { rgb: [22, 22, 30], label: "INK — brows, moustache, beard" },
  s: { rgb: [86, 95, 137], label: "STEEL — scroll curl highlights" },
  w: { rgb: [192, 202, 245], label: "BONE — eye slit sclera" },
  e: {
    rgb: [203, 166, 247],
    css: "var(--accent, #cba6f7)",
    label: "ACCENT — optional hour glow on nose tip (SVG only)",
  },
};

export const VOID = [26, 27, 38]; // yoru-void

export const ROLE_CHARS = Object.keys(ROLES);

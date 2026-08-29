import type { Hour } from "./types";

export type HourTokens = {
  void: string;
  obsidian: string;
  charcoal: string;
  steel: string;
  fog: string;
  bone: string;
  accent: string;
  select: string;
};

export const HOUR_TOKENS: Record<Hour, HourTokens> = {
  yoru: {
    void: "#131a2a",
    obsidian: "#0c1323",
    charcoal: "#212939",
    steel: "#404858",
    fog: "#aba6c6",
    bone: "#cbc5ec",
    accent: "#d2aaf7",
    select: "#3b2b46",
  },
  yoi: {
    void: "#232839",
    obsidian: "#1b2132",
    charcoal: "#373d4d",
    steel: "#4c5263",
    fog: "#aea5c4",
    bone: "#d5caf1",
    accent: "#d0a3e8",
    select: "#4b3b56",
  },
  asa: {
    void: "#353648",
    obsidian: "#2e2e40",
    charcoal: "#4a4b5d",
    steel: "#5b5c6d",
    fog: "#b4a3c1",
    bone: "#d6c1e6",
    accent: "#d39bd4",
    select: "#5d4b63",
  },
  hiru: {
    void: "#e5edff",
    obsidian: "#dbe3f5",
    charcoal: "#c7cedf",
    steel: "#b4baca",
    fog: "#555768",
    bone: "#3a3c4c",
    accent: "#67437d",
    select: "#ecdff3",
  },
};

/** Per-hour Mermaid `themeVariables`. Labels use bone on charcoal (AA). No handDrawn. */
export function mermaidThemeVariables(hour: Hour) {
  const t = HOUR_TOKENS[hour];
  return {
    darkMode: hour !== "hiru",
    background: t.obsidian,
    primaryColor: t.charcoal,
    primaryTextColor: t.bone,
    primaryBorderColor: t.steel,
    secondaryColor: t.obsidian,
    secondaryTextColor: t.bone,
    secondaryBorderColor: t.steel,
    tertiaryColor: t.void,
    tertiaryTextColor: t.bone,
    tertiaryBorderColor: t.steel,
    lineColor: t.steel,
    textColor: t.bone,
    mainBkg: t.charcoal,
    nodeBorder: t.steel,
    clusterBkg: t.void,
    clusterBorder: t.steel,
    titleColor: t.bone,
    edgeLabelBackground: t.obsidian,
    noteBkgColor: t.charcoal,
    noteTextColor: t.bone,
    noteBorderColor: t.steel,
    actorBkg: t.charcoal,
    actorBorder: t.steel,
    actorTextColor: t.bone,
    actorLineColor: t.steel,
    labelBoxBkgColor: t.charcoal,
    labelTextColor: t.bone,
    loopTextColor: t.bone,
    activationBkgColor: t.select,
    activationBorderColor: t.accent,
    signalColor: t.bone,
    signalTextColor: t.bone,
  };
}

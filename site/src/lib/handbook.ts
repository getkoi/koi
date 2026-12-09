// The topic the documentation overview renders as its own text. It has no
// page of its own: /docs/koi redirects to /docs.
export const overviewTopic = "koi";
// The topics the sidebar lists first, in reading order.
export const startTopics = [
  "koi/motivation",
  "koi/install",
  "koi/configuration",
  "koi/autonomous",
  "koi/resume",
  "koi/agents",
  "koi/cheatsheet",
] as const;
// The topic the sidebar lists last among the pages about Koi as a whole.
export const lastTopic = "koi/glossary";

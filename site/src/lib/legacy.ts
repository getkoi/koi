export const mergedTopics = new Map([
  ["koi/decisions", "architecture/files"],
  ["koi/agent-claude", "koi/agents"],
  ["koi/agent-codex", "koi/agents"],
  ["koi/agent-cursor", "koi/agents"],
  ["koi/agent-opencode", "koi/agents"],
  ["koi/agent-antigravity", "koi/agents"],
  ["koi/project-home", "architecture/files"],
  ["yokai/architecture", "architecture/phases"],
  ["yokai/build", "architecture/build-loop"],
  ["yokai/recovery", "architecture/recovery"],
  ["junji/skills", "junji"],
  ["yokai/sessions", "yokai/run"],
  ["yokai/cheatsheet", "yokai/cli"],
  ["yokai/skill", "yokai/preparation"],
  ["yokai/sensors/wire-your-bar", "yokai/sensors"],
]);

// The getting-started page became the first-run topic under Koi.
export const movedPages = new Map([
  ["/guia", "/docs/koi/quickstart"],
  ["/en/getting-started", "/en/docs/koi/quickstart"],
]);

export const sandboxSections = new Map([
  ["launch", ["iniciar-a-sandbox", "start-the-sandbox"]],
  ["sandbox-yml", ["preparar-a-imagem", "prepare-the-image"]],
  ["host-and-escape", ["rodar-no-host", "run-on-the-host"]],
]);

export function legacyTarget(path: string) {
  const clean = path.replace(/\/$/, "");
  const moved = movedPages.get(clean);
  if (moved) return moved;
  // The overview topic is the documentation's first page.
  if (clean === "/docs/koi") return "/docs";
  if (clean === "/en/docs/koi" || clean === "/koi/docs") return "/en/docs";
  const sandbox = clean.match(
    /^(\/en\/docs\/yokai|\/docs\/yokai|\/yokai\/docs)\/sandbox\/([^/]+)$/,
  );
  if (sandbox) {
    const section = sandboxSections.get(sandbox[2]);
    const pt = sandbox[1] === "/docs/yokai";
    if (section)
      return (pt ? "" : "/en") + "/docs/yokai/sandbox#" + section[pt ? 0 : 1];
  }
  const topic = clean.match(/^(\/en)?\/docs\/(.+)$/);
  if (topic && mergedTopics.has(topic[2]))
    return (topic[1] || "") + "/docs/" + mergedTopics.get(topic[2]);
  const markdown = clean.match(/^\/read\/(pt|en)\/(.+)\.md$/);
  if (
    markdown &&
    markdown[2].startsWith("yokai/sandbox/") &&
    sandboxSections.has(markdown[2].slice("yokai/sandbox/".length))
  )
    return "/read/" + markdown[1] + "/yokai/sandbox.md";
  if (markdown && mergedTopics.has(markdown[2]))
    return "/read/" + markdown[1] + "/" + mergedTopics.get(markdown[2]) + ".md";
  if (clean === "/blog") return "/en/stories";
  if (clean === "/blog/harvest-engineering")
    return "/en/stories/harvest-engineering";
  if (clean === "/yokai/recipes") return "/en/recipes";
  if (clean === "/junji" || clean === "/yokai") return "/en/docs" + clean;
  const doc = clean.match(/^\/(koi|junji|yokai)\/docs(\/.*)?$/);
  if (doc) {
    const id = doc[1] + (doc[2] || "");
    return "/en/docs/" + (mergedTopics.get(id) ?? id);
  }
  return null;
}

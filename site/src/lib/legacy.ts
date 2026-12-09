export const mergedTopics = new Map([
  ["koi/decisions", "architecture/files"],
  ["koi/agent-claude", "koi/agents"],
  ["koi/agent-codex", "koi/agents"],
  ["koi/agent-cursor", "koi/agents"],
  ["koi/agent-opencode", "koi/agents"],
  ["koi/agent-antigravity", "koi/agents"],
  ["koi/agent-registry", "koi/agents"],
  ["koi/project-home", "architecture/files"],
  ["yokai/architecture", "architecture/phases"],
  ["yokai/build", "architecture/phases"],
  ["yokai/recovery", "architecture/recovery"],
  ["junji/skills", "junji"],
  ["yokai/sessions", "yokai/run"],
  ["yokai/cheatsheet", "yokai/cli"],
  ["yokai/skill", "yokai/preparation"],
  ["yokai/sensors/wire-your-bar", "yokai/sensors"],
  ["architecture/sessions", "architecture/files"],
  ["architecture/build-loop", "architecture/phases"],
  ["yokai/glossary", "koi/glossary"],
  ["yokai/decisions", "architecture/decisions"],
  // The tutorials moved to the Guides tab.
  ["yokai/turn", "guides/another-agent"],
  ["koi/cli", "guides/migrate-cli"],
  ["koi/troubleshooting", "koi/install"],
  ["koi/quickstart", "guides/first-run"],
  ["koi/greenfield", "guides/new-project"],
  ["junji/guide", "guides/junji-run"],
]);

// The getting-started page became the first guide.
export const movedPages = new Map([
  // The author page became the Motivation topic; the Author tab leads to
  // the author's own site.
  ["/autor", "/docs/koi/motivation"],
  ["/en/author", "/en/docs/koi/motivation"],
  ["/guia", "/guias/first-run"],
  ["/en/getting-started", "/en/guides/first-run"],
]);

export const sandboxSections = new Map([
  ["launch", ["inicie-a-sandbox", "start-the-sandbox"]],
  ["sandbox-yml", ["prepare-a-imagem", "prepare-the-image"]],
  ["host-and-escape", ["rode-no-host", "run-on-the-host"]],
]);

// A topic's public address: guides/ topics live under the Guides tab.
export function topicUrl(prefix: "" | "/en" | string, id: string) {
  return id.startsWith("guides/")
    ? prefix + (prefix ? "/guides" : "/guias") + id.slice("guides".length)
    : prefix + "/docs/" + id;
}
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
    return topicUrl(topic[1] || "", mergedTopics.get(topic[2])!);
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
    return topicUrl("/en", mergedTopics.get(id) ?? id);
  }
  return null;
}

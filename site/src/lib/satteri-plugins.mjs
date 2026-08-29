/**
 * Sätteri HAST plugins for the docs reading room.
 * Wrap ```mermaid fences for client-side mermaid-render.ts;
 * style blockquotes to match the dither alert surface.
 */

/** @returns {import('satteri').HastPluginDefinition} */
export function mermaidFramesPlugin() {
  return {
    name: "mermaid-frames",
    element: {
      filter: ["pre"],
      /**
       * @param {any} node
       * @param {any} ctx
       */
      visit(node, ctx) {
        const codeChild = node.children?.find(
          (/** @type {any} */ c) =>
            c.type === "element" && c.tagName === "code",
        );
        if (!codeChild || codeChild.type !== "element") return;

        const className = codeChild.properties?.className;
        const classes = Array.isArray(className)
          ? className
          : typeof className === "string"
            ? className.split(/\s+/)
            : [];
        const lang =
          codeChild.data?.lang ??
          classes
            .find((/** @type {string} */ c) => c.startsWith("language-"))
            ?.replace(/^language-/, "");

        if (lang !== "mermaid") return;

        const source = ctx.textContent(codeChild).replace(/\n$/, "");
        return {
          type: "element",
          tagName: "figure",
          properties: {
            className: ["mermaid-frame", "pixel-frame", "dither-surface", "dither-diagram"],
            "data-slot": "mermaid",
            "data-mermaid-frame": "",
          },
          children: [
            {
              type: "element",
              tagName: "pre",
              properties: {
                className: ["mermaid"],
                "data-mermaid-source": "",
              },
              children: [{ type: "text", value: source }],
            },
          ],
        };
      },
    },
  };
}

/** @returns {import('satteri').HastPluginDefinition} */
export function docsBlockquotePlugin() {
  return {
    name: "docs-blockquote",
    element: {
      filter: ["blockquote"],
      /**
       * @param {any} node
       * @param {any} ctx
       */
      visit(node, ctx) {
        const existing = node.properties?.className;
        const classes = Array.isArray(existing)
          ? [...existing]
          : typeof existing === "string"
            ? existing.split(/\s+/).filter(Boolean)
            : [];
        for (const c of ["dither-surface", "dither-alert"]) {
          if (!classes.includes(c)) classes.push(c);
        }
        ctx.setProperty(node, "className", classes);
        node.properties = { ...node.properties, "data-slot": "alert", "data-status": "accent" };
      },
    },
  };
}

/** @returns {import('satteri').HastPluginDefinition} */
export function docsCodeFramesPlugin() {
  return {
    name: "docs-code-frames",
    element: {
      filter: ["pre"],
      /**
       * @param {any} node
       */
      visit(node) {
        const codeChild = node.children?.find(
          (/** @type {any} */ child) =>
            child.type === "element" && child.tagName === "code",
        );
        if (!codeChild || codeChild.type !== "element") return;

        const classes = Array.isArray(codeChild.properties?.className)
          ? codeChild.properties.className
          : [];
        const preClasses = Array.isArray(node.properties?.className)
          ? node.properties.className
          : typeof node.properties?.className === "string"
            ? node.properties.className.split(/\s+/)
            : [];
        if (classes.includes("language-mermaid") || preClasses.includes("mermaid")) return;

        const copyButton = {
          type: "element",
          tagName: "button",
          properties: {
            type: "button",
            className: ["copy"],
            "data-slot": "copy-button",
            "data-size": "sm",
            "data-surface": "frame",
            "aria-label": "Copy code snippet",
          },
          children: [{ type: "text", value: "copy" }],
        };

        return {
          type: "element",
          tagName: "figure",
          properties: { className: ["code-frame"], "data-slot": "code-block" },
          children: [copyButton, node],
        };
      },
    },
  };
}

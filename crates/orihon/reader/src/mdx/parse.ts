import remarkGfm from "remark-gfm";
import remarkMdx from "remark-mdx";
import remarkParse from "remark-parse";
import { unified } from "unified";

import type {
  ArchetypeContract,
  CatalogManifest,
  ComponentContract,
  PropContract,
} from "../catalog/types";
import type {
  Diagnostic,
  ParseResult,
  RenderNode,
  SourcePosition,
} from "./types";

type AstPosition = {
  start: { line: number; column: number; offset?: number };
  end: { line: number; column: number; offset?: number };
};

type AstAttribute = {
  type: "mdxJsxAttribute" | "mdxJsxExpressionAttribute";
  name?: string;
  value?: string | { type: string; value: string } | null;
};

type AstNode = {
  type: string;
  children?: AstNode[];
  position?: AstPosition;
  name?: string | null;
  attributes?: AstAttribute[];
  value?: string;
  url?: string;
  title?: string | null;
  alt?: string;
  depth?: number;
  ordered?: boolean;
  start?: number | null;
  lang?: string | null;
  identifier?: string;
};

const processor = unified().use(remarkParse).use(remarkMdx).use(remarkGfm);

export const parseArtifact = (
  source: string,
  path: string,
  archetype: string | undefined,
  catalog: CatalogManifest,
): ParseResult => {
  let tree: AstNode;
  try {
    tree = processor.parse(source) as AstNode;
  } catch (error) {
    const failure = error as {
      reason?: string;
      line?: number;
      column?: number;
    };
    return {
      diagnostics: [
        {
          path,
          line: failure.line ?? 1,
          column: failure.column ?? 1,
          rule: "orihon/syntax",
          message: failure.reason ?? String(error),
        },
      ],
    };
  }

  const definitions = collectDefinitions(tree);
  const validator = new Validator(path, catalog, definitions);
  validator.visit(tree);
  if (validator.diagnostics.length === 0) {
    validator.validateArchetype(archetype ?? validator.headerKind ?? "");
  }
  if (validator.diagnostics.length > 0) {
    return { diagnostics: validator.diagnostics };
  }

  return {
    root: lowerNode(tree, source, definitions),
    diagnostics: [],
  };
};

class Validator {
  readonly diagnostics: Diagnostic[] = [];
  readonly #path: string;
  readonly #components: Map<string, ComponentContract>;
  readonly #archetypes: Map<string, ArchetypeContract>;
  readonly #definitions: Map<string, { url: string; title?: string }>;
  readonly #ids = new Set<string>();
  readonly #componentCounts = new Map<string, number>();
  #headerHasReaderGoal = false;
  #headerKind: string | undefined;

  constructor(
    path: string,
    catalog: CatalogManifest,
    definitions: Map<string, { url: string; title?: string }>,
  ) {
    this.#path = path;
    this.#components = new Map(
      catalog.components.map((component) => [component.name, component]),
    );
    this.#archetypes = new Map(
      catalog.archetypes.map((entry) => [entry.name, entry]),
    );
    this.#definitions = definitions;
  }

  get headerKind(): string | undefined {
    return this.#headerKind;
  }

  visit(node: AstNode, parentComponent?: string): void {
    if (
      node.type === "mdxJsxFlowElement" ||
      node.type === "mdxJsxTextElement"
    ) {
      this.#visitElement(node, parentComponent);
      return;
    }
    if (
      node.type === "mdxFlowExpression" ||
      node.type === "mdxTextExpression"
    ) {
      this.#push(node, "orihon/no-expression", "JavaScript expressions are not allowed");
    } else if (node.type === "mdxjsEsm") {
      this.#push(node, "orihon/no-esm", "imports and exports are not allowed");
    } else if (node.type === "html") {
      this.#push(node, "orihon/no-html", "raw HTML is not allowed");
    } else if (node.type === "image") {
      this.#validateAsset(node);
    } else if (node.type === "imageReference") {
      this.#validateAsset(node, this.#definitions.get(node.identifier ?? "")?.url);
    } else if (node.type === "link" && !safeLink(node.url ?? "")) {
      this.#push(
        node,
        "orihon/safe-link",
        "links may not use executable or local-file URL schemes",
      );
    } else if (
      node.type === "linkReference" &&
      !safeLink(this.#definitions.get(node.identifier ?? "")?.url ?? "")
    ) {
      this.#push(
        node,
        "orihon/safe-link",
        "links may not use executable or local-file URL schemes",
      );
    } else if (
      node.type === "text" &&
      (node.value?.startsWith("import ") || node.value?.startsWith("export "))
    ) {
      this.#push(node, "orihon/no-esm", "imports and exports are not allowed");
    }

    node.children?.forEach((child) => this.visit(child, parentComponent));
  }

  validateArchetype(name: string): void {
    if (this.#headerKind !== name) {
      this.#push(
        undefined,
        "orihon/archetype",
        `ArtifactHeader.kind must match artifact archetype \`${name}\``,
      );
    }
    const contract = this.#archetypes.get(name);
    if (!contract) {
      this.#push(undefined, "orihon/archetype", `catalog has no archetype contract for \`${name}\``);
      return;
    }
    const missing = contract.required_components.filter(
      (component) => !this.#componentCounts.has(component),
    );
    if (missing.length > 0) {
      this.#push(
        undefined,
        "orihon/archetype",
        `archetype \`${name}\` requires ${missing.map((value) => `\`${value}\``).join(", ")}`,
      );
    }
    if (contract.reader_goal_required && !this.#headerHasReaderGoal) {
      this.#push(
        undefined,
        "orihon/archetype",
        "freeform artifacts require ArtifactHeader.readerGoal",
      );
    }
  }

  #visitElement(node: AstNode, parentComponent?: string): void {
    if (!node.name) {
      this.#push(node, "orihon/no-fragment", "JSX fragments are not allowed");
      return;
    }
    if (!/^[A-Z]/u.test(node.name)) {
      this.#push(node, "orihon/no-html", "raw HTML elements are not allowed");
      return;
    }
    const contract = this.#components.get(node.name);
    if (!contract) {
      this.#push(
        node,
        "orihon/known-component",
        `unknown Orihon component \`${node.name}\``,
      );
      return;
    }

    this.#componentCounts.set(
      node.name,
      (this.#componentCounts.get(node.name) ?? 0) + 1,
    );
    if (parentComponent) {
      const parent = this.#components.get(parentComponent);
      if (!parent?.slots.includes(node.name)) {
        this.#push(
          node,
          "orihon/valid-slot",
          `\`${node.name}\` is not allowed inside \`${parentComponent}\``,
        );
      }
    }

    this.#validateProps(node, contract);
    node.children?.forEach((child) => this.visit(child, node.name ?? undefined));
  }

  #validateProps(node: AstNode, contract: ComponentContract): void {
    const present = new Set<string>();
    for (const attribute of node.attributes ?? []) {
      if (attribute.type !== "mdxJsxAttribute" || !attribute.name) {
        this.#push(node, "orihon/literal-prop", "spread props are not allowed");
        continue;
      }
      present.add(attribute.name);
      if (contract.name === "ArtifactHeader" && attribute.name === "readerGoal") {
        this.#headerHasReaderGoal = true;
      }
      if (
        contract.name === "ArtifactHeader" &&
        attribute.name === "kind" &&
        typeof attribute.value === "string"
      ) {
        this.#headerKind = attribute.value;
      }
      if (attribute.name === "className" || attribute.name === "style") {
        this.#push(
          node,
          "orihon/no-style",
          "author-supplied className and style props are not allowed",
        );
        continue;
      }

      const prop = contract.props.find(({ name }) => name === attribute.name);
      if (!prop) {
        this.#push(
          node,
          "orihon/known-prop",
          `unknown prop \`${attribute.name}\` on \`${contract.name}\``,
        );
        continue;
      }
      if (!propAccepts(prop, attribute.value)) {
        const rule =
          typeof attribute.value === "object" && attribute.value !== null
            ? "orihon/literal-prop"
            : "orihon/prop-value";
        this.#push(
          node,
          rule,
          `prop \`${prop.name}\` on \`${contract.name}\` has an invalid literal value`,
        );
      }
      if (attribute.name === "id" && typeof attribute.value === "string") {
        if (this.#ids.has(attribute.value)) {
          this.#push(
            node,
            "orihon/unique-id",
            `duplicate component id \`${attribute.value}\``,
          );
        }
        this.#ids.add(attribute.value);
      }
    }

    contract.props
      .filter(({ required, name }) => required && !present.has(name))
      .forEach(({ name }) => {
        this.#push(
          node,
          "orihon/required-prop",
          `component \`${contract.name}\` requires prop \`${name}\``,
        );
      });
  }

  #validateAsset(node: AstNode, referencedUrl?: string): void {
    const url = referencedUrl ?? node.url ?? "";
    const segments = url.split("/");
    const valid =
      url.startsWith("assets/") &&
      !url.startsWith("/") &&
      segments.every((segment) => segment !== "" && segment !== "." && segment !== "..");
    if (!valid) {
      this.#push(
        node,
        "orihon/local-asset",
        "embedded images must use a bundle-local `assets/` path",
      );
    }
  }

  #push(node: AstNode | undefined, rule: string, message: string): void {
    this.diagnostics.push({
      path: this.#path,
      line: node?.position?.start.line ?? 1,
      column: node?.position?.start.column ?? 1,
      rule,
      message,
    });
  }
}

const propAccepts = (
  prop: PropContract,
  value: AstAttribute["value"],
): boolean => {
  if (prop.type === "boolean" && value == null) return true;
  if (prop.type === "string") return typeof value === "string";
  if (prop.type === "enum") {
    return typeof value === "string" && prop.values.includes(value);
  }
  if (typeof value !== "object" || value === null) return false;
  if (prop.type === "number") {
    const number = Number(value.value);
    return value.value.trim() !== "" && Number.isFinite(number);
  }
  return value.value === "true" || value.value === "false";
};

const lowerPosition = (
  position: AstPosition | undefined,
  source: string,
): SourcePosition | undefined =>
  position
    ? {
        start: {
          line: position.start.line,
          column: position.start.column,
          offset: utf8Offset(source, position.start.offset ?? 0),
        },
        end: {
          line: position.end.line,
          column: position.end.column,
          offset: utf8Offset(source, position.end.offset ?? 0),
        },
      }
    : undefined;

const lowerNode = (
  node: AstNode,
  source: string,
  definitions: Map<string, { url: string; title?: string }>,
): RenderNode => {
  const children = (): RenderNode[] =>
    (node.children ?? []).map((child) => lowerNode(child, source, definitions));
  switch (node.type) {
    case "root":
      return { type: "root", children: children() };
    case "mdxJsxFlowElement":
    case "mdxJsxTextElement": {
      const name = node.name ?? "";
      const inner =
        name === "FileTree" ? jsxInnerSource(source, node.position) : undefined;
      return {
        type: "component",
        name,
        props: Object.fromEntries(
          (node.attributes ?? [])
            .filter(
              (attribute): attribute is AstAttribute & { name: string } =>
                attribute.type === "mdxJsxAttribute" && Boolean(attribute.name),
            )
            .map((attribute) => [attribute.name, lowerProp(attribute.value)]),
        ),
        children:
          inner !== undefined
            ? [{ type: "text", value: inner }]
            : children(),
        position: lowerPosition(node.position, source),
      };
    }
    case "heading":
      return { type: "heading", depth: node.depth ?? 2, children: children() };
    case "list":
      return {
        type: "list",
        ordered: node.ordered ?? false,
        ...(node.start == null ? {} : { start: node.start }),
        children: children(),
      };
    case "text":
      return { type: "text", value: node.value ?? "" };
    case "code":
      return {
        type: "code",
        value: node.value ?? "",
        ...(node.lang ? { language: node.lang } : {}),
      };
    case "inlineCode":
      return { type: "inlineCode", value: node.value ?? "" };
    case "link":
      return {
        type: "link",
        url: node.url ?? "",
        ...(node.title ? { title: node.title } : {}),
        children: children(),
      };
    case "linkReference": {
      const definition = definitions.get(node.identifier ?? "");
      return {
        type: "link",
        url: definition?.url ?? "",
        ...(definition?.title ? { title: definition.title } : {}),
        children: children(),
      };
    }
    case "image":
      return {
        type: "image",
        url: node.url ?? "",
        alt: node.alt ?? "",
        ...(node.title ? { title: node.title } : {}),
      };
    case "imageReference": {
      const definition = definitions.get(node.identifier ?? "");
      return {
        type: "image",
        url: definition?.url ?? "",
        alt: node.alt ?? "",
        ...(definition?.title ? { title: definition.title } : {}),
      };
    }
    case "break":
    case "thematicBreak":
      return { type: node.type };
    case "paragraph":
      if (node.children?.some((child) => child.type.startsWith("mdxJsx"))) {
        return { type: "root", children: children() };
      }
      return { type: "paragraph", children: children() };
    case "blockquote":
    case "emphasis":
    case "strong":
    case "delete":
    case "listItem":
      return { type: node.type, children: children() };
    case "table":
      return {
        type: "table",
        children: (node.children ?? []).map((row, rowIndex) =>
          lowerTableRow(row, rowIndex === 0, source, definitions),
        ),
      };
    case "tableRow":
      return { type: "tableRow", children: children() };
    case "tableCell":
      return { type: "tableCell", children: children() };
    default:
      return { type: "root", children: children() };
  }
};

const lowerTableRow = (
  row: AstNode,
  header: boolean,
  source: string,
  definitions: Map<string, { url: string; title?: string }>,
): RenderNode => ({
  type: "tableRow",
  children: (row.children ?? []).map((cell) => {
    const lowered = lowerNode(cell, source, definitions);
    return lowered.type === "tableCell" ? { ...lowered, header } : lowered;
  }),
});

const lowerProp = (
  value: AstAttribute["value"],
): string | number | boolean => {
  if (value == null) return true;
  if (typeof value === "string") return value;
  if (value.value === "true") return true;
  if (value.value === "false") return false;
  return Number(value.value);
};

const safeLink = (url: string): boolean =>
  !["javascript:", "data:", "vbscript:", "file:"].some((scheme) =>
    url.trim().toLowerCase().startsWith(scheme),
  );

const jsxInnerSource = (source: string, position?: AstPosition): string => {
  const start = position?.start.offset;
  const end = position?.end.offset;
  if (start == null || end == null) return "";
  const slice = source.slice(start, end);
  const open = slice.indexOf(">");
  const close = slice.lastIndexOf("</");
  if (open < 0 || close <= open) return "";
  return slice.slice(open + 1, close);
};

const utf8Offset = (source: string, utf16Offset: number): number =>
  new TextEncoder().encode(source.slice(0, utf16Offset)).length;

const collectDefinitions = (
  root: AstNode,
): Map<string, { url: string; title?: string }> => {
  const definitions = new Map<string, { url: string; title?: string }>();
  const visit = (node: AstNode) => {
    if (node.type === "definition" && node.identifier && node.url) {
      definitions.set(node.identifier, {
        url: node.url,
        ...(node.title ? { title: node.title } : {}),
      });
    }
    node.children?.forEach(visit);
  };
  visit(root);
  return definitions;
};

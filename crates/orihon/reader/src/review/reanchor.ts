import type { RenderNode, SourcePosition } from "../mdx/types";
import { componentAnchorId } from "./anchors";
import type { CommentTarget, SourceSpan, TextQuote } from "./types";

type ResolutionMethod = "component_id" | "component_quote" | "document_quote";

export type PresentationAnchor =
  | {
      status: "resolved";
      component_id: string;
      source_span?: SourceSpan;
      via: ResolutionMethod;
    }
  | { status: "stale" };

type ComponentText = {
  id: string;
  text: string;
  position?: SourcePosition;
};

export const reanchor = (
  target: CommentTarget,
  document: RenderNode,
): PresentationAnchor => {
  const components = collectComponentText(document);
  const original = components.find(({ id }) => id === target.component_id);
  if (original && (target.origin === "element" || !target.text_quote)) {
    return resolved(original, "component_id");
  }
  const quote = target.text_quote;
  if (!quote?.exact) return { status: "stale" };
  if (original && uniqueQuote(original.text, quote)) {
    return resolved(original, "component_quote");
  }
  const matches = components.filter(({ text }) => uniqueQuote(text, quote));
  if (matches.length === 1) {
    return resolved(matches[0], "document_quote");
  }
  return { status: "stale" };
};

const uniqueQuote = (text: string, quote: TextQuote): boolean =>
  locateQuote(text, quote) !== undefined;

const locateQuote = (text: string, quote: TextQuote): number | undefined => {
  const exact = quote.exact;
  if (!exact) return undefined;
  const hits: number[] = [];
  let from = 0;
  while (from <= text.length) {
    const index = text.indexOf(exact, from);
    if (index < 0) break;
    const prefix = quote.prefix ?? "";
    const suffix = quote.suffix ?? "";
    const before = text.slice(Math.max(0, index - prefix.length), index);
    const after = text.slice(
      index + exact.length,
      index + exact.length + suffix.length,
    );
    if (before === prefix && after === suffix) hits.push(index);
    from = index + 1;
  }
  return hits.length === 1 ? hits[0] : undefined;
};

const resolved = (
  component: ComponentText,
  via: ResolutionMethod,
): PresentationAnchor => ({
  status: "resolved",
  component_id: component.id,
  source_span: component.position
    ? {
        start: component.position.start.offset,
        end: component.position.end.offset,
        line: component.position.start.line,
        column: component.position.start.column,
      }
    : undefined,
  via,
});

const collectComponentText = (root: RenderNode): ComponentText[] => {
  const components: ComponentText[] = [];
  const visit = (node: RenderNode): string => {
    if (!("children" in node)) {
      return "value" in node ? node.value : "";
    }
    const text = node.children.map(visit).join(" ");
    if (node.type === "component") {
      const id = componentAnchorId(node.name, node.props.id);
      if (id) components.push({ id, text, position: node.position });
    }
    return text;
  };
  visit(root);
  return components;
};


import type { RenderNode, SourcePosition } from "../mdx/types";
import { componentAnchorId } from "./anchors";
import type { CommentTarget, SourceSpan } from "./types";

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
  if (original && !target.text_quote) {
    return resolved(original, "component_id");
  }
  const exact = target.text_quote?.exact;
  if (!exact) return { status: "stale" };
  if (original && occurrences(original.text, exact) === 1) {
    return resolved(original, "component_quote");
  }
  const matches = components.filter(({ text }) => text.includes(exact));
  if (matches.length === 1 && occurrences(matches[0].text, exact) === 1) {
    return resolved(matches[0], "document_quote");
  }
  return { status: "stale" };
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

const occurrences = (text: string, exact: string): number =>
  exact ? text.split(exact).length - 1 : 0;

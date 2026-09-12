import type { CommentTarget, SourceSpan } from "./types";

export type CapturedSelection = {
  target: CommentTarget;
  range: Range;
  rect: DOMRect;
};

export const isEditableTarget = (node: EventTarget | null): boolean => {
  if (!(node instanceof HTMLElement)) return false;
  return Boolean(
    node.closest("input, textarea, select, [contenteditable='true']"),
  );
};

export const captureCommentTarget = (
  root: HTMLElement,
  revision: string,
  selection = window.getSelection(),
): CapturedSelection | undefined => {
  if (!selection || selection.rangeCount === 0 || selection.isCollapsed) return;
  const range = selection.getRangeAt(0);
  if (!root.contains(range.commonAncestorContainer)) return;
  const exact = range.toString();
  if (!exact.trim()) return;
  const container =
    range.commonAncestorContainer.nodeType === Node.ELEMENT_NODE
      ? (range.commonAncestorContainer as Element)
      : range.commonAncestorContainer.parentElement;
  if (!container || container.closest("[data-comment-ui]")) return;
  const component =
    container.closest<HTMLElement>("[data-component-id]") ?? root;
  const before = root.ownerDocument.createRange();
  before.selectNodeContents(component);
  try {
    before.setEnd(range.startContainer, range.startOffset);
  } catch {
    return;
  }
  const offset = before.toString().length;
  const text = component.textContent ?? "";
  const rect = lastRangeRect(range);
  return {
    range: range.cloneRange(),
    rect: rect.width > 1 ? rect : component.getBoundingClientRect(),
    target: {
      component_id: component.dataset.componentId || "artifact",
      source_span: datasetSpan(component),
      text_quote: {
        exact,
        prefix: text.slice(Math.max(0, offset - 32), offset),
        suffix: text.slice(
          offset + exact.length,
          offset + exact.length + 32,
        ),
      },
      revision,
    },
  };
};

export const datasetSpan = (element: HTMLElement): SourceSpan | undefined => {
  const start = Number(element.dataset.sourceStart);
  const end = Number(element.dataset.sourceEnd);
  const line = Number(element.dataset.sourceLine);
  const column = Number(element.dataset.sourceColumn);
  return [start, end, line, column].every(Number.isFinite)
    ? { start, end, line, column }
    : undefined;
};

const lastRangeRect = (range: Range): DOMRect => {
  if (typeof range.getClientRects === "function") {
    const rects = range.getClientRects();
    const last = rects.item(rects.length - 1);
    if (last && last.width > 1 && last.height > 0) return last;
  }
  if (typeof range.getBoundingClientRect === "function") {
    return range.getBoundingClientRect();
  }
  return new DOMRect();
};

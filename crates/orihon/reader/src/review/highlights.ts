export type HighlightRect = {
  top: number;
  left: number;
  width: number;
  height: number;
};

export const findQuoteRange = (root: Element, exact: string): Range | null => {
  if (!exact) return null;
  const walker = root.ownerDocument.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const nodes: Array<{ node: Text; start: number }> = [];
  let haystack = "";
  for (let current = walker.nextNode(); current; current = walker.nextNode()) {
    const node = current as Text;
    nodes.push({ node, start: haystack.length });
    haystack += node.data;
  }
  const index = haystack.indexOf(exact);
  if (index < 0) return null;
  const end = index + exact.length;
  const startNode = nodeAt(nodes, haystack.length, index);
  const endNode = nodeAt(nodes, haystack.length, Math.max(index, end - 1));
  if (!startNode || !endNode) return null;
  const range = root.ownerDocument.createRange();
  range.setStart(startNode.node, index - startNode.start);
  range.setEnd(endNode.node, end - endNode.start);
  return range;
};

export const quoteRects = (
  root: HTMLElement,
  componentId: string,
  exact: string,
): HighlightRect[] => {
  const component =
    root.querySelector<HTMLElement>(
      `[data-component-id="${cssEscape(componentId)}"]`,
    ) ?? (root.dataset.componentId === componentId ? root : null);
  if (!component) return [];
  const range = findQuoteRange(component, exact);
  if (!range) return [];
  const clientRects =
    typeof range.getClientRects === "function" ? [...range.getClientRects()] : [];
  const rootRect = root.getBoundingClientRect();
  return clientRects
    .filter((rect) => rect.width > 0 && rect.height > 0)
    .map((rect) => ({
      top: rect.top - rootRect.top + root.scrollTop,
      left: rect.left - rootRect.left + root.scrollLeft,
      width: rect.width,
      height: rect.height,
    }));
};

export const elementRect = (root: HTMLElement, componentId: string): HighlightRect | undefined => {
  const component =
    root.querySelector<HTMLElement>(`[data-component-id="${cssEscape(componentId)}"]`) ??
    (root.dataset.componentId === componentId ? root : null);
  if (!component) return;
  const rect = component.getBoundingClientRect();
  if (rect.width <= 0 || rect.height <= 0) return;
  const rootRect = root.getBoundingClientRect();
  return {
    top: rect.top - rootRect.top + root.scrollTop,
    left: rect.left - rootRect.left + root.scrollLeft,
    width: rect.width,
    height: rect.height,
  };
};

const nodeAt = (
  nodes: Array<{ node: Text; start: number }>,
  length: number,
  index: number,
) =>
  nodes.find((entry, offset) => {
    const next = nodes[offset + 1]?.start ?? length;
    return index >= entry.start && index < next;
  });

const cssEscape = (value: string): string =>
  typeof CSS !== "undefined" && typeof CSS.escape === "function"
    ? CSS.escape(value)
    : value.replaceAll(/["\\]/g, "\\$&");

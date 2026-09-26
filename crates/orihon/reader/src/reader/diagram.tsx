export type DiagramEdge = {
  from: string;
  to: string;
};

export const parseDiagramRelations = (text: string): DiagramEdge[] => {
  const edges: DiagramEdge[] = [];
  for (const raw of text.split(/\n/u)) {
    const line = raw.trim();
    if (!line) continue;
    const parts = line.split(/\s*(?:→|->|-->|⇒)\s*/u).filter(Boolean);
    for (let index = 0; index < parts.length - 1; index += 1) {
      edges.push({ from: parts[index] ?? "", to: parts[index + 1] ?? "" });
    }
  }
  return edges.filter((edge) => edge.from && edge.to);
};

export function FlowDiagram({
  summary,
  edges,
}: {
  summary: string;
  edges: DiagramEdge[];
}) {
  if (edges.length === 0) {
    return (
      <p className="diagram-fallback">
        {summary}. No labelled relations were supplied.
      </p>
    );
  }
  const sequence: string[] = [];
  for (const edge of edges) {
    if (sequence.at(-1) !== edge.from) sequence.push(edge.from);
    sequence.push(edge.to);
  }
  return (
    <div className="diagram-body" role="img" aria-label={summary}>
      {sequence.flatMap((name, index) => [
        index > 0 ? (
          <span key={`arrow-${index}`} className="diagram-arrow" aria-hidden="true">
            →
          </span>
        ) : null,
        <span key={`${name}-${index}`} className="diagram-node">
          {name}
        </span>,
      ])}
    </div>
  );
}

import { useId } from "react";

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
  const id = useId();
  const nodes = [...new Set(edges.flatMap((edge) => [edge.from, edge.to]))];
  const width = Math.max(320, nodes.length * 140);
  const height = 132;

  if (edges.length === 0) {
    return (
      <p className="diagram-fallback">
        {summary}. No labelled relations were supplied.
      </p>
    );
  }

  return (
    <svg
      className="flow-diagram"
      viewBox={`0 0 ${width} ${height}`}
      role="img"
      aria-label={summary}
    >
      <defs>
        <marker
          id={`${id}-arrow`}
          viewBox="0 0 10 10"
          refX="9"
          refY="5"
          markerWidth="8"
          markerHeight="8"
          orient="auto-start-reverse"
        >
          <path d="M 0 0 L 10 5 L 0 10 z" fill="currentColor" />
        </marker>
      </defs>
      {nodes.map((name, index) => {
        const x = 20 + index * 140;
        const y = 36;
        const outgoing = edges.filter((edge) => edge.from === name);
        return (
          <g key={name}>
            <rect
              x={x}
              y={y}
              width="112"
              height="44"
              rx="4"
              className="flow-node"
            />
            <text x={x + 56} y={y + 27} textAnchor="middle" className="flow-label">
              {name}
            </text>
            {outgoing.map((edge) => {
              const target = nodes.indexOf(edge.to);
              if (target < 0) return null;
              const tx = 20 + target * 140;
              return (
                <line
                  key={`${edge.from}-${edge.to}`}
                  x1={x + 112}
                  y1={y + 22}
                  x2={tx}
                  y2={y + 22}
                  className="flow-edge"
                  markerEnd={`url(#${id}-arrow)`}
                />
              );
            })}
          </g>
        );
      })}
    </svg>
  );
}

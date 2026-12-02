import type { Topic } from "../lib/catalog";
const states = ["Demo", "Worst", "Empty", "One", "1000"];
export function stressTopics(topics: Topic[], state: string): Topic[] {
  if (state === "Empty") return [];
  if (state === "One") return topics.slice(0, 1);
  if (state === "1000")
    return Array.from({ length: 1000 }, (_, i) => ({
      ...topics[i % topics.length],
      id: topics[i % topics.length].id + "#" + i,
    }));
  if (state !== "Worst") return topics;
  return topics.map((t, i) =>
    i === 0
      ? {
          ...t,
          title:
            "Validação de compatibilidade entre configurações de integração e agentes de código",
          description:
            "https://example.com/workspaces/engenharia-de-plataforma/projects/migracao-de-servicos-de-pedidos/docs/contrato-de-verificacao-do-agente",
        }
      : i === 1
        ? { ...t, title: "仕様の引き継ぎと実装記録", description: "" }
        : i === 2
          ? { ...t, title: "Go" }
          : t,
  );
}
export function StressControl({
  value,
  onChange,
}: {
  value: string;
  onChange: (s: string) => void;
}) {
  function change(s: string) {
    const url = new URL(window.location.href);
    url.searchParams.set("data", s);
    history.replaceState(history.state, "", url);
    onChange(s);
  }
  return (
    <fieldset className="stress">
      <legend>Demo data / Worst case</legend>
      {states.map((s) => (
        <button key={s} aria-pressed={s === value} onClick={() => change(s)}>
          {s}
        </button>
      ))}
    </fieldset>
  );
}

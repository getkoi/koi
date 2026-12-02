import { paths, type Language } from "../lib/site";
import type { Verb } from "../lib/verbs";

const stations: { step: Verb; branches: Verb[] }[] = [
  { step: "begin", branches: ["research", "design"] },
  { step: "plan", branches: ["grill"] },
  { step: "refine", branches: ["goal"] },
  { step: "next", branches: ["brief", "review", "iterate"] },
  { step: "consolidate", branches: [] },
];

const position: Record<Verb, [string, string]> = {
  begin: [
    "O trabalho começa aqui. Depois de conhecer o repositório, prepare o plano.",
    "Start here. Once you know the repository, write the plan.",
  ],
  research: [
    "Depois de begin, você pode investigar uma dúvida e voltar ao ponto em que estava.",
    "After begin, research an open question and return to where you left off.",
  ],
  design: [
    "Depois de begin, defina a interface antes de implementá-la. Você também pode voltar aqui durante o planejamento.",
    "After begin, work out the interface before building it. You can also come back here while planning.",
  ],
  plan: [
    "Entre o levantamento do projeto e a divisão em fases, defina o que precisa mudar.",
    "After the repository survey, define the change before splitting it into phases.",
  ],
  grill: [
    "Se o plano deixar alguma dúvida, esclareça o requisito e retome o planejamento.",
    "When a requirement is unclear, work through it and return to the plan.",
  ],
  refine: [
    "Com o plano pronto, organize as fases antes de executar a primeira.",
    "Once the plan is ready, put the phases in order before running the first one.",
  ],
  goal: [
    "Com o quadro pronto, goal roda as fases sozinho até o ponto que você escolher.",
    "Once the board is ready, goal runs the phases on its own up to the milestone you choose.",
  ],
  next: [
    "Execute uma fase acompanhando de perto, ou deixe goal ou o Yokai rodarem as próximas.",
    "Run one phase while you watch, or let goal or Yokai run the rest.",
  ],
  brief: [
    "Depois de pelo menos uma fase concluída, você já pode pedir um resumo.",
    "Once at least one phase is done, you can ask for a briefing.",
  ],
  review: [
    "Entre fases, revise as mudanças já registradas no Git. Se houver correções, volte a next.",
    "Between phases, review the committed changes. Return to next for any required fixes.",
  ],
  iterate: [
    "Com todas as fases concluídas e o quadro ainda aberto, acrescente trabalho e volte a next.",
    "Once every phase is done, add follow-up work before closing the run, then return to next.",
  ],
  consolidate: [
    "Depois de concluir as fases e aceitar a entrega, encerre o trabalho.",
    "Close the run once every phase is done and you’ve accepted the result.",
  ],
};

export function VerbMap({ current, lang }: { current: Verb; lang: Language }) {
  const pt = lang === "pt";
  function link(verb: Verb) {
    return (
      <a
        href={paths[lang].docs + "/junji/" + verb}
        aria-current={verb === current ? "page" : undefined}
      >
        {verb}
      </a>
    );
  }
  return (
    <nav className="verb-map" id="verb-map-title" aria-label={pt ? "Mapa dos verbos" : "Verb map"}>
      <svg className="map-wave" aria-hidden="true" focusable="false">
        <defs>
          <pattern id="verb-map-ripple" patternUnits="userSpaceOnUse" width="24" height="8">
            <path d="M0 4 Q6 0 12 4 T24 4" fill="none" stroke="currentColor" />
          </pattern>
        </defs>
        <rect width="100%" height="8" fill="url(#verb-map-ripple)" />
      </svg>
      <ol className="map-route">
        {stations.map(({ step, branches }) => (
          <li key={step}>
            {link(step)}
            {branches.length > 0 && (
              <ul
                className="map-branches"
                aria-label={pt ? "Opções" : "Options"}
              >
                {branches.map((verb) => (
                  <li key={verb}>{link(verb)}</li>
                ))}
              </ul>
            )}
          </li>
        ))}
      </ol>
      <p>{position[current][pt ? 0 : 1]}</p>
    </nav>
  );
}

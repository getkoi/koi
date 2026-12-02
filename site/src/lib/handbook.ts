import { paths, type Language } from "./i18n";

export const taskTopics = ["koi/autonomous", "yokai/preparation"] as const;

export function readingTasks(lang: Language) {
  const pt = lang === "pt",
    p = paths[lang];
  return [
    {
      id: "guide",
      href: p.guide,
      title: pt ? "Começar" : "Get started",
      detail: pt
        ? "Instale o Junji e execute a primeira fase do seu plano."
        : "Install Junji and run the first phase of your plan.",
    },
    {
      id: taskTopics[0],
      href: p.docs + "/" + taskTopics[0],
      title: pt ? "Rodar sozinho" : "Run on its own",
      detail: pt
        ? "Deixe as fases rodando e entre só quando o Koi chamar."
        : "Leave the phases running and step in only when Koi calls you.",
    },
    {
      id: taskTopics[1],
      href: p.docs + "/" + taskTopics[1],
      title: pt ? "Automatizar fases" : "Automate phases",
      detail: pt
        ? "Já tem um plano revisado? Configure o Yokai para executar as fases."
        : "Already have a reviewed plan? Set up Yokai to run the phases.",
    },
  ];
}

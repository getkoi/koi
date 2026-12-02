import { paths, type Language } from "./i18n";

export const taskTopics = ["koi/resume", "yokai/preparation"] as const;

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
      title: pt ? "Retomar o trabalho" : "Resume work",
      detail: pt
        ? "Abra outro chat e encontre o próximo passo no repositório."
        : "Open another chat and find the next step in the repository.",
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

export const verbs = {
  begin: { pt: "Conhecer o repositório", en: "Survey the repository" },
  research: { pt: "Investigar uma pergunta", en: "Research a question" },
  design: { pt: "Definir a interface", en: "Define the interface" },
  plan: { pt: "Escrever o plano", en: "Write the plan" },
  grill: { pt: "Questionar uma decisão", en: "Challenge a decision" },
  brief: { pt: "Resumir a entrega", en: "Brief a teammate" },
  refine: { pt: "Dividir o trabalho", en: "Split work into phases" },
  next: { pt: "Executar uma fase", en: "Run one phase" },
  goal: { pt: "Encadear fases", en: "Run phases in sequence" },
  review: { pt: "Revisar as mudanças", en: "Review the changes" },
  iterate: { pt: "Acrescentar trabalho", en: "Add follow-up work" },
  consolidate: { pt: "Encerrar o ciclo", en: "Archive the run" },
} as const;

export type Verb = keyof typeof verbs;
export const starterVerbs: Verb[] = ["begin", "plan", "refine", "next"];

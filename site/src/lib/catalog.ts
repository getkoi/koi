import type { Language } from "./i18n";
// Diátaxis (https://diataxis.fr): every handbook page has exactly one kind.
export const docKinds = ["tutorial", "how-to", "reference", "explanation"] as const;
export type DocKind = (typeof docKinds)[number];
export const kindLabels: Record<DocKind, Record<Language, string>> = {
  tutorial: { en: "Tutorials", pt: "Tutoriais" },
  "how-to": { en: "How-to guides", pt: "Guias práticos" },
  reference: { en: "Reference", pt: "Referência" },
  explanation: { en: "Explanation", pt: "Explicação" },
};
export type Topic = {
  id: string;
  title: string;
  description: string;
  group: string;
  order: number;
  kind: DocKind;
};
export type Catalog = Record<Language, Topic[]>;
export type DocumentBody = {
  html: string;
  headings: { text: string; id: string }[];
};
export type RecipeCard = {
  id: string;
  title: string;
  description: string;
  stack: string;
  kind: string;
  target: string;
  requirements: string[];
  files: { label: string; text: string }[];
  steps: string[];
};

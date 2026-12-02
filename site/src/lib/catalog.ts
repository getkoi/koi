import type { Language } from "./i18n";
export type Topic = {
  id: string;
  title: string;
  description: string;
  group: string;
  order: number;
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

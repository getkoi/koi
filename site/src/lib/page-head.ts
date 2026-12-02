import { notFound } from "@tanstack/react-router";
import {
  intro,
  metadata,
  paths,
  storyTitle,
  words,
  type Language,
  type Page,
} from "./site";
export function locale(value: string): Language {
  if (value === "pt" || value === "en") return value;
  throw notFound();
}
const titles = {
  pt: {
    home: "Trabalhe com diferentes agentes no mesmo projeto",
    article: storyTitle,
  },
  en: {
    home: "Work with different agents in the same repository",
    article: storyTitle,
  },
};
const descriptions = {
  pt: {
    guide:
      "Um prompt para instalar o Junji, planejar a mudança e verificar a primeira fase.",
    docs: "Guias e referência para trabalhar com Koi, Junji e Yokai.",
    stories: "Histórias de quem usa e constrói o Koi.",
    article:
      "Como Matheus organiza o trabalho com agentes em ciclos de colheita.",
    author: "Matheus P. Silva, criador do Koi, conta por que fez o projeto.",
    recipes:
      "Sensores e receitas de sandbox para verificar as fases com o Yokai.",
  },
  en: {
    guide:
      "A prompt to start with Junji, plan a change, and verify your first phase.",
    docs: "Guides and reference for working with Koi, Junji, and Yokai.",
    stories: "Stories from building and using Koi.",
    article: "How Matheus organizes work with coding agents into crop cycles.",
    author: "Matheus P. Silva on why he built Koi.",
    recipes:
      "Sensor scripts and sandbox recipes for verifying phases with Yokai.",
  },
};
export function pageHead(value: string, page: Page) {
  const l = locale(value);
  return metadata(
    l,
    paths[l][page],
    page === "home" || page === "article" ? titles[l][page] : words[l][page],
    page === "home" ? intro[l] : descriptions[l][page],
  );
}

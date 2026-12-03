import { notFound } from "@tanstack/react-router";
import {
  intro,
  metadata,
  paths,
  storyTitle,
  waysTitle,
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
    home: "Pare de vigiar seus agentes e recupere o seu tempo",
    article: storyTitle,
    ways: waysTitle.pt,
  },
  en: {
    home: "Stop babysitting your agents and get your time back",
    article: storyTitle,
    ways: waysTitle.en,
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
    ways: "Três rumos para o tempo que o Koi devolve: viver mais, produzir mais ou criar o que nunca coube.",
    author: "Matheus P. Silva, engenheiro especializado em DX e criador do Koi, conta por que fez o projeto.",
    recipes:
      "Sensores e receitas de sandbox para verificar as fases com o Yokai.",
    pricing:
      "O Koi é de graça para sempre: sem plano pago, sem paywall, sem cadastro, com código aberto (MIT). Sponsors são bem-vindos, nunca obrigatórios.",
  },
  en: {
    guide:
      "A prompt to start with Junji, plan a change, and verify your first phase.",
    docs: "Guides and reference for working with Koi, Junji, and Yokai.",
    stories: "Stories from building and using Koi.",
    article: "How Matheus organizes work with coding agents into crop cycles.",
    ways: "Three things to do with the time Koi gives back: live more, do more, or build what never fit.",
    author: "Matheus P. Silva, a DX-focused engineer, on why he built Koi.",
    recipes:
      "Sensor scripts and sandbox recipes for verifying phases with Yokai.",
    pricing:
      "Koi is free forever: no paid plan, no paywall, no sign-up, open source under MIT. Sponsors are welcome, never required.",
  },
};
export function pageHead(value: string, page: Page) {
  const l = locale(value);
  return metadata(
    l,
    paths[l][page],
    page === "home" || page === "article" || page === "ways"
      ? titles[l][page] : words[l][page],
    page === "home" ? intro[l] : descriptions[l][page],
  );
}

import { notFound } from "@tanstack/react-router";
import {
  intro,
  metadata,
  paths,
  published,
  structured,
  storyTitle,
  waysTitle,
  sensorsTitle,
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
    sensors: sensorsTitle.pt,
  },
  en: {
    home: "Stop babysitting your agents and get your time back",
    article: storyTitle,
    ways: waysTitle.en,
    sensors: sensorsTitle.en,
  },
};
export const descriptions = {
  pt: {
    docs: "Como o Koi funciona: você combina o plano e as provas, ele executa fase por fase e chama você para decidir ou testar.",
    stories: "Histórias de quem usa e constrói o Koi.",
    article:
      "Um método para trabalho longo com agentes de código: combine as provas antes, deixe as fases rodarem e volte para testar a entrega.",
    sensors:
      "O que é um sensor, o que ele entrega e como usar sensores com o Koi.",
    ways: "Três rumos para o tempo que o Koi devolve: viver mais, produzir mais ou criar o que nunca coube.",
    author: "Matheus P. Silva, engenheiro especializado em DX e criador do Koi, conta por que fez o projeto.",
    recipes:
      "Sensores e receitas de sandbox para verificar as fases com o Yokai.",
    pricing:
      "O Koi é de graça para sempre: sem plano pago, sem paywall, sem cadastro, com código aberto (MIT). Sponsors são bem-vindos, nunca obrigatórios.",
  },
  en: {
    docs: "How Koi works: you agree on the plan and the proofs, it runs phase by phase and calls you in to decide or to try the result.",
    stories: "Stories from building and using Koi.",
    article: "A method for long work with coding agents: agree on the proofs first, let the phases run, and come back to test the result.",
    sensors:
      "What a sensor is, what it gives you, and how to use sensors with Koi.",
    ways: "Three things to do with the time Koi gives back: live more, do more, or build what never fit.",
    author: "Matheus P. Silva, a DX-focused engineer, on why he built Koi.",
    recipes:
      "Sensor scripts and sandbox recipes for verifying phases with Yokai.",
    pricing:
      "Koi is free forever: no paid plan, no paywall, no sign-up, open source under MIT. Sponsors are welcome, never required.",
  },
};
export function pageHead(value: string, page: Page) {
  const l = locale(value),
    path = paths[l][page],
    title =
      page === "home" ||
      page === "article" ||
      page === "ways" ||
      page === "sensors"
        ? titles[l][page]
        : words[l][page],
    description = page === "home" ? intro[l] : descriptions[l][page];
  if (page === "article" || page === "ways" || page === "sensors")
    return metadata(l, path, title, description, {
      type: "article",
      published: published[page],
      data: [
        structured.article(l, path, title, description, published[page]),
        structured.breadcrumbs([
          ["Koi", paths[l].home],
          [words[l].stories, paths[l].stories],
          [title, path],
        ]),
      ],
    });
  const data =
    page === "home"
      ? [...structured.site(l), structured.software(l, intro[l])]
      : page === "pricing"
        ? [structured.software(l, description)]
        : [];
  return metadata(l, path, title, description, { data });
}

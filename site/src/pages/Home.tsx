import { useRef } from "react";
import { Tabs } from "@base-ui/react/tabs";
import { paths, repo, type Language } from "../lib/site";
import { PageLink } from "../ui/PageLink";
import { Icon } from "../ui/Icon";
import { WaterSpace, WaterControls } from "../ui/KoiPond";
import { StoryTeaser } from "../ui/StoryTeaser";
import { useReveal } from "../ui/reveal";
import { Clip } from "../ui/Clip";
// One recording per walkthrough tab, by position: plan, build, run on its own.
// Tab 2 (Build) gets a clip once an agent run is recorded (examples/videos/yokai-run.tape).
const tabClips = ["home-plan", null, "yokai-setup"] as const;
const stages = {
  pt: [
    [
      "Planejar",
      "Defina o que precisa mudar.",
      "Peça ao Junji para planejar a migração de uma API. Ele lê o código, divide o trabalho em fases e registra como testar cada uma.",
      "/junji plan",
      "PLAN.md",
      "Migrar a rota de pedidos. Manter as respostas compatíveis.",
      "CONTEXT.md",
      "Verificar o contrato com os testes existentes.",
    ],
    [
      "Executar",
      "Trabalhe em uma fase por vez.",
      "Com /junji next, o agente pega a próxima fase, altera o código e roda os testes. Quando passam, ele registra o resultado e faz o commit.",
      "/junji next",
      "phases/",
      "Fase 1: comportamento da rota coberto por testes.",
      "BOARD.json",
      "Próxima fase: portar a leitura de pedidos.",
    ],
    [
      "Rodar sozinho",
      "Deixe rodando.",
      "Com /junji goal, ou com o Yokai no terminal, as outras fases rodam uma depois da outra. Cada uma é verificada antes de a próxima começar. Quando precisa de uma decisão sua, o Koi para e mostra o motivo.",
      "/junji goal",
      "NOTES.md",
      "Preservar a ordem dos pedidos na resposta.",
      "BOARD.json",
      "Fase 3 pede aprovação: o Koi para e espera você.",
    ],
  ],
  en: [
    [
      "Plan",
      "Decide what needs to change.",
      "Ask Junji to plan an API migration. It reads the code, splits the work into phases, and records how to test each one.",
      "/junji plan",
      "PLAN.md",
      "Migrate the orders route. Keep responses compatible.",
      "CONTEXT.md",
      "Check the contract with the existing tests.",
    ],
    [
      "Build",
      "Work through one phase.",
      "With /junji next, the agent picks up the next phase, edits the code, and runs the checks. Once they pass, it records the outcome and commits.",
      "/junji next",
      "phases/",
      "Phase 1: tests cover the current route behavior.",
      "BOARD.json",
      "Next phase: port the order reads.",
    ],
    [
      "Run on its own",
      "Leave it running.",
      "With /junji goal, or Yokai in a terminal, the remaining phases run one after another. Each one is checked before the next starts. When Koi needs your decision, it stops and shows why.",
      "/junji goal",
      "NOTES.md",
      "Keep orders in the same order in the response.",
      "BOARD.json",
      "Phase 3 is gated: Koi stops and waits for you.",
    ],
  ],
};
function Walkthrough({ lang }: { lang: Language }) {
  const pt = lang === "pt",
    s = stages[lang];
  return (
    <section className="walk" id="workflow">
      <div className="wrap">
        <div className="section-intro river-intro">
          <div className="river-copy reading-glass" data-reveal="">
            <h2>
              {pt
                ? "Exemplo de uma migração de API"
                : "An API migration, step by step"}
            </h2>
            <p>
              {pt
                ? "Você planeja com o agente e acompanha a primeira fase. O resto roda sozinho, e o Koi só chama você quando precisa de uma decisão."
                : "You plan with the agent and watch the first phase. The rest runs on its own, and Koi calls you in only when it needs a decision."}
            </p>
          </div>
          <WaterSpace place="ford" />
        </div>
        <Tabs.Root
          defaultValue="0"
          className="demo reading-glass"
          data-reveal=""
        >
          <Tabs.List
            className="tabs"
            aria-label={pt ? "Etapas da migração" : "Migration steps"}
          >
            {s.map(([name], i) => (
              <Tabs.Tab key={name} value={String(i)}>
                <span className="step-no">0{i + 1}</span>
                {name}
              </Tabs.Tab>
            ))}
          </Tabs.List>
          {s.map(([name, title, body, cmd, file1, note1, file2, note2], i) => (
            <Tabs.Panel key={name} value={String(i)} className="demo-panel">
              <div>
                <h3>{title}</h3>
                <p>{body}</p>
                <code>{cmd}</code>
              </div>
              <div className="repo-sample">
                <div className="sample-label">
                  <Icon name="folder" size={16} /> .koi/run/{" "}
                </div>
                <dl>
                  <dt>{file1}</dt>
                  <dd>{note1}</dd>
                  <dt>{file2}</dt>
                  <dd>{note2}</dd>
                </dl>
              </div>
              {tabClips[i] && <Clip name={tabClips[i]} lang={lang} />}
            </Tabs.Panel>
          ))}
        </Tabs.Root>
      </div>
    </section>
  );
}
export function Home({ lang }: { lang: Language }) {
  const pt = lang === "pt",
    p = paths[lang];
  const landing = useRef<HTMLDivElement>(null);
  useReveal(landing);
  const files = pt
    ? [
        ["PLAN.md", "O que precisa mudar e por quê."],
        ["BOARD.json", "As fases e a próxima tarefa."],
        ["NOTES.md", "As decisões que as próximas fases precisam conhecer."],
      ]
    : [
        ["PLAN.md", "What needs to change and why."],
        ["BOARD.json", "The phases and the next task."],
        ["NOTES.md", "Decisions every later phase needs to know."],
      ];
  return (
    <div className="river-landing" ref={landing}>
      <svg
        className="current-contours"
        viewBox="0 0 1000 2000"
        preserveAspectRatio="none"
        aria-hidden="true"
      >
        <path d="M1035 62C861 49 826 181 682 209S358 247 267 365S79 487-46 470 M-24 521C133 536 208 454 323 476S685 693 866 729S1024 842 937 929 M981 1002C824 1108 505 1039 290 1191S18 1402-71 1393 M-17 1504C171 1446 357 1496 522 1621S756 1854 1030 1830" />
        <path d="M1030 77C849 65 827 188 677 216S363 255 282 356 M222 410C131 486 46 499-31 484 M48 520C175 511 221 460 324 483S697 711 845 733 M968 1019C836 1102 513 1055 302 1192S83 1383 25 1400 M400 1545C575 1633 643 1810 913 1837" />
        <path d="M887 139C793 239 598 211 463 271 M135 495C238 449 305 453 401 513 M857 1071C741 1109 542 1085 402 1156 M605 1704C737 1824 820 1852 1021 1840" />
      </svg>
      <section className="wrap cover">
        <div className="cover-heading">
          <div className="cover-copy reading-glass">
            <h1 className="reading-glass">
              <span aria-hidden="true">.koi/</span>
              <span className="sr-only">
                {pt
                  ? "Koi, um método para trabalhar com agentes de código"
                  : "Koi, a method for working with coding agents"}
              </span>
            </h1>
            <div className="cover-lead reading-glass">
              <p>
                {pt
                  ? "Você define o que muda e como provar que funciona. O Koi executa as fases sozinho, verifica cada uma e só chama você quando precisa de uma decisão ou quando a entrega está pronta para você testar."
                  : "You decide what changes and how to prove it works. Koi runs the phases on its own, checks each one, and only calls you in when it needs a decision or when the delivery is ready for you to try."}
              </p>
              <div className="cover-actions">
                <PageLink className="action primary" lang={lang} page="guide">
                  {pt ? "Começar com um prompt" : "Start with a prompt"}{" "}
                  <Icon name="arrow" size={16} />
                </PageLink>
                <a className="underlink" href="#workflow">
                  {pt ? "Ver um exemplo" : "See an example"}
                </a>
              </div>
            </div>
          </div>
          <WaterSpace place="spring" fish="sumi" />
        </div>
        <div className="cover-spread">
          <WaterSpace place="bank" fish="gin" />
          <div className="specimen reading-glass" data-reveal="">
            <h2>
              <Icon name="folder" size={19} />
              .koi/run/
            </h2>
            <p>
              {pt
                ? "O Junji guarda aqui o plano, os resultados e a próxima tarefa. Cada fase começa lendo esses arquivos. Por isso o trabalho segue sozinho por muitas sessões e agentes, sem que você precise carregar o contexto."
                : "Junji keeps the plan, results, and next task here. Every phase starts by reading these files, so the work keeps going across many sessions and agents without you carrying the context."}
            </p>
            <dl>
              {files.map(([name, note]) => (
                <div key={name}>
                  <dt>{name}</dt>
                  <dd>{note}</dd>
                </div>
              ))}
            </dl>
            <a className="underlink" href={p.docs + "/architecture/files"}>
              {pt ? "Consultar os arquivos" : "Browse the files"}
            </a>
          </div>
        </div>
        <div className="cover-credit reading-glass" data-reveal="">
          <span>
            {pt ? "Usado por engenheiros da" : "Trusted by engineers at"}{" "}
            <picture className="vtex">
              <source
                media="(prefers-color-scheme: dark)"
                srcSet="/brands/vtex-white.svg"
              />
              <img
                src="/brands/vtex-black.svg"
                alt="VTEX"
                width="800"
                height="284"
              />
            </picture>
          </span>
          <WaterControls lang={lang} />
          <a href={repo}>
            {pt ? "Código-fonte" : "Source code"}{" "}
            <Icon name="external" size={13} />
          </a>
        </div>
      </section>
      <Walkthrough lang={lang} />
      <section className="wrap tools-section">
        <div className="section-intro river-intro">
          <WaterSpace place="reeds" />
          <div className="river-copy reading-glass" data-reveal="">
            <h2>
              {pt ? "Onde entram Junji e Yokai" : "Where Junji and Yokai fit"}
            </h2>
            <p>
              {pt
                ? "Koi é o nome do projeto. Você instala o Junji no seu agente e acrescenta o Yokai quando quiser rodar as fases em um terminal, em um servidor ou no CI."
                : "Koi is the project name. Install Junji in your coding agent and add Yokai when you want the phases to run in a terminal, on a server, or in CI."}
            </p>
          </div>
        </div>
        <div className="tool-index reading-glass" data-reveal="">
          {[
            [
              "Junji",
              "junji",
              "/junji begin",
              pt
                ? "Planeje a mudança com o agente que você já usa e deixe as fases rodarem com /junji goal."
                : "Plan the change with the coding agent you already use, then let the phases run with /junji goal.",
              "sentinel",
            ],
            [
              "Yokai",
              "yokai",
              "yokai setup --once",
              pt
                ? "Escolha agentes e modelos por fase. O Yokai executa o plano, roda os testes e para nas fases que pedem sua aprovação."
                : "Choose agents and models by phase. Yokai runs the plan and tests, and stops at phases that need your approval.",
              "kitsune",
            ],
          ].map(([name, key, cmd, desc, art]) => (
            <a className="tool-entry" href={p.docs + "/" + key} key={key}>
              <img
                src={"/yoru-" + art + "-grey.svg"}
                alt=""
                loading="lazy"
                width="60"
                height="60"
              />
              <div>
                <h3>{name}</h3>
                <p>{desc}</p>
                <code>{cmd}</code>
              </div>
              <Icon name="arrow" />
            </a>
          ))}
        </div>
      </section>
      <section className="wrap home-story">
        <StoryTeaser lang={lang} />
        <WaterSpace place="mouth" />
      </section>
    </div>
  );
}

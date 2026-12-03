import { lazy, Suspense, useEffect, useState, type CSSProperties } from "react";
import { Tabs } from "@base-ui/react/tabs";
import { paths, repo, type Language } from "../lib/site";
import { PageLink } from "../ui/PageLink";
import { Icon } from "../ui/Icon";
import { WaterSpace, WaterCurrent } from "../ui/KoiPond";
import { StoryTeaser } from "../ui/StoryTeaser";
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
      "Vá fazer outra coisa.",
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
      "Go do something else.",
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
          <div className="river-copy reading-glass">
            <h2>
              {pt
                ? "Uma migração de API, do plano à entrega"
                : "An API migration, from plan to done"}
            </h2>
            <p>
              {pt
                ? "Você planeja com o agente e acompanha a primeira fase. Depois é com o Koi: as outras fases seguem sozinhas, e ele para quando precisa de você."
                : "Plan with the agent and watch the first phase. Then let go: the rest runs on its own, and Koi stops when it needs you."}
            </p>
          </div>
          <WaterSpace place="ford" />
        </div>
        <Tabs.Root
          defaultValue="0"
          className="demo reading-glass"
         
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
            </Tabs.Panel>
          ))}
        </Tabs.Root>
      </div>
    </section>
  );
}
const agents: [string, boolean][] = [
  ["Claude Code", true],
  ["Codex", true],
  ["Cursor", true],
  ["OpenCode", true],
  ["Gemini CLI", false],
];
const tiers = `tiers:
  low:
    - agent: claude
      model: haiku
  medium:
    - agent: codex
      model: gpt-6-sol
  high:
    - agent: claude
      model: opus
roles:
  judge:
    tier: high`;
function OwnAi({ lang }: { lang: Language }) {
  const pt = lang === "pt";
  const points = pt
    ? [
        [
          "Sua conta, seu contrato",
          "Você entra pelo próprio agente e paga direto ao provedor. O Yokai não tem login.",
        ],
        [
          "Um modelo para cada fase",
          "Use um modelo econômico no trabalho mecânico e o mais capaz onde o problema é difícil. O juiz pode ter o dele.",
        ],
        [
          "Troque quando quiser",
          "O plano e o progresso ficam no repositório, não no chat. Mude de agente ou de modelo no meio do projeto e a próxima fase continua de onde a última parou.",
        ],
      ]
    : [
        [
          "Your account, your terms",
          "You sign in through the agent itself and pay its provider directly. Yokai has no login of its own.",
        ],
        [
          "A model for every phase",
          "Put a cheap model on mechanical work and the most capable one where the problem is hard. The judge can have its own.",
        ],
        [
          "Switch whenever you like",
          "The plan and progress live in the repo, not the chat. Change agent or model midway and the next phase picks up where the last one stopped.",
        ],
      ];
  const mark = (yes: boolean) =>
    yes ? (
      <>
        <Icon name="check" size={16} />
        <span className="sr-only">{pt ? "sim" : "yes"}</span>
      </>
    ) : (
      <>
        <span aria-hidden="true">–</span>
        <span className="sr-only">{pt ? "não" : "no"}</span>
      </>
    );
  return (
    <section className="wrap gains own-ai" id="byo">
      <div className="gains-intro reading-glass">
        <h2>{pt ? "Traga a sua IA." : "Bring your own AI."}</h2>
        <p>
          {pt
            ? "O Koi não vende modelo nem revende tokens. Ele conduz o agente que já está instalado e logado na sua máquina, com a sua assinatura ou a sua chave. Não existe conta do Koi nem intermediário no caminho."
            : "Koi doesn’t sell models or resell tokens. It drives the coding agent already installed and signed in on your machine, on your subscription or your key. There’s no Koi account and nothing in the middle."}
        </p>
        <dl className="gains-list own-ai-points">
          {points.map(([term, text]) => (
            <div key={term}>
              <dt>{term}</dt>
              <dd>{text}</dd>
            </div>
          ))}
        </dl>
      </div>
      <div className="own-ai-proof reading-glass">
        <table className="agent-table">
          <caption>
            {pt ? "Agentes que você pode trazer" : "Agents you can bring"}
          </caption>
          <thead>
            <tr>
              <th scope="col">{pt ? "Agente" : "Agent"}</th>
              <th scope="col">Junji</th>
              <th scope="col">Yokai</th>
            </tr>
          </thead>
          <tbody>
            {agents.map(([name, yokai]) => (
              <tr key={name}>
                <th scope="row">{name}</th>
                <td>{mark(true)}</td>
                <td>{mark(yokai)}</td>
              </tr>
            ))}
          </tbody>
        </table>
        <p className="own-ai-note">
          {pt
            ? "O Junji funciona em qualquer agente que carregue skills. O Yokai conduz os quatro marcados."
            : "Junji works in any agent that loads skills. Yokai drives the four marked."}
        </p>
        <figure className="repo-sample own-ai-config">
          <div className="sample-label">
            <Icon name="folder" size={16} /> .koi/yokai.yml
          </div>
          <pre>
            <code>{tiers}</code>
          </pre>
          <figcaption>
            {pt
              ? "Um exemplo: três níveis de fase, três modelos, dois agentes."
              : "One example: three phase tiers, three models, two agents."}{" "}
            <a className="underlink" href={paths[lang].docs + "/yokai/models"}>
              {pt ? "Agentes e modelos" : "Agents and models"}
            </a>
          </figcaption>
        </figure>
      </div>
    </section>
  );
}
// Loaded while the splash is up; if it is not there in time, the sheet
// dissolves by itself (pond.css).
const CoverWipe = lazy(() => import("../ui/CoverWipe"));

// The cover opens once per document load. Arriving again by a link inside the
// site swaps the page in place, with no splash.
let opened = false;

export function Home({ lang }: { lang: Language }) {
  const [opening] = useState(() => !opened);
  // The sweep is only for a visit that sees the splash.
  const [wipe, setWipe] = useState(false);
  useEffect(() => {
    if (
      !opened &&
      matchMedia("(prefers-reduced-motion: no-preference)").matches
    )
      setWipe(true);
    opened = true;
  }, []);
  // Scroll entrances (reveal.ts), loaded apart from the page's own script.
  useEffect(() => {
    const page = document.querySelector<HTMLElement>(".river-landing");
    if (!page) return;
    let stop = () => {},
      gone = false;
    void import("../ui/reveal").then(({ revealOnScroll }) => {
      if (!gone) stop = revealOnScroll(page);
    });
    return () => {
      gone = true;
      stop();
    };
  }, [lang]);
  const pt = lang === "pt",
    p = paths[lang];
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
    <div className="river-landing" data-opening={opening ? "" : undefined}>
      {opening && <div className="cover-splash" aria-hidden="true" />}
      {wipe && (
        <Suspense>
          <CoverWipe />
        </Suspense>
      )}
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
        <canvas className="pond-ink" aria-hidden="true" />
        <div className="cover-heading">
          <div className="cover-copy reading-glass">
            <h1 className="reading-glass">
              {/* One span a character: the cover opening types the path, and the
                  caret after each one passes on to the next. */}
              <span aria-hidden="true">
                {Array.from(".koi/", (glyph, index) => (
                  <span
                    key={index}
                    className="cover-glyph"
                    style={{ "--glyph": index } as CSSProperties}
                  >
                    <span>{glyph}</span>
                  </span>
                ))}
              </span>
              <span className="sr-only">
                {pt
                  ? "Koi: pare de vigiar seus agentes e recupere o seu tempo"
                  : "Koi: stop babysitting your agents and get your time back"}
              </span>
            </h1>
            <div className="cover-lead reading-glass">
              <p>
                {pt
                  ? "Pare de vigiar seus agentes. Recupere o seu tempo."
                  : "Stop babysitting your agents. Get your time back."}
              </p>
              <p className="cover-sub">
                {pt
                  ? "Você combina o plano e como provar que funciona. O Koi executa fase por fase, confere cada resultado no repositório e só para quando a decisão é sua."
                  : "Agree on the plan and how to prove it works. Koi runs it phase by phase, checks every result in your repo, and stops only when the call is yours."}
              </p>
              <div className="cover-actions">
                <PageLink className="action primary" lang={lang} page="guide">
                  {pt ? "Começar agora" : "Get started"}{" "}
                  <Icon name="arrow" size={16} />
                </PageLink>
                <a className="underlink" href="#workflow">
                  {pt ? "Ver como funciona" : "See how it works"}
                </a>
              </div>
            </div>
          </div>
          <WaterSpace place="spring" fish="sumi" />
        </div>
        <div className="cover-spread">
          <WaterSpace place="bank" fish="gin" />
          <div className="specimen reading-glass">
            <h2>
              <Icon name="folder" size={19} />
              .koi/run/
            </h2>
            <p>
              {pt
                ? "A memória do projeto mora aqui. O Junji grava o plano, os resultados e a próxima tarefa nesta pasta, e toda fase começa lendo esses arquivos. Você não repete o contexto a cada sessão."
                : "This is where the project remembers. Junji writes the plan, the results and the next task to this folder, and every phase starts by reading it. You never re-explain the context to a new session."}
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
        <div className="cover-credit reading-glass">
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
          <PageLink lang={lang} page="pricing">
            {pt
              ? "De graça para sempre, código aberto"
              : "Free forever, open source"}
          </PageLink>
          <WaterCurrent />
          <a href={repo}>
            {pt ? "Código-fonte" : "Source code"}{" "}
            <Icon name="external" size={13} />
          </a>
        </div>
      <div className="pond-shore" aria-hidden="true" />
      </section>
      <section className="wrap gains">
        <div className="gains-intro reading-glass">
          <h2>{pt ? "Delegue de verdade." : "Hand it off for real."}</h2>
          <p>
            {pt
              ? "Delegar não devia ser ficar olhando o chat para responder “pode seguir”. Com o Koi, uma fase só termina quando os testes passam e o commit existe. Não precisa ficar em cima."
              : "Delegating shouldn’t mean watching a chat so you can type “keep going.” With Koi, a phase ends only when its checks pass and the commit lands. Nobody has to stand over it."}
          </p>
          <figure className="phase-line">
            <svg viewBox="0 0 304 40" role="img" aria-labelledby="phase-line-title">
              <title id="phase-line-title">
                {pt
                  ? "Seis fases em fila: três verificadas, uma à espera da sua decisão, duas por fazer."
                  : "Six phases in a row: three verified, one waiting for your decision, two still to run."}
              </title>
              <path className="pl-rail" d="M40 20h8m40 0h8m40 0h8m40 0h8m40 0h8" />
              {[0, 1, 2].map((i) => (
                <g key={i} transform={`translate(${i * 48} 0)`}>
                  <rect className="pl-done" x="0.5" y="0.5" width="39" height="39" />
                  <path className="pl-tick" d="m12 20 6 6 11-12" />
                </g>
              ))}
              <rect className="pl-gate" x="145.5" y="1.5" width="37" height="37" />
              <path className="pl-gate" d="M160 13v14m8-14v14" />
              <rect className="pl-todo" x="192.5" y="0.5" width="39" height="39" />
              <rect className="pl-todo" x="240.5" y="0.5" width="39" height="39" />
            </svg>
            <figcaption>
              {pt
                ? "Três fases verificadas e com commit. A quarta espera a sua decisão."
                : "Three phases checked and committed. The fourth waits for your call."}
            </figcaption>
          </figure>
        </div>
        <dl className="gains-list reading-glass">
          {(pt
            ? [
                [
                  "Seu tempo de volta",
                  "As fases rodam uma depois da outra, sem você na cadeira. O Koi só para quando falta uma decisão sua ou quando a entrega está pronta para você testar.",
                ],
                [
                  "Pronto quer dizer pronto",
                  "Nenhuma fase vale pela palavra do agente. Ela fecha quando as verificações combinadas passam e o commit está no repositório.",
                ],
                [
                  "O fio da meada não se perde",
                  "Plano, decisões e progresso ficam em arquivos no repositório. Qualquer sessão, de qualquer agente, retoma do ponto certo, mesmo semanas depois.",
                ],
              ]
            : [
                [
                  "Your time back",
                  "Phases run one after another without you in the chair. Koi stops only when a decision is yours to make, or when the work is ready for you to try.",
                ],
                [
                  "Done means done",
                  "No phase is taken on the agent’s word. It closes when the checks you agreed on pass and the commit is in your repository.",
                ],
                [
                  "The plot survives",
                  "The plan, decisions and progress live in files in your repo. Any session, from any agent, picks up at the right place, even weeks later.",
                ],
              ]
          ).map(([term, text]) => (
            <div key={term}>
              <dt>{term}</dt>
              <dd>{text}</dd>
            </div>
          ))}
        </dl>
      </section>
      <Walkthrough lang={lang} />
      <section className="wrap tools-section">
        <div className="section-intro river-intro">
          <WaterSpace place="reeds" />
          <div className="river-copy reading-glass">
            <h2>
              {pt ? "Um CLI, duas ferramentas" : "One CLI, two tools"}
            </h2>
            <p>
              {pt
                ? "O koi é o CLI que instala tudo. O Junji é o método: organiza projetos longos em fases, dentro do agente que você já usa. O Yokai executa essas fases sozinho, no terminal, em um servidor ou no CI."
                : "koi is the CLI that installs everything. Junji is the method: it turns long projects into phases, inside the coding agent you already use. Yokai runs those phases on its own, in a terminal, on a server or in CI."}
            </p>
          </div>
        </div>
        <div className="tool-index reading-glass">
          {[
            [
              "Junji",
              "junji",
              "/junji begin",
              pt
                ? "O método para projetos longos. Planeje com o agente que você já usa, divida o trabalho em fases e avance uma por vez, ou deixe todas rodarem com /junji goal."
                : "The method for long projects. Plan with the agent you already use, split the work into phases, and take them one at a time, or let them all run with /junji goal.",
              "sentinel",
            ],
            [
              "Yokai",
              "yokai",
              "yokai setup --once",
              pt
                ? "O executor. Um coder escreve, os testes rodam e um juiz revisa cada mudança antes do commit. Você escolhe agente e modelo por fase, e ele para nas que pedem a sua aprovação."
                : "The driver. A coder writes, the checks run, and a judge reviews every change before it commits. You pick the agent and model per phase, and it stops at the ones that need your approval.",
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
      <OwnAi lang={lang} />
      <section className="wrap home-story">
        <StoryTeaser lang={lang} />
        <WaterSpace place="mouth" />
      </section>
    </div>
  );
}

import { paths, repo, sponsors, type Language } from "../lib/site";
import { Icon } from "../ui/Icon";

const copy = {
  pt: {
    eyebrow: "Preço",
    title: "O Koi é de graça, para sempre",
    lead: "Sem plano pago, sem paywall e sem conta. Todo o código é aberto, sob a licença MIT.",
    price: "R$ 0",
    priceNote: "para sempre, com tudo incluído",
    included: [
      "O executável koi: setup, update, doctor e board",
      "Junji, a skill que planeja e executa as fases",
      "Yokai, o executor opcional de fases",
      "Documentação, receitas e sensores",
      "Todas as versões futuras",
    ],
    freeTitle: "O que “livre” quer dizer aqui",
    free: [
      [
        "Completamente aberto.",
        "Todo o código do Koi está no GitHub, sob a licença MIT. Você pode ler, mudar, redistribuir e usar no trabalho, inclusive em projetos comerciais.",
      ],
      [
        "Sem paywall.",
        "Nenhuma função fica reservada a um plano pago, e nenhuma vai ficar. Não existe versão Pro nem limite de uso.",
      ],
      [
        "Sem conta.",
        "Não há cadastro, login ou chave do Koi. Você instala e usa.",
      ],
    ],
    costTitle: "O que você paga",
    cost: "Só o agente de código e o modelo que você já usa, direto ao provedor. O Koi não cobra nada e não fica com parte do que você paga a eles.",
    sponsorTitle: "Sponsors são bem-vindos, nunca obrigatórios",
    sponsor:
      "O único dinheiro que o Koi aceita é o patrocínio voluntário pelo GitHub Sponsors. Patrocinar não libera nada a mais: quem patrocina e quem não patrocina usa exatamente o mesmo Koi.",
    sponsorAction: "Patrocinar no GitHub",
    start: "Começar a usar",
    source: "Ver o código no GitHub",
  },
  en: {
    eyebrow: "Pricing",
    title: "Koi is free, forever",
    lead: "No paid plan, no paywall and no account. All of the code is open, under the MIT License.",
    price: "$0",
    priceNote: "forever, everything included",
    included: [
      "The koi CLI: setup, update, doctor and board",
      "Junji, the skill that plans and runs the phases",
      "Yokai, the optional phase driver",
      "Docs, recipes and sensors",
      "Every future release",
    ],
    freeTitle: "What “free” means here",
    free: [
      [
        "Completely open.",
        "All of Koi’s code is on GitHub under the MIT License. You can read it, change it, redistribute it and use it at work, commercial projects included.",
      ],
      [
        "No paywall.",
        "No feature is held back for a paid plan, and none ever will be. There is no Pro version and no usage limit.",
      ],
      [
        "No account.",
        "There is no sign-up, login or Koi key. You install it and use it.",
      ],
    ],
    costTitle: "What you pay for",
    cost: "Only the coding agent and model you already use, paid straight to their provider. Koi charges nothing and takes no cut of what you pay them.",
    sponsorTitle: "Sponsors welcome, never required",
    sponsor:
      "The only money Koi takes is voluntary sponsorship through GitHub Sponsors. Sponsoring unlocks nothing extra: sponsors and everyone else use exactly the same Koi.",
    sponsorAction: "Sponsor on GitHub",
    start: "Get started",
    source: "Read the code on GitHub",
  },
};

export function Pricing({ lang }: { lang: Language }) {
  const t = copy[lang];
  return (
    <div className="reader pricing-page">
      <header className="reading-head">
        <span className="eyebrow">{t.eyebrow}</span>
        <h1>{t.title}</h1>
        <p>{t.lead}</p>
      </header>
      <section className="price-plate" aria-label={t.eyebrow}>
        <div className="price-figure">
          <strong>{t.price}</strong>
          <span>{t.priceNote}</span>
        </div>
        <ul className="price-list">
          {t.included.map((item) => (
            <li key={item}>
              <Icon name="check" size={16} />
              {item}
            </li>
          ))}
        </ul>
      </section>
      <div className="prose">
        <h2>{t.freeTitle}</h2>
        {t.free.map(([lead, body]) => (
          <p key={lead}>
            <strong>{lead}</strong> {body}
          </p>
        ))}
        <h2>{t.costTitle}</h2>
        <p>{t.cost}</p>
        <aside className="sponsor">
          <Icon name="heart" size={32} />
          <div>
            <h2>{t.sponsorTitle}</h2>
            <p>{t.sponsor}</p>
            <a className="action outline" href={sponsors}>
              {t.sponsorAction} <Icon name="external" size={15} />
            </a>
          </div>
        </aside>
        <div className="pricing-actions">
          <a className="action primary" href={paths[lang].guide}>
            {t.start} <Icon name="arrow" size={15} />
          </a>
          <a className="action outline" href={repo}>
            {t.source} <Icon name="external" size={15} />
          </a>
        </div>
      </div>
    </div>
  );
}

import { paths, repo, sponsors, type Language } from "../lib/site";
import { Icon } from "../ui/Icon";

const copy = {
  pt: {
    eyebrow: "Preço",
    title: "De graça. Para sempre.",
    lead: "O Koi inteiro é seu: sem plano pago, sem paywall, sem cadastro. O código é aberto, sob a licença MIT.",
    price: "R$ 0",
    priceNote: "para sempre, com tudo incluído",
    included: [
      "O executável koi: setup, update, doctor e board",
      "Junji, a skill que planeja e executa as fases",
      "Yokai, o executor opcional de fases",
      "Documentação, receitas e sensores",
      "Todas as versões futuras",
    ],
    freeTitle: "Livre de verdade",
    free: [
      [
        "Aberto por inteiro.",
        "Todo o código está no GitHub, sob a licença MIT. Leia, modifique, redistribua e use no trabalho, inclusive em projetos comerciais.",
      ],
      [
        "Sem paywall.",
        "Não existe versão Pro, limite de uso nem função guardada para quem paga. E não vai existir.",
      ],
      [
        "Sem conta.",
        "Nada de cadastro, login ou chave. Instalou, está usando.",
      ],
    ],
    costTitle: "O que você paga",
    cost: "Só o agente de código e o modelo que você já usa, direto ao provedor. O Koi não cobra nada e não fica com nenhuma parte.",
    sponsorTitle: "Sponsors são bem-vindos, nunca obrigatórios",
    sponsor:
      "Se o Koi devolveu algumas horas do seu dia, você pode apoiar o projeto pelo GitHub Sponsors. É um agradecimento, e só: patrocinar não desbloqueia nada, e todo mundo usa exatamente o mesmo Koi.",
    sponsorAction: "Patrocinar no GitHub",
    start: "Começar a usar",
    source: "Ver o código no GitHub",
  },
  en: {
    eyebrow: "Pricing",
    title: "Free. Forever.",
    lead: "All of Koi is yours: no paid plan, no paywall, no sign-up. The code is open source under the MIT License.",
    price: "$0",
    priceNote: "forever, everything included",
    included: [
      "The koi CLI: setup, update, doctor and board",
      "Junji, the skill that plans and runs the phases",
      "Yokai, the optional phase driver",
      "Docs, recipes and sensors",
      "Every future release",
    ],
    freeTitle: "Free, with no asterisk",
    free: [
      [
        "Open all the way down.",
        "Every line is on GitHub under the MIT License. Read it, change it, redistribute it, and use it at work, commercial projects included.",
      ],
      [
        "No paywall.",
        "There’s no Pro tier, no usage cap and no feature saved for paying customers. There never will be.",
      ],
      [
        "No account.",
        "No sign-up, no login, no key. Install it and you’re running.",
      ],
    ],
    costTitle: "What you pay for",
    cost: "Only the coding agent and model you already use, paid straight to their provider. Koi charges nothing and takes no cut.",
    sponsorTitle: "Sponsors welcome, never required",
    sponsor:
      "If Koi gave you a few hours back, you can support the project through GitHub Sponsors. It’s a thank-you and nothing more: sponsoring unlocks nothing, and everyone runs exactly the same Koi.",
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

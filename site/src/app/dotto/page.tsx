import type { Metadata } from "next";
import { MermaidPageEffects } from "@/components/shell/PageEffects";
import DottoFoundations from "@/components/docs/DottoFoundations";
import DottoGallery from "@/components/docs/DottoGallery";
import { AppLink } from "@/components/AppLink";

export const metadata: Metadata = {
  title: "dotto — pixel design system",
  description: "Internal noindex gallery for the dotto design system: Astryx primitives wearing the theme.",
  robots: { index: false, follow: false },
};

export default function DottoPage() {
  return (
    <>
      <div className="wrap py-12">
        <p className="kicker">dotto</p>
        <h1 className="pixel mb-3 text-[clamp(1.85rem,4vw,2.6rem)] text-bone">Design system</h1>
        <p className="mb-10 max-w-[62ch] text-fog">
          koi is the product. This page is the kit: two hours, Astryx primitives, pixel chrome.
          Toggle yoru / hiru in the rail. Not linked from the product chrome.
        </p>

        <DottoFoundations />
        <DottoGallery />

        <section className="mt-12 flex flex-col gap-4">
          <h2 className="pixel m-0 text-xl text-bone">Presentational</h2>
          <nav data-slot="breadcrumb" aria-label="Example breadcrumb">
            <ol data-slot="breadcrumb-list">
              <li data-slot="breadcrumb-item">
                <AppLink data-slot="breadcrumb-link" href="/docs">
                  Docs
                </AppLink>
              </li>
              <li data-slot="breadcrumb-item">
                <span data-slot="breadcrumb-current" aria-current="page">
                  dotto
                </span>
              </li>
            </ol>
          </nav>
          <p>
            Inline{" "}
            <AppLink data-slot="link" href="/docs">
              link
            </AppLink>{" "}
            and <kbd data-slot="kbd">/</kbd> to search.
          </p>
          <div className="flex flex-wrap gap-2">
            <span data-slot="badge">neutral</span>
            <span data-slot="badge" data-status="accent">
              accent
            </span>
            <span data-slot="badge" data-status="jade">
              jade
            </span>
            <span data-slot="badge" data-status="amber">
              amber
            </span>
            <span data-slot="badge" data-status="blood">
              blood
            </span>
            <span data-slot="badge" data-status="plan">
              plan
            </span>
          </div>
          <label data-slot="chip">
            <input data-slot="checkbox" type="checkbox" defaultChecked />
            <span data-slot="chip-label">rust</span>
          </label>
          <div data-slot="alert" data-status="accent">
            A callout uses the alert slot.
          </div>
          <div data-slot="panel" className="p-4 text-fog">
            Panel.
          </div>
          <figure data-slot="code-block">
            <button
              type="button"
              className="copy"
              data-slot="copy-button"
              data-size="sm"
              data-surface="frame"
              aria-label="Copy snippet"
            >
              copy
            </button>
            <pre>
              <code>koi doctor --probe</code>
            </pre>
          </figure>
          <table data-slot="table">
            <thead>
              <tr>
                <th>Hour</th>
                <th>Sense</th>
              </tr>
            </thead>
            <tbody>
              <tr>
                <td>yoru</td>
                <td>deep night</td>
              </tr>
              <tr>
                <td>hiru</td>
                <td>day courtyard</td>
              </tr>
            </tbody>
          </table>
        </section>

        <section className="mt-12">
          <h2 className="pixel mb-4 text-xl text-bone">Mermaid</h2>
          <figure
            className="mermaid-frame pixel-frame dither-surface dither-diagram"
            data-slot="mermaid"
            data-mermaid-frame=""
          >
            <pre className="mermaid" data-mermaid-source="">
              {`flowchart LR
  accTitle: Hour remap
  accDescr: Tokens remap under each hour; mermaid labels stay bone on charcoal.
  tokens[tokens.css] --> slots[data-slot CSS]
  slots --> pages[docs recipes CTAs]`}
            </pre>
          </figure>
        </section>
      </div>
      <MermaidPageEffects />
    </>
  );
}

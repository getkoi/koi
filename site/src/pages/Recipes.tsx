import { useState, useEffect } from "react";
import { paths, words, type Language } from "../lib/site";
import { CopyBox } from "../ui/CopyBox";
import type { RecipeCard } from "../lib/catalog";
import { Handbook } from "../ui/Handbook";
export function Recipes({
  lang,
  recipes,
}: {
  lang: Language;
  recipes: RecipeCard[];
}) {
  const pt = lang === "pt";
  const [filter, setFilter] = useState("all"),
    [selected, setSelected] = useState("");
  useEffect(() => {
    function locate() {
      const id = location.hash.slice(1);
      if (id === "sandboxes") {
        setFilter("sandbox");
        return;
      }
      if (recipes.some((r) => r.id === id)) {
        setFilter("all");
        setSelected(id);
        requestAnimationFrame(() =>
          document.getElementById(id)?.scrollIntoView(),
        );
      }
    }
    locate();
    window.addEventListener("hashchange", locate);
    return () => window.removeEventListener("hashchange", locate);
  }, [recipes]);
  const visible = recipes.filter(
    (r) => filter === "all" || r.stack === filter || r.kind === filter,
  );
  return (
    <Handbook
      lang={lang}
      page="recipes"
      sections={visible.map((r) => ({ id: r.id, text: r.title }))}
    >
      <div className="reader">
        <header className="reading-head">
          <a href={paths[lang].docs} className="eyebrow">
            {words[lang].docs}
          </a>
          <h1>{words[lang].recipes}</h1>
          <p>
            {pt
              ? "Escolha um script de verificação ou uma receita de sandbox. Confira os pré-requisitos antes de copiar os arquivos para o repositório."
              : "Choose a verification script or a sandbox recipe. Check its prerequisites before copying the files into your repository."}
          </p>
        </header>
        <label className="filter-label" id="sandboxes">
          {pt ? "Filtrar por ferramenta" : "Filter by tool"}{" "}
          <select value={filter} onChange={(e) => setFilter(e.target.value)}>
            {["all", "rust", "node", "go", "python", "docs", "sandbox"].map(
              (v) => (
                <option value={v} key={v}>
                  {v === "all" ? (pt ? "Todas" : "All") : v}
                </option>
              ),
            )}
          </select>
        </label>
        <div className="recipe-list">
          {visible.map((r) => (
            <details
              key={r.id}
              id={r.id}
              open={selected === r.id}
              onToggle={(e) => {
                if (e.currentTarget.open) setSelected(r.id);
                else setSelected((curr) => (curr === r.id ? "" : curr));
              }}
            >
              <summary>
                <span className="topic-group">{r.stack}</span> {r.title}
              </summary>
              {selected === r.id && (
                <div className="prose">
                  <p>{r.description}</p>
                  <code>{r.target}</code>
                  <h3>{pt ? "Antes de usar" : "Prerequisites"}</h3>
                  <ul>
                    {r.requirements.map((s) => (
                      <li key={s}>{s}</li>
                    ))}
                  </ul>
                  {r.files.map((file) => (
                    <CopyBox
                      key={file.label}
                      lang={lang}
                      label={file.label}
                      text={file.text}
                    />
                  ))}
                  <CopyBox
                    lang={lang}
                    label={pt ? "Conferir" : "Verify"}
                    text={r.steps.join("\n")}
                  />
                  <a href={"#" + r.id}>
                    {pt ? "Link para esta receita" : "Link to this recipe"}
                  </a>
                </div>
              )}
            </details>
          ))}
        </div>
      </div>
    </Handbook>
  );
}

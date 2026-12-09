import { useState, useEffect } from "react";
import { paths, words, type Language } from "../lib/site";
import { CopyBox } from "../ui/CopyBox";
import type { RecipeCard } from "../lib/catalog";
import { Handbook } from "../ui/Handbook";
export function Recipes({
  lang,
  kind,
  recipes,
}: {
  lang: Language;
  kind: "sensor" | "sandbox";
  recipes: RecipeCard[];
}) {
  const pt = lang === "pt",
    sandbox = kind === "sandbox",
    page = sandbox ? "sandboxRecipes" : "recipes",
    topic = paths[lang].docs + (sandbox ? "/yokai/sandbox" : "/yokai/sensors"),
    stacks = [...new Set(recipes.map((r) => r.stack))];
  const [filter, setFilter] = useState("all"),
    [selected, setSelected] = useState("");
  useEffect(() => {
    function locate() {
      const id = location.hash.slice(1);
      // The sandbox recipes used to share this page: old links still land.
      if (!sandbox && (id === "sandboxes" || id.startsWith("sandbox-"))) {
        location.replace(
          paths[lang].sandboxRecipes + (id === "sandboxes" ? "" : "#" + id),
        );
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
  }, [recipes, sandbox, lang]);
  const visible = recipes.filter(
    (r) => filter === "all" || r.stack === filter,
  );
  return (
    <Handbook
      lang={lang}
      page={page}
      sections={visible.map((r) => ({ id: r.id, text: r.title }))}
    >
      <div className="reader">
        <header className="reading-head">
          <a href={topic} className="eyebrow">
            {sandbox ? "Sandboxes" : pt ? "Sensores" : "Sensors"}
          </a>
          <h1>{words[lang][page]}</h1>
          <p>
            {sandbox
              ? pt
                ? "Dockerfiles e configurações de sandbox prontos para copiar para o .koi/ do seu projeto, por stack, backend e agente."
                : "Sandbox Dockerfiles and settings, ready to copy into your project's .koi/ folder, by stack, backend and agent."
              : pt
                ? "Scripts de sensor prontos para copiar para o .koi/sensors/ do seu projeto."
                : "Sensor scripts, ready to copy into your project's .koi/sensors/ folder."}
          </p>
        </header>
        <div className="prose">
          <ol>
            <li>
              {pt
                ? "Escolha a receita e confira os pré-requisitos."
                : "Pick a recipe and check its prerequisites."}
            </li>
            <li>
              {pt
                ? "Copie cada arquivo para o caminho indicado na receita."
                : "Copy each file to the path the recipe names."}
            </li>
            <li>
              {pt
                ? "Rode os comandos de conferência na raiz do repositório."
                : "Run the verify commands from the repository root."}
            </li>
            <li>
              {sandbox
                ? pt
                  ? "Monte a imagem e teste os sensores de novo no "
                  : "Build the image and test the sensors again in "
                : pt
                  ? "Revise os sensores no "
                  : "Review the sensors in "}
              <code>yokai setup</code>
              {sandbox
                ? pt
                  ? ", porque eles precisam passar dentro da sandbox."
                  : ", because they have to pass inside the sandbox."
                : pt
                  ? ", porque o Yokai só executa fases com sensores revisados."
                  : ", because Yokai runs phases only with reviewed sensors."}
            </li>
          </ol>
          <p>
            <a href={topic}>
              {sandbox ? "Sandboxes" : pt ? "Sensores" : "Sensors"}
            </a>{" "}
            {sandbox
              ? pt
                ? "mostra como montar a imagem e iniciar a sandbox."
                : "shows how to build the image and start the sandbox."
              : pt
                ? "explica como o Yokai roda os scripts e como escrever o seu."
                : "explains how Yokai runs the scripts and how to write your own."}
          </p>
        </div>
        <label className="filter-label">
          {pt ? "Mostrar" : "Show"}{" "}
          <select value={filter} onChange={(e) => setFilter(e.target.value)}>
            {["all", ...stacks].map(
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
                  <h3>{pt ? "Pré-requisitos" : "Prerequisites"}</h3>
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

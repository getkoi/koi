// The site search: one field in a modal, opened from the top bar or with
// Ctrl/⌘ K. MiniSearch and the index load on first use, so a reader who
// never searches pays for neither. The index is built by scripts/content.ts
// from the documentation, the stories and the recipes, one entry per h2
// section, so a result lands on the section that matched.
import {
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import type MiniSearch from "minisearch";
import type { Language } from "../lib/site";
import { Icon } from "./Icon";

type Entry = { u: string; g: string; t: string; h: string; x: string };
type Engine = MiniSearch<Entry>;

const indexes = import.meta.glob<Entry[]>("../generated/search/*.json", {
  import: "default",
});
// "execucao" finds "execução": accents and case are folded on both sides.
const fold = (s: string) =>
  s
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .toLowerCase();

// Flags and file names stay whole ("max-cost", "yokai.yml") and are also
// indexed by their parts, so both "max-cost" and "cost" find `--max-cost`.
function tokenize(text: string) {
  const words = text.match(/[\p{L}\p{N}_]+(?:[-.][\p{L}\p{N}_]+)*/gu) ?? [];
  return words.flatMap((word) =>
    /[-.]/.test(word) ? [word, ...word.split(/[-.]/)] : [word],
  );
}

const engines = new Map<Language, Promise<Engine>>();
function load(lang: Language) {
  let engine = engines.get(lang);
  if (!engine) {
    engine = Promise.all([
      import("minisearch"),
      indexes["../generated/search/" + lang + ".json"](),
    ]).then(([{ default: Search }, entries]) => {
      const built = new Search<Entry>({
        idField: "u",
        fields: ["t", "h", "x"],
        storeFields: ["u", "g", "t", "h", "x"],
        tokenize,
        processTerm: (term) => fold(term) || null,
        searchOptions: {
          prefix: true,
          // Short words have too many neighbours one letter away.
          fuzzy: (term) => (term.length > 4 ? 0.2 : false),
          combineWith: "AND",
          boost: { t: 3, h: 2 },
        },
      });
      built.addAll(entries);
      return built;
    });
    engines.set(lang, engine);
  }
  return engine;
}

// The text around the first matched word, with the word marked.
function excerpt(text: string, terms: string[]): ReactNode {
  const folded = fold(text),
    short = (s: string) => (s.length > 150 ? s.slice(0, 150) + "…" : s);
  // Folding keeps one character per letter in Portuguese and English; if it
  // ever does not, the positions would not line up, so skip the mark.
  if (folded.length !== text.length) return short(text);
  // `terms` come in order of preference; the first one in the text wins.
  const term = terms.find((t) => folded.includes(t));
  if (!term) return short(text);
  const at = folded.indexOf(term),
    size = term.length;
  const from = at > 60 ? text.indexOf(" ", at - 60) + 1 : 0,
    to = Math.min(text.length, at + size + 100);
  return (
    <>
      {(from ? "…" : "") + text.slice(from, at)}
      <mark>{text.slice(at, at + size)}</mark>
      {text.slice(at + size, to) + (to < text.length ? "…" : "")}
    </>
  );
}

export function SiteSearch({ lang }: { lang: Language }) {
  const pt = lang === "pt";
  const dialog = useRef<HTMLDialogElement>(null),
    input = useRef<HTMLInputElement>(null),
    list = useId();
  const [query, setQuery] = useState(""),
    [active, setActive] = useState(0),
    [ready, setReady] = useState<{ lang: Language; engine: Engine }>(),
    [mac, setMac] = useState(false);
  const engine = ready?.lang === lang ? ready.engine : undefined;
  const results = useMemo(
    () => (engine && query.trim() ? engine.search(query).slice(0, 8) : []),
    [engine, query],
  );

  // What the reader typed, longest first, then whatever else matched.
  const typed = useMemo(
    () => tokenize(fold(query)).sort((a, b) => b.length - a.length),
    [query],
  );

  const warm = () => {
    load(lang).then((engine) => setReady({ lang, engine }));
  };
  const open = () => {
    warm();
    if (!dialog.current?.open) dialog.current?.showModal();
    input.current?.select();
  };

  useEffect(() => {
    setMac(/Mac|iPhone|iPad/.test(navigator.platform));
    const onKey = (event: KeyboardEvent) => {
      const typing =
        event.target instanceof HTMLElement &&
        (event.target.isContentEditable ||
          /^(INPUT|TEXTAREA|SELECT)$/.test(event.target.tagName));
      const shortcut =
        (event.key === "k" && (event.metaKey || event.ctrlKey)) ||
        (event.key === "/" && !typing);
      if (!shortcut || event.altKey) return;
      event.preventDefault();
      open();
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  });

  // Safari has no `closedby` yet: close on a press and release outside.
  useEffect(() => {
    const el = dialog.current;
    if (!el || "closedBy" in HTMLDialogElement.prototype) return;
    const outside = (e: PointerEvent) => {
      const r = el.getBoundingClientRect();
      return (
        e.clientX < r.left ||
        e.clientX > r.right ||
        e.clientY < r.top ||
        e.clientY > r.bottom
      );
    };
    let pressed = false;
    const down = (e: PointerEvent) => void (pressed = outside(e));
    const up = (e: PointerEvent) => pressed && outside(e) && el.close();
    el.addEventListener("pointerdown", down);
    el.addEventListener("pointerup", up);
    return () => {
      el.removeEventListener("pointerdown", down);
      el.removeEventListener("pointerup", up);
    };
  }, []);

  useEffect(() => {
    document
      .getElementById(list + "-" + active)
      ?.scrollIntoView({ block: "nearest" });
  }, [active, list]);

  const label = pt ? "Buscar no site" : "Search the site";
  return (
    <>
      <button
        type="button"
        className="nav-control search-trigger"
        aria-label={label}
        onClick={open}
        onPointerEnter={warm}
        onFocus={warm}
      >
        <Icon name="search" size={16} />
        <span>{pt ? "Buscar" : "Search"}</span>
        <kbd aria-hidden="true">{mac ? "⌘K" : "Ctrl K"}</kbd>
      </button>
      <dialog
        ref={dialog}
        className="search-dialog"
        aria-label={label}
        {...({ closedby: "any" } as object)}
        onClose={() => {
          setQuery("");
          setActive(0);
        }}
      >
        <label className="search-field">
          <Icon name="search" size={18} />
          <input
            ref={input}
            type="search"
            role="combobox"
            aria-label={label}
            aria-autocomplete="list"
            aria-expanded={results.length > 0}
            aria-controls={list}
            aria-activedescendant={
              results.length ? list + "-" + active : undefined
            }
            autoFocus
            autoComplete="off"
            spellCheck={false}
            placeholder={
              pt ? "Buscar por comando, flag ou assunto…" : "Search commands, flags or topics…"
            }
            value={query}
            onChange={(event) => {
              setQuery(event.target.value);
              setActive(0);
            }}
            onKeyDown={(event) => {
              const step =
                event.key === "ArrowDown" ? 1 : event.key === "ArrowUp" ? -1 : 0;
              if (step && results.length) {
                event.preventDefault();
                setActive((active + step + results.length) % results.length);
              }
              if (event.key === "Enter") {
                event.preventDefault();
                document
                  .getElementById(list + "-" + active)
                  ?.querySelector("a")
                  ?.click();
              }
            }}
          />
        </label>
        <ul id={list} role="listbox" aria-label={pt ? "Resultados" : "Results"}>
          {results.map((result, i) => (
            <li
              key={result.u}
              id={list + "-" + i}
              role="option"
              aria-selected={i === active}
              onPointerMove={() => i !== active && setActive(i)}
            >
              <a
                href={result.u}
                tabIndex={-1}
                onClick={() => dialog.current?.close()}
              >
                <small>{result.g}</small>
                <strong>
                  {result.t}
                  {result.h && <span> › {result.h}</span>}
                </strong>
                <span>{excerpt(result.x, [...typed, ...result.terms])}</span>
              </a>
            </li>
          ))}
        </ul>
        <p className="search-status" role="status">
          {!query.trim()
            ? pt
              ? "Digite para buscar na documentação, nas histórias e nas receitas."
              : "Type to search the documentation, the stories and the recipes."
            : !engine
              ? pt
                ? "Carregando o índice…"
                : "Loading the index…"
              : results.length
                ? ""
                : pt
                  ? `Nenhum resultado para “${query.trim()}”.`
                  : `No results for “${query.trim()}”.`}
        </p>
        <p className="search-keys" aria-hidden="true">
          <kbd>↑</kbd> <kbd>↓</kbd> {pt ? "navegar" : "navigate"} <kbd>Enter</kbd>{" "}
          {pt ? "abrir" : "open"} <kbd>Esc</kbd> {pt ? "fechar" : "close"}
        </p>
      </dialog>
    </>
  );
}

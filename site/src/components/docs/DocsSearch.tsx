import { useEffect, useId, useState } from "react";
import { Combobox } from "../../dotto/react/combobox";

export type DocsSearchEntry = {
  title: string;
  navLabel: string;
  description: string;
  section: string;
  href: string;
  text: string;
};

function matches(item: DocsSearchEntry, query: string) {
  const trimmed = query.trim();
  if (trimmed.length < 2) return false;
  const terms = trimmed.toLocaleLowerCase().split(/\s+/).filter(Boolean);
  const haystack =
    `${item.title} ${item.navLabel} ${item.description} ${item.section} ${item.text}`.toLocaleLowerCase();
  return terms.every((term) => haystack.includes(term));
}

export default function DocsSearch() {
  const [items, setItems] = useState<DocsSearchEntry[]>([]);
  const [query, setQuery] = useState("");
  const [error, setError] = useState(false);
  const labelId = useId();

  useEffect(() => {
    let cancelled = false;
    fetch("/docs/search.json")
      .then((response) => {
        if (!response.ok) throw new Error(`docs search failed: ${response.status}`);
        return response.json() as Promise<DocsSearchEntry[]>;
      })
      .then((data) => {
        if (!cancelled) setItems(data);
      })
      .catch(() => {
        if (!cancelled) setError(true);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  return (
    <div data-slot="combobox" data-docs-search>
      <Combobox.Root
        items={items}
        filter={matches}
        itemToStringLabel={(item) => item.title}
        autoHighlight
        openOnInputClick={false}
        onInputValueChange={(value) => setQuery(value)}
        onValueChange={(item) => {
          if (item) location.assign(item.href);
        }}
      >
        <div data-slot="field">
          <span data-slot="combobox-label" id={labelId}>
            Search docs
          </span>
          <Combobox.Input
            placeholder="sensor, sandbox, recovery…"
            autoComplete="off"
            aria-labelledby={labelId}
          />
        </div>
        <p data-slot="field-description">
          Press <kbd data-slot="kbd">/</kbd> to search
        </p>
        <Combobox.Portal>
          <Combobox.Positioner side="bottom" align="start" sideOffset={6}>
            <Combobox.Popup>
              {error ? (
                <p data-slot="combobox-empty">Search is unavailable.</p>
              ) : (
                <>
                  <Combobox.Empty>
                    {query.trim().length < 2
                      ? "Type at least two characters."
                      : "No matching documentation."}
                  </Combobox.Empty>
                  <Combobox.List>
                    {(item: DocsSearchEntry) => (
                      <Combobox.Item key={item.href} value={item}>
                        <strong>{item.title}</strong>
                        <span>
                          {item.section} · {item.description}
                        </span>
                      </Combobox.Item>
                    )}
                  </Combobox.List>
                </>
              )}
            </Combobox.Popup>
          </Combobox.Positioner>
        </Combobox.Portal>
      </Combobox.Root>
    </div>
  );
}

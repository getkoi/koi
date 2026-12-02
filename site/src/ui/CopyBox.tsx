import { useEffect, useRef, useState } from "react";
import { Button } from "@base-ui/react/button";
import { words, type Language } from "../lib/site";
import { Icon } from "./Icon";
export function CopyBox({
  lang,
  text,
  label,
}: {
  lang: Language;
  text: string;
  label: string;
}) {
  const [state, setState] = useState<"idle" | "ok" | "error">("idle");
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  async function copy() {
    clearTimeout(timer.current);
    try {
      await navigator.clipboard.writeText(text);
      setState("ok");
      timer.current = setTimeout(() => setState("idle"), 2400);
    } catch {
      setState("error");
    }
  }
  return (
    <section className="copy-box">
      <div className="code-bar">
        <span>
          <Icon name="terminal" size={16} />
          {label}
        </span>
        <Button onClick={copy}>
          <Icon name={state === "ok" ? "check" : "copy"} size={15} />
          <span aria-live="polite">
            {state === "ok" ? words[lang].copied : words[lang].copy}
          </span>
        </Button>
      </div>
      <pre tabIndex={0}>
        <code>{text}</code>
      </pre>
      {state === "error" && <p role="status">{words[lang].copyFail}</p>}
    </section>
  );
}

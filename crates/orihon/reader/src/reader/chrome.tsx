import { useEffect, useState, type ReactNode } from "react";

import { isEditableTarget } from "../review/selection";

export function applyLightTheme() {
  window.document.documentElement.dataset.theme = "light";
}

export function applyZen(zen: boolean) {
  window.document.documentElement.toggleAttribute("data-zen", zen);
  sessionStorage.setItem("orihon-zen", zen ? "1" : "0");
}

export function applyCommentMode(on: boolean) {
  window.document.documentElement.toggleAttribute("data-comment", on);
  sessionStorage.setItem("orihon-comment", on ? "1" : "0");
}

export const readStoredZen = (): boolean => sessionStorage.getItem("orihon-zen") === "1";

export const readStoredCommentMode = (): boolean =>
  sessionStorage.getItem("orihon-comment") === "1";

export const isMacPlatform = (): boolean =>
  typeof navigator !== "undefined" && /Mac|iPhone|iPad/u.test(navigator.platform);

const ShortcutKeys = ({ keycap }: { keycap: string }) => (
  <span className="keys" aria-hidden="true">
    <kbd>{isMacPlatform() ? "⌘" : "Ctrl"}</kbd>
    <kbd>{keycap}</kbd>
  </span>
);

export function Statusline({
  copy,
  commentMode,
  onCommentMode,
  zen,
  onZen,
}: {
  copy: string;
  commentMode: boolean;
  onCommentMode: (on: boolean) => void;
  zen: boolean;
  onZen: (on: boolean) => void;
}) {
  const commentShortcut = isMacPlatform() ? "Meta+I" : "Control+I";
  const zenShortcut = isMacPlatform() ? "Meta+Z" : "Control+Z";
  return (
    <footer className="statusline" aria-label="Reader status">
      <p className="status-copy">{copy}</p>
      <div className="status-tools">
        <button
          className="zen-toggle"
          type="button"
          aria-pressed={commentMode}
          aria-keyshortcuts={commentShortcut}
          onClick={() => onCommentMode(!commentMode)}
        >
          Comment
          <ShortcutKeys keycap="I" />
        </button>
        <button
          className="zen-toggle"
          type="button"
          aria-pressed={zen}
          aria-keyshortcuts={zenShortcut}
          onClick={() => onZen(!zen)}
        >
          Zen
          <ShortcutKeys keycap="Z" />
        </button>
      </div>
    </footer>
  );
}

export function ReaderChrome({
  identity,
  extra,
}: {
  identity?: ReactNode;
  extra?: ReactNode;
}) {
  return (
    <header className="chrome">
      <a className="mark" href="#artifact-content" aria-label="Orihon artifact reader">
        <svg viewBox="0 0 18 18" aria-hidden="true">
          <path fill="currentColor" d="M2 3h14v2H2V3zm0 5h14v2H2V8zm0 5h9v2H2v-2z" />
        </svg>
        orihon
      </a>
      <div className="identity">{identity}</div>
      <div className="chrome-tools">{extra}</div>
    </header>
  );
}

export function useLightTheme() {
  useEffect(() => {
    applyLightTheme();
  }, []);
}

export function useZen() {
  const [zen, setZen] = useState<boolean>(readStoredZen);
  useEffect(() => {
    applyZen(zen);
  }, [zen]);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!(event.metaKey || event.ctrlKey) || event.shiftKey || event.altKey) return;
      if (event.key !== "z" && event.key !== "Z") return;
      if (isEditableTarget(event.target)) return;
      event.preventDefault();
      setZen((current) => !current);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  return [zen, setZen] as const;
}

export function useCommentMode() {
  const [commentMode, setCommentMode] = useState<boolean>(readStoredCommentMode);
  useEffect(() => {
    applyCommentMode(commentMode);
  }, [commentMode]);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!(event.metaKey || event.ctrlKey) || event.shiftKey || event.altKey) return;
      if (event.key !== "i" && event.key !== "I") return;
      if (isEditableTarget(event.target)) return;
      event.preventDefault();
      setCommentMode((current) => !current);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  return [commentMode, setCommentMode] as const;
}

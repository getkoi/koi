import { useEffect, useRef } from "react";
import type { Language } from "../lib/i18n";
import { clipHtml, type ClipName } from "../lib/clips";
import { playClips } from "./clip-player";

// A usage recording for .tsx pages. Markdown pages write <Clip name="…" /> instead; both render
// the same markup from lib/clips.ts.
export function Clip({ name, lang }: { name: ClipName; lang: Language }) {
  const host = useRef<HTMLDivElement>(null);
  useEffect(() => playClips(host.current!), [name, lang]);
  return (
    <div
      className="clip-host"
      ref={host}
      dangerouslySetInnerHTML={{ __html: clipHtml(name, lang) }}
    />
  );
}

// Enhances the clips inside Markdown rendered with dangerouslySetInnerHTML.
export function useClips(
  root: React.RefObject<HTMLElement | null>,
  html: string,
) {
  useEffect(() => playClips(root.current!), [root, html]);
}

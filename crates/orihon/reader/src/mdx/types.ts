export type SourcePosition = {
  start: { line: number; column: number; offset: number };
  end: { line: number; column: number; offset: number };
};

export type Diagnostic = {
  path: string;
  line: number;
  column: number;
  rule: string;
  message: string;
};

export type RenderNode =
  | { type: "root"; children: RenderNode[] }
  | {
      type: "component";
      name: string;
      props: Record<string, string | number | boolean>;
      children: RenderNode[];
      position?: SourcePosition;
    }
  | {
      type:
        | "paragraph"
        | "blockquote"
        | "emphasis"
        | "strong"
        | "delete"
        | "listItem"
        | "table";
      children: RenderNode[];
    }
  | { type: "tableRow"; children: RenderNode[] }
  | { type: "tableCell"; header?: boolean; children: RenderNode[] }
  | { type: "heading"; depth: number; children: RenderNode[] }
  | { type: "list"; ordered: boolean; start?: number; children: RenderNode[] }
  | { type: "text"; value: string }
  | { type: "code"; value: string; language?: string }
  | { type: "inlineCode"; value: string }
  | { type: "link"; url: string; title?: string; children: RenderNode[] }
  | { type: "image"; url: string; alt: string; title?: string }
  | { type: "break" | "thematicBreak" };

export type ParseResult = {
  root?: RenderNode;
  diagnostics: Diagnostic[];
};

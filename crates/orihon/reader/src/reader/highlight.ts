const KEYWORDS = new Set([
  "fn",
  "let",
  "mut",
  "const",
  "var",
  "function",
  "return",
  "if",
  "else",
  "for",
  "while",
  "match",
  "impl",
  "struct",
  "enum",
  "pub",
  "use",
  "mod",
  "async",
  "await",
  "import",
  "from",
  "export",
  "class",
  "type",
  "interface",
  "pub",
  "self",
  "true",
  "false",
  "null",
  "None",
  "Some",
  "Ok",
  "Err",
  "def",
  "class",
  "yield",
  "new",
  "this",
  "try",
  "catch",
  "throw",
]);

export type TokenKind = "plain" | "kw" | "str" | "cm" | "num" | "fn";

export type HighlightToken = { kind: TokenKind; value: string };

export const highlightSource = (source: string, language: string): HighlightToken[] => {
  if (!language || language === "text" || language === "plain") {
    return [{ kind: "plain", value: source }];
  }

  const tokens: HighlightToken[] = [];
  const pattern =
    /(\/\/[^\n]*|#[^\n]*|\/\*[\s\S]*?\*\/)|("(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|`(?:\\.|[^`\\])*`)|(\b\d+(?:\.\d+)?\b)|(\b[A-Za-z_][\w]*\b)|(\s+)|(.)/gu;

  for (const match of source.matchAll(pattern)) {
    const [value, comment, string, number, word, space, other] = match;
    if (comment) tokens.push({ kind: "cm", value });
    else if (string) tokens.push({ kind: "str", value });
    else if (number) tokens.push({ kind: "num", value });
    else if (word) {
      const next = source.slice((match.index ?? 0) + value.length).trimStart();
      if (KEYWORDS.has(word)) tokens.push({ kind: "kw", value });
      else if (next.startsWith("(")) tokens.push({ kind: "fn", value });
      else tokens.push({ kind: "plain", value });
    } else if (space) tokens.push({ kind: "plain", value });
    else tokens.push({ kind: "plain", value: other ?? value });
  }

  return tokens.length > 0 ? tokens : [{ kind: "plain", value: source }];
};

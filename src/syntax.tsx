import type { ReactNode } from "react";

const KEYWORDS = new Set([
  "fn",
  "pub",
  "let",
  "mut",
  "struct",
  "enum",
  "impl",
  "use",
  "mod",
  "match",
  "if",
  "else",
  "for",
  "while",
  "return",
  "const",
  "function",
  "export",
  "import",
  "from",
  "interface",
  "type",
  "async",
  "await",
  "class",
  "public",
  "private",
  "void",
  "static",
  "final",
  "new",
  "true",
  "false",
  "null",
  "None",
  "Some",
  "Ok",
  "Err",
]);

const TOKEN_RE =
  /(\/\/.*$|#.*$|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|\b\d+(?:\.\d+)?\b|\b[A-Za-z_][A-Za-z0-9_]*\b)/g;

export function renderHighlightedLine(line: string, language: string | null): ReactNode {
  if (!line) return " ";
  if (!language || language === "plaintext" || language === "directory") {
    return line;
  }

  const parts: ReactNode[] = [];
  let lastIndex = 0;
  let key = 0;

  for (const match of line.matchAll(TOKEN_RE)) {
    const idx = match.index ?? 0;
    const token = match[0];

    if (idx > lastIndex) {
      parts.push(line.slice(lastIndex, idx));
    }

    let color: string | undefined;
    if (token.startsWith("//") || (language === "python" || language === "toml" || language === "yaml" || language === "shell") && token.startsWith("#")) {
      color = "var(--syn-comment)";
    } else if (token.startsWith('"') || token.startsWith("'")) {
      color = "var(--syn-string)";
    } else if (/^\d/.test(token)) {
      color = "var(--syn-number)";
    } else if (KEYWORDS.has(token)) {
      color = "var(--syn-keyword)";
    } else if (/^[A-Z][A-Za-z0-9_]*$/.test(token)) {
      color = "var(--syn-type)";
    }

    if (color) {
      parts.push(
        <span key={key++} style={{ color }}>
          {token}
        </span>
      );
    } else {
      parts.push(token);
    }

    lastIndex = idx + token.length;
  }

  if (lastIndex < line.length) {
    parts.push(line.slice(lastIndex));
  }

  return parts.length > 0 ? parts : line;
}

export function extractHighlightTerms(rawQuery: string): string[] {
  return rawQuery
    .split(/[\s|]+/)
    .map((t) =>
      t
        .replace(/^(fts:ai:|fts:doc:|fts:docs:|fts:|content:)/i, "")
        .replace(/^"|"$/g, "")
        .trim()
    )
    .filter(
      (t) =>
        t.length > 0 &&
        !t.startsWith("!") &&
        !t.includes("*") &&
        !t.includes("?") &&
        !/^(f:|file:|p:|ai:|d:|folder:|ext:|noext:|kind:|size:|dm:|in:|regex:)/i.test(
          t
        ) &&
        !/^[a-z]:[\\/]/i.test(t)
    )
    .map((t) => t.toLowerCase());
}

export function compileHighlightRegex(terms: string[]): RegExp | null {
  if (terms.length === 0) return null;
  const escaped = Array.from(new Set(terms))
    .filter((t) => t.length >= 1)
    .sort((a, b) => b.length - a.length)
    .map((t) => t.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));
  if (escaped.length === 0) return null;
  return new RegExp(`(${escaped.join("|")})`, "gi");
}

export function renderQueryHighlight(
  text: string,
  termsOrRegex: string[] | RegExp | null
): ReactNode {
  if (!text || !termsOrRegex) return text;
  const re = Array.isArray(termsOrRegex)
    ? compileHighlightRegex(termsOrRegex)
    : termsOrRegex;
  if (!re) return text;

  re.lastIndex = 0;
  const parts: ReactNode[] = [];
  let lastIndex = 0;
  let key = 0;
  let hits = 0;

  for (const match of text.matchAll(re)) {
    const idx = match.index ?? 0;
    const tok = match[0];
    if (!tok) continue;
    if (idx > lastIndex) {
      parts.push(text.slice(lastIndex, idx));
    }
    parts.push(
      <mark
        key={key++}
        className="rounded px-0.5 font-medium"
        style={{
          backgroundColor: "var(--mark-bg)",
          color: "var(--mark-fg)",
        }}
      >
        {tok}
      </mark>
    );
    lastIndex = idx + tok.length;
    hits += 1;
    if (hits >= 24) break;
  }

  if (hits === 0) return text;
  if (lastIndex < text.length) {
    parts.push(text.slice(lastIndex));
  }
  return parts;
}

export function renderMatchedText(
  text: string,
  rawQueryOrTerms: string | string[]
): ReactNode {
  const cleaned = Array.isArray(rawQueryOrTerms)
    ? rawQueryOrTerms
    : extractHighlightTerms(rawQueryOrTerms);
  if (cleaned.length === 0) return text;

  const lower = text.toLowerCase();
  for (const token of cleaned) {
    const idx = lower.indexOf(token);
    if (idx !== -1) {
      return (
        <>
          {text.slice(0, idx)}
          <span style={{ color: "var(--accent)" }} className="font-semibold">
            {text.slice(idx, idx + token.length)}
          </span>
          {text.slice(idx + token.length)}
        </>
      );
    }
  }

  return text;
}

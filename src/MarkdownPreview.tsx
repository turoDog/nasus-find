import { memo, useMemo, useState, type ReactNode } from "react";
import { Check, Copy } from "lucide-react";
import type { Messages } from "./i18n";
import { renderHighlightedLine } from "./syntax";

type MdBlock =
  | { kind: "heading"; level: number; text: string }
  | { kind: "code"; language: string | null; value: string }
  | { kind: "quote"; lines: string[] }
  | { kind: "ul"; items: string[] }
  | { kind: "ol"; items: string[] }
  | { kind: "hr" }
  | { kind: "paragraph"; text: string };

function parseMarkdownBlocks(raw: string): MdBlock[] {
  const lines = raw.split(/\r?\n/);
  const blocks: MdBlock[] = [];
  let i = 0;

  while (i < lines.length) {
    const line = lines[i];
    const trimmed = line.trim();

    if (!trimmed) {
      i += 1;
      continue;
    }

    // Fenced code block
    if (trimmed.startsWith("```")) {
      const lang = trimmed.slice(3).trim().toLowerCase() || null;
      i += 1;
      const codeLines: string[] = [];
      while (i < lines.length && !lines[i].trimStart().startsWith("```")) {
        codeLines.push(lines[i]);
        i += 1;
      }
      if (i < lines.length) i += 1;
      blocks.push({ kind: "code", language: lang, value: codeLines.join("\n") });
      continue;
    }

    // Horizontal rule
    if (/^([-*_])\1{2,}$/.test(trimmed)) {
      blocks.push({ kind: "hr" });
      i += 1;
      continue;
    }

    // Heading (# .. ####)
    const headingMatch = /^(#{1,4})\s+(.+)$/.exec(trimmed);
    if (headingMatch) {
      blocks.push({
        kind: "heading",
        level: headingMatch[1].length,
        text: headingMatch[2].trim(),
      });
      i += 1;
      continue;
    }

    // Blockquote
    if (trimmed.startsWith(">")) {
      const qLines: string[] = [];
      while (i < lines.length && lines[i].trimStart().startsWith(">")) {
        qLines.push(lines[i].trimStart().replace(/^>\s?/, ""));
        i += 1;
      }
      blocks.push({ kind: "quote", lines: qLines });
      continue;
    }

    // Unordered list
    if (/^[-*+]\s+/.test(trimmed)) {
      const items: string[] = [];
      while (i < lines.length && /^[-*+]\s+/.test(lines[i].trim())) {
        items.push(lines[i].trim().replace(/^[-*+]\s+/, ""));
        i += 1;
      }
      blocks.push({ kind: "ul", items });
      continue;
    }

    // Ordered list
    if (/^\d+\.\s+/.test(trimmed)) {
      const items: string[] = [];
      while (i < lines.length && /^\d+\.\s+/.test(lines[i].trim())) {
        items.push(lines[i].trim().replace(/^\d+\.\s+/, ""));
        i += 1;
      }
      blocks.push({ kind: "ol", items });
      continue;
    }

    // Paragraph (join contiguous plain lines)
    const pLines: string[] = [];
    while (i < lines.length) {
      const cur = lines[i].trim();
      if (
        !cur ||
        cur.startsWith("```") ||
        /^#{1,4}\s+/.test(cur) ||
        cur.startsWith(">") ||
        /^[-*+]\s+/.test(cur) ||
        /^\d+\.\s+/.test(cur) ||
        /^([-*_])\1{2,}$/.test(cur)
      ) {
        break;
      }
      pLines.push(lines[i]);
      i += 1;
    }
    if (pLines.length > 0) {
      blocks.push({ kind: "paragraph", text: pLines.join("\n") });
    }
  }

  return blocks;
}

const INLINE_REGEX =
  /(`[^`]+`|\*\*[^*]+\*\*|\*[^*\s][^*]*\*|\[[^\]]+\]\([^)]+\))/g;

function renderInline(text: string): ReactNode[] {
  const parts: ReactNode[] = [];
  let lastIndex = 0;
  let match: RegExpExecArray | null;
  let key = 0;

  INLINE_REGEX.lastIndex = 0;
  while ((match = INLINE_REGEX.exec(text)) !== null) {
    if (match.index > lastIndex) {
      parts.push(text.slice(lastIndex, match.index));
    }
    const tok = match[0];
    if (tok.startsWith("`") && tok.endsWith("`")) {
      parts.push(
        <code
          key={key++}
          className="font-code rounded px-1.5 py-0.5 text-[12.5px]"
          style={{
            backgroundColor: "var(--bg-subtle)",
            color: "var(--accent)",
          }}
        >
          {tok.slice(1, -1)}
        </code>
      );
    } else if (tok.startsWith("**") && tok.endsWith("**")) {
      parts.push(
        <strong
          key={key++}
          className="font-semibold"
          style={{ color: "var(--text-primary)" }}
        >
          {tok.slice(2, -2)}
        </strong>
      );
    } else if (tok.startsWith("*") && tok.endsWith("*")) {
      parts.push(
        <em key={key++} className="italic">
          {tok.slice(1, -1)}
        </em>
      );
    } else if (tok.startsWith("[")) {
      const linkMatch = /^\[([^\]]+)\]\(([^)]+)\)$/.exec(tok);
      if (linkMatch) {
        parts.push(
          <span
            key={key++}
            className="underline decoration-dotted underline-offset-2"
            style={{ color: "var(--accent)" }}
            title={linkMatch[2]}
          >
            {linkMatch[1]}
          </span>
        );
      } else {
        parts.push(tok);
      }
    } else {
      parts.push(tok);
    }
    lastIndex = match.index + tok.length;
  }

  if (lastIndex < text.length) {
    parts.push(text.slice(lastIndex));
  }
  return parts;
}

export const MarkdownPreview = memo(function MarkdownPreview({
  content,
  truncated,
  msg,
  onCopyText,
}: {
  content: string;
  truncated: boolean;
  msg: Messages;
  onCopyText: (text: string, label: string) => void;
}) {
  const [copiedIdx, setCopiedIdx] = useState<number | null>(null);
  const blocks = useMemo(() => parseMarkdownBlocks(content), [content]);

  const handleCopyCode = (idx: number, code: string) => {
    onCopyText(code, msg.toastCopiedCode);
    setCopiedIdx(idx);
    window.setTimeout(() => {
      setCopiedIdx((prev) => (prev === idx ? null : prev));
    }, 1400);
  };

  return (
    <div className="space-y-3 text-[14px] leading-6">
      {blocks.map((blk, idx) => {
        switch (blk.kind) {
          case "heading": {
            const sizeClass =
              blk.level === 1
                ? "text-[18px] pb-1.5"
                : blk.level === 2
                  ? "text-[16px] pt-1"
                  : blk.level === 3
                    ? "text-[15px] pt-0.5"
                    : "text-[14px]";
            return (
              <div
                key={idx}
                className={`font-semibold tracking-[-0.01em] ${sizeClass}`}
                style={{
                  color: "var(--text-primary)",
                  borderBottom:
                    blk.level === 1
                      ? "1px solid var(--border-hairline)"
                      : undefined,
                }}
              >
                {renderInline(blk.text)}
              </div>
            );
          }
          case "hr":
            return (
              <hr
                key={idx}
                style={{ borderColor: "var(--border-hairline)" }}
              />
            );
          case "quote":
            return (
              <blockquote
                key={idx}
                className="pl-3 py-0.5 space-y-1 text-[13.5px]"
                style={{
                  borderLeft: "2.5px solid var(--accent-line)",
                  color: "var(--text-secondary)",
                }}
              >
                {blk.lines.map((l, li) => (
                  <p key={li}>{renderInline(l)}</p>
                ))}
              </blockquote>
            );
          case "ul":
            return (
              <ul
                key={idx}
                className="list-disc pl-5 space-y-1"
                style={{ color: "var(--text-primary)" }}
              >
                {blk.items.map((item, ii) => (
                  <li key={ii}>{renderInline(item)}</li>
                ))}
              </ul>
            );
          case "ol":
            return (
              <ol
                key={idx}
                className="list-decimal pl-5 space-y-1"
                style={{ color: "var(--text-primary)" }}
              >
                {blk.items.map((item, ii) => (
                  <li key={ii}>{renderInline(item)}</li>
                ))}
              </ol>
            );
          case "code": {
            const lines = blk.value.split(/\r?\n/);
            return (
              <div
                key={idx}
                className="rounded-md overflow-hidden"
                style={{
                  backgroundColor: "var(--bg-subtle)",
                  border: "1px solid var(--border-hairline)",
                }}
              >
                <div
                  className="px-3 py-1 flex items-center justify-between text-[12.5px]"
                  style={{
                    borderBottom: "1px solid var(--border-hairline)",
                    color: "var(--text-muted)",
                  }}
                >
                  <span className="font-code">{blk.language ?? "code"}</span>
                  <button
                    type="button"
                    onClick={() => handleCopyCode(idx, blk.value)}
                    className="ui-transition inline-flex items-center gap-1 hover:opacity-80"
                    style={{
                      color:
                        copiedIdx === idx
                          ? "var(--accent)"
                          : "var(--text-secondary)",
                    }}
                  >
                    {copiedIdx === idx ? (
                      <Check className="h-3.5 w-3.5" />
                    ) : (
                      <Copy className="h-3.5 w-3.5" />
                    )}
                    {copiedIdx === idx ? msg.actionCopied : msg.actionCopyCode}
                  </button>
                </div>
                <div className="overflow-x-auto px-3 py-2 font-code text-[13px] leading-6">
                  {lines.map((line, lIdx) => (
                    <pre
                      key={lIdx}
                      className="whitespace-pre"
                      style={{ color: "var(--text-primary)" }}
                    >
                      {renderHighlightedLine(line, blk.language)}
                    </pre>
                  ))}
                </div>
              </div>
            );
          }
          case "paragraph":
            return (
              <p
                key={idx}
                className="whitespace-pre-wrap break-words"
                style={{ color: "var(--text-primary)" }}
              >
                {renderInline(blk.text)}
              </p>
            );
        }
      })}

      {truncated && (
        <p
          className="pt-2 text-[13px]"
          style={{
            color: "var(--text-muted)",
            borderTop: "1px solid var(--border-hairline)",
          }}
        >
          {msg.previewMdTruncated}
        </p>
      )}
    </div>
  );
});

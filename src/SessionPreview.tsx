import { useMemo, useState } from "react";
import { Check, Copy } from "lucide-react";
import {
  extractHighlightTerms,
  renderHighlightedLine,
  renderQueryHighlight,
} from "./syntax";
import type { AiMessage } from "./types";

interface ContentBlock {
  type: "text" | "code";
  language: string | null;
  value: string;
}

function splitMarkdownBlocks(content: string): ContentBlock[] {
  const lines = content.split(/\r?\n/);
  const blocks: ContentBlock[] = [];
  let textBuf: string[] = [];
  let codeBuf: string[] = [];
  let inCode = false;
  let codeLang: string | null = null;

  const flushText = () => {
    const joined = textBuf.join("\n").trim();
    if (joined) {
      blocks.push({ type: "text", language: null, value: joined });
    }
    textBuf = [];
  };

  const flushCode = () => {
    const joined = codeBuf.join("\n");
    if (joined.trim()) {
      blocks.push({ type: "code", language: codeLang || "plaintext", value: joined });
    }
    codeBuf = [];
    codeLang = null;
  };

  for (const line of lines) {
    const trimmed = line.trimStart();
    if (trimmed.startsWith("```")) {
      if (!inCode) {
        flushText();
        inCode = true;
        const lang = trimmed.slice(3).trim().toLowerCase();
        codeLang = lang || null;
      } else {
        flushCode();
        inCode = false;
      }
    } else if (inCode) {
      codeBuf.push(line);
    } else {
      textBuf.push(line);
    }
  }

  if (inCode) {
    flushCode();
  } else {
    flushText();
  }

  return blocks;
}

function formatShortTimestamp(ts: string | null): string {
  if (!ts) return "";
  const d = new Date(ts);
  if (Number.isNaN(d.getTime())) return "";
  return `${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")} ${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

export function SessionPreview({
  messages,
  toolSource,
  truncated,
  highlightQuery,
  onCopyText,
}: {
  messages: AiMessage[];
  toolSource: string | null;
  truncated: boolean;
  highlightQuery?: string;
  onCopyText: (text: string, label: string) => void;
}) {
  const [copiedKey, setCopiedKey] = useState<string | null>(null);
  const highlightTerms = useMemo(
    () => (highlightQuery ? extractHighlightTerms(highlightQuery) : []),
    [highlightQuery]
  );

  const handleCopy = (key: string, text: string, label: string) => {
    onCopyText(text, label);
    setCopiedKey(key);
    window.setTimeout(() => {
      setCopiedKey((prev) => (prev === key ? null : prev));
    }, 1400);
  };

  return (
    <div className="space-y-4">
      {messages.map((msg, idx) => {
        const isUser = msg.role === "user";
        const blocks = splitMarkdownBlocks(msg.content);
        const msgKey = `msg-${idx}`;
        const tsText = formatShortTimestamp(msg.timestamp);

        return (
          <article
            key={msgKey}
            className="rounded-lg px-3.5 py-3"
            style={{
              backgroundColor: isUser ? "var(--bg-shell)" : "transparent",
              borderLeft: isUser
                ? "2.5px solid var(--accent)"
                : "2.5px solid var(--border-hairline)",
            }}
          >
            <div className="flex items-center justify-between gap-2 text-[13px] mb-1.5">
              <div className="flex items-center gap-2">
                <span
                  className="font-semibold"
                  style={{
                    color: isUser ? "var(--accent)" : "var(--text-primary)",
                  }}
                >
                  {isUser ? "你" : toolSource ?? "AI 助手"}
                </span>
                {tsText && (
                  <span style={{ color: "var(--text-muted)" }}>{tsText}</span>
                )}
              </div>
              <button
                type="button"
                onClick={() => handleCopy(msgKey, msg.content, "已复制该条对话")}
                className="ui-transition inline-flex items-center gap-1 hover:opacity-80"
                style={{
                  color:
                    copiedKey === msgKey
                      ? "var(--accent)"
                      : "var(--text-muted)",
                }}
              >
                {copiedKey === msgKey ? (
                  <Check className="h-3.5 w-3.5" />
                ) : (
                  <Copy className="h-3.5 w-3.5" />
                )}
                {copiedKey === msgKey ? "已复制" : "复制"}
              </button>
            </div>

            <div className="space-y-2.5 text-[14px] leading-6">
              {blocks.map((blk, bIdx) => {
                if (blk.type === "text") {
                  return (
                    <p
                      key={bIdx}
                      className="whitespace-pre-wrap break-words"
                      style={{ color: "var(--text-primary)" }}
                    >
                      {highlightTerms.length > 0
                        ? renderQueryHighlight(blk.value, highlightTerms)
                        : blk.value}
                    </p>
                  );
                }

                const codeKey = `${msgKey}-code-${bIdx}`;
                const codeLines = blk.value.split(/\r?\n/);
                return (
                  <div
                    key={bIdx}
                    className="rounded-md overflow-hidden"
                    style={{
                      backgroundColor: "var(--bg-subtle)",
                      border: "1px solid var(--border-hairline)",
                    }}
                  >
                    <div
                      className="px-3 py-1 flex items-center justify-between text-[13px]"
                      style={{
                        borderBottom: "1px solid var(--border-hairline)",
                        color: "var(--text-muted)",
                      }}
                    >
                      <span>{blk.language ?? "code"}</span>
                      <button
                        type="button"
                        onClick={() =>
                          handleCopy(codeKey, blk.value, "已复制代码块")
                        }
                        className="ui-transition inline-flex items-center gap-1 hover:opacity-80"
                        style={{
                          color:
                            copiedKey === codeKey
                              ? "var(--accent)"
                              : "var(--text-secondary)",
                        }}
                      >
                        {copiedKey === codeKey ? (
                          <Check className="h-3.5 w-3.5" />
                        ) : (
                          <Copy className="h-3.5 w-3.5" />
                        )}
                        {copiedKey === codeKey ? "已复制" : "复制代码"}
                      </button>
                    </div>
                    <div className="overflow-x-auto px-3 py-2 font-code text-[13px] leading-6">
                      {codeLines.map((line, lIdx) => (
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
              })}
            </div>
          </article>
        );
      })}

      {truncated && (
        <p
          className="pt-2 text-[13px]"
          style={{
            color: "var(--text-muted)",
            borderTop: "1px solid var(--border-hairline)",
          }}
        >
          会话较长，当前展示最近 60 条对话记录
        </p>
      )}
    </div>
  );
}

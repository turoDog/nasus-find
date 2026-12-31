import { memo, useMemo, useState } from "react";
import { Check, Copy } from "lucide-react";
import type { Messages } from "./i18n";
import {
  compileHighlightRegex,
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

export const SessionPreview = memo(function SessionPreview({
  messages,
  toolSource,
  truncated,
  highlightQuery,
  msg,
  onCopyText,
}: {
  messages: AiMessage[];
  toolSource: string | null;
  truncated: boolean;
  highlightQuery?: string;
  msg: Messages;
  onCopyText: (text: string, label: string) => void;
}) {
  const [copiedKey, setCopiedKey] = useState<string | null>(null);
  const highlightRegex = useMemo(
    () =>
      highlightQuery
        ? compileHighlightRegex(extractHighlightTerms(highlightQuery))
        : null,
    [highlightQuery]
  );
  const parsedMessages = useMemo(
    () =>
      messages.map((item) => ({
        item,
        blocks: splitMarkdownBlocks(item.content),
        tsText: formatShortTimestamp(item.timestamp),
      })),
    [messages]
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
      {parsedMessages.map(({ item, blocks, tsText }, idx) => {
        const isUser = item.role === "user";
        const msgKey = `msg-${idx}`;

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
                  {isUser ? msg.roleUser : toolSource ?? msg.roleAssistantFallback}
                </span>
                {tsText && (
                  <span style={{ color: "var(--text-muted)" }}>{tsText}</span>
                )}
              </div>
              <button
                type="button"
                onClick={() => handleCopy(msgKey, item.content, msg.toastCopiedMsg)}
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
                {copiedKey === msgKey ? msg.actionCopied : msg.actionCopy}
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
                      {highlightRegex
                        ? renderQueryHighlight(blk.value, highlightRegex)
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
                          handleCopy(codeKey, blk.value, msg.toastCopiedCode)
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
                        {copiedKey === codeKey ? msg.actionCopied : msg.actionCopyCode}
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
          {msg.previewSessionTruncated}
        </p>
      )}
    </div>
  );
});

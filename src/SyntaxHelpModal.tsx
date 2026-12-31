import { X } from "lucide-react";
import type { Messages } from "./i18n";

export function SyntaxHelpModal({
  msg,
  onTryExample,
  onClose,
}: {
  msg: Messages;
  onTryExample: (example: string) => void;
  onClose: () => void;
}) {
  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label={msg.helpTitle}
      className="fixed inset-0 z-50 flex items-center justify-center p-5"
      style={{ backgroundColor: "rgba(10, 14, 24, 0.45)" }}
      onClick={onClose}
    >
      <div
        className="w-full max-w-[840px] max-h-[520px] flex flex-col rounded-xl overflow-hidden shadow-xl"
        style={{
          backgroundColor: "var(--bg-surface)",
          border: "1px solid var(--border-strong)",
        }}
        onClick={(e) => e.stopPropagation()}
      >
        <div
          className="shrink-0 flex items-center justify-between px-5 py-3.5"
          style={{ borderBottom: "1px solid var(--border-hairline)" }}
        >
          <div>
            <h2
              className="text-[15px] font-semibold"
              style={{ color: "var(--text-primary)" }}
            >
              {msg.helpTitle}
            </h2>
            <p
              className="mt-0.5 text-[12.5px]"
              style={{ color: "var(--text-muted)" }}
            >
              {msg.helpSubtitle}
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label={msg.helpCloseAria}
            className="ui-transition rounded-md p-1.5 hover:bg-[var(--bg-hover)]"
            style={{ color: "var(--text-muted)" }}
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div
          className="flex-1 min-h-0 grid grid-cols-2 divide-x overflow-y-auto"
          style={{ borderColor: "var(--border-hairline)" }}
        >
          <div className="p-4 space-y-1">
            <h3
              className="px-2 pb-1.5 text-[12.5px] font-semibold"
              style={{ color: "var(--text-secondary)" }}
            >
              {msg.helpSyntaxHeading}
            </h3>
            {msg.helpSyntaxItems.map((item) => {
              const clickable = !item.example.includes(" / ");
              return (
                <button
                  key={item.example}
                  type="button"
                  onClick={() =>
                    onTryExample(clickable ? item.example : "file: ")
                  }
                  className="ui-transition w-full text-left rounded-md px-2 py-1.5 hover:bg-[var(--bg-hover)]"
                >
                  <div
                    className="font-code text-[12.5px] font-medium"
                    style={{ color: "var(--accent)" }}
                  >
                    {item.example}
                  </div>
                  <div
                    className="text-[12.5px]"
                    style={{ color: "var(--text-muted)" }}
                  >
                    {item.desc}
                  </div>
                </button>
              );
            })}
          </div>

          <div
            className="p-4 space-y-1"
            style={{ borderLeft: "1px solid var(--border-hairline)" }}
          >
            <h3
              className="px-2 pb-1.5 text-[12.5px] font-semibold"
              style={{ color: "var(--text-secondary)" }}
            >
              {msg.helpShortcutsHeading}
            </h3>
            {msg.helpShortcutItems.map((sc) => (
              <div
                key={sc.keys}
                className="flex items-baseline justify-between gap-3 rounded-md px-2 py-1.5 text-[12.5px]"
              >
                <span
                  className="shrink-0 font-code font-medium"
                  style={{ color: "var(--text-primary)" }}
                >
                  {sc.keys}
                </span>
                <span
                  className="text-right"
                  style={{ color: "var(--text-muted)" }}
                >
                  {sc.desc}
                </span>
              </div>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}

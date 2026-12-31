import { memo } from "react";
import { ChevronRight, FileCode2, Folder } from "lucide-react";
import type { Messages } from "./i18n";
import type { DirPreviewEntry } from "./types";

function formatShortSize(bytes: number): string {
  if (bytes === 0) return "";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export const DirectoryPreview = memo(function DirectoryPreview({
  entries,
  truncated,
  msg,
  onDrillDown,
  onOpenEntry,
}: {
  entries: DirPreviewEntry[];
  truncated: boolean;
  msg: Messages;
  onDrillDown: (entry: DirPreviewEntry) => void;
  onOpenEntry: (entry: DirPreviewEntry) => void;
}) {
  if (entries.length === 0) {
    return (
      <div className="h-full flex flex-col items-center justify-center text-center bg-precision-grid rounded-lg px-6">
        <p
          className="text-[14px] font-medium"
          style={{ color: "var(--text-primary)" }}
        >
          {msg.previewDirEmpty}
        </p>
      </div>
    );
  }

  return (
    <div className="space-y-2">
      <div
        className="flex items-center justify-between text-[12.5px] pb-1.5"
        style={{
          color: "var(--text-muted)",
          borderBottom: "1px solid var(--border-hairline)",
        }}
      >
        <span>
          {truncated ? msg.previewDirTruncated : msg.resultsCount(entries.length)}
        </span>
        <span>{msg.previewDirTip}</span>
      </div>

      <div className="space-y-0.5">
        {entries.map((entry) => (
          <button
            key={entry.path}
            type="button"
            onClick={() => onDrillDown(entry)}
            onDoubleClick={() => onOpenEntry(entry)}
            className="ui-transition group w-full flex items-center justify-between gap-3 rounded-md px-2.5 py-1.5 text-left text-[13px] hover:bg-[var(--bg-hover)]"
          >
            <div className="flex items-center gap-2.5 min-w-0">
              {entry.isDir ? (
                <Folder
                  className="h-4 w-4 shrink-0"
                  style={{ color: "#d97706" }}
                />
              ) : (
                <FileCode2
                  className="h-4 w-4 shrink-0"
                  style={{ color: "var(--text-muted)" }}
                />
              )}
              <span
                className="truncate font-code"
                style={{
                  color: "var(--text-primary)",
                  fontWeight: entry.isDir ? 500 : 400,
                }}
              >
                {entry.name}
                {entry.isDir ? "/" : ""}
              </span>
            </div>

            <div className="shrink-0 flex items-center gap-2">
              {!entry.isDir && entry.sizeBytes > 0 && (
                <span
                  className="font-code text-[12px]"
                  style={{ color: "var(--text-muted)" }}
                >
                  {formatShortSize(entry.sizeBytes)}
                </span>
              )}
              {entry.isDir && (
                <ChevronRight
                  className="h-3.5 w-3.5 opacity-45 group-hover:opacity-100"
                  style={{ color: "var(--accent)" }}
                />
              )}
            </div>
          </button>
        ))}
      </div>
    </div>
  );
});

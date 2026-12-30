import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ClipboardEvent,
} from "react";
import {
  Check,
  Code2,
  Copy,
  ExternalLink,
  FileCode2,
  Folder,
  FolderOpen,
  GitBranch,
  HelpCircle,
  Moon,
  PanelRight,
  RefreshCw,
  Search,
  Settings,
  Sparkles,
  Sun,
  Terminal,
  X,
} from "lucide-react";
import {
  executeAction,
  getActiveShortcut,
  getEngineStats,
  getPreview,
  getSettingsSnapshot,
  hideWindow,
  onIndexUpdated,
  onOverlayShown,
  rebuildIndex,
  searchItems,
} from "./api";
import appIconUrl from "./assets/app-icon.png";
import { SessionPreview } from "./SessionPreview";
import { SettingsPanel } from "./SettingsPanel";
import { SyntaxHelpModal } from "./SyntaxHelpModal";
import { renderHighlightedLine, renderMatchedText } from "./syntax";
import type {
  DeveloperAction,
  EngineStats,
  ItemKind,
  PreviewPayload,
  SearchResult,
  SettingsSnapshot,
} from "./types";

type ThemeMode = "light" | "dark";

const THEME_STORAGE_KEY = "nasus-find-theme-v3";

const SCOPE_TABS = [
  { id: "all", label: "全部", prefix: "" },
  { id: "file", label: "文件", prefix: "f:" },
  { id: "project", label: "仓库", prefix: "p:" },
  { id: "ai", label: "AI 会话", prefix: "ai:" },
];

function getInitialTheme(): ThemeMode {
  if (typeof window === "undefined") return "light";
  const urlTheme = new URLSearchParams(window.location.search).get("theme");
  if (urlTheme === "dark" || urlTheme === "light") return urlTheme;
  const saved = window.localStorage.getItem(THEME_STORAGE_KEY);
  if (saved === "dark" || saved === "light") return saved;
  return "light";
}

function formatBytes(bytes: number): string {
  if (bytes === 0) return "";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function formatRelativeTime(unixSecs: number): string {
  if (!unixSecs) return "未知时间";
  const diff = Math.max(0, Math.floor(Date.now() / 1000) - unixSecs);
  if (diff < 60) return "刚刚";
  if (diff < 3600) return `${Math.floor(diff / 60)} 分钟前`;
  if (diff < 86400) return `${Math.floor(diff / 3600)} 小时前`;
  if (diff < 86400 * 30) return `${Math.floor(diff / 86400)} 天前`;
  const d = new Date(unixSecs * 1000);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

function formatElapsed(us: number): string {
  if (us < 1000) return `${us} µs`;
  return `${(us / 1000).toFixed(2)} ms`;
}

function kindText(kind: ItemKind, ext: string | null): string {
  if (kind === "project") return "Git 仓库";
  if (kind === "ai_session") return "AI 会话";
  if (kind === "directory") return "目录";
  return ext ? `${ext.toUpperCase()} 文件` : "文件";
}

function cleanPastedText(raw: string): string | null {
  let s = raw.trim();
  if (!s || s.includes("\n")) return null;
  const orig = s;

  if (/^file:\/\/\//i.test(s)) {
    s = decodeURIComponent(s.replace(/^file:\/\/\//i, ""));
  }

  // Strip surrounding quotes and trailing :line or :line:col (e.g. "D:\a\App.tsx":42:10)
  const strippedQuotes = s.replace(/^"(.*)"(?=(?::\d+){1,2}$|$)/, "$1");
  s = strippedQuotes.replace(/(?<=[A-Za-z0-9._\u4e00-\u9fa5])(?::\d+){1,2}$/, "");

  return s !== orig ? s : null;
}

function BrandMark() {
  return (
    <img
      src={appIconUrl}
      alt=""
      width={22}
      height={22}
      aria-hidden="true"
      className="h-[22px] w-[22px] shrink-0 object-contain"
    />
  );
}

function KindIcon({ kind, selected }: { kind: ItemKind; selected?: boolean }) {
  const color = selected
    ? "var(--accent)"
    : kind === "project"
      ? "#059669"
      : kind === "ai_session"
        ? "#6366f1"
        : kind === "directory"
          ? "#d97706"
          : "var(--text-muted)";

  switch (kind) {
    case "project":
      return <GitBranch className="h-4 w-4 shrink-0" style={{ color }} />;
    case "ai_session":
      return <Sparkles className="h-4 w-4 shrink-0" style={{ color }} />;
    case "directory":
      return <Folder className="h-4 w-4 shrink-0" style={{ color }} />;
    default:
      return <FileCode2 className="h-4 w-4 shrink-0" style={{ color }} />;
  }
}

export default function App() {
  const rootRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const openBtnRef = useRef<HTMLButtonElement>(null);
  const itemRefs = useRef<Array<HTMLButtonElement | null>>([]);

  const [theme, setTheme] = useState<ThemeMode>(getInitialTheme);
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<SearchResult[]>([]);
  const [selectedIndex, setSelectedIndex] = useState(0);
  const [elapsedUs, setElapsedUs] = useState(0);
  const [queryWarning, setQueryWarning] = useState<string | null>(null);
  const [stats, setStats] = useState<EngineStats | null>(null);
  const [shortcutLabel, setShortcutLabel] = useState("Alt+Space");
  const [preview, setPreview] = useState<PreviewPayload | null>(null);
  const [previewLoading, setPreviewLoading] = useState(false);
  const [wrapLines, setWrapLines] = useState(true);
  const [showPreview, setShowPreview] = useState(true);
  const [helpOpen, setHelpOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsSnapshot, setSettingsSnapshot] =
    useState<SettingsSnapshot | null>(null);
  const [toast, setToast] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);

  const selectedItem = results[selectedIndex] ?? null;

  useEffect(() => {
    document.documentElement.setAttribute("data-theme", theme);
    window.localStorage.setItem(THEME_STORAGE_KEY, theme);
  }, [theme]);

  const showToast = useCallback((msg: string) => {
    setToast(msg);
    window.setTimeout(() => {
      setToast((prev) => (prev === msg ? null : prev));
    }, 2200);
  }, []);

  const refreshSettings = useCallback(async () => {
    try {
      const next = await getSettingsSnapshot();
      setSettingsSnapshot(next);
    } catch {
      // ignore settings fetch error
    }
  }, []);

  const refreshStats = useCallback(async () => {
    try {
      const next = await getEngineStats();
      setStats(next);
    } catch {
      // ignore stats errors
    }
  }, []);

  const runSearch = useCallback(
    async (q: string) => {
      try {
        const res = await searchItems(q, 40);
        setResults(res.items);
        setElapsedUs(res.elapsedUs);
        setQueryWarning(res.queryWarning ?? null);
        setSelectedIndex((prev) =>
          res.items.length === 0 ? 0 : Math.min(prev, res.items.length - 1)
        );
      } catch (err) {
        showToast(`搜索失败：${String(err)}`);
      }
    },
    [showToast]
  );

  useEffect(() => {
    inputRef.current?.focus();
    void refreshStats();
    void refreshSettings();
    void getActiveShortcut().then(setShortcutLabel).catch(() => {});

    let unlistenShown: (() => void) | undefined;
    let unlistenIndex: (() => void) | undefined;

    void onOverlayShown(() => {
      inputRef.current?.focus();
      inputRef.current?.select();
    }).then((fn) => {
      unlistenShown = fn;
    });

    void onIndexUpdated(() => {
      void refreshStats();
      void runSearch(inputRef.current?.value ?? "");
    }).then((fn) => {
      unlistenIndex = fn;
    });

    return () => {
      unlistenShown?.();
      unlistenIndex?.();
    };
  }, [refreshStats, runSearch]);

  useEffect(() => {
    void runSearch(query);
  }, [query, runSearch]);

  useEffect(() => {
    const el = itemRefs.current[selectedIndex];
    if (el) {
      el.scrollIntoView({ block: "nearest" });
    }
  }, [selectedIndex]);

  useEffect(() => {
    if (!selectedItem) {
      setPreview(null);
      return;
    }

    let cancelled = false;
    setPreviewLoading(true);
    void getPreview(selectedItem.path, selectedItem.kind)
      .then((payload) => {
        if (!cancelled) {
          setPreview(payload);
        }
      })
      .finally(() => {
        if (!cancelled) {
          setPreviewLoading(false);
        }
      });

    return () => {
      cancelled = true;
    };
  }, [selectedItem]);

  const copyArbitraryText = useCallback(
    (text: string, label: string) => {
      void navigator.clipboard
        .writeText(text)
        .then(() => showToast(label))
        .catch(() => showToast("剪贴板写入失败"));
    },
    [showToast]
  );

  const handleAction = useCallback(
    async (action: DeveloperAction) => {
      if (!selectedItem) return;
      if (action === "record_copy") {
        const copyTarget =
          selectedItem.kind === "ai_session" && preview?.content
            ? preview.content
            : selectedItem.path;
        const copyLabel =
          selectedItem.kind === "ai_session" && preview?.content
            ? "已复制完整对话内容"
            : "已复制完整路径";
        try {
          await navigator.clipboard.writeText(copyTarget);
          setCopied(true);
          window.setTimeout(() => setCopied(false), 1400);
          await executeAction(selectedItem.path, "record_copy");
          showToast(copyLabel);
        } catch {
          showToast("剪贴板写入失败");
        }
        return;
      }

      const resolvedPath =
        selectedItem.kind === "ai_session" &&
        (action === "ide" || action === "terminal") &&
        (selectedItem.workspaceDir || preview?.workspaceDir)
          ? (selectedItem.workspaceDir || preview?.workspaceDir)!
          : selectedItem.path;

      try {
        const msg = await executeAction(resolvedPath, action);
        showToast(msg);
        if (action === "open" || action === "ide" || action === "terminal") {
          window.setTimeout(() => {
            void hideWindow();
          }, 120);
        }
      } catch (err) {
        showToast(String(err));
      }
    },
    [selectedItem, preview, showToast]
  );

  const applyFilterPrefix = useCallback(
    (prefix: string) => {
      const cleaned = query.replace(/^(f:|file:|p:|ai:|d:|folder:)\s*/i, "");
      const next = prefix ? `${prefix} ${cleaned}`.trimStart() : cleaned;
      setQuery(next);
      setSelectedIndex(0);
      inputRef.current?.focus();
    },
    [query]
  );

  const activePrefix = useMemo(() => {
    const lower = query.trimStart().toLowerCase();
    if (lower.startsWith("f:") || lower.startsWith("file:")) return "f:";
    if (lower.startsWith("p:")) return "p:";
    if (lower.startsWith("ai:")) return "ai:";
    return "";
  }, [query]);

  const handleInputPaste = (e: ClipboardEvent<HTMLInputElement>) => {
    const pasted = e.clipboardData.getData("text");
    const cleaned = cleanPastedText(pasted);
    if (cleaned) {
      e.preventDefault();
      setQuery(cleaned);
      setSelectedIndex(0);
      showToast("已自动清洗粘贴路径");
    }
  };

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const keyLower = e.key.toLowerCase();

      if (e.key === "Escape") {
        e.preventDefault();
        if (helpOpen) {
          setHelpOpen(false);
          window.setTimeout(() => inputRef.current?.focus(), 0);
        } else if (settingsOpen) {
          setSettingsOpen(false);
          window.setTimeout(() => inputRef.current?.focus(), 0);
        } else if (document.activeElement !== inputRef.current) {
          inputRef.current?.focus();
        } else if (query.length > 0) {
          setQuery("");
          setSelectedIndex(0);
        } else {
          void hideWindow();
        }
        return;
      }

      if ((e.ctrlKey && !e.altKey && e.key === "/") || e.key === "F1") {
        e.preventDefault();
        setHelpOpen((v) => !v);
        return;
      }

      if (e.ctrlKey && !e.altKey && e.key === ",") {
        e.preventDefault();
        setHelpOpen(false);
        setSettingsOpen((open) => {
          const next = !open;
          if (next) void refreshSettings();
          return next;
        });
        return;
      }

      if (
        e.key === "F5" ||
        (e.ctrlKey && !e.altKey && !e.shiftKey && keyLower === "r")
      ) {
        e.preventDefault();
        void rebuildIndex();
        showToast("正在后台重新扫描工作区...");
        return;
      }

      if (e.ctrlKey && !e.altKey && !e.shiftKey && keyLower === "l") {
        e.preventDefault();
        setHelpOpen(false);
        setSettingsOpen(false);
        window.setTimeout(() => {
          inputRef.current?.focus();
          inputRef.current?.select();
        }, 0);
        return;
      }

      if (e.ctrlKey && e.key === "Tab" && !settingsOpen && !helpOpen) {
        e.preventDefault();
        const curIdx = SCOPE_TABS.findIndex((t) => t.prefix === activePrefix);
        const dir = e.shiftKey ? -1 : 1;
        const nextTab =
          SCOPE_TABS[(curIdx + dir + SCOPE_TABS.length) % SCOPE_TABS.length];
        applyFilterPrefix(nextTab.prefix);
        return;
      }

      if (e.key === "Tab") {
        const root = rootRef.current;
        if (!root) return;
        const focusables = Array.from(
          root.querySelectorAll<HTMLElement>(
            'input:not([disabled]), button:not([disabled]), [role="tab"]:not([disabled]), [role="switch"]:not([disabled])'
          )
        ).filter((el) => el.offsetParent !== null);
        if (focusables.length === 0) return;

        if (
          !settingsOpen &&
          !helpOpen &&
          !e.shiftKey &&
          document.activeElement === inputRef.current &&
          openBtnRef.current
        ) {
          e.preventDefault();
          openBtnRef.current.focus();
          return;
        }

        const currentIdx = focusables.indexOf(
          document.activeElement as HTMLElement
        );
        if (
          !e.shiftKey &&
          (currentIdx === -1 || currentIdx === focusables.length - 1)
        ) {
          e.preventDefault();
          focusables[0].focus();
        } else if (e.shiftKey && currentIdx <= 0) {
          e.preventDefault();
          focusables[focusables.length - 1].focus();
        }
        return;
      }

      if (settingsOpen || helpOpen) return;

      if (e.altKey && !e.ctrlKey && !e.shiftKey) {
        if (keyLower === "p") {
          e.preventDefault();
          setShowPreview((v) => !v);
          return;
        }
        if (e.key >= "1" && e.key <= "9") {
          const idx = Number(e.key) - 1;
          const target = results[idx];
          if (target) {
            e.preventDefault();
            setSelectedIndex(idx);
            void executeAction(target.path, "open")
              .then((msg) => {
                showToast(msg);
                window.setTimeout(() => void hideWindow(), 120);
              })
              .catch((err) => showToast(String(err)));
          }
          return;
        }
      }

      if (
        e.key === "ArrowDown" ||
        (e.ctrlKey && !e.altKey && !e.shiftKey && keyLower === "n")
      ) {
        e.preventDefault();
        setSelectedIndex((prev) =>
          results.length === 0 ? 0 : (prev + 1) % results.length
        );
      } else if (
        e.key === "ArrowUp" ||
        (e.ctrlKey && !e.altKey && !e.shiftKey && keyLower === "p")
      ) {
        e.preventDefault();
        setSelectedIndex((prev) =>
          results.length === 0 ? 0 : (prev - 1 + results.length) % results.length
        );
      } else if (e.key === "PageDown") {
        e.preventDefault();
        setSelectedIndex((prev) =>
          results.length === 0 ? 0 : Math.min(results.length - 1, prev + 8)
        );
      } else if (e.key === "PageUp") {
        e.preventDefault();
        setSelectedIndex((prev) => Math.max(0, prev - 8));
      } else if (e.key === "Enter" && selectedItem) {
        if (e.ctrlKey) {
          e.preventDefault();
          void handleAction("reveal");
        } else if (document.activeElement === inputRef.current) {
          e.preventDefault();
          void handleAction("open");
        }
      } else if (e.ctrlKey && e.shiftKey && !e.altKey && keyLower === "c") {
        if (selectedItem) {
          e.preventDefault();
          copyArbitraryText(selectedItem.name, "已复制文件名");
        }
      } else if (e.ctrlKey && !e.shiftKey && !e.altKey) {
        if (keyLower === "o" && selectedItem) {
          e.preventDefault();
          void handleAction("reveal");
        } else if (keyLower === "t" && selectedItem) {
          e.preventDefault();
          void handleAction("terminal");
        } else if (keyLower === "e" && selectedItem) {
          e.preventDefault();
          void handleAction("ide");
        } else if (
          keyLower === "c" &&
          selectedItem &&
          !window.getSelection()?.toString()
        ) {
          e.preventDefault();
          void handleAction("record_copy");
        }
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    results,
    selectedItem,
    handleAction,
    copyArbitraryText,
    query,
    settingsOpen,
    helpOpen,
    activePrefix,
    applyFilterPrefix,
    refreshSettings,
    showToast,
  ]);

  const previewLines = useMemo(() => {
    if (!preview?.content) return [];
    return preview.content.split(/\r?\n/).slice(0, 260);
  }, [preview]);

  return (
    <div
      ref={rootRef}
      className="h-screen w-screen flex flex-col overflow-hidden select-none"
      style={{
        backgroundColor: "var(--bg-shell)",
        color: "var(--text-primary)",
        border: "1px solid var(--border-hairline)",
      }}
    >
      {/* Top 2px precision scan rail */}
      <div
        className="h-[2px] w-full shrink-0 overflow-hidden"
        style={{ backgroundColor: "var(--border-hairline)" }}
      >
        {stats?.indexing ? (
          <div
            className="h-full w-1/3 scan-bar"
            style={{ backgroundColor: "var(--accent)" }}
          />
        ) : (
          <div
            className="h-full w-full opacity-60"
            style={{
              background:
                "linear-gradient(90deg, var(--accent) 0%, transparent 45%)",
            }}
          />
        )}
      </div>

      {/* Header: Compact Masthead + Clean Search Bar + Segmented Scope Tabs */}
      <header
        className="shrink-0"
        style={{
          backgroundColor: "var(--bg-surface)",
          borderBottom: "1px solid var(--border-hairline)",
        }}
      >
        {/* Single-line Masthead & Window Controls */}
        <div
          data-tauri-drag-region
          className="flex items-center justify-between px-5 pt-3 pb-1"
        >
          <div className="flex items-center gap-2.5 pointer-events-none">
            <BrandMark />
            <span
              className="text-[15px] font-semibold tracking-[-0.02em]"
              style={{ color: "var(--text-primary)" }}
            >
              nasus-find
            </span>
          </div>

          <div className="flex items-center gap-2 text-[13px]">
            <span
              className="pointer-events-none pr-1"
              style={{ color: "var(--text-muted)" }}
            >
              {shortcutLabel}
            </span>
            <button
              type="button"
              onClick={() => setHelpOpen((v) => !v)}
              title="搜索语法与快捷键速查 (Ctrl+/)"
              aria-label="搜索语法与快捷键速查"
              className="ui-transition rounded-md p-1.5 hover:bg-[var(--bg-hover)]"
              style={{
                color: helpOpen ? "var(--accent)" : "var(--text-muted)",
              }}
            >
              <HelpCircle className="h-4 w-4" />
            </button>
            <button
              type="button"
              onClick={() => setShowPreview((v) => !v)}
              title="展开 / 折叠右侧预览 (Alt+P)"
              aria-label="展开或折叠右侧预览"
              className="ui-transition rounded-md p-1.5 hover:bg-[var(--bg-hover)]"
              style={{
                color: showPreview ? "var(--text-muted)" : "var(--accent)",
              }}
            >
              <PanelRight className="h-4 w-4" />
            </button>
            <button
              type="button"
              onClick={() => {
                setHelpOpen(false);
                setSettingsOpen((open) => {
                  const next = !open;
                  if (next) void refreshSettings();
                  return next;
                });
              }}
              title="索引目录与偏好设置 (Ctrl+,)"
              aria-label="索引目录与偏好设置"
              className="ui-transition rounded-md p-1.5 hover:bg-[var(--bg-hover)]"
              style={{
                color: settingsOpen ? "var(--accent)" : "var(--text-muted)",
              }}
            >
              <Settings className="h-4 w-4" />
            </button>
            <button
              type="button"
              onClick={() => setTheme((t) => (t === "light" ? "dark" : "light"))}
              title={theme === "light" ? "切换至深色外观" : "切换至清爽浅色外观"}
              aria-label={
                theme === "light" ? "切换至深色外观" : "切换至清爽浅色外观"
              }
              className="ui-transition rounded-md p-1.5 hover:bg-[var(--bg-hover)]"
              style={{ color: "var(--text-muted)" }}
            >
              {theme === "light" ? (
                <Moon className="h-4 w-4" />
              ) : (
                <Sun className="h-4 w-4" />
              )}
            </button>
            <button
              type="button"
              onClick={() => {
                void rebuildIndex();
                showToast("正在后台重新扫描工作区...");
              }}
              title="重新构建索引"
              aria-label="重新构建索引"
              className="ui-transition rounded-md p-1.5 hover:bg-[var(--bg-hover)]"
              style={{ color: "var(--text-muted)" }}
            >
              <RefreshCw
                className={`h-4 w-4 ${stats?.indexing ? "animate-spin" : ""}`}
                style={stats?.indexing ? { color: "var(--accent)" } : undefined}
              />
            </button>
            <button
              type="button"
              onClick={() => void hideWindow()}
              title="隐藏窗口 (Esc)"
              aria-label="隐藏窗口"
              className="ui-transition rounded-md p-1.5 hover:bg-[var(--bg-hover)]"
              style={{ color: "var(--text-muted)" }}
            >
              <X className="h-4 w-4" />
            </button>
          </div>
        </div>

        {!settingsOpen && (
          <>
            {/* Primary Search Bar */}
            <div className="flex items-center gap-3 px-5 py-3">
          <Search
            className="h-5 w-5 shrink-0"
            style={{ color: "var(--accent)" }}
          />
          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setSelectedIndex(0);
            }}
            onPaste={handleInputPaste}
            placeholder="搜索文件、拼音、驼峰或语法（如 ext:rs;ts、!node_modules、dm:today，按 Ctrl+/ 看速查）"
            aria-label="搜索本地文件、仓库或 AI 会话"
            className="search-input w-full bg-transparent text-[18px] tracking-[-0.01em] focus:outline-none"
            style={{ color: "var(--text-primary)" }}
            spellCheck={false}
            autoComplete="off"
          />
          {query && (
            <button
              type="button"
              onClick={() => {
                setQuery("");
                setSelectedIndex(0);
                inputRef.current?.focus();
              }}
              className="ui-transition shrink-0 text-[13px] hover:opacity-80"
              style={{ color: "var(--text-muted)" }}
            >
              清空
            </button>
          )}
          <span
            className="shrink-0 w-[64px] text-right text-[13px] font-medium"
            style={{ color: "var(--accent)" }}
          >
            {formatElapsed(elapsedUs)}
          </span>
        </div>

        {/* Connected Segmented Scope Tabs */}
        <div className="flex items-center justify-between px-5">
          <div
            role="tablist"
            aria-label="检索范围"
            className="flex items-center gap-5"
          >
            {SCOPE_TABS.map((tab) => {
              const active = activePrefix === tab.prefix;
              return (
                <button
                  key={tab.id}
                  role="tab"
                  aria-selected={active}
                  type="button"
                  onClick={() => applyFilterPrefix(tab.prefix)}
                  className="ui-transition relative pb-2.5 text-[13px]"
                  style={{
                    color: active ? "var(--text-primary)" : "var(--text-muted)",
                    fontWeight: active ? 600 : 400,
                  }}
                >
                  {tab.label}
                  <span
                    className="ui-transition absolute bottom-0 left-0 right-0 h-[2px] rounded-full"
                    style={{
                      backgroundColor: active ? "var(--accent)" : "transparent",
                    }}
                  />
                </button>
              );
            })}
          </div>
          <div className="pb-2.5 flex items-center gap-3 text-[13px]">
            {queryWarning && (
              <span className="text-amber-600 dark:text-amber-400">
                {queryWarning}
              </span>
            )}
            <span style={{ color: "var(--text-muted)" }}>
              {results.length} 项结果
            </span>
          </div>
        </div>
          </>
        )}
      </header>

      {/* Main Workspace Split or Settings View */}
      {settingsOpen ? (
        <SettingsPanel
          snapshot={settingsSnapshot}
          onChange={(next) => {
            setSettingsSnapshot(next);
            void refreshStats();
          }}
          onClose={() => {
            setSettingsOpen(false);
            window.setTimeout(() => inputRef.current?.focus(), 0);
          }}
          onToast={showToast}
        />
      ) : (
        <main className="flex-1 min-h-0 flex">
        {/* Left Results Rail */}
        <section
          className={`${showPreview ? "w-[43%]" : "w-full"} flex flex-col min-h-0`}
          style={{
            backgroundColor: "var(--bg-shell)",
            borderRight: showPreview
              ? "1px solid var(--border-hairline)"
              : undefined,
          }}
        >
          {results.length === 0 ? (
            <div className="flex-1 flex flex-col items-center justify-center px-6 text-center bg-precision-grid">
              <p
                className="text-[14px] font-medium"
                style={{ color: "var(--text-primary)" }}
              >
                {stats?.indexing
                  ? "正在建立工作区索引..."
                  : activePrefix === "ai:"
                    ? "未找到匹配的本地 AI 会话记录"
                    : "没有匹配的文件或仓库"}
              </p>
              <p
                className="mt-1.5 text-[13px]"
                style={{ color: "var(--text-muted)" }}
              >
                支持拼音首字母、驼峰缩写，或输入 p: / ext: 精准筛选
              </p>
            </div>
          ) : (
            <div className="flex-1 overflow-y-auto py-1.5">
              {results.map((item, idx) => {
                const selected = idx === selectedIndex;
                return (
                  <button
                    key={item.id}
                    ref={(el) => {
                      itemRefs.current[idx] = el;
                    }}
                    type="button"
                    onClick={() => setSelectedIndex(idx)}
                    onDoubleClick={() => void handleAction("open")}
                    className="ui-transition relative w-full text-left px-5 py-2.5 flex items-start gap-3 hover:bg-[var(--bg-hover)]"
                    style={{
                      backgroundColor: selected
                        ? "var(--accent-soft)"
                        : undefined,
                    }}
                  >
                    <span
                      className="ui-transition absolute left-0 top-1.5 bottom-1.5 w-[2.5px] rounded-r-full"
                      style={{
                        backgroundColor: selected
                          ? "var(--accent)"
                          : "transparent",
                      }}
                    />
                    <div className="mt-0.5">
                      <KindIcon kind={item.kind} selected={selected} />
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-2">
                        <div
                          className="truncate text-[14px] leading-5"
                          style={{
                            color: "var(--text-primary)",
                            fontWeight: selected ? 600 : 500,
                          }}
                        >
                          {renderMatchedText(item.name, query)}
                        </div>
                        {idx < 9 && (
                          <span
                            className="shrink-0 font-code text-[13px]"
                            style={{ color: "var(--text-muted)", opacity: 0.65 }}
                            title={`按 Alt+${idx + 1} 直接打开`}
                          >
                            {idx + 1}
                          </span>
                        )}
                      </div>
                      <div
                        className="mt-0.5 flex items-center gap-1.5 text-[13px] leading-5"
                        style={{ color: "var(--text-muted)" }}
                      >
                        <span className="truncate">
                          {item.kind === "ai_session" && item.subtitle
                            ? `${item.subtitle} · ${item.parentDir}`
                            : item.parentDir}
                        </span>
                        <span className="shrink-0">·</span>
                        <span className="shrink-0">{item.matchReason}</span>
                      </div>
                    </div>
                  </button>
                );
              })}
            </div>
          )}
        </section>

        {/* Right Instant Preview Stage */}
        {showPreview && (
        <section
          className="w-[57%] flex flex-col min-h-0"
          style={{ backgroundColor: "var(--bg-surface)" }}
        >
          {selectedItem ? (
            <>
              {/* Item Header + Primary CTA + Windows-Consistent Inline Commands */}
              <div
                className="shrink-0 px-5 py-4"
                style={{ borderBottom: "1px solid var(--border-hairline)" }}
              >
                <div className="flex items-baseline justify-between gap-3">
                  <h2
                    className="truncate text-[14px] font-semibold"
                    style={{ color: "var(--text-primary)" }}
                  >
                    {selectedItem.name}
                  </h2>
                  <span
                    className="shrink-0 text-[13px]"
                    style={{ color: "var(--text-muted)" }}
                  >
                    {selectedItem.kind === "ai_session"
                      ? `${preview?.toolSource ?? selectedItem.subtitle ?? "AI 会话"}${
                          preview?.messages
                            ? ` · ${preview.messages.length} 条对话`
                            : ""
                        }`
                      : `${kindText(selectedItem.kind, selectedItem.ext)}${
                          formatBytes(selectedItem.sizeBytes)
                            ? ` · ${formatBytes(selectedItem.sizeBytes)}`
                            : ""
                        }`}
                    {` · ${formatRelativeTime(selectedItem.modifiedSecs)}`}
                  </span>
                </div>

                <div className="mt-1 flex items-center justify-between gap-3">
                  <span
                    className="truncate text-[13px] select-text"
                    style={{ color: "var(--text-muted)" }}
                  >
                    {selectedItem.kind === "ai_session" &&
                    (selectedItem.workspaceDir || preview?.workspaceDir)
                      ? selectedItem.workspaceDir || preview?.workspaceDir
                      : selectedItem.path}
                  </span>
                  <button
                    type="button"
                    onClick={() => void handleAction("record_copy")}
                    className="ui-transition shrink-0 inline-flex items-center gap-1 text-[13px] hover:opacity-80"
                    style={{
                      color: copied ? "var(--accent)" : "var(--text-secondary)",
                    }}
                  >
                    {copied ? (
                      <Check className="h-3.5 w-3.5" />
                    ) : (
                      <Copy className="h-3.5 w-3.5" />
                    )}
                    {copied
                      ? "已复制"
                      : selectedItem.kind === "ai_session"
                        ? "复制对话"
                        : "复制路径"}
                  </button>
                </div>

                {/* One Primary Action + Borderless Inline Developer Commands */}
                <div className="mt-3 flex items-center justify-between gap-2 flex-wrap">
                  <div className="flex items-center gap-3 flex-wrap">
                    <button
                      ref={openBtnRef}
                      type="button"
                      onClick={() => void handleAction("open")}
                      className="ui-transition inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 text-[13px] font-medium hover:opacity-90"
                      style={{
                        backgroundColor: "var(--accent)",
                        color: "var(--accent-ink)",
                      }}
                    >
                      <ExternalLink className="h-3.5 w-3.5" />
                      打开
                      <span className="font-code">↵</span>
                    </button>

                    <div className="flex items-center gap-3 text-[13px]">
                      <button
                        type="button"
                        onClick={() => void handleAction("ide")}
                        className="ui-transition inline-flex items-center gap-1.5 hover:opacity-75"
                        style={{ color: "var(--text-secondary)" }}
                      >
                        <Code2
                          className="h-3.5 w-3.5"
                          style={{ color: "var(--accent)" }}
                        />
                        IDE
                        <span style={{ color: "var(--text-muted)" }}>
                          Ctrl+E
                        </span>
                      </button>
                      <button
                        type="button"
                        onClick={() => void handleAction("terminal")}
                        className="ui-transition inline-flex items-center gap-1.5 hover:opacity-75"
                        style={{ color: "var(--text-secondary)" }}
                      >
                        <Terminal
                          className="h-3.5 w-3.5"
                          style={{ color: "var(--accent)" }}
                        />
                        终端
                        <span style={{ color: "var(--text-muted)" }}>
                          Ctrl+T
                        </span>
                      </button>
                      <button
                        type="button"
                        onClick={() => void handleAction("reveal")}
                        className="ui-transition inline-flex items-center gap-1.5 hover:opacity-75"
                        style={{ color: "var(--text-secondary)" }}
                      >
                        <FolderOpen
                          className="h-3.5 w-3.5"
                          style={{ color: "var(--accent)" }}
                        />
                        定位
                        <span style={{ color: "var(--text-muted)" }}>
                          Ctrl+O
                        </span>
                      </button>
                    </div>
                  </div>

                  {selectedItem.kind !== "ai_session" &&
                    previewLines.length > 0 && (
                      <button
                        type="button"
                        onClick={() => setWrapLines((v) => !v)}
                        className="ui-transition text-[13px] hover:opacity-80"
                        style={{
                          color: wrapLines
                            ? "var(--accent)"
                            : "var(--text-muted)",
                        }}
                      >
                        {wrapLines ? "自动换行" : "横向滚动"}
                      </button>
                    )}
                </div>
              </div>

              {/* Clean Open Preview Canvas */}
              <div
                tabIndex={-1}
                className="flex-1 min-h-0 overflow-auto px-5 py-4 select-text"
              >
                {previewLoading ? (
                  <p
                    className="text-[13px]"
                    style={{ color: "var(--text-muted)" }}
                  >
                    正在读取预览内容...
                  </p>
                ) : preview?.error ? (
                  <p className="text-[13px] text-rose-600 dark:text-rose-400">
                    {preview.error}
                  </p>
                ) : preview?.kind === "ai_session" &&
                  preview.messages &&
                  preview.messages.length > 0 ? (
                  <SessionPreview
                    messages={preview.messages}
                    toolSource={preview.toolSource}
                    truncated={preview.truncated}
                    onCopyText={copyArbitraryText}
                  />
                ) : preview?.binary ? (
                  <div className="h-full flex flex-col items-center justify-center text-center bg-precision-grid rounded-lg px-6">
                    <p
                      className="text-[14px] font-medium"
                      style={{ color: "var(--text-primary)" }}
                    >
                      二进制文件暂不提供文本预览
                    </p>
                    <p
                      className="mt-1 text-[13px]"
                      style={{ color: "var(--text-muted)" }}
                    >
                      文件大小 {formatBytes(preview.sizeBytes)}，按 Enter 可直接用默认程序打开
                    </p>
                  </div>
                ) : previewLines.length > 0 ? (
                  <div
                    className={`font-code text-[13px] leading-6 ${
                      wrapLines ? "w-full" : "min-w-max"
                    }`}
                  >
                    {previewLines.map((line, i) => (
                      <div key={i} className="flex">
                        <span
                          className="w-9 shrink-0 pr-3 text-right select-none"
                          style={{ color: "var(--text-muted)", opacity: 0.65 }}
                        >
                          {i + 1}
                        </span>
                        <pre
                          className={`flex-1 ${
                            wrapLines
                              ? "whitespace-pre-wrap break-words"
                              : "whitespace-pre"
                          }`}
                          style={{ color: "var(--text-primary)" }}
                        >
                          {renderHighlightedLine(
                            line,
                            preview?.language ?? null
                          )}
                        </pre>
                      </div>
                    ))}
                    {preview?.truncated && (
                      <p
                        className="mt-3 pt-2 text-[13px]"
                        style={{
                          color: "var(--text-muted)",
                          borderTop: "1px solid var(--border-hairline)",
                        }}
                      >
                        文件较大，预览已截断至前 64 KB
                      </p>
                    )}
                  </div>
                ) : (
                  <p
                    className="text-[13px]"
                    style={{ color: "var(--text-muted)" }}
                  >
                    暂无可预览内容
                  </p>
                )}
              </div>
            </>
          ) : (
            <div className="flex-1 flex flex-col items-center justify-center px-6 text-center bg-precision-grid">
              <p
                className="text-[14px] font-medium"
                style={{ color: "var(--text-primary)" }}
              >
                选择左侧条目即可即时预览
              </p>
              <p
                className="mt-1 text-[13px]"
                style={{ color: "var(--text-muted)" }}
              >
                代码、文档、目录结构与开发者快捷动作一屏直达
              </p>
            </div>
          )}
        </section>
        )}
        </main>
      )}

      {/* Single-line Status & Keyboard Bar */}
      <footer
        className="shrink-0 h-9 px-5 flex items-center justify-between text-[13px]"
        style={{
          backgroundColor: "var(--bg-subtle)",
          borderTop: "1px solid var(--border-hairline)",
          color: "var(--text-muted)",
        }}
      >
        <div className="truncate">
          ↑↓ 选择 · Alt+1~9 直达 · Ctrl+/ 语法速查 · Alt+P 预览 · Esc 隐藏
        </div>
        <div className="shrink-0 pl-4">
          {toast ? (
            <span style={{ color: "var(--accent)", fontWeight: 500 }}>
              {toast}
            </span>
          ) : stats ? (
            <span title={stats.roots.join("\n")}>
              {stats.indexing
                ? "索引扫描中..."
                : `已索引 ${stats.totalEntries.toLocaleString()} 项${
                    stats.sessionCount > 0
                      ? ` (${stats.sessionCount} 会话)`
                      : ""
                  } · ${stats.lastIndexedMs} ms`}
            </span>
          ) : null}
        </div>
      </footer>

      {helpOpen && (
        <SyntaxHelpModal
          onTryExample={(example) => {
            setHelpOpen(false);
            setSettingsOpen(false);
            setQuery(example);
            setSelectedIndex(0);
            window.setTimeout(() => inputRef.current?.focus(), 0);
          }}
          onClose={() => {
            setHelpOpen(false);
            window.setTimeout(() => inputRef.current?.focus(), 0);
          }}
        />
      )}
    </div>
  );
}

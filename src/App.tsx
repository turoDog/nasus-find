import {
  lazy,
  memo,
  Suspense,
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
  History,
  Maximize2,
  Minimize2,
  RefreshCw,
  Settings,
  Sparkles,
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
  isWindowMaximized,
  onIndexUpdated,
  onOverlayHidden,
  onOverlayShown,
  onWindowMaximized,
  rebuildIndex,
  searchItems,
  setIndexMode,
  toggleMaximize,
} from "./api";
import {
  applyAppearanceToDom,
  getSystemTheme,
  loadAppearancePrefs,
  resolveTheme,
  saveAppearancePrefs,
  type AppearancePrefs,
  type ResolvedTheme,
} from "./appearance";
import { BrandMark } from "./BrandMark";
import { DirectoryPreview } from "./DirectoryPreview";
import { DynamicBackground } from "./DynamicBackground";
import { getMessages, type Messages } from "./i18n";
import { ImagePreview } from "./ImagePreview";
import { MarkdownPreview } from "./MarkdownPreview";
import { SessionPreview } from "./SessionPreview";
import {
  extractHighlightTerms,
  renderHighlightedLine,
  renderMatchedText,
} from "./syntax";
import type {
  DeveloperAction,
  DirPreviewEntry,
  EngineStats,
  ItemKind,
  PreviewPayload,
  SearchResult,
  SettingsSnapshot,
} from "./types";

const SettingsPanel = lazy(() =>
  import("./SettingsPanel").then((m) => ({ default: m.SettingsPanel }))
);
const SyntaxHelpModal = lazy(() =>
  import("./SyntaxHelpModal").then((m) => ({ default: m.SyntaxHelpModal }))
);

const SHOW_PREVIEW_STORAGE_KEY = "nasus-find-show-preview-v1";
const SPLIT_RATIO_STORAGE_KEY = "nasus-find-split-ratio-v1";
const MD_MODE_STORAGE_KEY = "nasus-find-md-mode-v1";
const HISTORY_STORAGE_KEY = "nasus-find-history-v1";
const DEFAULT_SPLIT_PCT = 44;
const MAX_SEARCH_HISTORY = 20;
const MAX_PREVIEW_CACHE = 20;
const PREVIEW_DEBOUNCE_MS = 45;
const FTS_QUERY_DEBOUNCE_MS = 75;

interface FilterChip {
  raw: string;
  label: string;
  negated: boolean;
}

function loadSavedBoolean(key: string, fallback: boolean): boolean {
  if (typeof window === "undefined") return fallback;
  const raw = window.localStorage.getItem(key);
  if (raw === "true") return true;
  if (raw === "false") return false;
  return fallback;
}

function loadSavedSplitPct(): number {
  if (typeof window === "undefined") return DEFAULT_SPLIT_PCT;
  const n = Number(window.localStorage.getItem(SPLIT_RATIO_STORAGE_KEY));
  if (!Number.isFinite(n)) return DEFAULT_SPLIT_PCT;
  return Math.min(60, Math.max(30, n));
}

function loadSavedHistory(): string[] {
  if (typeof window === "undefined") return [];
  try {
    const parsed = JSON.parse(window.localStorage.getItem(HISTORY_STORAGE_KEY) || "[]");
    if (Array.isArray(parsed)) {
      return parsed
        .filter((v): v is string => typeof v === "string" && v.trim().length > 0)
        .slice(0, MAX_SEARCH_HISTORY);
    }
  } catch {
    // ignore corrupt history
  }
  return [];
}

function extractFilterChips(query: string, msg: Messages): FilterChip[] {
  const chips: FilterChip[] = [];
  const tokens = query.trim().split(/\s+/).filter(Boolean);
  for (const tok of tokens) {
    if (tok === "|" || tok === "!") continue;
    const negated = tok.startsWith("!");
    const body = negated ? tok.slice(1) : tok;
    const lower = body.toLowerCase();

    const isDrivePath = /^[a-z]:[\\/]/i.test(body);
    const isHomePath = body.startsWith("~/") || body.startsWith("~\\");
    const isStructured =
      isDrivePath ||
      isHomePath ||
      negated ||
      lower === "noext:" ||
      /^(fts:ai:|fts:doc:|fts:docs:|ext:|kind:|size:|dm:|in:|regex:|file:|folder:|d:)/i.test(
        lower
      );

    if (isStructured) {
      let label = tok;
      if (lower.startsWith("fts:ai:")) label = msg.chipFtsAi;
      else if (lower.startsWith("fts:doc:") || lower.startsWith("fts:docs:"))
        label = msg.chipFtsDoc;
      else if (lower.startsWith("ext:")) label = msg.chipExt(body.slice(4));
      else if (lower.startsWith("kind:")) label = msg.chipKind(body.slice(5));
      else if (lower.startsWith("size:")) label = msg.chipSize(body.slice(5));
      else if (lower.startsWith("dm:")) label = msg.chipDate(body.slice(3));
      else if (lower.startsWith("in:")) label = msg.chipDir(body.slice(3));
      else if (lower === "noext:") label = msg.chipNoExt;
      else if (negated) label = msg.chipExclude(body);
      chips.push({ raw: tok, label, negated });
    }
  }
  return chips;
}

function removeQueryToken(query: string, tokenToRemove: string): string {
  let removed = false;
  const kept = query
    .trim()
    .split(/\s+/)
    .filter((tok) => {
      if (!removed && tok === tokenToRemove) {
        removed = true;
        return false;
      }
      return true;
    });
  return kept.join(" ");
}

function formatBytes(bytes: number): string {
  if (bytes === 0) return "";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function formatElapsed(us: number): string {
  if (us < 1000) return `${us} µs`;
  return `${(us / 1000).toFixed(2)} ms`;
}

function cleanPastedText(raw: string): string | null {
  let s = raw.trim();
  if (!s || s.includes("\n")) return null;
  const orig = s;

  if (/^file:\/\/\//i.test(s)) {
    s = decodeURIComponent(s.replace(/^file:\/\/\//i, ""));
  }

  const strippedQuotes = s.replace(/^"(.*)"(?=(?::\d+){1,2}$|$)/, "$1");
  s = strippedQuotes.replace(/(?<=[A-Za-z0-9._\u4e00-\u9fa5])(?::\d+){1,2}$/, "");

  return s !== orig ? s : null;
}

function KindIcon({
  kind,
  selected,
}: {
  kind: ItemKind;
  selected?: boolean;
}) {
  const color = selected
    ? "var(--accent)"
    : kind === "project"
      ? "#10b981"
      : kind === "ai_session"
        ? "#8b5cf6"
        : kind === "directory"
          ? "#d97706"
          : "var(--text-muted)";

  const iconEl = (() => {
    switch (kind) {
      case "project":
        return <GitBranch className="h-3.5 w-3.5 shrink-0" style={{ color }} />;
      case "ai_session":
        return <Sparkles className="h-3.5 w-3.5 shrink-0" style={{ color }} />;
      case "directory":
        return <Folder className="h-3.5 w-3.5 shrink-0" style={{ color }} />;
      default:
        return <FileCode2 className="h-3.5 w-3.5 shrink-0" style={{ color }} />;
    }
  })();

  return (
    <div
      className="h-6 w-6 rounded-md grid place-items-center shrink-0 mt-0.5"
      style={{
        backgroundColor: selected ? "var(--accent-soft)" : "var(--bg-subtle)",
      }}
    >
      {iconEl}
    </div>
  );
}

const ResultRow = memo(function ResultRow({
  item,
  idx,
  selected,
  highlightTerms,
  setRef,
  onSelect,
  onOpen,
}: {
  item: SearchResult;
  idx: number;
  selected: boolean;
  highlightTerms: string[];
  setRef: (idx: number, el: HTMLButtonElement | null) => void;
  onSelect: (idx: number) => void;
  onOpen: () => void;
}) {
  return (
    <button
      ref={(el) => setRef(idx, el)}
      type="button"
      onClick={() => onSelect(idx)}
      onDoubleClick={onOpen}
      className="ui-transition relative w-full text-left flex items-start gap-2.5 px-2.5 py-2 rounded-[9px] hover:bg-[var(--bg-hover)]"
      style={{
        backgroundColor: selected ? "var(--bg-selected)" : undefined,
        border: selected
          ? "1px solid var(--border-hairline)"
          : "1px solid transparent",
        boxShadow: selected
          ? "inset 0 1px 0 var(--specular-top)"
          : undefined,
      }}
    >
      <KindIcon kind={item.kind} selected={selected} />

      <div className="min-w-0 flex-1">
        <div className="flex items-center justify-between gap-2">
          <div
            className="truncate text-[13.5px] leading-5"
            style={{
              color: "var(--text-primary)",
              fontWeight: selected ? 600 : 500,
            }}
          >
            {renderMatchedText(item.name, highlightTerms)}
          </div>
          {idx < 9 && (
            <span
              className="kbd-chip shrink-0"
              style={{
                color: "var(--text-muted)",
              }}
              title={`Alt+${idx + 1}`}
            >
              {idx === 0 ? "Alt+1" : idx + 1}
            </span>
          )}
        </div>

        <div
          className="mt-0.5 flex items-center gap-1.5 text-[12px] leading-4"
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

        {item.snippet && item.snippet.length > 0 && (
          <p
            className="mt-1.5 text-[12.5px] leading-[18px] line-clamp-2"
            style={{ color: "var(--text-secondary)" }}
          >
            {item.snippet.map((part, sIdx) =>
              part.hit ? (
                <mark
                  key={sIdx}
                  className="rounded px-1 font-medium"
                  style={{
                    backgroundColor: "var(--mark-bg)",
                    color: "var(--mark-fg)",
                  }}
                >
                  {part.text}
                </mark>
              ) : (
                <span key={sIdx}>{part.text}</span>
              )
            )}
          </p>
        )}
      </div>
    </button>
  );
});

export default function App() {
  const rootRef = useRef<HTMLDivElement>(null);
  const mainRef = useRef<HTMLElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const openBtnRef = useRef<HTMLButtonElement>(null);
  const itemRefs = useRef<Array<HTMLButtonElement | null>>([]);
  const searchSeqRef = useRef(0);
  const previewCacheRef = useRef<Map<string, PreviewPayload>>(new Map());
  const toastTimerRef = useRef<number | null>(null);
  const copiedTimerRef = useRef<number | null>(null);

  const [appearance, setAppearance] = useState<AppearancePrefs>(loadAppearancePrefs);
  const [systemTheme, setSystemTheme] = useState<ResolvedTheme>(getSystemTheme);
  const resolvedTheme = resolveTheme(appearance.mode, systemTheme);
  const msg = useMemo(() => getMessages(appearance.language), [appearance.language]);

  const [overlayHidden, setOverlayHidden] = useState(false);
  const [isMaximized, setIsMaximized] = useState(false);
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
  const [showPreview, setShowPreview] = useState<boolean>(() =>
    loadSavedBoolean(SHOW_PREVIEW_STORAGE_KEY, true)
  );
  const [leftWidthPct, setLeftWidthPct] = useState<number>(loadSavedSplitPct);
  const [draggingSplit, setDraggingSplit] = useState(false);
  const [mdRenderMode, setMdRenderMode] = useState<"rendered" | "source">(() =>
    typeof window !== "undefined" &&
    window.localStorage.getItem(MD_MODE_STORAGE_KEY) === "source"
      ? "source"
      : "rendered"
  );
  const [searchHistory, setSearchHistory] = useState<string[]>(loadSavedHistory);
  const [historyOpen, setHistoryOpen] = useState(false);
  const [historyCursor, setHistoryCursor] = useState(-1);
  const [helpOpen, setHelpOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsSnapshot, setSettingsSnapshot] =
    useState<SettingsSnapshot | null>(null);
  const [toast, setToast] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);

  const selectedItem = results[selectedIndex] ?? null;
  const filterChips = useMemo(() => extractFilterChips(query, msg), [query, msg]);
  const queryHighlightTerms = useMemo(() => extractHighlightTerms(query), [query]);

  const scopeTabs = useMemo(
    () => [
      { id: "all", label: msg.scopeShortAll, prefix: "" },
      { id: "file", label: msg.scopeShortFile, prefix: "f:" },
      { id: "project", label: msg.scopeShortProject, prefix: "p:" },
      { id: "ai", label: msg.scopeShortAi, prefix: "ai:" },
      { id: "fts", label: msg.scopeShortFts, prefix: "fts:" },
    ],
    [msg]
  );

  // Follow OS color scheme changes live when mode === "system"
  useEffect(() => {
    if (typeof window === "undefined" || !window.matchMedia) return;
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const listener = (ev: MediaQueryListEvent) =>
      setSystemTheme(ev.matches ? "dark" : "light");
    mq.addEventListener("change", listener);
    return () => mq.removeEventListener("change", listener);
  }, []);

  useEffect(() => {
    applyAppearanceToDom(appearance, resolvedTheme);
    saveAppearancePrefs(appearance);
  }, [appearance, resolvedTheme]);

  const updateAppearance = useCallback((patch: Partial<AppearancePrefs>) => {
    setAppearance((prev) => ({ ...prev, ...patch }));
  }, []);

  useEffect(() => {
    window.localStorage.setItem(SHOW_PREVIEW_STORAGE_KEY, String(showPreview));
  }, [showPreview]);

  useEffect(() => {
    window.localStorage.setItem(
      SPLIT_RATIO_STORAGE_KEY,
      String(Math.round(leftWidthPct * 10) / 10)
    );
  }, [leftWidthPct]);

  useEffect(() => {
    window.localStorage.setItem(MD_MODE_STORAGE_KEY, mdRenderMode);
  }, [mdRenderMode]);

  useEffect(() => {
    if (!draggingSplit) return;
    const onMove = (ev: PointerEvent) => {
      const rect = mainRef.current?.getBoundingClientRect();
      if (!rect || rect.width <= 0) return;
      const pct = ((ev.clientX - rect.left) / rect.width) * 100;
      setLeftWidthPct(Math.min(60, Math.max(30, pct)));
    };
    const onUp = () => setDraggingSplit(false);
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    return () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
    };
  }, [draggingSplit]);

  const recordSearchHistory = useCallback((raw: string) => {
    const trimmed = raw.trim();
    if (!trimmed) return;
    setSearchHistory((prev) => {
      const next = [trimmed, ...prev.filter((q) => q !== trimmed)].slice(
        0,
        MAX_SEARCH_HISTORY
      );
      try {
        window.localStorage.setItem(HISTORY_STORAGE_KEY, JSON.stringify(next));
      } catch {
        // ignore storage quota errors
      }
      return next;
    });
    setHistoryCursor(-1);
  }, []);

  const showToast = useCallback((text: string) => {
    setToast(text);
    if (toastTimerRef.current !== null) {
      window.clearTimeout(toastTimerRef.current);
    }
    toastTimerRef.current = window.setTimeout(() => {
      toastTimerRef.current = null;
      setToast((prev) => (prev === text ? null : prev));
    }, 2200);
  }, []);

  useEffect(() => {
    return () => {
      if (toastTimerRef.current !== null) {
        window.clearTimeout(toastTimerRef.current);
      }
      if (copiedTimerRef.current !== null) {
        window.clearTimeout(copiedTimerRef.current);
      }
    };
  }, []);

  const refreshSettings = useCallback(async () => {
    try {
      const next = await getSettingsSnapshot();
      setSettingsSnapshot(next);
    } catch {
      // ignore
    }
  }, []);

  const refreshStats = useCallback(async () => {
    try {
      const next = await getEngineStats();
      setStats(next);
    } catch {
      // ignore
    }
  }, []);

  const runSearch = useCallback(
    async (q: string) => {
      const seq = ++searchSeqRef.current;
      try {
        const res = await searchItems(q, 40);
        if (seq !== searchSeqRef.current) return;
        setResults(res.items);
        setElapsedUs(res.elapsedUs);
        setQueryWarning(res.queryWarning ?? null);
        setSelectedIndex((prev) =>
          res.items.length === 0 ? 0 : Math.min(prev, res.items.length - 1)
        );
      } catch (err) {
        if (seq !== searchSeqRef.current) return;
        showToast(msg.toastSearchFailed(String(err)));
      }
    },
    [showToast, msg]
  );

  const runSearchRef = useRef(runSearch);
  runSearchRef.current = runSearch;
  const queryRef = useRef(query);
  queryRef.current = query;

  useEffect(() => {
    inputRef.current?.focus();
    void refreshStats();
    void refreshSettings();
    void getActiveShortcut().then(setShortcutLabel).catch(() => {});
    void isWindowMaximized().then(setIsMaximized).catch(() => {});

    let unlistenShown: (() => void) | undefined;
    let unlistenHidden: (() => void) | undefined;
    let unlistenIndex: (() => void) | undefined;
    let unlistenMaximized: (() => void) | undefined;

    void onOverlayShown(() => {
      setOverlayHidden(false);
      inputRef.current?.focus();
      inputRef.current?.select();
    }).then((fn) => {
      unlistenShown = fn;
    });

    void onOverlayHidden(() => {
      setOverlayHidden(true);
    }).then((fn) => {
      unlistenHidden = fn;
    });

    void onWindowMaximized((maximized) => {
      setIsMaximized(maximized);
    }).then((fn) => {
      unlistenMaximized = fn;
    });

    void onIndexUpdated(() => {
      previewCacheRef.current.clear();
      void refreshStats();
      void runSearchRef.current(inputRef.current?.value ?? queryRef.current);
    }).then((fn) => {
      unlistenIndex = fn;
    });

    return () => {
      unlistenShown?.();
      unlistenHidden?.();
      unlistenIndex?.();
      unlistenMaximized?.();
    };
  }, [refreshStats, refreshSettings]);

  useEffect(() => {
    const trimmed = query.trimStart().toLowerCase();
    const isFtsQuery =
      trimmed.startsWith("fts:") || trimmed.startsWith("content:");
    if (!isFtsQuery) {
      void runSearch(query);
      return;
    }
    const timer = window.setTimeout(() => {
      void runSearch(query);
    }, FTS_QUERY_DEBOUNCE_MS);
    return () => window.clearTimeout(timer);
  }, [query, runSearch]);

  useEffect(() => {
    const el = itemRefs.current[selectedIndex];
    if (el) {
      el.scrollIntoView({ block: "nearest" });
    }
  }, [selectedIndex]);

  const previewQuery = selectedItem?.kind === "ai_session" ? query : "";

  useEffect(() => {
    if (!selectedItem || !showPreview) {
      if (!selectedItem) setPreview(null);
      return;
    }

    const cacheKey = `${selectedItem.path}|${selectedItem.kind}|${selectedItem.modifiedSecs}|${previewQuery}`;
    const cached = previewCacheRef.current.get(cacheKey);
    if (cached) {
      // Refresh LRU recency
      previewCacheRef.current.delete(cacheKey);
      previewCacheRef.current.set(cacheKey, cached);
      setPreview(cached);
      setPreviewLoading(false);
      return;
    }

    let cancelled = false;
    const timer = window.setTimeout(() => {
      setPreviewLoading(true);
      void getPreview(selectedItem.path, selectedItem.kind, previewQuery)
        .then((payload) => {
          if (cancelled) return;
          if (!payload.error) {
            previewCacheRef.current.set(cacheKey, payload);
            if (previewCacheRef.current.size > MAX_PREVIEW_CACHE) {
              const oldest = previewCacheRef.current.keys().next().value;
              if (oldest !== undefined) previewCacheRef.current.delete(oldest);
            }
          }
          setPreview(payload);
        })
        .finally(() => {
          if (!cancelled) {
            setPreviewLoading(false);
          }
        });
    }, PREVIEW_DEBOUNCE_MS);

    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [selectedItem, previewQuery, showPreview]);

  const copyArbitraryText = useCallback(
    (text: string, label: string) => {
      void navigator.clipboard
        .writeText(text)
        .then(() => showToast(label))
        .catch(() => showToast(msg.toastClipboardFailed));
    },
    [showToast, msg]
  );

  const handleAction = useCallback(
    async (action: DeveloperAction) => {
      if (!selectedItem) return;
      recordSearchHistory(query);
      setHistoryOpen(false);
      if (action === "record_copy") {
        const copyTarget =
          selectedItem.kind === "ai_session" && preview?.content
            ? preview.content
            : selectedItem.path;
        const copyLabel =
          selectedItem.kind === "ai_session" && preview?.content
            ? msg.toastCopiedChat
            : msg.toastCopiedPath;
        try {
          await navigator.clipboard.writeText(copyTarget);
          setCopied(true);
          if (copiedTimerRef.current !== null) {
            window.clearTimeout(copiedTimerRef.current);
          }
          copiedTimerRef.current = window.setTimeout(() => {
            copiedTimerRef.current = null;
            setCopied(false);
          }, 1400);
          await executeAction(selectedItem.path, "record_copy");
          showToast(copyLabel);
        } catch {
          showToast(msg.toastClipboardFailed);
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
        const resMsg = await executeAction(resolvedPath, action);
        showToast(resMsg);
        if (action === "open" || action === "ide" || action === "terminal") {
          window.setTimeout(() => {
            void hideWindow();
          }, 120);
        }
      } catch (err) {
        showToast(String(err));
      }
    },
    [selectedItem, preview, showToast, query, recordSearchHistory, msg]
  );

  const handleDirDrillDown = useCallback((entry: DirPreviewEntry) => {
    const next = entry.isDir
      ? `${entry.path.replace(/[\\/]+$/, "")}\\`
      : entry.path;
    setQuery(next);
    setSelectedIndex(0);
    setHistoryOpen(false);
    window.setTimeout(() => inputRef.current?.focus(), 0);
  }, []);

  const handleOpenPathDirect = useCallback(
    async (targetPath: string) => {
      try {
        const resMsg = await executeAction(targetPath, "open");
        showToast(resMsg);
        window.setTimeout(() => void hideWindow(), 120);
      } catch (err) {
        showToast(String(err));
      }
    },
    [showToast]
  );

  const applyFilterPrefix = useCallback(
    (prefix: string) => {
      const cleaned = query.replace(
        /^(fts:ai:|fts:doc:|fts:docs:|fts:|content:|f:|file:|p:|ai:|d:|folder:)\s*/i,
        ""
      );
      const next = prefix ? `${prefix} ${cleaned}`.trimStart() : cleaned;
      setQuery(next);
      setSelectedIndex(0);
      inputRef.current?.focus();
    },
    [query]
  );

  const activePrefix = useMemo(() => {
    const lower = query.trimStart().toLowerCase();
    if (lower.startsWith("fts:") || lower.startsWith("content:")) return "fts:";
    if (lower.startsWith("f:") || lower.startsWith("file:")) return "f:";
    if (lower.startsWith("p:")) return "p:";
    if (lower.startsWith("ai:")) return "ai:";
    return "";
  }, [query]);

  const handleToggleIndexMode = useCallback(() => {
    const isFull = stats?.indexMode === "full_disk";
    if (!isFull && !settingsSnapshot?.ntfsService.connected) {
      setHelpOpen(false);
      setSettingsOpen(true);
      void refreshSettings();
      showToast(msg.toastNeedNtfsService);
      return;
    }
    const nextMode = isFull ? "workspace" : "full_disk";
    void setIndexMode(nextMode)
      .then((snap) => {
        setSettingsSnapshot(snap);
        void refreshStats();
        showToast(
          nextMode === "full_disk"
            ? msg.toastSwitchedFullDisk
            : msg.toastSwitchedWorkspace
        );
      })
      .catch((err) => showToast(String(err)));
  }, [stats, settingsSnapshot, refreshSettings, refreshStats, showToast, msg]);

  const handleInputPaste = (e: ClipboardEvent<HTMLInputElement>) => {
    const pasted = e.clipboardData.getData("text");
    const cleaned = cleanPastedText(pasted);
    if (cleaned) {
      e.preventDefault();
      setQuery(cleaned);
      setSelectedIndex(0);
      showToast(msg.toastPastedCleaned);
    }
  };

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const keyLower = e.key.toLowerCase();

      if (e.key === "Escape") {
        e.preventDefault();
        if (historyOpen) {
          setHistoryOpen(false);
          window.setTimeout(() => inputRef.current?.focus(), 0);
        } else if (helpOpen) {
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
        showToast(msg.toastReindexing);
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
        const curIdx = scopeTabs.findIndex((t) => t.prefix === activePrefix);
        const dir = e.shiftKey ? -1 : 1;
        const nextTab =
          scopeTabs[(curIdx + dir + scopeTabs.length) % scopeTabs.length];
        applyFilterPrefix(nextTab.prefix);
        return;
      }

      if (e.key === "Tab") {
        const root = rootRef.current;
        if (!root) return;
        const focusables = Array.from(
          root.querySelectorAll<HTMLElement>(
            'input:not([disabled]), select:not([disabled]), button:not([disabled]), [role="tab"]:not([disabled]), [role="switch"]:not([disabled]), [role="radio"]:not([disabled])'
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
        if (e.key === "ArrowUp" && searchHistory.length > 0) {
          e.preventDefault();
          const nextIdx = Math.min(searchHistory.length - 1, historyCursor + 1);
          setHistoryCursor(nextIdx);
          setQuery(searchHistory[nextIdx]);
          setSelectedIndex(0);
          return;
        }
        if (e.key === "ArrowDown" && historyCursor >= 0) {
          e.preventDefault();
          const nextIdx = historyCursor - 1;
          setHistoryCursor(nextIdx);
          setQuery(nextIdx >= 0 ? searchHistory[nextIdx] : "");
          setSelectedIndex(0);
          return;
        }
        if (e.key >= "1" && e.key <= "9") {
          const idx = Number(e.key) - 1;
          const target = results[idx];
          if (target) {
            e.preventDefault();
            setSelectedIndex(idx);
            void executeAction(target.path, "open")
              .then((resMsg) => {
                showToast(resMsg);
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
          copyArbitraryText(selectedItem.name, msg.toastCopiedFilename);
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
    historyOpen,
    searchHistory,
    historyCursor,
    activePrefix,
    applyFilterPrefix,
    refreshSettings,
    showToast,
    scopeTabs,
    msg,
  ]);

  const handleOpenDirEntry = useCallback(
    (ent: DirPreviewEntry) => {
      void handleOpenPathDirect(ent.path);
    },
    [handleOpenPathDirect]
  );

  const setResultItemRef = useCallback(
    (idx: number, el: HTMLButtonElement | null) => {
      itemRefs.current[idx] = el;
    },
    []
  );

  const handleOpenSelected = useCallback(() => {
    void handleAction("open");
  }, [handleAction]);

  const previewLines = useMemo(() => {
    if (!preview?.content) return [];
    return preview.content.split(/\r?\n/).slice(0, 260);
  }, [preview]);

  const highlightedPreviewLines = useMemo(
    () =>
      previewLines.map((line) =>
        renderHighlightedLine(line, preview?.language ?? null)
      ),
    [previewLines, preview?.language]
  );

  // Shared preview reading body
  const renderPreviewBody = () => {
    if (previewLoading) {
      return (
        <p className="text-[13px]" style={{ color: "var(--text-muted)" }}>
          {msg.previewLoading}
        </p>
      );
    }
    if (preview?.error) {
      return (
        <p className="text-[13px] text-rose-600 dark:text-rose-400">
          {preview.error}
        </p>
      );
    }
    if (
      preview?.kind === "ai_session" &&
      preview.messages &&
      preview.messages.length > 0
    ) {
      return (
        <SessionPreview
          messages={preview.messages}
          toolSource={preview.toolSource}
          truncated={preview.truncated}
          highlightQuery={query}
          msg={msg}
          onCopyText={copyArbitraryText}
        />
      );
    }
    if (preview?.imageDataUrl && selectedItem) {
      return (
        <ImagePreview
          src={preview.imageDataUrl}
          name={selectedItem.name}
          ext={selectedItem.ext}
          sizeBytes={preview.sizeBytes}
          msg={msg}
        />
      );
    }
    if (preview?.dirEntries) {
      return (
        <DirectoryPreview
          entries={preview.dirEntries}
          truncated={preview.truncated}
          msg={msg}
          onDrillDown={handleDirDrillDown}
          onOpenEntry={handleOpenDirEntry}
        />
      );
    }
    if (preview?.binary) {
      return (
        <div className="h-full flex flex-col items-center justify-center text-center bg-precision-grid rounded-lg px-6">
          <p
            className="text-[14px] font-medium"
            style={{ color: "var(--text-primary)" }}
          >
            {preview.language === "image"
              ? msg.previewImageTooBig
              : msg.previewBinaryTitle}
          </p>
          <p className="mt-1 text-[13px]" style={{ color: "var(--text-muted)" }}>
            {msg.previewBinaryTip(formatBytes(preview.sizeBytes))}
          </p>
        </div>
      );
    }
    if (
      preview?.language === "markdown" &&
      mdRenderMode === "rendered" &&
      preview.content
    ) {
      return (
        <MarkdownPreview
          content={preview.content}
          truncated={preview.truncated}
          msg={msg}
          onCopyText={copyArbitraryText}
        />
      );
    }
    if (previewLines.length > 0) {
      return (
        <div
          className={`font-code text-[12.5px] leading-6 ${
            wrapLines ? "w-full" : "min-w-max"
          }`}
        >
          {highlightedPreviewLines.map((highlighted, i) => (
            <div key={i} className="flex">
              <span
                className="w-9 shrink-0 pr-3 text-right select-none"
                style={{ color: "var(--text-muted)", opacity: 0.7 }}
              >
                {i + 1}
              </span>
              <pre
                className={`flex-1 ${
                  wrapLines ? "whitespace-pre-wrap break-words" : "whitespace-pre"
                }`}
                style={{ color: "var(--text-primary)" }}
              >
                {highlighted}
              </pre>
            </div>
          ))}
          {preview?.truncated && (
            <p
              className="mt-3 pt-2 text-[12.5px]"
              style={{
                color: "var(--text-muted)",
                borderTop: "1px solid var(--border-hairline)",
              }}
            >
              {msg.previewTruncated64k}
            </p>
          )}
        </div>
      );
    }
    return (
      <p className="text-[13px]" style={{ color: "var(--text-muted)" }}>
        {msg.previewNone}
      </p>
    );
  };

  // Shared preview header extra toggles (Markdown source/render + Wrap toggle + Copy)
  const renderPreviewExtras = () => (
    <div className="shrink-0 flex items-center gap-2.5 text-[12px]">
      {preview?.language === "markdown" && previewLines.length > 0 && (
        <button
          type="button"
          onClick={() =>
            setMdRenderMode((m) => (m === "rendered" ? "source" : "rendered"))
          }
          className="ui-transition font-medium hover:opacity-80"
          style={{ color: "var(--accent)" }}
        >
          {mdRenderMode === "rendered" ? msg.mdShowSource : msg.mdShowRendered}
        </button>
      )}
      {selectedItem &&
        selectedItem.kind !== "ai_session" &&
        !preview?.imageDataUrl &&
        !preview?.dirEntries &&
        !(preview?.language === "markdown" && mdRenderMode === "rendered") &&
        previewLines.length > 0 && (
          <button
            type="button"
            onClick={() => setWrapLines((v) => !v)}
            className="ui-transition hover:opacity-80"
            style={{
              color: wrapLines ? "var(--accent)" : "var(--text-muted)",
            }}
          >
            {wrapLines ? msg.wrapOn : msg.wrapOff}
          </button>
        )}
      {selectedItem && (
        <button
          type="button"
          onClick={() => void handleAction("record_copy")}
          className="ui-transition inline-flex items-center gap-1 hover:opacity-80"
          style={{ color: copied ? "var(--accent)" : "var(--text-muted)" }}
        >
          {copied ? (
            <Check className="h-3.5 w-3.5" />
          ) : (
            <Copy className="h-3.5 w-3.5" />
          )}
          {copied
            ? msg.actionCopied
            : selectedItem.kind === "ai_session"
              ? msg.actionCopyChat
              : msg.actionCopyPath}
        </button>
      )}
    </div>
  );

  // Shared results list renderer (adapts row shape subtly per skin)
  const renderResultsList = () => {
    if (results.length === 0) {
      return (
        <div className="flex-1 flex flex-col items-center justify-center px-6 text-center bg-precision-grid">
          <p
            className="text-[14px] font-medium"
            style={{ color: "var(--text-primary)" }}
          >
            {stats?.indexing || (activePrefix === "fts:" && stats?.ftsIndexing)
              ? activePrefix === "fts:"
                ? msg.emptyFtsIndexing
                : msg.emptyWorkspaceIndexing
              : activePrefix === "fts:"
                ? msg.emptyFtsNoResult
                : activePrefix === "ai:"
                  ? msg.emptyAiNoResult
                  : msg.emptyGeneralNoResult}
          </p>
          <p
            className="mt-1.5 text-[12.5px]"
            style={{ color: "var(--text-muted)" }}
          >
            {activePrefix === "fts:" ? msg.emptyFtsTip : msg.emptyGeneralTip}
          </p>
        </div>
      );
    }

    return (
      <div className="flex-1 overflow-y-auto px-2 py-1.5 space-y-0.5">
        {results.map((item, idx) => (
          <ResultRow
            key={item.id}
            item={item}
            idx={idx}
            selected={idx === selectedIndex}
            highlightTerms={queryHighlightTerms}
            setRef={setResultItemRef}
            onSelect={setSelectedIndex}
            onOpen={handleOpenSelected}
          />
        ))}
      </div>
    );
  };

  // Shared Search History Dropdown
  const renderHistoryPopover = () =>
    historyOpen && searchHistory.length > 0 ? (
      <div
        className="absolute right-4 top-full z-40 mt-1.5 w-[350px] max-h-[250px] overflow-y-auto rounded-lg shadow-xl py-1"
        style={{
          backgroundColor: "var(--bg-surface)",
          border: "1px solid var(--border-strong)",
        }}
      >
        <div
          className="flex items-center justify-between px-3 py-1.5 text-[12px]"
          style={{
            color: "var(--text-muted)",
            borderBottom: "1px solid var(--border-hairline)",
          }}
        >
          <span>{msg.historyHint}</span>
          <button
            type="button"
            onClick={() => {
              setSearchHistory([]);
              setHistoryOpen(false);
              setHistoryCursor(-1);
              window.localStorage.removeItem(HISTORY_STORAGE_KEY);
            }}
            className="hover:opacity-80"
            style={{ color: "var(--accent)" }}
          >
            {msg.clearHistory}
          </button>
        </div>
        {searchHistory.map((h) => (
          <button
            key={h}
            type="button"
            onClick={() => {
              setQuery(h);
              setSelectedIndex(0);
              setHistoryOpen(false);
              inputRef.current?.focus();
            }}
            className="ui-transition w-full truncate px-3 py-1.5 text-left font-code text-[12.5px] hover:bg-[var(--bg-hover)]"
            style={{ color: "var(--text-primary)" }}
          >
            {h}
          </button>
        ))}
      </div>
    ) : null;

  // Shared Active Structured Filter Chips Row
  const renderFilterChipsRow = () =>
    filterChips.length > 0 ? (
      <div
        className="flex items-center gap-1.5 flex-wrap px-4 py-1.5"
        style={{
          backgroundColor: "var(--bg-chrome)",
          borderTop: "1px solid var(--border-hairline)",
        }}
      >
        {filterChips.map((chip, idx) => (
          <button
            key={`${chip.raw}-${idx}`}
            type="button"
            onClick={() => {
              setQuery((q) => removeQueryToken(q, chip.raw));
              setSelectedIndex(0);
              inputRef.current?.focus();
            }}
            title={msg.chipRemoveTitle(chip.raw)}
            className="ui-transition inline-flex items-center gap-1 rounded px-2 py-0.5 font-code text-[11.5px] hover:opacity-80"
            style={{
              backgroundColor: chip.negated
                ? "rgba(225, 29, 72, 0.12)"
                : "var(--accent-soft)",
              color: chip.negated ? "#e11d48" : "var(--accent)",
            }}
          >
            <span>{chip.label}</span>
            <X className="h-3 w-3" />
          </button>
        ))}
      </div>
    ) : null;

  const openActionLabel =
    selectedItem?.kind === "ai_session" ? msg.actionOpenChat : msg.actionOpen;

  const statusText = toast ? (
    <span style={{ color: "var(--accent)", fontWeight: 500 }}>{toast}</span>
  ) : stats ? (
    <span title={stats.roots.join("\n")}>
      {stats.indexing
        ? msg.statusIndexing
        : msg.statusSummary(
            stats.totalEntries,
            stats.sessionCount,
            stats.ftsEnabled,
            stats.ftsIndexing,
            stats.ftsDocCount,
            stats.lastIndexedMs
          )}
    </span>
  ) : null;

  return (
    <div
      ref={rootRef}
      className="workbench-shell relative flex flex-col h-screen w-screen overflow-hidden select-none"
      style={{
        backgroundColor: "var(--bg-canvas)",
        color: "var(--text-primary)",
        border: "1px solid var(--border-hairline)",
        boxShadow: "inset 0 1px 0 var(--specular-top)",
      }}
    >
      <DynamicBackground
        effect={appearance.dynamicBg}
        theme={resolvedTheme}
        paused={overlayHidden}
      />

      {/* Main Content Column */}
      <div className="relative z-10 flex-1 min-w-0 min-h-0 flex flex-col">
        {/* Top 2px precision scan rail */}
        <div
          className="h-[2px] w-full shrink-0 overflow-hidden"
          style={{ backgroundColor: "var(--border-hairline)" }}
        >
          {stats?.indexing || stats?.ftsIndexing ? (
            <div
              className="h-full w-1/3 scan-bar"
              style={{ backgroundColor: "var(--accent)" }}
            />
          ) : (
            <div
              className="h-full w-full opacity-50"
              style={{
                background:
                  "linear-gradient(90deg, var(--accent) 0%, transparent 45%)",
              }}
            />
          )}
        </div>

        {/* =================================================================
            SINGLE FUSED TOP COMMAND BAR
           ================================================================= */}
        <header
          data-tauri-drag-region
          className="relative shrink-0 h-[54px] px-4 flex items-center gap-2.5"
          style={{
            backgroundColor: "var(--bg-chrome)",
            borderBottom: "1px solid var(--border-hairline)",
          }}
        >
          {/* Left Brand Mark (theme-reactive Chevron Command SVG) */}
          <div
            data-tauri-drag-region
            title={`nasus-find (${shortcutLabel})`}
            className="shrink-0 h-6 w-6 rounded-md grid place-items-center cursor-grab"
          >
            <BrandMark size={21} />
          </div>

          {settingsOpen ? (
            <div
              data-tauri-drag-region
              className="flex-1 min-w-0 flex items-center gap-2.5"
            >
              <span
                className="pointer-events-none text-[14.5px] font-semibold tracking-[-0.01em]"
                style={{ color: "var(--text-primary)" }}
              >
                nasus-find
              </span>
              <span
                className="pointer-events-none text-[12.5px]"
                style={{ color: "var(--text-muted)" }}
              >
                · {msg.settingsTitle}
              </span>
            </div>
          ) : (
            <>
              <input
                ref={inputRef}
                type="text"
                value={query}
                onChange={(e) => {
                  setQuery(e.target.value);
                  setSelectedIndex(0);
                  setHistoryCursor(-1);
                }}
                onPaste={handleInputPaste}
                placeholder={msg.searchPlaceholder}
                aria-label={msg.searchAriaLabel}
                className="search-input flex-1 min-w-0 bg-transparent text-[15px] tracking-[-0.01em]"
                style={{ color: "var(--text-primary)" }}
                spellCheck={false}
                autoComplete="off"
              />

              {searchHistory.length > 0 && (
                <button
                  type="button"
                  onClick={() => setHistoryOpen((v) => !v)}
                  title={msg.historyTitle}
                  aria-label={msg.historyTitle}
                  className="ui-transition shrink-0 rounded-md p-1 hover:bg-[var(--bg-hover)]"
                  style={{
                    color: historyOpen ? "var(--accent)" : "var(--text-muted)",
                  }}
                >
                  <History className="h-3.5 w-3.5" />
                </button>
              )}

              {query && (
                <button
                  type="button"
                  onClick={() => {
                    setQuery("");
                    setSelectedIndex(0);
                    setHistoryCursor(-1);
                    inputRef.current?.focus();
                  }}
                  className="ui-transition shrink-0 text-[12px] hover:opacity-80"
                  style={{ color: "var(--text-muted)" }}
                >
                  {msg.clear}
                </button>
              )}

              {queryWarning && (
                <span className="shrink-0 text-[12px] text-amber-600 dark:text-amber-400">
                  {queryWarning}
                </span>
              )}

              <span
                className="shrink-0 font-code text-[12px]"
                style={{ color: "var(--text-muted)" }}
              >
                {formatElapsed(elapsedUs)}
              </span>

              {/* Inline Compact Scope Switcher */}
              <div
                role="tablist"
                aria-label="Scope"
                className="shrink-0 inline-flex items-center gap-0.5 p-0.5 rounded-[8px]"
                style={{
                  backgroundColor: "var(--bg-subtle)",
                  border: "1px solid var(--border-hairline)",
                }}
              >
                {scopeTabs.map((tab) => {
                  const active = activePrefix === tab.prefix;
                  return (
                    <button
                      key={tab.id}
                      role="tab"
                      aria-selected={active}
                      type="button"
                      onClick={() => applyFilterPrefix(tab.prefix)}
                      className="ui-transition px-2 py-1 text-[12px] rounded-[5px]"
                      style={{
                        backgroundColor: active
                          ? "var(--bg-selected)"
                          : "transparent",
                        color: active
                          ? "var(--text-primary)"
                          : "var(--text-muted)",
                        fontWeight: active ? 600 : 400,
                      }}
                    >
                      {tab.label}
                    </button>
                  );
                })}
              </div>
            </>
          )}

          {/* Right compact utility controls */}
          <div className="shrink-0 flex items-center gap-1">
            <button
              type="button"
              onClick={() => {
                void rebuildIndex();
                showToast(msg.toastReindexing);
              }}
              title={msg.reindexTooltip}
              aria-label={msg.reindexTooltip}
              className="ui-transition rounded-md p-1.5 hover:bg-[var(--bg-hover)]"
              style={{ color: "var(--text-muted)" }}
            >
              <RefreshCw
                className={`h-3.5 w-3.5 ${stats?.indexing ? "animate-spin" : ""}`}
                style={stats?.indexing ? { color: "var(--accent)" } : undefined}
              />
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
              title={msg.settingsTooltip}
              aria-label={msg.settingsTooltip}
              className="ui-transition rounded-md p-1.5 hover:bg-[var(--bg-hover)]"
              style={{
                color: settingsOpen ? "var(--accent)" : "var(--text-muted)",
              }}
            >
              <Settings className="h-4 w-4" />
            </button>
            <button
              type="button"
              onClick={() => {
                void toggleMaximize()
                  .then((next) => setIsMaximized((prev) => (typeof next === "boolean" ? next : !prev)))
                  .catch(() => {});
              }}
              title={msg.maximizeTooltip(isMaximized)}
              aria-label={msg.maximizeTooltip(isMaximized)}
              className="ui-transition rounded-md p-1.5 hover:bg-[var(--bg-hover)]"
              style={{ color: "var(--text-muted)" }}
            >
              {isMaximized ? (
                <Minimize2 className="h-3.5 w-3.5" />
              ) : (
                <Maximize2 className="h-3.5 w-3.5" />
              )}
            </button>
            <button
              type="button"
              onClick={() => void hideWindow()}
              title={msg.hideTooltip}
              aria-label={msg.hideTooltip}
              className="ui-transition rounded-md p-1.5 hover:bg-[var(--bg-hover)]"
              style={{ color: "var(--text-muted)" }}
            >
              <X className="h-4 w-4" />
            </button>
          </div>

          {renderHistoryPopover()}
        </header>

        {!settingsOpen && renderFilterChipsRow()}

        {/* =================================================================
            MAIN STAGE (Settings Panel OR Dual-Pane Results + Preview)
           ================================================================= */}
        {settingsOpen ? (
          <Suspense
            fallback={
              <main
                className="flex-1 min-h-0 flex items-center justify-center text-[13px]"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  color: "var(--text-muted)",
                }}
              >
                {msg.previewLoading}
              </main>
            }
          >
            <SettingsPanel
              snapshot={settingsSnapshot}
              appearance={appearance}
              msg={msg}
              onAppearanceChange={updateAppearance}
              onChange={(next) => {
                setSettingsSnapshot(next);
                if (next.config.shortcut) {
                  setShortcutLabel(next.config.shortcut);
                }
                void refreshStats();
              }}
              onClose={() => {
                setSettingsOpen(false);
                window.setTimeout(() => inputRef.current?.focus(), 0);
              }}
              onToast={showToast}
            />
          </Suspense>
        ) : (
          <main ref={mainRef} className="flex-1 min-h-0 flex">
            {/* Left Results Pane */}
            <section
              className="flex flex-col min-h-0 shrink-0"
              style={{
                width: showPreview ? `${leftWidthPct}%` : "100%",
                backgroundColor: "var(--bg-shell)",
              }}
            >
              {/* Compact List Sub-header */}
              <div
                className="shrink-0 flex items-center justify-between text-[11.5px] px-3.5 pt-2.5 pb-1"
                style={{ color: "var(--text-muted)" }}
              >
                <span>
                  {msg.resultsListHeader(results.length, activePrefix === "fts:")}
                </span>
                <span>{msg.sortHint(activePrefix === "fts:")}</span>
              </div>

              {renderResultsList()}
            </section>

            {/* Draggable Split Divider + Right Instant Preview Stage */}
            {showPreview && (
              <>
                <div
                  role="separator"
                  aria-orientation="vertical"
                  aria-label="Resize split pane"
                  onPointerDown={(e) => {
                    e.preventDefault();
                    setDraggingSplit(true);
                  }}
                  onDoubleClick={() => setLeftWidthPct(DEFAULT_SPLIT_PCT)}
                  className="w-[5px] -mx-[2px] z-10 shrink-0 cursor-col-resize flex justify-center"
                >
                  <div
                    className="w-[1px] h-full ui-transition"
                    style={{
                      backgroundColor: draggingSplit
                        ? "var(--accent)"
                        : "var(--border-hairline)",
                    }}
                  />
                </div>

                <section
                  className="flex-1 min-w-0 flex flex-col min-h-0"
                  style={{ backgroundColor: "var(--bg-surface)" }}
                >
                  {selectedItem ? (
                    <>
                      {/* Slim 40px 1-line breadcrumb preview header */}
                      <div
                        className="shrink-0 h-[40px] px-4 flex items-center justify-between gap-3"
                        style={{
                          borderBottom: "1px solid var(--border-hairline)",
                        }}
                      >
                        <div className="min-w-0 flex items-baseline gap-2 truncate">
                          <h2
                            className="truncate text-[13px] font-semibold"
                            style={{ color: "var(--text-primary)" }}
                          >
                            {selectedItem.name}
                          </h2>
                          <span
                            className="truncate text-[12px] select-text"
                            style={{ color: "var(--text-muted)" }}
                          >
                            {selectedItem.kind === "ai_session" &&
                            (selectedItem.workspaceDir ||
                              preview?.workspaceDir)
                              ? selectedItem.workspaceDir ||
                                preview?.workspaceDir
                              : selectedItem.parentDir}
                          </span>
                        </div>
                        {renderPreviewExtras()}
                      </div>

                      {/* Open Preview Reading Canvas */}
                      <div
                        tabIndex={-1}
                        className="flex-1 min-h-0 overflow-auto px-5 py-4 select-text"
                      >
                        {renderPreviewBody()}
                      </div>
                    </>
                  ) : (
                    <div className="flex-1 flex flex-col items-center justify-center px-6 text-center bg-precision-grid">
                      <p
                        className="text-[14px] font-medium"
                        style={{ color: "var(--text-primary)" }}
                      >
                        {msg.previewEmptyTitle}
                      </p>
                      <p
                        className="mt-1 text-[12.5px]"
                        style={{ color: "var(--text-muted)" }}
                      >
                        {msg.previewEmptyTip}
                      </p>
                    </div>
                  )}
                </section>
              </>
            )}
          </main>
        )}

        {/* =================================================================
            BOTTOM ACTION & STATUS BAR
           ================================================================= */}
        <footer
          className="shrink-0 h-[40px] px-3.5 flex items-center justify-between text-[12px]"
          style={{
            backgroundColor: "var(--bg-chrome)",
            borderTop: "1px solid var(--border-hairline)",
            color: "var(--text-muted)",
          }}
        >
          <div className="min-w-0 flex items-center gap-2.5 truncate">
            <button
              type="button"
              onClick={handleToggleIndexMode}
              title={msg.modeToggleTitle}
              className="ui-transition shrink-0 font-medium hover:opacity-80"
              style={{
                color:
                  stats?.indexMode === "full_disk"
                    ? "var(--accent)"
                    : "var(--text-secondary)",
              }}
            >
              {stats?.indexMode === "full_disk"
                ? msg.modeFullDisk
                : msg.modeWorkspace}
            </button>
            <span>·</span>
            <span className="truncate">{statusText}</span>
            <span>·</span>
            <button
              type="button"
              onClick={() => setHelpOpen((v) => !v)}
              className="ui-transition shrink-0 hover:opacity-80"
              style={{ color: "var(--text-muted)" }}
            >
              {msg.footerSyntaxShort}
            </button>
          </div>

          {!settingsOpen && selectedItem ? (
            <div className="shrink-0 flex items-center gap-3 pl-3">
              <button
                type="button"
                onClick={() => void handleAction("ide")}
                className="ui-transition inline-flex items-center gap-1.5 hover:opacity-80"
                style={{ color: "var(--text-secondary)" }}
              >
                <Code2 className="h-3.5 w-3.5" style={{ color: "var(--text-muted)" }} />
                <span>{msg.actionIde}</span>
                <span className="kbd-chip">Ctrl+E</span>
              </button>
              <button
                type="button"
                onClick={() => void handleAction("terminal")}
                className="ui-transition inline-flex items-center gap-1.5 hover:opacity-80"
                style={{ color: "var(--text-secondary)" }}
              >
                <Terminal className="h-3.5 w-3.5" style={{ color: "var(--text-muted)" }} />
                <span>{msg.actionTerminal}</span>
                <span className="kbd-chip">Ctrl+T</span>
              </button>
              <button
                type="button"
                onClick={() => void handleAction("reveal")}
                className="ui-transition inline-flex items-center gap-1.5 hover:opacity-80"
                style={{ color: "var(--text-secondary)" }}
              >
                <FolderOpen className="h-3.5 w-3.5" style={{ color: "var(--text-muted)" }} />
                <span>{msg.actionReveal}</span>
                <span className="kbd-chip">Ctrl+O</span>
              </button>
              <button
                ref={openBtnRef}
                type="button"
                onClick={() => void handleAction("open")}
                className="ui-transition inline-flex items-center gap-1.5 px-2.5 py-1 rounded-[6px] text-[12.5px] font-medium hover:opacity-90"
                style={{
                  backgroundColor: "var(--accent-soft)",
                  border: "1px solid var(--accent-line)",
                  color: "var(--accent)",
                }}
              >
                <ExternalLink className="h-3.5 w-3.5" />
                <span>{openActionLabel}</span>
                <span className="font-code text-[11px]">↵</span>
              </button>
            </div>
          ) : (
            <div className="shrink-0 pl-3 font-code text-[11.5px]">
              {shortcutLabel}
            </div>
          )}
        </footer>
      </div>

      {helpOpen && (
        <Suspense fallback={null}>
          <SyntaxHelpModal
            msg={msg}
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
        </Suspense>
      )}
    </div>
  );
}

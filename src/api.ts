import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  DeveloperAction,
  EngineStats,
  ItemKind,
  PreviewPayload,
  SearchResponse,
  SearchResult,
  SettingsSnapshot,
} from "./types";

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && Boolean(window.__TAURI_INTERNALS__);
}

const PREVIEW_DEMO_ITEMS: SearchResult[] = [
  {
    id: "D:\\projects\\nasus-find",
    name: "nasus-find",
    path: "D:\\projects\\nasus-find",
    parentDir: "D:\\projects",
    ext: null,
    kind: "project",
    sizeBytes: 0,
    modifiedSecs: Math.floor(Date.now() / 1000) - 120,
    score: 980,
    matchReason: "Git 仓库",
    subtitle: "Git 仓库",
    workspaceDir: null,
  },
  {
    id: "demo-ai-session-1",
    name: "如何优化百万级文件索引内存占用？",
    path: "C:\\Users\\demo\\.gemini\\antigravity-cli\\brain\\demo-1\\.system_generated\\logs\\transcript.jsonl",
    parentDir: "D:\\projects\\nasus-find",
    ext: null,
    kind: "ai_session",
    sizeBytes: 18420,
    modifiedSecs: Math.floor(Date.now() / 1000) - 240,
    score: 910,
    matchReason: "对话标题",
    subtitle: "Antigravity",
    workspaceDir: "D:\\projects\\nasus-find",
  },
  {
    id: "D:\\projects\\nasus-find\\crates\\core\\src\\matcher.rs",
    name: "matcher.rs",
    path: "D:\\projects\\nasus-find\\crates\\core\\src\\matcher.rs",
    parentDir: "D:\\projects\\nasus-find\\crates\\core\\src",
    ext: "rs",
    kind: "file",
    sizeBytes: 6420,
    modifiedSecs: Math.floor(Date.now() / 1000) - 300,
    score: 860,
    matchReason: "文件名",
    subtitle: null,
    workspaceDir: null,
  },
  {
    id: "D:\\projects\\demo\\UserService.java",
    name: "UserService.java",
    path: "D:\\projects\\demo\\UserService.java",
    parentDir: "D:\\projects\\demo",
    ext: "java",
    kind: "file",
    sizeBytes: 4210,
    modifiedSecs: Math.floor(Date.now() / 1000) - 3600,
    score: 720,
    matchReason: "驼峰缩写",
    subtitle: null,
    workspaceDir: null,
  },
];

export async function searchItems(query: string, limit = 40): Promise<SearchResponse> {
  if (!isTauriRuntime()) {
    const raw = query.trim().toLowerCase();
    const onlyAi = raw.startsWith("ai:");
    const onlyProj = raw.startsWith("p:");
    const onlyFile = raw.startsWith("f:");
    const term = raw.replace(/^(ai:|p:|f:|d:)\s*/, "");

    const filtered = PREVIEW_DEMO_ITEMS.filter((i) => {
      if (onlyAi && i.kind !== "ai_session") return false;
      if (onlyProj && i.kind !== "project") return false;
      if (onlyFile && i.kind !== "file") return false;
      if (!term) return true;
      return (
        i.name.toLowerCase().includes(term) ||
        i.path.toLowerCase().includes(term) ||
        (i.subtitle ?? "").toLowerCase().includes(term)
      );
    });

    return {
      items: filtered.slice(0, limit),
      totalIndexed: PREVIEW_DEMO_ITEMS.length,
      elapsedUs: 380,
      activeFilter: onlyAi ? "ai:" : onlyProj ? "p:" : onlyFile ? "f:" : "all",
      queryWarning: null,
    };
  }
  return invoke<SearchResponse>("search_items", { query, limit });
}

export async function getPreview(path: string, kind?: ItemKind): Promise<PreviewPayload> {
  if (!isTauriRuntime()) {
    if (kind === "ai_session" || path.endsWith("transcript.jsonl")) {
      return {
        path,
        kind: "ai_session",
        content: "[用户]\n如何优化百万级文件索引内存占用？\n\n[助手]\n使用 parent_id 树压缩与连续字节池（String Arena）。",
        language: "ai_session",
        truncated: false,
        binary: false,
        sizeBytes: 18420,
        modifiedSecs: Math.floor(Date.now() / 1000) - 240,
        error: null,
        toolSource: "Antigravity",
        workspaceDir: "D:\\projects\\nasus-find",
        messages: [
          {
            role: "user",
            content: "如何优化百万级文件索引内存占用？",
            timestamp: "2026-12-30T19:38:10Z",
          },
          {
            role: "assistant",
            content:
              "可以用 parent_id 替代重复绝对路径，再把所有文件名拍平到连续字节池（String Arena）：\n\n```rust\npub struct CompactEntry {\n    pub parent_id: u32,\n    pub name_offset: u32,\n    pub name_len: u16,\n}\n```\n\n100 万条记录可压至 60--100 MB 以内。",
            timestamp: "2026-12-30T19:38:18Z",
          },
        ],
      };
    }

    return {
      path,
      kind: path.endsWith("nasus-find") ? "project" : "file",
      content: `// Browser preview mode (Tauri desktop runtime will read real files)\n// Target: ${path}\n\npub fn score_entry(query: &str) -> i32 {\n    // Pinyin initials + CamelCase + Path + Frecency\n    1000\n}\n`,
      language: "rust",
      truncated: false,
      binary: false,
      sizeBytes: 6420,
      modifiedSecs: Math.floor(Date.now() / 1000) - 120,
      error: null,
      messages: null,
      toolSource: null,
      workspaceDir: null,
    };
  }
  return invoke<PreviewPayload>("get_preview", { path, kind: kind ?? null });
}

export async function getEngineStats(): Promise<EngineStats> {
  if (!isTauriRuntime()) {
    return {
      totalEntries: PREVIEW_DEMO_ITEMS.length,
      fileCount: 2,
      directoryCount: 0,
      projectCount: 1,
      sessionCount: 1,
      roots: ["D:\\projects"],
      indexing: false,
      lastIndexedMs: 42,
    };
  }
  return invoke<EngineStats>("get_engine_stats");
}

export async function getActiveShortcut(): Promise<string> {
  if (!isTauriRuntime()) {
    return "Alt+Space";
  }
  return invoke<string>("get_active_shortcut");
}

export async function hideWindow(): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }
  await invoke("hide_window");
}

export async function rebuildIndex(): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }
  await invoke("rebuild_index");
}

export async function executeAction(path: string, action: DeveloperAction): Promise<string> {
  if (!isTauriRuntime()) {
    return `预览模式：已模拟执行 ${action}`;
  }
  return invoke<string>("execute_action", { path, action });
}

let demoSettings: SettingsSnapshot = {
  config: {
    scanRoots: [
      "D:\\projects",
      "C:\\Users\\demo\\Desktop",
      "C:\\Users\\demo\\Documents",
    ],
    enableAiSessions: true,
  },
  configDir: "C:\\Users\\demo\\AppData\\Roaming\\nasus-find",
  frecencyCount: 12,
};

export async function getSettingsSnapshot(): Promise<SettingsSnapshot> {
  if (!isTauriRuntime()) {
    return {
      ...demoSettings,
      config: { ...demoSettings.config, scanRoots: [...demoSettings.config.scanRoots] },
    };
  }
  return invoke<SettingsSnapshot>("get_settings_snapshot");
}

export async function addScanRoot(path: string): Promise<SettingsSnapshot> {
  if (!isTauriRuntime()) {
    const trimmed = path.trim();
    if (!trimmed) throw new Error("请输入有效的目录路径");
    if (!demoSettings.config.scanRoots.includes(trimmed)) {
      demoSettings.config.scanRoots = [...demoSettings.config.scanRoots, trimmed];
    }
    return getSettingsSnapshot();
  }
  return invoke<SettingsSnapshot>("add_scan_root", { path });
}

export async function removeScanRoot(path: string): Promise<SettingsSnapshot> {
  if (!isTauriRuntime()) {
    demoSettings.config.scanRoots = demoSettings.config.scanRoots.filter((r) => r !== path);
    return getSettingsSnapshot();
  }
  return invoke<SettingsSnapshot>("remove_scan_root", { path });
}

export async function resetScanRoots(): Promise<SettingsSnapshot> {
  if (!isTauriRuntime()) {
    demoSettings.config.scanRoots = [
      "D:\\projects",
      "C:\\Users\\demo\\Desktop",
      "C:\\Users\\demo\\Documents",
    ];
    return getSettingsSnapshot();
  }
  return invoke<SettingsSnapshot>("reset_scan_roots");
}

export async function setAiSessionsEnabled(enabled: boolean): Promise<SettingsSnapshot> {
  if (!isTauriRuntime()) {
    demoSettings.config.enableAiSessions = enabled;
    return getSettingsSnapshot();
  }
  return invoke<SettingsSnapshot>("set_ai_sessions_enabled", { enabled });
}

export async function clearFrecencyHistory(): Promise<SettingsSnapshot> {
  if (!isTauriRuntime()) {
    demoSettings.frecencyCount = 0;
    return getSettingsSnapshot();
  }
  return invoke<SettingsSnapshot>("clear_frecency_history");
}

export async function pickDirectory(): Promise<string | null> {
  if (!isTauriRuntime()) {
    return "D:\\workspace";
  }
  return invoke<string | null>("pick_directory");
}

export async function onOverlayShown(cb: () => void): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen("overlay-shown", () => cb());
}

export async function onIndexUpdated(cb: () => void): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen("index-updated", () => cb());
}

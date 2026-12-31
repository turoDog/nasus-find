import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  DeveloperAction,
  EngineStats,
  IndexMode,
  ItemKind,
  NtfsServiceSnapshot,
  PreferredIde,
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
    id: "D:\\projects\\nasus-find\\docs\\architecture.md",
    name: "architecture.md",
    path: "D:\\projects\\nasus-find\\docs\\architecture.md",
    parentDir: "D:\\projects\\nasus-find\\docs",
    ext: "md",
    kind: "file",
    sizeBytes: 3840,
    modifiedSecs: Math.floor(Date.now() / 1000) - 180,
    score: 940,
    matchReason: "文件名",
    subtitle: "知识库",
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
    id: "D:\\projects\\nasus-find\\assets\\brand-lens.svg",
    name: "brand-lens.svg",
    path: "D:\\projects\\nasus-find\\assets\\brand-lens.svg",
    parentDir: "D:\\projects\\nasus-find\\assets",
    ext: "svg",
    kind: "file",
    sizeBytes: 1280,
    modifiedSecs: Math.floor(Date.now() / 1000) - 900,
    score: 790,
    matchReason: "图片文件",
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

const PREVIEW_FTS_DEMO_ITEMS: SearchResult[] = [
  {
    id: "demo-ai-session-1",
    name: "如何优化百万级文件索引内存占用？",
    path: "C:\\Users\\demo\\.gemini\\antigravity-cli\\brain\\demo-1\\.system_generated\\logs\\transcript.jsonl",
    parentDir: "D:\\projects\\nasus-find",
    ext: null,
    kind: "ai_session",
    sizeBytes: 18420,
    modifiedSecs: Math.floor(Date.now() / 1000) - 240,
    score: 960,
    matchReason: "全文对话",
    subtitle: "Antigravity",
    workspaceDir: "D:\\projects\\nasus-find",
    snippet: [
      { text: "…使用 parent_id 树压缩与连续字节池（", hit: false },
      { text: "String Arena", hit: true },
      { text: "），100 万条记录常驻 ", hit: false },
      { text: "内存", hit: true },
      { text: " 可压至 60 MB 以内…", hit: false },
    ],
  },
  {
    id: "D:\\projects\\nasus-find\\docs\\architecture.md",
    name: "architecture.md",
    path: "D:\\projects\\nasus-find\\docs\\architecture.md",
    parentDir: "D:\\projects\\nasus-find\\docs",
    ext: "md",
    kind: "file",
    sizeBytes: 3840,
    modifiedSecs: Math.floor(Date.now() / 1000) - 180,
    score: 890,
    matchReason: "正文命中",
    subtitle: "知识库",
    workspaceDir: null,
    snippet: [
      { text: "…MVP 2 锁定 ", hit: false },
      { text: "Tantivy", hit: true },
      { text: " + CJK Bigram 分词、15 MB 写缓冲用完即释，专注 AI 长对话与知识目录", hit: false },
      { text: "全文检索", hit: true },
      { text: "…", hit: false },
    ],
  },
];

export async function searchItems(query: string, limit = 40): Promise<SearchResponse> {
  if (!isTauriRuntime()) {
    const raw = query.trim().toLowerCase();
    const isFts = raw.startsWith("fts:") || raw.startsWith("content:");
    if (isFts) {
      if (!demoSettings.config.enableFts) {
        return {
          items: [],
          totalIndexed: 0,
          elapsedUs: 120,
          activeFilter: "fts:",
          queryWarning: "全文正文检索已在设置中关闭",
        };
      }
      const ftsBody = raw.replace(/^(fts:ai:|fts:doc:|fts:|content:)\s*/, "");
      const aiOnly = raw.startsWith("fts:ai:");
      const docOnly = raw.startsWith("fts:doc:");
      const items = PREVIEW_FTS_DEMO_ITEMS.filter((i) => {
        if (aiOnly && i.kind !== "ai_session") return false;
        if (docOnly && i.kind !== "file") return false;
        if (!ftsBody) return true;
        const joinedSnippet = (i.snippet ?? []).map((p) => p.text).join("").toLowerCase();
        return (
          i.name.toLowerCase().includes(ftsBody) ||
          joinedSnippet.includes(ftsBody) ||
          i.path.toLowerCase().includes(ftsBody)
        );
      });
      return {
        items: items.slice(0, limit),
        totalIndexed: PREVIEW_FTS_DEMO_ITEMS.length,
        elapsedUs: 640,
        activeFilter: "fts:",
        queryWarning: null,
      };
    }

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

export async function getPreview(
  path: string,
  kind?: ItemKind,
  query?: string
): Promise<PreviewPayload> {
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

    if (path.endsWith(".svg")) {
      const svg =
        '<svg xmlns="http://www.w3.org/2000/svg" width="320" height="200" viewBox="0 0 320 200"><rect width="320" height="200" rx="18" fill="#0f172a"/><circle cx="144" cy="96" r="46" fill="none" stroke="#38bdf8" stroke-width="10"/><line x1="178" y1="130" x2="216" y2="168" stroke="#0066ff" stroke-width="12" stroke-linecap="round"/><circle cx="144" cy="96" r="14" fill="#38bdf8" opacity="0.25"/></svg>';
      return {
        path,
        kind: "file",
        content: null,
        language: "image",
        truncated: false,
        binary: false,
        sizeBytes: 1280,
        modifiedSecs: Math.floor(Date.now() / 1000) - 900,
        error: null,
        messages: null,
        toolSource: null,
        workspaceDir: null,
        imageDataUrl: `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`,
        dirEntries: null,
      };
    }

    if (path.endsWith(".md")) {
      return {
        path,
        kind: "file",
        content:
          "# nasus-find 架构设计\n\n> 极速本地开发搜索工作台 -- 纯 Rust 紧凑索引 + 零 UAC 默认体验。\n\n## 核心指标\n\n- **102 万节点内存**：实测 `60.90 MB`（32 B 紧凑节点 + String Arena）\n- **击键延迟**：精确文件名 `1.92 ms`、中文拼音 `3.63 ms`\n\n```rust\npub struct CompactNode {\n    pub size_bytes: u64,\n    pub parent_id: u32,\n}\n```\n",
        language: "markdown",
        truncated: false,
        binary: false,
        sizeBytes: 3840,
        modifiedSecs: Math.floor(Date.now() / 1000) - 180,
        error: null,
        messages: null,
        toolSource: null,
        workspaceDir: null,
        imageDataUrl: null,
        dirEntries: null,
      };
    }

    if (kind === "project" || kind === "directory" || path.endsWith("nasus-find")) {
      return {
        path,
        kind: "project",
        content: "[DIR]  crates/\n[DIR]  docs/\n[DIR]  src/\n[FILE] Cargo.toml\n[FILE] README.md",
        language: "directory",
        truncated: false,
        binary: false,
        sizeBytes: 0,
        modifiedSecs: Math.floor(Date.now() / 1000) - 120,
        error: null,
        messages: null,
        toolSource: null,
        workspaceDir: null,
        imageDataUrl: null,
        dirEntries: [
          { name: "crates", path: `${path}\\crates`, isDir: true, sizeBytes: 0, ext: null },
          { name: "docs", path: `${path}\\docs`, isDir: true, sizeBytes: 0, ext: null },
          { name: "src", path: `${path}\\src`, isDir: true, sizeBytes: 0, ext: null },
          { name: "Cargo.toml", path: `${path}\\Cargo.toml`, isDir: false, sizeBytes: 512, ext: "toml" },
          { name: "README.md", path: `${path}\\README.md`, isDir: false, sizeBytes: 4280, ext: "md" },
        ],
      };
    }

    return {
      path,
      kind: "file",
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
      imageDataUrl: null,
      dirEntries: null,
    };
  }
  return invoke<PreviewPayload>("get_preview", {
    path,
    kind: kind ?? null,
    query: query && query.trim() ? query : null,
  });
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
      indexMode: demoSettings.config.indexMode,
      ntfsConnected: false,
      ftsEnabled: demoSettings.config.enableFts,
      ftsDocCount: demoSettings.ftsDocCount,
      ftsIndexing: false,
      ftsLastIndexedMs: 185,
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
    indexMode: "workspace",
    fullDiskVolumes: [],
    shortcut: "Alt+Space",
    preferredIde: "auto",
    hideOnBlur: true,
    launchAtStartup: false,
    enableFts: true,
    knowledgeRoots: ["D:\\projects\\nasus-find\\docs"],
  },
  configDir: "C:\\Users\\demo\\AppData\\Roaming\\nasus-find",
  frecencyCount: 12,
  ntfsService: {
    connected: false,
    serviceVersion: null,
    volumes: [],
    binaryFound: true,
    message: "NTFS 全盘服务未运行（当前自动使用零 UAC 工作区模式）",
  },
  ftsDocCount: 48,
  ftsIndexDir: "C:\\Users\\demo\\AppData\\Roaming\\nasus-find\\fts-index",
  ftsIndexBytes: 4_820_000,
  ftsIndexing: false,
};

export async function getSettingsSnapshot(): Promise<SettingsSnapshot> {
  if (!isTauriRuntime()) {
    return {
      ...demoSettings,
      config: {
        ...demoSettings.config,
        scanRoots: [...demoSettings.config.scanRoots],
        knowledgeRoots: [...demoSettings.config.knowledgeRoots],
      },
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

export async function setFtsEnabled(enabled: boolean): Promise<SettingsSnapshot> {
  if (!isTauriRuntime()) {
    demoSettings.config.enableFts = enabled;
    return getSettingsSnapshot();
  }
  return invoke<SettingsSnapshot>("set_fts_enabled", { enabled });
}

export async function addKnowledgeRoot(path: string): Promise<SettingsSnapshot> {
  if (!isTauriRuntime()) {
    const trimmed = path.trim();
    if (!trimmed) throw new Error("请输入有效的知识库目录路径");
    if (!demoSettings.config.knowledgeRoots.includes(trimmed)) {
      demoSettings.config.knowledgeRoots = [...demoSettings.config.knowledgeRoots, trimmed];
    }
    return getSettingsSnapshot();
  }
  return invoke<SettingsSnapshot>("add_knowledge_root", { path });
}

export async function removeKnowledgeRoot(path: string): Promise<SettingsSnapshot> {
  if (!isTauriRuntime()) {
    demoSettings.config.knowledgeRoots = demoSettings.config.knowledgeRoots.filter((r) => r !== path);
    return getSettingsSnapshot();
  }
  return invoke<SettingsSnapshot>("remove_knowledge_root", { path });
}

export async function rebuildFtsIndex(): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }
  await invoke("rebuild_fts_index");
}

export async function setIndexMode(mode: IndexMode): Promise<SettingsSnapshot> {
  if (!isTauriRuntime()) {
    demoSettings.config.indexMode = mode;
    return getSettingsSnapshot();
  }
  return invoke<SettingsSnapshot>("set_index_mode", { mode });
}

export async function getNtfsServiceStatus(): Promise<NtfsServiceSnapshot> {
  if (!isTauriRuntime()) {
    return { ...demoSettings.ntfsService };
  }
  return invoke<NtfsServiceSnapshot>("get_ntfs_service_status");
}

export async function installNtfsService(): Promise<string> {
  if (!isTauriRuntime()) {
    return "预览模式：需在桌面端点击安装独立 NTFS 服务";
  }
  return invoke<string>("install_ntfs_service");
}

export async function setShortcut(shortcut: string): Promise<SettingsSnapshot> {
  if (!isTauriRuntime()) {
    demoSettings.config.shortcut = shortcut;
    return getSettingsSnapshot();
  }
  return invoke<SettingsSnapshot>("set_shortcut", { shortcut });
}

export async function setPreferredIde(ide: PreferredIde): Promise<SettingsSnapshot> {
  if (!isTauriRuntime()) {
    demoSettings.config.preferredIde = ide;
    return getSettingsSnapshot();
  }
  return invoke<SettingsSnapshot>("set_preferred_ide", { ide });
}

export async function setHideOnBlur(enabled: boolean): Promise<SettingsSnapshot> {
  if (!isTauriRuntime()) {
    demoSettings.config.hideOnBlur = enabled;
    return getSettingsSnapshot();
  }
  return invoke<SettingsSnapshot>("set_hide_on_blur", { enabled });
}

export async function setLaunchAtStartup(enabled: boolean): Promise<SettingsSnapshot> {
  if (!isTauriRuntime()) {
    demoSettings.config.launchAtStartup = enabled;
    return getSettingsSnapshot();
  }
  return invoke<SettingsSnapshot>("set_launch_at_startup", { enabled });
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

export async function onOverlayHidden(cb: () => void): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen("overlay-hidden", () => cb());
}

export async function onIndexUpdated(cb: () => void): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen("index-updated", () => cb());
}

export async function isWindowMaximized(): Promise<boolean> {
  if (!isTauriRuntime()) {
    return false;
  }
  return invoke<boolean>("is_window_maximized");
}

export async function toggleMaximize(): Promise<boolean> {
  if (!isTauriRuntime()) {
    return false;
  }
  return invoke<boolean>("toggle_maximize");
}

export async function onWindowMaximized(
  cb: (maximized: boolean) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<boolean>("window-maximized", (event) => cb(Boolean(event.payload)));
}

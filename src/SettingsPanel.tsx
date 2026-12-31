import { useState, type FormEvent } from "react";
import {
  ArrowLeft,
  BookOpen,
  Folder,
  FolderPlus,
  HardDrive,
  RefreshCw,
  RotateCcw,
  ShieldCheck,
  Trash2,
} from "lucide-react";
import {
  addKnowledgeRoot,
  addScanRoot,
  clearFrecencyHistory,
  getSettingsSnapshot,
  installNtfsService,
  pickDirectory,
  rebuildFtsIndex,
  removeKnowledgeRoot,
  removeScanRoot,
  resetScanRoots,
  setAiSessionsEnabled,
  setFtsEnabled,
  setHideOnBlur,
  setIndexMode,
  setLaunchAtStartup,
  setPreferredIde,
  setShortcut,
} from "./api";
import type { IndexMode, PreferredIde, SettingsSnapshot } from "./types";

const SHORTCUT_PRESETS = [
  "Alt+Space",
  "Ctrl+Shift+Space",
  "Ctrl+Alt+Space",
  "Alt+Q",
  "Ctrl+Alt+F",
];

const IDE_OPTIONS: Array<{ id: PreferredIde; label: string }> = [
  { id: "auto", label: "自动检测" },
  { id: "cursor", label: "Cursor" },
  { id: "vscode", label: "VS Code" },
  { id: "idea", label: "IDEA" },
];

function formatIndexBytes(bytes: number): string {
  if (bytes <= 0) return "0 KB";
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function SettingsPanel({
  snapshot,
  onChange,
  onClose,
  onToast,
}: {
  snapshot: SettingsSnapshot | null;
  onChange: (next: SettingsSnapshot) => void;
  onClose: () => void;
  onToast: (msg: string) => void;
}) {
  const [newPath, setNewPath] = useState("");
  const [newKnowledgePath, setNewKnowledgePath] = useState("");
  const [busy, setBusy] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [ftsErrorMsg, setFtsErrorMsg] = useState<string | null>(null);

  const handleAdd = async (e?: FormEvent) => {
    e?.preventDefault();
    const trimmed = newPath.trim();
    if (!trimmed) {
      setErrorMsg("请输入或选择目录路径");
      return;
    }
    setBusy(true);
    setErrorMsg(null);
    try {
      const next = await addScanRoot(trimmed);
      onChange(next);
      setNewPath("");
      onToast("已添加索引目录，正在后台刷新索引");
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handlePick = async () => {
    setErrorMsg(null);
    try {
      const chosen = await pickDirectory();
      if (chosen) {
        setNewPath(chosen);
      }
    } catch (err) {
      setErrorMsg(String(err));
    }
  };

  const handleRemove = async (root: string) => {
    setBusy(true);
    setErrorMsg(null);
    try {
      const next = await removeScanRoot(root);
      onChange(next);
      onToast("已移除目录并更新索引");
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleResetRoots = async () => {
    setBusy(true);
    setErrorMsg(null);
    try {
      const next = await resetScanRoots();
      onChange(next);
      onToast("已恢复默认索引目录");
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleToggleAi = async () => {
    if (!snapshot) return;
    setBusy(true);
    try {
      const next = await setAiSessionsEnabled(!snapshot.config.enableAiSessions);
      onChange(next);
      onToast(
        next.config.enableAiSessions
          ? "已开启本地 AI 会话只读索引"
          : "已关闭本地 AI 会话索引"
      );
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleSelectMode = async (mode: IndexMode) => {
    if (!snapshot || snapshot.config.indexMode === mode) return;
    setBusy(true);
    setErrorMsg(null);
    try {
      const next = await setIndexMode(mode);
      onChange(next);
      if (mode === "full_disk") {
        onToast(
          next.ntfsService.connected
            ? "已切换至全盘 NTFS 秒搜模式"
            : "已保存全盘偏好；服务未运行时将自动降级为工作区模式"
        );
      } else {
        onToast("已切换至零 UAC 工作区模式");
      }
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleRefreshService = async () => {
    setBusy(true);
    setErrorMsg(null);
    try {
      const next = await getSettingsSnapshot();
      onChange(next);
      onToast(
        next.ntfsService.connected
          ? `NTFS 服务已在线：${next.ntfsService.message}`
          : "未检测到运行中的 NTFS 服务"
      );
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleInstallService = async () => {
    setBusy(true);
    setErrorMsg(null);
    try {
      const msg = await installNtfsService();
      onToast(msg);
      const next = await getSettingsSnapshot();
      onChange(next);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleShortcutChange = async (nextShortcut: string) => {
    if (!snapshot || snapshot.config.shortcut === nextShortcut) return;
    setBusy(true);
    setErrorMsg(null);
    try {
      const next = await setShortcut(nextShortcut);
      onChange(next);
      onToast(`全局快捷键已更新为 ${next.config.shortcut}`);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleIdeChange = async (ide: PreferredIde) => {
    if (!snapshot || snapshot.config.preferredIde === ide) return;
    setBusy(true);
    setErrorMsg(null);
    try {
      const next = await setPreferredIde(ide);
      onChange(next);
      onToast("已更新默认 IDE 偏好");
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleToggleHideOnBlur = async () => {
    if (!snapshot) return;
    setBusy(true);
    setErrorMsg(null);
    try {
      const next = await setHideOnBlur(!snapshot.config.hideOnBlur);
      onChange(next);
      onToast(
        next.config.hideOnBlur
          ? "已开启窗口失焦自动隐藏"
          : "已关闭失焦自动隐藏（窗口将保持显示）"
      );
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleToggleStartup = async () => {
    if (!snapshot) return;
    setBusy(true);
    setErrorMsg(null);
    try {
      const next = await setLaunchAtStartup(!snapshot.config.launchAtStartup);
      onChange(next);
      onToast(
        next.config.launchAtStartup
          ? "已开启 Windows 登录自动启动"
          : "已取消开机自启动"
      );
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleClearFrecency = async () => {
    setBusy(true);
    try {
      const next = await clearFrecencyHistory();
      onChange(next);
      onToast("已清空高频排序学习记录");
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleToggleFts = async () => {
    if (!snapshot) return;
    setBusy(true);
    setFtsErrorMsg(null);
    try {
      const next = await setFtsEnabled(!snapshot.config.enableFts);
      onChange(next);
      onToast(
        next.config.enableFts
          ? "已开启全文正文检索，正在后台增量同步"
          : "已关闭全文正文检索"
      );
    } catch (err) {
      setFtsErrorMsg(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleAddKnowledge = async (e?: FormEvent) => {
    e?.preventDefault();
    const trimmed = newKnowledgePath.trim();
    if (!trimmed) {
      setFtsErrorMsg("请输入或选择知识库目录路径");
      return;
    }
    setBusy(true);
    setFtsErrorMsg(null);
    try {
      const next = await addKnowledgeRoot(trimmed);
      onChange(next);
      setNewKnowledgePath("");
      onToast("已添加知识库目录，正在后台同步正文索引");
    } catch (err) {
      setFtsErrorMsg(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handlePickKnowledge = async () => {
    setFtsErrorMsg(null);
    try {
      const chosen = await pickDirectory();
      if (chosen) {
        setNewKnowledgePath(chosen);
      }
    } catch (err) {
      setFtsErrorMsg(String(err));
    }
  };

  const handleRemoveKnowledge = async (root: string) => {
    setBusy(true);
    setFtsErrorMsg(null);
    try {
      const next = await removeKnowledgeRoot(root);
      onChange(next);
      onToast("已移除知识库目录并同步清理全文索引");
    } catch (err) {
      setFtsErrorMsg(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleRebuildFts = async () => {
    setBusy(true);
    setFtsErrorMsg(null);
    try {
      await rebuildFtsIndex();
      onToast("正在后台全量重建全文正文索引...");
      const next = await getSettingsSnapshot();
      onChange(next);
    } catch (err) {
      setFtsErrorMsg(String(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <main
      className="flex-1 min-h-0 overflow-y-auto px-6 py-5"
      style={{ backgroundColor: "var(--bg-surface)" }}
    >
      <div className="max-w-[740px] mx-auto space-y-6">
        {/* Settings Top Row */}
        <div
          className="flex items-center justify-between pb-3"
          style={{ borderBottom: "1px solid var(--border-hairline)" }}
        >
          <div>
            <h1
              className="text-[16px] font-semibold"
              style={{ color: "var(--text-primary)" }}
            >
              索引目录与偏好设置
            </h1>
            <p
              className="mt-0.5 text-[13px]"
              style={{ color: "var(--text-muted)" }}
            >
              所有配置与高频排序记录自动保存在本机，重启后立即生效
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="ui-transition inline-flex items-center gap-1.5 rounded-md px-2.5 py-1.5 text-[13px] hover:bg-[var(--bg-hover)]"
            style={{ color: "var(--accent)", fontWeight: 500 }}
          >
            <ArrowLeft className="h-4 w-4" />
            返回搜索
          </button>
        </div>

        {/* Section 0: Index Mode (Workspace vs NTFS Full-Disk) */}
        <section className="space-y-3">
          <div className="flex items-center justify-between gap-3">
            <div>
              <h2
                className="text-[14px] font-semibold"
                style={{ color: "var(--text-primary)" }}
              >
                索引引擎模式（工作区 / 全盘 NTFS）
              </h2>
              <p
                className="mt-0.5 text-[13px]"
                style={{ color: "var(--text-muted)" }}
              >
                主程序始终以普通用户权限运行；全盘模式仅通过独立服务只读本地 NTFS 卷，不写磁盘、不联网
              </p>
            </div>
            <div
              className="shrink-0 inline-flex rounded-md p-0.5 text-[13px]"
              style={{
                backgroundColor: "var(--bg-shell)",
                border: "1px solid var(--border-hairline)",
              }}
            >
              {(
                [
                  { id: "workspace", label: "仅工作区" },
                  { id: "full_disk", label: "全盘 NTFS" },
                ] as const
              ).map((opt) => {
                const active = (snapshot?.config.indexMode ?? "workspace") === opt.id;
                return (
                  <button
                    key={opt.id}
                    type="button"
                    disabled={busy}
                    onClick={() => void handleSelectMode(opt.id)}
                    className="ui-transition rounded-[5px] px-3 py-1 font-medium disabled:opacity-50"
                    style={{
                      backgroundColor: active ? "var(--accent)" : "transparent",
                      color: active ? "var(--accent-ink)" : "var(--text-secondary)",
                    }}
                  >
                    {opt.label}
                  </button>
                );
              })}
            </div>
          </div>

          <div
            className="flex items-center justify-between gap-3 rounded-lg px-4 py-2.5 text-[13px]"
            style={{
              backgroundColor: "var(--bg-shell)",
              border: "1px solid var(--border-hairline)",
            }}
          >
            <div className="flex items-center gap-2 min-w-0">
              {snapshot?.ntfsService.connected ? (
                <ShieldCheck className="h-4 w-4 shrink-0 text-emerald-600 dark:text-emerald-400" />
              ) : (
                <HardDrive
                  className="h-4 w-4 shrink-0"
                  style={{ color: "var(--text-muted)" }}
                />
              )}
              <span
                className="truncate"
                style={{ color: "var(--text-secondary)" }}
              >
                {snapshot?.ntfsService.message ?? "正在检测独立 NTFS 服务状态..."}
              </span>
            </div>
            <div className="shrink-0 flex items-center gap-2">
              <button
                type="button"
                disabled={busy}
                onClick={() => void handleRefreshService()}
                className="ui-transition inline-flex items-center gap-1 rounded-md px-2.5 py-1 hover:bg-[var(--bg-hover)] disabled:opacity-50"
                style={{ color: "var(--text-muted)" }}
              >
                <RefreshCw className="h-3.5 w-3.5" />
                检测
              </button>
              {!snapshot?.ntfsService.connected && (
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => void handleInstallService()}
                  className="ui-transition rounded-md px-2.5 py-1 font-medium hover:opacity-90 disabled:opacity-50"
                  style={{
                    backgroundColor: "var(--accent-soft)",
                    color: "var(--accent)",
                    border: "1px solid var(--accent-line)",
                  }}
                >
                  安装全盘服务
                </button>
              )}
            </div>
          </div>
        </section>

        {/* Section 1: Custom Scan Roots */}
        <section
          className="pt-4 space-y-3"
          style={{ borderTop: "1px solid var(--border-hairline)" }}
        >
          <div className="flex items-baseline justify-between gap-2">
            <h2
              className="text-[14px] font-semibold"
              style={{ color: "var(--text-primary)" }}
            >
              自定义索引目录
            </h2>
            <button
              type="button"
              disabled={busy}
              onClick={() => void handleResetRoots()}
              className="ui-transition inline-flex items-center gap-1 text-[13px] hover:opacity-80 disabled:opacity-50"
              style={{ color: "var(--text-muted)" }}
            >
              <RotateCcw className="h-3.5 w-3.5" />
              恢复默认目录
            </button>
          </div>

          <form onSubmit={(e) => void handleAdd(e)} className="flex items-center gap-2.5">
            <input
              type="text"
              value={newPath}
              onChange={(e) => {
                setNewPath(e.target.value);
                if (errorMsg) setErrorMsg(null);
              }}
              placeholder="输入或粘贴本地目录路径，例如 D:\workspace"
              aria-label="新增索引目录路径"
              className="search-input flex-1 rounded-md px-3 py-2 text-[14px]"
              style={{
                backgroundColor: "var(--bg-shell)",
                border: "1px solid var(--border-hairline)",
                color: "var(--text-primary)",
              }}
              spellCheck={false}
            />
            <button
              type="button"
              disabled={busy}
              onClick={() => void handlePick()}
              className="ui-transition inline-flex items-center gap-1.5 rounded-md px-3 py-2 text-[13px] hover:bg-[var(--bg-hover)] disabled:opacity-50"
              style={{
                border: "1px solid var(--border-hairline)",
                color: "var(--text-secondary)",
              }}
            >
              <FolderPlus className="h-4 w-4" style={{ color: "var(--accent)" }} />
              浏览选择
            </button>
            <button
              type="submit"
              disabled={busy}
              className="ui-transition rounded-md px-3.5 py-2 text-[13px] font-medium hover:opacity-90 disabled:opacity-50"
              style={{
                backgroundColor: "var(--accent)",
                color: "var(--accent-ink)",
              }}
            >
              添加目录
            </button>
          </form>

          {errorMsg && (
            <p className="text-[13px] text-rose-600 dark:text-rose-400">
              {errorMsg}
            </p>
          )}

          <div
            className="rounded-lg overflow-hidden"
            style={{
              backgroundColor: "var(--bg-shell)",
              border: "1px solid var(--border-hairline)",
            }}
          >
            {!snapshot || snapshot.config.scanRoots.length === 0 ? (
              <p
                className="px-4 py-3 text-[13px]"
                style={{ color: "var(--text-muted)" }}
              >
                当前未配置任何文件索引目录（仍可单独检索本地 AI 会话）
              </p>
            ) : (
              snapshot.config.scanRoots.map((root, idx) => (
                <div
                  key={root}
                  className="flex items-center justify-between gap-3 px-4 py-2.5 text-[13px]"
                  style={
                    idx > 0
                      ? { borderTop: "1px solid var(--border-hairline)" }
                      : undefined
                  }
                >
                  <div className="flex items-center gap-2.5 min-w-0">
                    <Folder
                      className="h-4 w-4 shrink-0"
                      style={{ color: "var(--accent)" }}
                    />
                    <span
                      className="truncate font-code"
                      style={{ color: "var(--text-primary)" }}
                    >
                      {root}
                    </span>
                  </div>
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => void handleRemove(root)}
                    className="ui-transition shrink-0 inline-flex items-center gap-1 hover:opacity-80 disabled:opacity-50"
                    style={{ color: "var(--text-muted)" }}
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                    移除
                  </button>
                </div>
              ))
            )}
          </div>
        </section>

        {/* Section 2: Desktop Interaction & Window Behavior */}
        <section
          className="pt-4 space-y-4"
          style={{ borderTop: "1px solid var(--border-hairline)" }}
        >
          <div>
            <h2
              className="text-[14px] font-semibold"
              style={{ color: "var(--text-primary)" }}
            >
              桌面端交互与行为偏好
            </h2>
            <p
              className="mt-0.5 text-[13px]"
              style={{ color: "var(--text-muted)" }}
            >
              自定义全局呼出快捷键、默认 IDE 与窗口焦点策略（已内置单实例防重复启动）
            </p>
          </div>

          <div className="flex items-center justify-between gap-4 flex-wrap">
            <span className="text-[13px] font-medium" style={{ color: "var(--text-secondary)" }}>
              全局呼出快捷键
            </span>
            <div className="flex items-center gap-1.5 flex-wrap">
              {SHORTCUT_PRESETS.map((preset) => {
                const active =
                  (snapshot?.config.shortcut ?? "Alt+Space").toLowerCase() ===
                  preset.toLowerCase();
                return (
                  <button
                    key={preset}
                    type="button"
                    disabled={busy}
                    onClick={() => void handleShortcutChange(preset)}
                    className="ui-transition rounded-md px-2.5 py-1 font-code text-[12px] font-medium disabled:opacity-50"
                    style={{
                      backgroundColor: active ? "var(--accent)" : "var(--bg-shell)",
                      color: active ? "var(--accent-ink)" : "var(--text-secondary)",
                      border: active
                        ? "1px solid var(--accent)"
                        : "1px solid var(--border-hairline)",
                    }}
                  >
                    {preset}
                  </button>
                );
              })}
            </div>
          </div>

          <div className="flex items-center justify-between gap-4 flex-wrap">
            <span className="text-[13px] font-medium" style={{ color: "var(--text-secondary)" }}>
              默认 IDE（Ctrl+E）
            </span>
            <div
              className="inline-flex rounded-md p-0.5 text-[12.5px]"
              style={{
                backgroundColor: "var(--bg-shell)",
                border: "1px solid var(--border-hairline)",
              }}
            >
              {IDE_OPTIONS.map((opt) => {
                const active = (snapshot?.config.preferredIde ?? "auto") === opt.id;
                return (
                  <button
                    key={opt.id}
                    type="button"
                    disabled={busy}
                    onClick={() => void handleIdeChange(opt.id)}
                    className="ui-transition rounded-[5px] px-2.5 py-1 font-medium disabled:opacity-50"
                    style={{
                      backgroundColor: active ? "var(--accent)" : "transparent",
                      color: active ? "var(--accent-ink)" : "var(--text-secondary)",
                    }}
                  >
                    {opt.label}
                  </button>
                );
              })}
            </div>
          </div>

          <div className="grid grid-cols-2 gap-4 pt-1">
            <div className="flex items-center justify-between gap-3">
              <div>
                <div className="text-[13px] font-medium" style={{ color: "var(--text-primary)" }}>
                  失焦自动隐藏窗口
                </div>
                <div className="text-[12px]" style={{ color: "var(--text-muted)" }}>
                  切去其他软件时自动收起悬浮框
                </div>
              </div>
              <button
                type="button"
                role="switch"
                aria-label="失焦自动隐藏窗口"
                aria-checked={snapshot?.config.hideOnBlur ?? true}
                disabled={busy}
                onClick={() => void handleToggleHideOnBlur()}
                className="ui-transition relative inline-flex h-6 w-11 shrink-0 items-center rounded-full px-0.5 disabled:opacity-50"
                style={{
                  backgroundColor: (snapshot?.config.hideOnBlur ?? true)
                    ? "var(--accent)"
                    : "var(--border-strong)",
                }}
              >
                <span
                  className="ui-transition inline-block h-5 w-5 rounded-full bg-white shadow-xs"
                  style={{
                    transform: (snapshot?.config.hideOnBlur ?? true)
                      ? "translateX(20px)"
                      : "translateX(0px)",
                  }}
                />
              </button>
            </div>

            <div className="flex items-center justify-between gap-3">
              <div>
                <div className="text-[13px] font-medium" style={{ color: "var(--text-primary)" }}>
                  开机自启动
                </div>
                <div className="text-[12px]" style={{ color: "var(--text-muted)" }}>
                  登录 Windows 后自动常驻托盘
                </div>
              </div>
              <button
                type="button"
                role="switch"
                aria-label="开机自启动"
                aria-checked={snapshot?.config.launchAtStartup ?? false}
                disabled={busy}
                onClick={() => void handleToggleStartup()}
                className="ui-transition relative inline-flex h-6 w-11 shrink-0 items-center rounded-full px-0.5 disabled:opacity-50"
                style={{
                  backgroundColor: snapshot?.config.launchAtStartup
                    ? "var(--accent)"
                    : "var(--border-strong)",
                }}
              >
                <span
                  className="ui-transition inline-block h-5 w-5 rounded-full bg-white shadow-xs"
                  style={{
                    transform: snapshot?.config.launchAtStartup
                      ? "translateX(20px)"
                      : "translateX(0px)",
                  }}
                />
              </button>
            </div>
          </div>
        </section>

        {/* Section 3: Local AI Sessions Toggle */}
        <section
          className="pt-4 flex items-center justify-between gap-4"
          style={{ borderTop: "1px solid var(--border-hairline)" }}
        >
          <div>
            <h2
              className="text-[14px] font-semibold"
              style={{ color: "var(--text-primary)" }}
            >
              本地 AI 会话只读索引
            </h2>
            <p
              className="mt-0.5 text-[13px]"
              style={{ color: "var(--text-muted)" }}
            >
              自动只读解析 Antigravity / Gemini、Codex 与 Claude Code 本地会话记录，不修改原文件
            </p>
          </div>
          <button
            type="button"
            role="switch"
            aria-checked={snapshot?.config.enableAiSessions ?? true}
            disabled={busy}
            onClick={() => void handleToggleAi()}
            className="ui-transition relative inline-flex h-6 w-11 shrink-0 items-center rounded-full px-0.5 disabled:opacity-50"
            style={{
              backgroundColor: snapshot?.config.enableAiSessions
                ? "var(--accent)"
                : "var(--border-strong)",
            }}
          >
            <span
              className="ui-transition inline-block h-5 w-5 rounded-full bg-white shadow-xs"
              style={{
                transform: snapshot?.config.enableAiSessions
                  ? "translateX(20px)"
                  : "translateX(0px)",
              }}
            />
          </button>
        </section>

        {/* Section 4: Full-Text Search (MVP 2 · Tantivy + CJK Bigram) */}
        <section
          className="pt-4 space-y-3"
          style={{ borderTop: "1px solid var(--border-hairline)" }}
        >
          <div className="flex items-center justify-between gap-4">
            <div>
              <h2
                className="text-[14px] font-semibold"
                style={{ color: "var(--text-primary)" }}
              >
                全文正文检索（AI 长对话 + 知识目录）
              </h2>
              <p
                className="mt-0.5 text-[13px]"
                style={{ color: "var(--text-muted)" }}
              >
                使用 <code className="font-code">fts:</code> 或顶部「正文」标签秒搜 AI 完整对话与指定知识库纯文本 / Markdown / 代码文档（15 MB 写缓冲用完即释，不扫描全盘正文）
              </p>
            </div>
            <button
              type="button"
              role="switch"
              aria-label="开启全文正文检索"
              aria-checked={snapshot?.config.enableFts ?? true}
              disabled={busy}
              onClick={() => void handleToggleFts()}
              className="ui-transition relative inline-flex h-6 w-11 shrink-0 items-center rounded-full px-0.5 disabled:opacity-50"
              style={{
                backgroundColor: (snapshot?.config.enableFts ?? true)
                  ? "var(--accent)"
                  : "var(--border-strong)",
              }}
            >
              <span
                className="ui-transition inline-block h-5 w-5 rounded-full bg-white shadow-xs"
                style={{
                  transform: (snapshot?.config.enableFts ?? true)
                    ? "translateX(20px)"
                    : "translateX(0px)",
                }}
              />
            </button>
          </div>

          <div
            className="flex items-center justify-between gap-3 rounded-lg px-4 py-2.5 text-[13px]"
            style={{
              backgroundColor: "var(--bg-shell)",
              border: "1px solid var(--border-hairline)",
            }}
          >
            <div className="flex items-center gap-2 min-w-0">
              <BookOpen
                className="h-4 w-4 shrink-0"
                style={{ color: "var(--accent)" }}
              />
              <span className="truncate" style={{ color: "var(--text-secondary)" }}>
                {snapshot?.ftsIndexing
                  ? "正在后台增量同步全文正文索引..."
                  : `已索引 ${snapshot?.ftsDocCount ?? 0} 篇正文 · 磁盘占用 ${formatIndexBytes(
                      snapshot?.ftsIndexBytes ?? 0
                    )}`}
              </span>
            </div>
            <button
              type="button"
              disabled={busy || !(snapshot?.config.enableFts ?? true)}
              onClick={() => void handleRebuildFts()}
              className="ui-transition shrink-0 inline-flex items-center gap-1 rounded-md px-2.5 py-1 hover:bg-[var(--bg-hover)] disabled:opacity-45"
              style={{ color: "var(--accent)", fontWeight: 500 }}
            >
              <RefreshCw
                className={`h-3.5 w-3.5 ${snapshot?.ftsIndexing ? "animate-spin" : ""}`}
              />
              重建全文索引
            </button>
          </div>

          <form
            onSubmit={(e) => void handleAddKnowledge(e)}
            className="flex items-center gap-2.5"
          >
            <input
              type="text"
              value={newKnowledgePath}
              onChange={(e) => {
                setNewKnowledgePath(e.target.value);
                if (ftsErrorMsg) setFtsErrorMsg(null);
              }}
              placeholder="添加知识库 / 笔记目录（如 D:\notes、Obsidian 仓库）"
              aria-label="新增知识库全文检索目录"
              disabled={busy || !(snapshot?.config.enableFts ?? true)}
              className="search-input flex-1 rounded-md px-3 py-2 text-[14px] disabled:opacity-50"
              style={{
                backgroundColor: "var(--bg-shell)",
                border: "1px solid var(--border-hairline)",
                color: "var(--text-primary)",
              }}
              spellCheck={false}
            />
            <button
              type="button"
              disabled={busy || !(snapshot?.config.enableFts ?? true)}
              onClick={() => void handlePickKnowledge()}
              className="ui-transition inline-flex items-center gap-1.5 rounded-md px-3 py-2 text-[13px] hover:bg-[var(--bg-hover)] disabled:opacity-50"
              style={{
                border: "1px solid var(--border-hairline)",
                color: "var(--text-secondary)",
              }}
            >
              <FolderPlus className="h-4 w-4" style={{ color: "var(--accent)" }} />
              浏览选择
            </button>
            <button
              type="submit"
              disabled={busy || !(snapshot?.config.enableFts ?? true)}
              className="ui-transition rounded-md px-3.5 py-2 text-[13px] font-medium hover:opacity-90 disabled:opacity-50"
              style={{
                backgroundColor: "var(--accent)",
                color: "var(--accent-ink)",
              }}
            >
              添加知识库
            </button>
          </form>

          {ftsErrorMsg && (
            <p className="text-[13px] text-rose-600 dark:text-rose-400">
              {ftsErrorMsg}
            </p>
          )}

          <div
            className="rounded-lg overflow-hidden"
            style={{
              backgroundColor: "var(--bg-shell)",
              border: "1px solid var(--border-hairline)",
            }}
          >
            {!snapshot || snapshot.config.knowledgeRoots.length === 0 ? (
              <p
                className="px-4 py-3 text-[13px]"
                style={{ color: "var(--text-muted)" }}
              >
                暂未添加自定义知识库目录（当前已自动索引本地 AI 长对话完整正文）
              </p>
            ) : (
              snapshot.config.knowledgeRoots.map((root, idx) => (
                <div
                  key={root}
                  className="flex items-center justify-between gap-3 px-4 py-2.5 text-[13px]"
                  style={
                    idx > 0
                      ? { borderTop: "1px solid var(--border-hairline)" }
                      : undefined
                  }
                >
                  <div className="flex items-center gap-2.5 min-w-0">
                    <BookOpen
                      className="h-4 w-4 shrink-0"
                      style={{ color: "var(--accent)" }}
                    />
                    <span
                      className="truncate font-code"
                      style={{ color: "var(--text-primary)" }}
                    >
                      {root}
                    </span>
                  </div>
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => void handleRemoveKnowledge(root)}
                    className="ui-transition shrink-0 inline-flex items-center gap-1 hover:opacity-80 disabled:opacity-50"
                    style={{ color: "var(--text-muted)" }}
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                    移除
                  </button>
                </div>
              ))
            )}
          </div>
        </section>

        {/* Section 5: Frecency Persistence */}
        <section
          className="pt-4 flex items-center justify-between gap-4"
          style={{ borderTop: "1px solid var(--border-hairline)" }}
        >
          <div className="min-w-0">
            <h2
              className="text-[14px] font-semibold"
              style={{ color: "var(--text-primary)" }}
            >
              高频访问排序持久化（Frecency）
            </h2>
            <p
              className="mt-0.5 text-[13px]"
              style={{ color: "var(--text-muted)" }}
            >
              已记住 {snapshot?.frecencyCount ?? 0} 条常用文件或会话的访问频次；本地存储位置：
              <span className="font-code ml-1">{snapshot?.configDir ?? "%APPDATA%\\nasus-find"}</span>
            </p>
          </div>
          <button
            type="button"
            disabled={busy || (snapshot?.frecencyCount ?? 0) === 0}
            onClick={() => void handleClearFrecency()}
            className="ui-transition shrink-0 rounded-md px-3 py-1.5 text-[13px] hover:bg-[var(--bg-hover)] disabled:opacity-45"
            style={{
              border: "1px solid var(--border-hairline)",
              color: "var(--text-secondary)",
            }}
          >
            清空学习记录
          </button>
        </section>
      </div>
    </main>
  );
}

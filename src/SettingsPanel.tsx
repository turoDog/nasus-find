import { useState, type FormEvent } from "react";
import { ArrowLeft, Folder, FolderPlus, RotateCcw, Trash2 } from "lucide-react";
import {
  addScanRoot,
  clearFrecencyHistory,
  pickDirectory,
  removeScanRoot,
  resetScanRoots,
  setAiSessionsEnabled,
} from "./api";
import type { SettingsSnapshot } from "./types";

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
  const [busy, setBusy] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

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

        {/* Section 1: Custom Scan Roots */}
        <section className="space-y-3">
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

        {/* Section 2: Local AI Sessions Toggle */}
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

        {/* Section 3: Frecency Persistence */}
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

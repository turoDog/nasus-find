import { useState, type FormEvent } from "react";
import {
  ArrowLeft,
  BookOpen,
  Folder,
  FolderPlus,
  Globe,
  HardDrive,
  Layers,
  Palette,
  RefreshCw,
  RotateCcw,
  ShieldCheck,
  Sparkles,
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
import {
  ACCENT_PRESETS,
  type AppearanceMode,
  type AppearancePrefs,
  type DynamicBgEffect,
  type UiLanguage,
} from "./appearance";
import type { Messages } from "./i18n";
import type { IndexMode, PreferredIde, SettingsSnapshot } from "./types";

const SHORTCUT_PRESETS = [
  "Alt+Space",
  "Ctrl+Shift+Space",
  "Ctrl+Alt+Space",
  "Alt+Q",
  "Ctrl+Alt+F",
];

function formatIndexBytes(bytes: number): string {
  if (bytes <= 0) return "0 KB";
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function SettingsPanel({
  snapshot,
  appearance,
  msg,
  onAppearanceChange,
  onChange,
  onClose,
  onToast,
}: {
  snapshot: SettingsSnapshot | null;
  appearance: AppearancePrefs;
  msg: Messages;
  onAppearanceChange: (patch: Partial<AppearancePrefs>) => void;
  onChange: (next: SettingsSnapshot) => void;
  onClose: () => void;
  onToast: (msg: string) => void;
}) {
  const [newPath, setNewPath] = useState("");
  const [newKnowledgePath, setNewKnowledgePath] = useState("");
  const [busy, setBusy] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [ftsErrorMsg, setFtsErrorMsg] = useState<string | null>(null);

  const radius = "rounded-lg";
  const pillRadius = "rounded-md";

  const ideOptions: Array<{ id: PreferredIde; label: string }> = [
    { id: "auto", label: msg.ideAuto },
    { id: "cursor", label: "Cursor" },
    { id: "vscode", label: "VS Code" },
    { id: "idea", label: "IDEA" },
  ];

  const modeOptions: Array<{ id: AppearanceMode; label: string }> = [
    { id: "system", label: msg.modeSystem },
    { id: "light", label: msg.modeLight },
    { id: "dark", label: msg.modeDark },
  ];

  const bgOptions: Array<{ id: DynamicBgEffect; label: string }> = [
    { id: "rain", label: msg.bgRain },
    { id: "snow", label: msg.bgSnow },
    { id: "meteor", label: msg.bgMeteor },
    { id: "firefly", label: msg.bgFirefly },
    { id: "off", label: msg.bgOff },
  ];

  const handleAdd = async (e?: FormEvent) => {
    e?.preventDefault();
    const trimmed = newPath.trim();
    if (!trimmed) {
      setErrorMsg(msg.rootsErrorEmpty);
      return;
    }
    setBusy(true);
    setErrorMsg(null);
    try {
      const next = await addScanRoot(trimmed);
      onChange(next);
      setNewPath("");
      onToast(msg.rootsToastAdded);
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
      if (chosen) setNewPath(chosen);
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
      onToast(msg.rootsToastRemoved);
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
      onToast(msg.rootsToastReset);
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
      onToast(next.config.enableAiSessions ? msg.toastAiOn : msg.toastAiOff);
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
            ? msg.toastSwitchedFullDisk
            : msg.ntfsToastSavedFallback
        );
      } else {
        onToast(msg.toastSwitchedWorkspace);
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
          ? msg.ntfsToastOnline(next.ntfsService.message)
          : msg.ntfsToastOffline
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
      const resMsg = await installNtfsService();
      onToast(resMsg);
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
      onToast(msg.toastShortcutUpdated(next.config.shortcut));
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
      onToast(msg.toastIdeUpdated);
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
      onToast(next.config.hideOnBlur ? msg.toastBlurOn : msg.toastBlurOff);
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
      onToast(next.config.launchAtStartup ? msg.toastStartupOn : msg.toastStartupOff);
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
      onToast(msg.frecencyToastCleared);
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
      onToast(next.config.enableFts ? msg.ftsToastOn : msg.ftsToastOff);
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
      setFtsErrorMsg(msg.ftsErrorEmpty);
      return;
    }
    setBusy(true);
    setFtsErrorMsg(null);
    try {
      const next = await addKnowledgeRoot(trimmed);
      onChange(next);
      setNewKnowledgePath("");
      onToast(msg.ftsToastAdded);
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
      if (chosen) setNewKnowledgePath(chosen);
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
      onToast(msg.ftsToastRemoved);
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
      onToast(msg.ftsToastRebuilding);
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
      style={{
        backgroundColor: "var(--bg-surface)",
      }}
    >
      <div className="max-w-[740px] mx-auto space-y-6">
        {/* Top Row */}
        <div
          className="flex items-center justify-between pb-3"
          style={{ borderBottom: "1px solid var(--border-hairline)" }}
        >
          <div>
            <h1
              className="text-[16px] font-semibold"
              style={{ color: "var(--text-primary)" }}
            >
              {msg.settingsTitle}
            </h1>
            <p
              className="mt-0.5 text-[12.5px]"
              style={{ color: "var(--text-muted)" }}
            >
              {msg.settingsSubtitle}
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className={`ui-transition inline-flex items-center gap-1.5 ${pillRadius} px-2.5 py-1.5 text-[13px] hover:bg-[var(--bg-hover)]`}
            style={{ color: "var(--accent)", fontWeight: 500 }}
          >
            <ArrowLeft className="h-4 w-4" />
            {msg.settingsBack}
          </button>
        </div>

        {/* Section 0: Appearance & Language (matches requested control matrix) */}
        <section className="space-y-4">
          <div>
            <h2
              className="text-[14px] font-semibold"
              style={{ color: "var(--text-primary)" }}
            >
              {msg.appearanceSectionTitle}
            </h2>
            <p
              className="mt-0.5 text-[12.5px]"
              style={{ color: "var(--text-muted)" }}
            >
              {msg.appearanceSectionDesc}
            </p>
          </div>

          <div
            className={`${radius} p-4 space-y-3.5`}
            style={{
              backgroundColor: "var(--bg-shell)",
              border: "1px solid var(--border-hairline)",
            }}
          >
            {/* Appearance Mode (System / Light / Dark) */}
            <div className="flex items-center justify-between gap-4 flex-wrap">
              <div
                className="inline-flex items-center gap-2 text-[13px] font-medium"
                style={{ color: "var(--text-primary)" }}
              >
                <Sparkles
                  className="h-4 w-4"
                  style={{ color: "var(--text-muted)" }}
                />
                <span>{msg.labelAppearanceMode}</span>
              </div>
              <div
                className={`inline-flex ${radius} p-0.5 text-[12.5px]`}
                style={{
                  backgroundColor: "var(--bg-surface)",
                  border: "1px solid var(--border-hairline)",
                }}
              >
                {modeOptions.map((opt) => {
                  const active = appearance.mode === opt.id;
                  return (
                    <button
                      key={opt.id}
                      type="button"
                      onClick={() => onAppearanceChange({ mode: opt.id })}
                      className={`ui-transition ${pillRadius} px-3 py-1 font-medium`}
                      style={{
                        backgroundColor: active
                          ? "var(--accent-soft)"
                          : "transparent",
                        color: active
                          ? "var(--accent)"
                          : "var(--text-secondary)",
                      }}
                    >
                      {opt.label}
                    </button>
                  );
                })}
              </div>
            </div>

            {/* 8 Accent Swatches */}
            <div className="flex items-center justify-between gap-4 flex-wrap">
              <div
                className="inline-flex items-center gap-2 text-[13px] font-medium"
                style={{ color: "var(--text-primary)" }}
              >
                <Palette
                  className="h-4 w-4"
                  style={{ color: "var(--text-muted)" }}
                />
                <span>{msg.labelAccentPalette}</span>
              </div>
              <div
                role="radiogroup"
                aria-label={msg.labelAccentPalette}
                className="flex items-center gap-2"
              >
                {ACCENT_PRESETS.map((preset) => {
                  const active = appearance.accent === preset.id;
                  const title =
                    appearance.language === "en" ? preset.labelEn : preset.labelZh;
                  return (
                    <button
                      key={preset.id}
                      type="button"
                      role="radio"
                      aria-checked={active}
                      aria-label={title}
                      title={title}
                      onClick={() => onAppearanceChange({ accent: preset.id })}
                      className="ui-transition relative h-[22px] w-[22px] rounded-full flex items-center justify-center hover:scale-105"
                      style={{
                        border: active
                          ? "2px solid var(--text-primary)"
                          : `1.5px solid ${preset.swatch}`,
                        padding: "2px",
                      }}
                    >
                      <span
                        className="block h-full w-full rounded-full"
                        style={{ backgroundColor: preset.swatch }}
                      />
                    </button>
                  );
                })}
              </div>
            </div>

            {/* Dynamic Ambient Background (5-segment full-width bar) */}
            <div className="space-y-2">
              <div
                className="inline-flex items-center gap-2 text-[13px] font-medium"
                style={{ color: "var(--text-primary)" }}
              >
                <Layers
                  className="h-4 w-4"
                  style={{ color: "var(--text-muted)" }}
                />
                <span>{msg.labelDynamicBg}</span>
              </div>
              <div
                className={`grid grid-cols-5 gap-1 ${radius} p-1 text-[12.5px]`}
                style={{
                  backgroundColor: "var(--bg-surface)",
                  border: "1px solid var(--border-hairline)",
                }}
              >
                {bgOptions.map((opt) => {
                  const active = appearance.dynamicBg === opt.id;
                  return (
                    <button
                      key={opt.id}
                      type="button"
                      onClick={() => onAppearanceChange({ dynamicBg: opt.id })}
                      className={`ui-transition ${pillRadius} py-1.5 text-center font-medium`}
                      style={{
                        backgroundColor: active
                          ? "var(--accent-soft)"
                          : "transparent",
                        color: active
                          ? "var(--accent)"
                          : "var(--text-secondary)",
                      }}
                    >
                      {opt.label}
                    </button>
                  );
                })}
              </div>
            </div>

            {/* UI Language Select */}
            <div className="flex items-center justify-between gap-4 flex-wrap">
              <div
                className="inline-flex items-center gap-2 text-[13px] font-medium"
                style={{ color: "var(--text-primary)" }}
              >
                <Globe
                  className="h-4 w-4"
                  style={{ color: "var(--text-muted)" }}
                />
                <span>{msg.labelLanguage}</span>
              </div>
              <select
                aria-label={msg.labelLanguage}
                value={appearance.language}
                onChange={(e) =>
                  onAppearanceChange({
                    language: e.target.value as UiLanguage,
                  })
                }
                className={`ui-transition ${pillRadius} px-3 py-1.5 text-[13px] font-medium cursor-pointer`}
                style={{
                  backgroundColor: "var(--bg-surface)",
                  border: "1px solid var(--border-hairline)",
                  color: "var(--text-primary)",
                }}
              >
                <option value="zh-CN">简体中文</option>
                <option value="en">English</option>
              </select>
            </div>
          </div>
        </section>

        {/* Section 1: Index Mode (Workspace vs NTFS Full-Disk) */}
        <section
          className="pt-4 space-y-3"
          style={{ borderTop: "1px solid var(--border-hairline)" }}
        >
          <div className="flex items-center justify-between gap-3">
            <div>
              <h2
                className="text-[14px] font-semibold"
                style={{ color: "var(--text-primary)" }}
              >
                {msg.indexModeTitle}
              </h2>
              <p
                className="mt-0.5 text-[12.5px]"
                style={{ color: "var(--text-muted)" }}
              >
                {msg.indexModeDesc}
              </p>
            </div>
            <div
              className={`shrink-0 inline-flex ${pillRadius} p-0.5 text-[12.5px]`}
              style={{
                backgroundColor: "var(--bg-shell)",
                border: "1px solid var(--border-hairline)",
              }}
            >
              {(
                [
                  { id: "workspace", label: msg.indexModeWorkspace },
                  { id: "full_disk", label: msg.indexModeFullDisk },
                ] as const
              ).map((opt) => {
                const active = (snapshot?.config.indexMode ?? "workspace") === opt.id;
                return (
                  <button
                    key={opt.id}
                    type="button"
                    disabled={busy}
                    onClick={() => void handleSelectMode(opt.id)}
                    className={`ui-transition ${pillRadius} px-3 py-1 font-medium disabled:opacity-50`}
                    style={{
                      backgroundColor: active
                        ? "var(--accent-solid)"
                        : "transparent",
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
            className={`flex items-center justify-between gap-3 ${radius} px-4 py-2.5 text-[13px]`}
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
                {snapshot?.ntfsService.message ?? msg.ntfsDetecting}
              </span>
            </div>
            <div className="shrink-0 flex items-center gap-2">
              <button
                type="button"
                disabled={busy}
                onClick={() => void handleRefreshService()}
                className={`ui-transition inline-flex items-center gap-1 ${pillRadius} px-2.5 py-1 hover:bg-[var(--bg-hover)] disabled:opacity-50`}
                style={{ color: "var(--text-muted)" }}
              >
                <RefreshCw className="h-3.5 w-3.5" />
                {msg.ntfsCheckBtn}
              </button>
              {!snapshot?.ntfsService.connected && (
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => void handleInstallService()}
                  className={`ui-transition ${pillRadius} px-2.5 py-1 font-medium hover:opacity-90 disabled:opacity-50`}
                  style={{
                    backgroundColor: "var(--accent-soft)",
                    color: "var(--accent)",
                    border: "1px solid var(--accent-line)",
                  }}
                >
                  {msg.ntfsInstallBtn}
                </button>
              )}
            </div>
          </div>
        </section>

        {/* Section 2: Custom Scan Roots */}
        <section
          className="pt-4 space-y-3"
          style={{ borderTop: "1px solid var(--border-hairline)" }}
        >
          <div className="flex items-baseline justify-between gap-2">
            <h2
              className="text-[14px] font-semibold"
              style={{ color: "var(--text-primary)" }}
            >
              {msg.rootsTitle}
            </h2>
            <button
              type="button"
              disabled={busy}
              onClick={() => void handleResetRoots()}
              className="ui-transition inline-flex items-center gap-1 text-[12.5px] hover:opacity-80 disabled:opacity-50"
              style={{ color: "var(--text-muted)" }}
            >
              <RotateCcw className="h-3.5 w-3.5" />
              {msg.rootsResetBtn}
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
              placeholder={msg.rootsPlaceholder}
              aria-label={msg.rootsTitle}
              className={`search-input flex-1 ${pillRadius} px-3 py-2 text-[13.5px]`}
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
              className={`ui-transition inline-flex items-center gap-1.5 ${pillRadius} px-3 py-2 text-[13px] hover:bg-[var(--bg-hover)] disabled:opacity-50`}
              style={{
                border: "1px solid var(--border-hairline)",
                color: "var(--text-secondary)",
              }}
            >
              <FolderPlus className="h-4 w-4" style={{ color: "var(--accent)" }} />
              {msg.rootsBrowseBtn}
            </button>
            <button
              type="submit"
              disabled={busy}
              className={`ui-transition ${pillRadius} px-3.5 py-2 text-[13px] font-medium hover:opacity-90 disabled:opacity-50`}
              style={{
                backgroundColor: "var(--accent-solid)",
                color: "var(--accent-ink)",
              }}
            >
              {msg.rootsAddBtn}
            </button>
          </form>

          {errorMsg && (
            <p className="text-[12.5px] text-rose-600 dark:text-rose-400">
              {errorMsg}
            </p>
          )}

          <div
            className={`${radius} overflow-hidden`}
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
                {msg.rootsEmpty}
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
                    {msg.rootsRemoveBtn}
                  </button>
                </div>
              ))
            )}
          </div>
        </section>

        {/* Section 3: Desktop Interaction */}
        <section
          className="pt-4 space-y-4"
          style={{ borderTop: "1px solid var(--border-hairline)" }}
        >
          <div>
            <h2
              className="text-[14px] font-semibold"
              style={{ color: "var(--text-primary)" }}
            >
              {msg.desktopTitle}
            </h2>
            <p
              className="mt-0.5 text-[12.5px]"
              style={{ color: "var(--text-muted)" }}
            >
              {msg.desktopDesc}
            </p>
          </div>

          <div className="flex items-center justify-between gap-4 flex-wrap">
            <span className="text-[13px] font-medium" style={{ color: "var(--text-secondary)" }}>
              {msg.labelShortcut}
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
                    className={`ui-transition ${pillRadius} px-2.5 py-1 font-code text-[12px] font-medium disabled:opacity-50`}
                    style={{
                      backgroundColor: active ? "var(--accent-soft)" : "var(--bg-shell)",
                      color: active ? "var(--accent)" : "var(--text-secondary)",
                      border: active
                        ? "1px solid var(--accent-line)"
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
              {msg.labelIde}
            </span>
            <div
              className={`inline-flex ${pillRadius} p-0.5 text-[12.5px]`}
              style={{
                backgroundColor: "var(--bg-shell)",
                border: "1px solid var(--border-hairline)",
              }}
            >
              {ideOptions.map((opt) => {
                const active = (snapshot?.config.preferredIde ?? "auto") === opt.id;
                return (
                  <button
                    key={opt.id}
                    type="button"
                    disabled={busy}
                    onClick={() => void handleIdeChange(opt.id)}
                    className={`ui-transition ${pillRadius} px-2.5 py-1 font-medium disabled:opacity-50`}
                    style={{
                      backgroundColor: active ? "var(--accent-soft)" : "transparent",
                      color: active ? "var(--accent)" : "var(--text-secondary)",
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
                  {msg.labelHideOnBlur}
                </div>
                <div className="text-[12px]" style={{ color: "var(--text-muted)" }}>
                  {msg.descHideOnBlur}
                </div>
              </div>
              <button
                type="button"
                role="switch"
                aria-label={msg.labelHideOnBlur}
                aria-checked={snapshot?.config.hideOnBlur ?? true}
                disabled={busy}
                onClick={() => void handleToggleHideOnBlur()}
                className="ui-transition relative inline-flex h-6 w-11 shrink-0 items-center rounded-full px-0.5 disabled:opacity-50"
                style={{
                  backgroundColor: (snapshot?.config.hideOnBlur ?? true)
                    ? "var(--accent-solid)"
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
                  {msg.labelStartup}
                </div>
                <div className="text-[12px]" style={{ color: "var(--text-muted)" }}>
                  {msg.descStartup}
                </div>
              </div>
              <button
                type="button"
                role="switch"
                aria-label={msg.labelStartup}
                aria-checked={snapshot?.config.launchAtStartup ?? false}
                disabled={busy}
                onClick={() => void handleToggleStartup()}
                className="ui-transition relative inline-flex h-6 w-11 shrink-0 items-center rounded-full px-0.5 disabled:opacity-50"
                style={{
                  backgroundColor: snapshot?.config.launchAtStartup
                    ? "var(--accent-solid)"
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

        {/* Section 4: Local AI Sessions */}
        <section
          className="pt-4 flex items-center justify-between gap-4"
          style={{ borderTop: "1px solid var(--border-hairline)" }}
        >
          <div>
            <h2
              className="text-[14px] font-semibold"
              style={{ color: "var(--text-primary)" }}
            >
              {msg.aiTitle}
            </h2>
            <p
              className="mt-0.5 text-[12.5px]"
              style={{ color: "var(--text-muted)" }}
            >
              {msg.aiDesc}
            </p>
          </div>
          <button
            type="button"
            role="switch"
            aria-label={msg.aiTitle}
            aria-checked={snapshot?.config.enableAiSessions ?? true}
            disabled={busy}
            onClick={() => void handleToggleAi()}
            className="ui-transition relative inline-flex h-6 w-11 shrink-0 items-center rounded-full px-0.5 disabled:opacity-50"
            style={{
              backgroundColor: snapshot?.config.enableAiSessions
                ? "var(--accent-solid)"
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

        {/* Section 5: Full-Text Content Search */}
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
                {msg.ftsTitle}
              </h2>
              <p
                className="mt-0.5 text-[12.5px]"
                style={{ color: "var(--text-muted)" }}
              >
                {msg.ftsDescPrefix}
                <code className="font-code">fts:</code>
                {msg.ftsDescSuffix}
              </p>
            </div>
            <button
              type="button"
              role="switch"
              aria-label={msg.ftsTitle}
              aria-checked={snapshot?.config.enableFts ?? true}
              disabled={busy}
              onClick={() => void handleToggleFts()}
              className="ui-transition relative inline-flex h-6 w-11 shrink-0 items-center rounded-full px-0.5 disabled:opacity-50"
              style={{
                backgroundColor: (snapshot?.config.enableFts ?? true)
                  ? "var(--accent-solid)"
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
            className={`flex items-center justify-between gap-3 ${radius} px-4 py-2.5 text-[13px]`}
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
                  ? msg.ftsStatusSyncing
                  : msg.ftsStatusSummary(
                      snapshot?.ftsDocCount ?? 0,
                      formatIndexBytes(snapshot?.ftsIndexBytes ?? 0)
                    )}
              </span>
            </div>
            <button
              type="button"
              disabled={busy || !(snapshot?.config.enableFts ?? true)}
              onClick={() => void handleRebuildFts()}
              className={`ui-transition shrink-0 inline-flex items-center gap-1 ${pillRadius} px-2.5 py-1 hover:bg-[var(--bg-hover)] disabled:opacity-45`}
              style={{ color: "var(--accent)", fontWeight: 500 }}
            >
              <RefreshCw
                className={`h-3.5 w-3.5 ${snapshot?.ftsIndexing ? "animate-spin" : ""}`}
              />
              {msg.ftsRebuildBtn}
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
              placeholder={msg.ftsPlaceholder}
              aria-label={msg.ftsTitle}
              disabled={busy || !(snapshot?.config.enableFts ?? true)}
              className={`search-input flex-1 ${pillRadius} px-3 py-2 text-[13.5px] disabled:opacity-50`}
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
              className={`ui-transition inline-flex items-center gap-1.5 ${pillRadius} px-3 py-2 text-[13px] hover:bg-[var(--bg-hover)] disabled:opacity-50`}
              style={{
                border: "1px solid var(--border-hairline)",
                color: "var(--text-secondary)",
              }}
            >
              <FolderPlus className="h-4 w-4" style={{ color: "var(--accent)" }} />
              {msg.rootsBrowseBtn}
            </button>
            <button
              type="submit"
              disabled={busy || !(snapshot?.config.enableFts ?? true)}
              className={`ui-transition ${pillRadius} px-3.5 py-2 text-[13px] font-medium hover:opacity-90 disabled:opacity-50`}
              style={{
                backgroundColor: "var(--accent-solid)",
                color: "var(--accent-ink)",
              }}
            >
              {msg.ftsAddBtn}
            </button>
          </form>

          {ftsErrorMsg && (
            <p className="text-[12.5px] text-rose-600 dark:text-rose-400">
              {ftsErrorMsg}
            </p>
          )}

          <div
            className={`${radius} overflow-hidden`}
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
                {msg.ftsEmpty}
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
                    {msg.rootsRemoveBtn}
                  </button>
                </div>
              ))
            )}
          </div>
        </section>

        {/* Section 6: Frecency Persistence */}
        <section
          className="pt-4 flex items-center justify-between gap-4"
          style={{ borderTop: "1px solid var(--border-hairline)" }}
        >
          <div className="min-w-0">
            <h2
              className="text-[14px] font-semibold"
              style={{ color: "var(--text-primary)" }}
            >
              {msg.frecencyTitle}
            </h2>
            <p
              className="mt-0.5 text-[12.5px]"
              style={{ color: "var(--text-muted)" }}
            >
              {msg.frecencyDesc(snapshot?.frecencyCount ?? 0)}
              <span className="font-code ml-1">
                {snapshot?.configDir ?? "%APPDATA%\\nasus-find"}
              </span>
            </p>
          </div>
          <button
            type="button"
            disabled={busy || (snapshot?.frecencyCount ?? 0) === 0}
            onClick={() => void handleClearFrecency()}
            className={`ui-transition shrink-0 ${pillRadius} px-3 py-1.5 text-[13px] hover:bg-[var(--bg-hover)] disabled:opacity-45`}
            style={{
              border: "1px solid var(--border-hairline)",
              color: "var(--text-secondary)",
            }}
          >
            {msg.frecencyClearBtn}
          </button>
        </section>
      </div>
    </main>
  );
}

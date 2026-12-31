import type { UiLanguage } from "./appearance";

export interface Messages {
  // Scope tabs
  scopeAll: string;
  scopeFile: string;
  scopeProject: string;
  scopeAi: string;
  scopeFts: string;
  scopeShortAll: string;
  scopeShortFile: string;
  scopeShortProject: string;
  scopeShortAi: string;
  scopeShortFts: string;

  // Search bar & header
  searchPlaceholder: string;
  searchAriaLabel: string;
  clear: string;
  historyTitle: string;
  historyHint: string;
  clearHistory: string;
  resultsCount: (n: number) => string;
  resultsListHeader: (n: number, isFts: boolean) => string;
  sortHint: (isFts: boolean) => string;
  modeWorkspace: string;
  modeFullDisk: string;
  modeToggleTitle: string;

  // Tooltips & icon controls
  helpTooltip: string;
  previewTooltip: string;
  settingsTooltip: string;
  themeTooltip: (isDark: boolean) => string;
  reindexTooltip: string;
  maximizeTooltip: (isMaximized: boolean) => string;
  hideTooltip: string;

  // Empty states
  emptyFtsIndexing: string;
  emptyWorkspaceIndexing: string;
  emptyFtsNoResult: string;
  emptyAiNoResult: string;
  emptyGeneralNoResult: string;
  emptyFtsTip: string;
  emptyGeneralTip: string;
  previewEmptyTitle: string;
  previewEmptyTip: string;

  // Actions & preview
  actionOpen: string;
  actionOpenChat: string;
  actionIde: string;
  actionTerminal: string;
  actionReveal: string;
  actionCopyPath: string;
  actionCopyChat: string;
  actionCopied: string;
  actionCopy: string;
  actionCopyCode: string;
  mdShowSource: string;
  mdShowRendered: string;
  wrapOn: string;
  wrapOff: string;
  previewLoading: string;
  previewNone: string;
  previewImageTooBig: string;
  previewBinaryTitle: string;
  previewBinaryTip: (size: string) => string;
  previewTruncated64k: string;
  previewMdTruncated: string;
  previewSessionTruncated: string;
  previewDirEmpty: string;
  previewDirTip: string;
  previewDirTruncated: string;
  previewImageMeta: (ext: string, size: string) => string;
  roleUser: string;
  roleAssistantFallback: string;
  messagesCount: (n: number) => string;
  kindProject: string;
  kindAi: string;
  kindDir: string;
  kindFile: (ext: string | null) => string;
  unknownTime: string;
  justNow: string;
  minsAgo: (n: number) => string;
  hoursAgo: (n: number) => string;
  daysAgo: (n: number) => string;

  // Filter chips
  chipFtsAi: string;
  chipFtsDoc: string;
  chipExt: (v: string) => string;
  chipKind: (v: string) => string;
  chipSize: (v: string) => string;
  chipDate: (v: string) => string;
  chipDir: (v: string) => string;
  chipNoExt: string;
  chipExclude: (v: string) => string;
  chipRemoveTitle: (raw: string) => string;

  // Status bar
  footerShortcuts: string;
  footerSyntaxShort: string;
  statusIndexing: string;
  statusSummary: (total: number, sessions: number, ftsEnabled: boolean, ftsIndexing: boolean, ftsDocs: number, ms: number) => string;

  // Toasts
  toastSearchFailed: (err: string) => string;
  toastReindexing: string;
  toastClipboardFailed: string;
  toastCopiedChat: string;
  toastCopiedPath: string;
  toastCopiedFilename: string;
  toastCopiedMsg: string;
  toastCopiedCode: string;
  toastPastedCleaned: string;
  toastNeedNtfsService: string;
  toastSwitchedFullDisk: string;
  toastSwitchedWorkspace: string;

  // Settings panel
  settingsTitle: string;
  settingsSubtitle: string;
  settingsBack: string;

  appearanceSectionTitle: string;
  appearanceSectionDesc: string;
  labelAppearanceMode: string;
  modeSystem: string;
  modeLight: string;
  modeDark: string;
  labelAccentPalette: string;
  labelDynamicBg: string;
  bgRain: string;
  bgSnow: string;
  bgMeteor: string;
  bgFirefly: string;
  bgOff: string;
  labelLanguage: string;

  indexModeTitle: string;
  indexModeDesc: string;
  indexModeWorkspace: string;
  indexModeFullDisk: string;
  ntfsDetecting: string;
  ntfsCheckBtn: string;
  ntfsInstallBtn: string;
  ntfsToastOnline: (msg: string) => string;
  ntfsToastOffline: string;
  ntfsToastSavedFallback: string;

  rootsTitle: string;
  rootsResetBtn: string;
  rootsPlaceholder: string;
  rootsBrowseBtn: string;
  rootsAddBtn: string;
  rootsEmpty: string;
  rootsRemoveBtn: string;
  rootsErrorEmpty: string;
  rootsToastAdded: string;
  rootsToastRemoved: string;
  rootsToastReset: string;

  desktopTitle: string;
  desktopDesc: string;
  labelShortcut: string;
  labelIde: string;
  ideAuto: string;
  labelHideOnBlur: string;
  descHideOnBlur: string;
  labelStartup: string;
  descStartup: string;
  toastShortcutUpdated: (sc: string) => string;
  toastIdeUpdated: string;
  toastBlurOn: string;
  toastBlurOff: string;
  toastStartupOn: string;
  toastStartupOff: string;

  aiTitle: string;
  aiDesc: string;
  toastAiOn: string;
  toastAiOff: string;

  ftsTitle: string;
  ftsDescPrefix: string;
  ftsDescSuffix: string;
  ftsStatusSyncing: string;
  ftsStatusSummary: (docs: number, size: string) => string;
  ftsRebuildBtn: string;
  ftsPlaceholder: string;
  ftsAddBtn: string;
  ftsEmpty: string;
  ftsErrorEmpty: string;
  ftsToastOn: string;
  ftsToastOff: string;
  ftsToastAdded: string;
  ftsToastRemoved: string;
  ftsToastRebuilding: string;

  frecencyTitle: string;
  frecencyDesc: (count: number) => string;
  frecencyClearBtn: string;
  frecencyToastCleared: string;

  // Help modal
  helpTitle: string;
  helpSubtitle: string;
  helpCloseAria: string;
  helpSyntaxHeading: string;
  helpShortcutsHeading: string;
  helpSyntaxItems: Array<{ example: string; desc: string }>;
  helpShortcutItems: Array<{ keys: string; desc: string }>;
}

const ZH: Messages = {
  scopeAll: "全部",
  scopeFile: "文件",
  scopeProject: "仓库",
  scopeAi: "AI 会话",
  scopeFts: "正文",
  scopeShortAll: "全部",
  scopeShortFile: "文件",
  scopeShortProject: "仓库",
  scopeShortAi: "AI",
  scopeShortFts: "正文",

  searchPlaceholder: "搜索文件、拼音、驼峰，或 fts: / ext:（Ctrl+/ 速查）",
  searchAriaLabel: "搜索本地文件、仓库或 AI 会话",
  clear: "清空",
  historyTitle: "最近搜索历史 (Alt+↑/↓)",
  historyHint: "最近搜索（Alt+↑ / ↓ 快速回溯）",
  clearHistory: "清空历史",
  resultsCount: (n) => `${n} 项结果`,
  resultsListHeader: (n, isFts) => (isFts ? `全文命中 · ${n} 项` : `匹配结果 · ${n} 项`),
  sortHint: (isFts) => (isFts ? "BM25 + 频次" : "相关性 + 频次"),
  modeWorkspace: "工作区",
  modeFullDisk: "全盘 NTFS",
  modeToggleTitle: "切换仅工作区 / 全盘 NTFS 模式",

  helpTooltip: "搜索语法与快捷键速查 (Ctrl+/)",
  previewTooltip: "展开 / 折叠右侧预览 (Alt+P)",
  settingsTooltip: "外观、索引目录与偏好设置 (Ctrl+,)",
  themeTooltip: (isDark) => (isDark ? "切换至浅色外观" : "切换至深色外观"),
  reindexTooltip: "重新构建索引 (F5)",
  maximizeTooltip: (isMaximized) =>
    isMaximized ? "还原窗口大小" : "最大化窗口（可双击顶栏）",
  hideTooltip: "隐藏窗口 (Esc)",

  emptyFtsIndexing: "正在构建全文正文索引...",
  emptyWorkspaceIndexing: "正在建立工作区索引...",
  emptyFtsNoResult: "未找到匹配的正文内容",
  emptyAiNoResult: "未找到匹配的本地 AI 会话记录",
  emptyGeneralNoResult: "没有匹配的文件或仓库",
  emptyFtsTip: "支持检索 AI 长对话与知识库文档正文，可在设置 (Ctrl+,) 中添加知识库目录",
  emptyGeneralTip: "支持拼音首字母、驼峰缩写，或输入 fts: / p: / ext: 精准筛选",
  previewEmptyTitle: "选择左侧条目即可即时预览",
  previewEmptyTip: "代码、文档、目录结构与开发者快捷动作一屏直达",

  actionOpen: "打开",
  actionOpenChat: "打开对话",
  actionIde: "IDE",
  actionTerminal: "终端",
  actionReveal: "定位",
  actionCopyPath: "复制路径",
  actionCopyChat: "复制对话",
  actionCopied: "已复制",
  actionCopy: "复制",
  actionCopyCode: "复制代码",
  mdShowSource: "查看源码",
  mdShowRendered: "渲染预览",
  wrapOn: "自动换行",
  wrapOff: "横向滚动",
  previewLoading: "正在读取预览内容...",
  previewNone: "暂无可预览内容",
  previewImageTooBig: "图片文件超过 4 MB 预览上限",
  previewBinaryTitle: "二进制文件暂不提供文本预览",
  previewBinaryTip: (size) => `文件大小 ${size}，按 Enter 可直接用默认程序打开`,
  previewTruncated64k: "文件较大，预览已截断至前 64 KB",
  previewMdTruncated: "文档较大，预览已截断至前 64 KB",
  previewSessionTruncated: "会话较长，当前展示匹配上下文或最近 60 条对话",
  previewDirEmpty: "空目录",
  previewDirTip: "单击子目录可继续钻取筛选，双击任意条目直接打开",
  previewDirTruncated: "目录条目较多，当前展示前 80 项",
  previewImageMeta: (ext, size) => `${ext.toUpperCase()} 图片 · ${size}`,
  roleUser: "你",
  roleAssistantFallback: "AI 助手",
  messagesCount: (n) => `${n} 条对话`,
  kindProject: "Git 仓库",
  kindAi: "AI 会话",
  kindDir: "目录",
  kindFile: (ext) => (ext ? `${ext.toUpperCase()} 文件` : "文件"),
  unknownTime: "未知时间",
  justNow: "刚刚",
  minsAgo: (n) => `${n} 分钟前`,
  hoursAgo: (n) => `${n} 小时前`,
  daysAgo: (n) => `${n} 天前`,

  chipFtsAi: "仅 AI 对话",
  chipFtsDoc: "仅知识库",
  chipExt: (v) => `后缀 ${v}`,
  chipKind: (v) => `类别 ${v}`,
  chipSize: (v) => `大小 ${v}`,
  chipDate: (v) => `日期 ${v}`,
  chipDir: (v) => `目录 ${v}`,
  chipNoExt: "无后缀",
  chipExclude: (v) => `排除 ${v}`,
  chipRemoveTitle: (raw) => `点击移除筛选：${raw}`,

  footerShortcuts: "↑↓ 选择 · Alt+1~9 直达 · Ctrl+/ 语法速查 · Alt+P 预览 · Esc 隐藏",
  footerSyntaxShort: "Ctrl+/ 语法",
  statusIndexing: "索引扫描中...",
  statusSummary: (total, sessions, ftsEnabled, ftsIndexing, ftsDocs, ms) =>
    `已索引 ${total.toLocaleString()} 项${sessions > 0 ? ` (${sessions} 会话)` : ""}${
      ftsEnabled
        ? ftsIndexing
          ? " · 正文同步中..."
          : ftsDocs > 0
            ? ` · 正文 ${ftsDocs} 篇`
            : ""
        : ""
    } · ${ms} ms`,

  toastSearchFailed: (err) => `搜索失败：${err}`,
  toastReindexing: "正在后台重新扫描工作区...",
  toastClipboardFailed: "剪贴板写入失败",
  toastCopiedChat: "已复制完整对话内容",
  toastCopiedPath: "已复制完整路径",
  toastCopiedFilename: "已复制文件名",
  toastCopiedMsg: "已复制该条对话",
  toastCopiedCode: "已复制代码块",
  toastPastedCleaned: "已自动清洗粘贴路径",
  toastNeedNtfsService: "开启全盘模式需先安装独立 NTFS 服务",
  toastSwitchedFullDisk: "已切换至全盘 NTFS 秒搜模式",
  toastSwitchedWorkspace: "已切换至仅工作区模式",

  settingsTitle: "外观、索引目录与偏好设置",
  settingsSubtitle: "所有外观偏好、索引目录与高频学习记录均保存在本机，立即生效",
  settingsBack: "返回搜索",

  appearanceSectionTitle: "外观与语言",
  appearanceSectionDesc: "自由组合深浅模式、8 套全界面配色、4 套氛围动态背景与中英双语",
  labelAppearanceMode: "外观模式",
  modeSystem: "跟随系统",
  modeLight: "浅色",
  modeDark: "深色",
  labelAccentPalette: "配色主题",
  labelDynamicBg: "动态背景",
  bgRain: "雷雨",
  bgSnow: "初雪",
  bgMeteor: "星陨",
  bgFirefly: "萤火",
  bgOff: "关闭",
  labelLanguage: "界面语言",

  indexModeTitle: "索引引擎模式（工作区 / 全盘 NTFS）",
  indexModeDesc: "主程序始终以普通用户权限运行；全盘模式仅通过独立服务只读本地 NTFS 卷，不写磁盘、不联网",
  indexModeWorkspace: "仅工作区",
  indexModeFullDisk: "全盘 NTFS",
  ntfsDetecting: "正在检测独立 NTFS 服务状态...",
  ntfsCheckBtn: "检测",
  ntfsInstallBtn: "安装全盘服务",
  ntfsToastOnline: (msg) => `NTFS 服务已在线：${msg}`,
  ntfsToastOffline: "未检测到运行中的 NTFS 服务",
  ntfsToastSavedFallback: "已保存全盘偏好；服务未运行时将自动降级为工作区模式",

  rootsTitle: "自定义索引目录",
  rootsResetBtn: "恢复默认目录",
  rootsPlaceholder: "输入或粘贴本地目录路径，例如 D:\\workspace",
  rootsBrowseBtn: "浏览选择",
  rootsAddBtn: "添加目录",
  rootsEmpty: "当前未配置任何文件索引目录（仍可单独检索本地 AI 会话）",
  rootsRemoveBtn: "移除",
  rootsErrorEmpty: "请输入或选择目录路径",
  rootsToastAdded: "已添加索引目录，正在后台刷新索引",
  rootsToastRemoved: "已移除目录并更新索引",
  rootsToastReset: "已恢复默认索引目录",

  desktopTitle: "桌面端交互与行为偏好",
  desktopDesc: "自定义全局呼出快捷键、默认 IDE 与窗口焦点策略（已内置单实例防重复启动）",
  labelShortcut: "全局呼出快捷键",
  labelIde: "默认 IDE（Ctrl+E）",
  ideAuto: "自动检测",
  labelHideOnBlur: "失焦自动隐藏窗口",
  descHideOnBlur: "切去其他软件时自动收起悬浮框",
  labelStartup: "开机自启动",
  descStartup: "登录 Windows 后自动常驻托盘",
  toastShortcutUpdated: (sc) => `全局快捷键已更新为 ${sc}`,
  toastIdeUpdated: "已更新默认 IDE 偏好",
  toastBlurOn: "已开启窗口失焦自动隐藏",
  toastBlurOff: "已关闭失焦自动隐藏（窗口将保持显示）",
  toastStartupOn: "已开启 Windows 登录自动启动",
  toastStartupOff: "已取消开机自启动",

  aiTitle: "本地 AI 会话只读索引",
  aiDesc: "自动只读解析 Antigravity / Gemini、Codex 与 Claude Code 本地会话记录，不修改原文件",
  toastAiOn: "已开启本地 AI 会话只读索引",
  toastAiOff: "已关闭本地 AI 会话索引",

  ftsTitle: "全文正文检索（AI 长对话 + 知识目录）",
  ftsDescPrefix: "使用 ",
  ftsDescSuffix: " 或顶部「正文」标签秒搜 AI 完整对话与指定知识库纯文本 / Markdown / 代码文档（15 MB 写缓冲用完即释，不扫描全盘正文）",
  ftsStatusSyncing: "正在后台增量同步全文正文索引...",
  ftsStatusSummary: (docs, size) => `已索引 ${docs} 篇正文 · 磁盘占用 ${size}`,
  ftsRebuildBtn: "重建全文索引",
  ftsPlaceholder: "添加知识库 / 笔记目录（如 D:\\notes、Obsidian 仓库）",
  ftsAddBtn: "添加知识库",
  ftsEmpty: "暂未添加自定义知识库目录（当前已自动索引本地 AI 长对话完整正文）",
  ftsErrorEmpty: "请输入或选择知识库目录路径",
  ftsToastOn: "已开启全文正文检索，正在后台增量同步",
  ftsToastOff: "已关闭全文正文检索",
  ftsToastAdded: "已添加知识库目录，正在后台同步正文索引",
  ftsToastRemoved: "已移除知识库目录并同步清理全文索引",
  ftsToastRebuilding: "正在后台全量重建全文正文索引...",

  frecencyTitle: "高频访问排序持久化（Frecency）",
  frecencyDesc: (count) => `已记住 ${count} 条常用文件或会话的访问频次；本地存储位置：`,
  frecencyClearBtn: "清空学习记录",
  frecencyToastCleared: "已清空高频排序学习记录",

  helpTitle: "搜索语法与 Windows 快捷键速查",
  helpSubtitle: "点击左侧任意语法示例可直接填入搜索框；支持直接粘贴带引号、file:/// 或 :行号:列号 的路径",
  helpCloseAria: "关闭速查",
  helpSyntaxHeading: "搜索语法（点击填入）",
  helpShortcutsHeading: "Windows 键盘快捷键",
  helpSyntaxItems: [
    { example: "fts:分布式锁", desc: "全文正文检索（AI 长对话完整正文 + 知识库文档，带命中高亮片段）" },
    { example: "fts:ai: Redisson", desc: "仅全文检索本地 AI 长对话正文（也支持 fts:doc: 仅搜知识库文档）" },
    { example: "foo bar", desc: "同时包含多个词（支持 \"带空格词组\"）" },
    { example: "makefile | *.rs", desc: "竖线表示 OR，命中任一条件" },
    { example: "readme !node_modules", desc: "感叹号排除指定词或目录" },
    { example: "User*Service.java", desc: "通配符 *（任意字符）与 ?（单字符）" },
    { example: "regex:^IMG_\\d+", desc: "正则表达式匹配文件名或路径" },
    { example: "ext:rs;ts;tsx", desc: "多后缀筛选（支持 ; 或 , 分隔）" },
    { example: "noext:", desc: "仅查找无扩展名文件（Makefile、.env）" },
    { example: "kind:code", desc: "按类别筛选：code / doc / image / video / audio / archive / config" },
    { example: "file: / folder: / p: / ai:", desc: "按类型限定：文件 / 文件夹 / Git 仓库 / AI 会话" },
    { example: "size:>10mb", desc: "大小筛选，支持 <500kb、1mb..5mb、empty" },
    { example: "dm:today", desc: "修改日期：today / week / 7d / 2026-12-01..2026-12-30" },
    { example: "D:\\projects\\ matcher", desc: "限定目录范围（也支持 in:目录名 与 ~/Desktop/）" },
  ],
  helpShortcutItems: [
    { keys: "Alt + Space", desc: "全局呼出 / 隐藏悬浮框" },
    { keys: "Ctrl + / 或 F1", desc: "打开 / 关闭语法与快捷键速查" },
    { keys: "Ctrl + ,", desc: "打开 / 关闭外观与偏好设置" },
    { keys: "F5 或 Ctrl + R", desc: "后台立即重扫索引" },
    { keys: "↑ ↓ / Ctrl + N P", desc: "上下切换结果（PageUp / Down 翻页）" },
    { keys: "Ctrl + Tab", desc: "循环切换范围标签" },
    { keys: "Alt + 1 ~ 9", desc: "一键直接打开列表第 1--9 项" },
    { keys: "Alt + ↑ / ↓", desc: "回溯最近搜索历史" },
    { keys: "Alt + P", desc: "展开 / 折叠右侧预览面板" },
    { keys: "Ctrl + L", desc: "聚焦搜索框并全选输入" },
    { keys: "Enter", desc: "使用系统默认程序打开" },
    { keys: "Ctrl + Enter / Ctrl + O", desc: "在资源管理器中定位目录" },
    { keys: "Ctrl + E / Ctrl + T", desc: "IDE 打开 / 终端进入目录" },
    { keys: "Ctrl + C / Ctrl + Shift + C", desc: "复制完整路径或对话 / 仅复制文件名" },
    { keys: "Esc", desc: "逐级返回：关浮层 -> 回输入 -> 清空 -> 隐藏" },
  ],
};

const EN: Messages = {
  scopeAll: "All",
  scopeFile: "Files",
  scopeProject: "Repos",
  scopeAi: "AI Chats",
  scopeFts: "Full-Text",
  scopeShortAll: "All",
  scopeShortFile: "Files",
  scopeShortProject: "Repos",
  scopeShortAi: "AI",
  scopeShortFts: "FTS",

  searchPlaceholder: "Search files, Pinyin, CamelCase, or fts: / ext: (Ctrl+/)",
  searchAriaLabel: "Search local files, repositories, or AI sessions",
  clear: "Clear",
  historyTitle: "Recent search history (Alt+↑/↓)",
  historyHint: "Recent searches (Alt+↑ / ↓ to cycle)",
  clearHistory: "Clear",
  resultsCount: (n) => `${n} results`,
  resultsListHeader: (n, isFts) => (isFts ? `Full-Text · ${n} hits` : `Matches · ${n} items`),
  sortHint: (isFts) => (isFts ? "BM25 + Frecency" : "Relevance + Frecency"),
  modeWorkspace: "Workspace",
  modeFullDisk: "Full NTFS",
  modeToggleTitle: "Switch Workspace / Full-Disk NTFS mode",

  helpTooltip: "Search syntax & shortcuts (Ctrl+/)",
  previewTooltip: "Toggle preview pane (Alt+P)",
  settingsTooltip: "Appearance, indexing & preferences (Ctrl+,)",
  themeTooltip: (isDark) => (isDark ? "Switch to Light mode" : "Switch to Dark mode"),
  reindexTooltip: "Rebuild index (F5)",
  maximizeTooltip: (isMaximized) =>
    isMaximized ? "Restore window size" : "Maximize window (or double-click header)",
  hideTooltip: "Hide window (Esc)",

  emptyFtsIndexing: "Building full-text index...",
  emptyWorkspaceIndexing: "Scanning workspace index...",
  emptyFtsNoResult: "No matching full-text content",
  emptyAiNoResult: "No matching local AI sessions",
  emptyGeneralNoResult: "No matching files or repositories",
  emptyFtsTip: "Search full AI transcripts and knowledge docs; add folders in Settings (Ctrl+,)",
  emptyGeneralTip: "Supports Pinyin initials, CamelCase, or fts: / p: / ext: filters",
  previewEmptyTitle: "Select an item to preview instantly",
  previewEmptyTip: "Code, Markdown, directories, and developer actions in one view",

  actionOpen: "Open",
  actionOpenChat: "Open Chat",
  actionIde: "IDE",
  actionTerminal: "Terminal",
  actionReveal: "Reveal",
  actionCopyPath: "Copy Path",
  actionCopyChat: "Copy Chat",
  actionCopied: "Copied",
  actionCopy: "Copy",
  actionCopyCode: "Copy Code",
  mdShowSource: "Source",
  mdShowRendered: "Rendered",
  wrapOn: "Wrap",
  wrapOff: "Scroll",
  previewLoading: "Loading preview...",
  previewNone: "No preview available",
  previewImageTooBig: "Image exceeds 4 MB preview limit",
  previewBinaryTitle: "Binary files are not previewed as text",
  previewBinaryTip: (size) => `File size ${size}. Press Enter to open with default app.`,
  previewTruncated64k: "Large file: preview truncated to first 64 KB",
  previewMdTruncated: "Large document: preview truncated to first 64 KB",
  previewSessionTruncated: "Long session: showing matched turns or latest 60 messages",
  previewDirEmpty: "Empty directory",
  previewDirTip: "Click a subfolder to drill down; double-click any item to open",
  previewDirTruncated: "Showing first 80 directory entries",
  previewImageMeta: (ext, size) => `${ext.toUpperCase()} Image · ${size}`,
  roleUser: "You",
  roleAssistantFallback: "AI Assistant",
  messagesCount: (n) => `${n} msgs`,
  kindProject: "Git Repo",
  kindAi: "AI Session",
  kindDir: "Folder",
  kindFile: (ext) => (ext ? `${ext.toUpperCase()} File` : "File"),
  unknownTime: "Unknown",
  justNow: "Just now",
  minsAgo: (n) => `${n}m ago`,
  hoursAgo: (n) => `${n}h ago`,
  daysAgo: (n) => `${n}d ago`,

  chipFtsAi: "AI Only",
  chipFtsDoc: "Docs Only",
  chipExt: (v) => `Ext ${v}`,
  chipKind: (v) => `Kind ${v}`,
  chipSize: (v) => `Size ${v}`,
  chipDate: (v) => `Date ${v}`,
  chipDir: (v) => `Dir ${v}`,
  chipNoExt: "No Ext",
  chipExclude: (v) => `Exclude ${v}`,
  chipRemoveTitle: (raw) => `Remove filter: ${raw}`,

  footerShortcuts: "↑↓ Navigate · Alt+1~9 Open · Ctrl+/ Syntax · Alt+P Preview · Esc Hide",
  footerSyntaxShort: "Ctrl+/ Syntax",
  statusIndexing: "Indexing...",
  statusSummary: (total, sessions, ftsEnabled, ftsIndexing, ftsDocs, ms) =>
    `${total.toLocaleString()} indexed${sessions > 0 ? ` (${sessions} chats)` : ""}${
      ftsEnabled
        ? ftsIndexing
          ? " · FTS syncing..."
          : ftsDocs > 0
            ? ` · ${ftsDocs} FTS docs`
            : ""
        : ""
    } · ${ms} ms`,

  toastSearchFailed: (err) => `Search failed: ${err}`,
  toastReindexing: "Re-scanning workspace in background...",
  toastClipboardFailed: "Failed to write clipboard",
  toastCopiedChat: "Copied conversation text",
  toastCopiedPath: "Copied full path",
  toastCopiedFilename: "Copied filename",
  toastCopiedMsg: "Copied message",
  toastCopiedCode: "Copied code block",
  toastPastedCleaned: "Cleaned pasted path automatically",
  toastNeedNtfsService: "Install standalone NTFS service in Settings first",
  toastSwitchedFullDisk: "Switched to Full-Disk NTFS mode",
  toastSwitchedWorkspace: "Switched to Workspace mode",

  settingsTitle: "Appearance, Indexing & Preferences",
  settingsSubtitle: "All appearance preferences, index folders, and frecency data stay local and apply instantly",
  settingsBack: "Back to Search",

  appearanceSectionTitle: "Appearance & Language",
  appearanceSectionDesc: "Customize light/dark mode, 8 full-surface color themes, 4 ambient backgrounds, and language",
  labelAppearanceMode: "Appearance",
  modeSystem: "System",
  modeLight: "Light",
  modeDark: "Dark",
  labelAccentPalette: "Accent Theme",
  labelDynamicBg: "Ambient Background",
  bgRain: "Rain",
  bgSnow: "Snow",
  bgMeteor: "Meteor",
  bgFirefly: "Firefly",
  bgOff: "Off",
  labelLanguage: "Language",

  indexModeTitle: "Index Engine Mode (Workspace / Full-Disk NTFS)",
  indexModeDesc: "Main app runs zero-UAC; full-disk mode reads local NTFS volumes strictly read-only via standalone service",
  indexModeWorkspace: "Workspace",
  indexModeFullDisk: "Full NTFS",
  ntfsDetecting: "Checking standalone NTFS service status...",
  ntfsCheckBtn: "Check",
  ntfsInstallBtn: "Install Service",
  ntfsToastOnline: (msg) => `NTFS service online: ${msg}`,
  ntfsToastOffline: "No running NTFS service detected",
  ntfsToastSavedFallback: "Full-disk preference saved; falls back to Workspace until service runs",

  rootsTitle: "Custom Workspace Roots",
  rootsResetBtn: "Reset Defaults",
  rootsPlaceholder: "Enter or paste a local folder path, e.g. D:\\workspace",
  rootsBrowseBtn: "Browse",
  rootsAddBtn: "Add Folder",
  rootsEmpty: "No workspace folders configured (local AI sessions remain searchable)",
  rootsRemoveBtn: "Remove",
  rootsErrorEmpty: "Please enter or choose a folder path",
  rootsToastAdded: "Folder added, refreshing index in background",
  rootsToastRemoved: "Folder removed and index updated",
  rootsToastReset: "Restored default scan folders",

  desktopTitle: "Desktop Interaction & Window Behavior",
  desktopDesc: "Customize global hotkey, preferred IDE, and focus behavior (single-instance built in)",
  labelShortcut: "Global Hotkey",
  labelIde: "Preferred IDE (Ctrl+E)",
  ideAuto: "Auto Detect",
  labelHideOnBlur: "Hide on Blur",
  descHideOnBlur: "Automatically hide overlay when switching apps",
  labelStartup: "Launch at Startup",
  descStartup: "Start minimized to tray on Windows sign-in",
  toastShortcutUpdated: (sc) => `Global hotkey updated to ${sc}`,
  toastIdeUpdated: "Preferred IDE updated",
  toastBlurOn: "Auto-hide on blur enabled",
  toastBlurOff: "Auto-hide on blur disabled",
  toastStartupOn: "Launch at Windows startup enabled",
  toastStartupOff: "Launch at startup disabled",

  aiTitle: "Read-Only Local AI Session Indexing",
  aiDesc: "Safely indexes Antigravity / Gemini, Codex, and Claude Code transcripts without modifying source files",
  toastAiOn: "Local AI session indexing enabled",
  toastAiOff: "Local AI session indexing disabled",

  ftsTitle: "Full-Text Content Search (AI Long Chats + Knowledge Roots)",
  ftsDescPrefix: "Use ",
  ftsDescSuffix: " or the Full-Text tab to search complete AI transcripts and knowledge folders (15 MB ephemeral writer, never scans whole disk)",
  ftsStatusSyncing: "Syncing full-text index in background...",
  ftsStatusSummary: (docs, size) => `${docs} docs indexed · Disk ${size}`,
  ftsRebuildBtn: "Rebuild FTS",
  ftsPlaceholder: "Add notes / knowledge folder (e.g. D:\\notes, Obsidian vault)",
  ftsAddBtn: "Add Folder",
  ftsEmpty: "No custom knowledge folders yet (local AI transcripts are indexed automatically)",
  ftsErrorEmpty: "Please enter or choose a knowledge folder path",
  ftsToastOn: "Full-text search enabled, syncing in background",
  ftsToastOff: "Full-text search disabled",
  ftsToastAdded: "Knowledge folder added, syncing content index",
  ftsToastRemoved: "Knowledge folder removed and index cleaned",
  ftsToastRebuilding: "Rebuilding full-text index in background...",

  frecencyTitle: "Frecency Ranking Persistence",
  frecencyDesc: (count) => `Remembering ${count} frequently opened items · Local path:`,
  frecencyClearBtn: "Clear History",
  frecencyToastCleared: "Cleared frecency history",

  helpTitle: "Search Syntax & Windows Shortcuts",
  helpSubtitle: "Click any syntax example on the left to insert; pasted file:/// links, quotes, and :line:col are auto-cleaned",
  helpCloseAria: "Close help",
  helpSyntaxHeading: "Search Syntax (Click to try)",
  helpShortcutsHeading: "Windows Shortcuts",
  helpSyntaxItems: [
    { example: "fts:distributed lock", desc: "Full-text search across AI transcripts & knowledge docs with snippets" },
    { example: "fts:ai: Redisson", desc: "Search local AI long transcripts only (or fts:doc: for knowledge docs)" },
    { example: "foo bar", desc: "Match all terms (supports \"quoted phrases\")" },
    { example: "makefile | *.rs", desc: "Pipe for OR -- match either branch" },
    { example: "readme !node_modules", desc: "Bang to exclude terms or folders" },
    { example: "User*Service.java", desc: "Wildcards * (any chars) and ? (single char)" },
    { example: "regex:^IMG_\\d+", desc: "Regular expression on filename or path" },
    { example: "ext:rs;ts;tsx", desc: "Multi-extension filter (; or , separated)" },
    { example: "noext:", desc: "Files without an extension (Makefile, .env)" },
    { example: "kind:code", desc: "Category: code / doc / image / video / audio / archive / config" },
    { example: "file: / folder: / p: / ai:", desc: "Restrict kind: file / folder / Git repo / AI session" },
    { example: "size:>10mb", desc: "Size range: <500kb, 1mb..5mb, empty" },
    { example: "dm:today", desc: "Modified date: today / week / 7d / 2026-12-01..2026-12-30" },
    { example: "D:\\projects\\ matcher", desc: "Scope to folder (also supports in:folder and ~/Desktop/)" },
  ],
  helpShortcutItems: [
    { keys: "Alt + Space", desc: "Toggle floating search workbench globally" },
    { keys: "Ctrl + / or F1", desc: "Toggle syntax & shortcuts cheat sheet" },
    { keys: "Ctrl + ,", desc: "Toggle appearance & preferences" },
    { keys: "F5 or Ctrl + R", desc: "Rescan index in background" },
    { keys: "↑ ↓ / Ctrl + N P", desc: "Move selection (PageUp / PageDown)" },
    { keys: "Ctrl + Tab", desc: "Cycle scope tabs" },
    { keys: "Alt + 1 ~ 9", desc: "Open item 1--9 directly" },
    { keys: "Alt + ↑ / ↓", desc: "Cycle recent search history" },
    { keys: "Alt + P", desc: "Toggle preview pane" },
    { keys: "Ctrl + L", desc: "Focus & select search input" },
    { keys: "Enter", desc: "Open with system default app" },
    { keys: "Ctrl + Enter / Ctrl + O", desc: "Reveal in Windows Explorer" },
    { keys: "Ctrl + E / Ctrl + T", desc: "Open in IDE / open terminal" },
    { keys: "Ctrl + C / Ctrl + Shift + C", desc: "Copy path or chat / copy filename only" },
    { keys: "Esc", desc: "Close modal -> focus input -> clear -> hide" },
  ],
};

export function getMessages(lang: UiLanguage): Messages {
  return lang === "en" ? EN : ZH;
}

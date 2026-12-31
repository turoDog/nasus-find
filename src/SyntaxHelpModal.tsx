import { X } from "lucide-react";

const SYNTAX_ITEMS = [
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
];

const SHORTCUT_ITEMS = [
  { keys: "Alt + Space", desc: "全局呼出 / 隐藏悬浮框" },
  { keys: "Ctrl + / 或 F1", desc: "打开 / 关闭语法与快捷键速查" },
  { keys: "Ctrl + ,", desc: "打开 / 关闭索引目录与偏好设置" },
  { keys: "F5 或 Ctrl + R", desc: "后台立即重扫索引" },
  { keys: "↑ ↓ / Ctrl + N P", desc: "上下切换结果（PageUp / Down 翻页）" },
  { keys: "Ctrl + Tab", desc: "循环切换顶部范围标签" },
  { keys: "Alt + 1 ~ 9", desc: "一键直接打开列表第 1--9 项" },
  { keys: "Alt + ↑ / ↓", desc: "回溯最近搜索历史" },
  { keys: "Alt + P", desc: "展开 / 折叠右侧预览面板" },
  { keys: "Ctrl + L", desc: "聚焦搜索框并全选输入" },
  { keys: "Enter", desc: "使用系统默认程序打开" },
  { keys: "Ctrl + Enter / Ctrl + O", desc: "在资源管理器中定位目录" },
  { keys: "Ctrl + E / Ctrl + T", desc: "IDE 打开 / 终端进入目录" },
  { keys: "Ctrl + C / Ctrl + Shift + C", desc: "复制完整路径或对话 / 仅复制文件名" },
  { keys: "Esc", desc: "逐级返回：关浮层 -> 回输入 -> 清空 -> 隐藏" },
];

export function SyntaxHelpModal({
  onTryExample,
  onClose,
}: {
  onTryExample: (example: string) => void;
  onClose: () => void;
}) {
  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="搜索语法与快捷键速查"
      className="fixed inset-0 z-50 flex items-center justify-center p-5"
      style={{ backgroundColor: "rgba(15, 23, 42, 0.36)" }}
      onClick={onClose}
    >
      <div
        className="w-full max-w-[860px] max-h-[530px] flex flex-col rounded-xl overflow-hidden shadow-xl"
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
              搜索语法与 Windows 快捷键速查
            </h2>
            <p
              className="mt-0.5 text-[13px]"
              style={{ color: "var(--text-muted)" }}
            >
              点击左侧任意语法示例可直接填入搜索框；支持直接粘贴带引号、file:/// 或 :行号:列号 的路径
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="关闭速查"
            className="ui-transition rounded-md p-1.5 hover:bg-[var(--bg-hover)]"
            style={{ color: "var(--text-muted)" }}
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex-1 min-h-0 grid grid-cols-2 divide-x overflow-y-auto" style={{ borderColor: "var(--border-hairline)" }}>
          {/* Left: Syntax */}
          <div className="p-4 space-y-1">
            <h3
              className="px-2 pb-1.5 text-[13px] font-semibold"
              style={{ color: "var(--text-secondary)" }}
            >
              搜索语法（点击填入）
            </h3>
            {SYNTAX_ITEMS.map((item) => {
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
                    className="font-code text-[13px] font-medium"
                    style={{ color: "var(--accent)" }}
                  >
                    {item.example}
                  </div>
                  <div
                    className="text-[13px]"
                    style={{ color: "var(--text-muted)" }}
                  >
                    {item.desc}
                  </div>
                </button>
              );
            })}
          </div>

          {/* Right: Windows Shortcuts */}
          <div
            className="p-4 space-y-1"
            style={{ borderLeft: "1px solid var(--border-hairline)" }}
          >
            <h3
              className="px-2 pb-1.5 text-[13px] font-semibold"
              style={{ color: "var(--text-secondary)" }}
            >
              Windows 键盘快捷键
            </h3>
            {SHORTCUT_ITEMS.map((sc) => (
              <div
                key={sc.keys}
                className="flex items-baseline justify-between gap-3 rounded-md px-2 py-1.5 text-[13px]"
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

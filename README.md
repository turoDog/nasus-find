# nasus-find

面向 Windows 开发者与 AI 重度用户的开源极速搜索工作台（Rust + Tauri v2），旨在提供一个比系统搜索更快、比传统文件工具更懂开发者与 AI 工作流的本地统一入口。

> 当前状态：MVP 1 全部功能已完工（清爽双外观悬浮窗 + 托盘 + 全局快捷键 + 零 UAC 工作区索引 + 拼音/驼峰匹配 + Antigravity / Codex / Claude Code 本地只读 AI 会话检索与对话流预览 + 自定义索引目录与高频排序持久化 + 开发者动作）。

## 核心功能规划

- **双模式极速文件检索**：零 UAC 工作区高速扫描与实时监听（MVP 1），以及基于 NTFS MFT + USN Journal 的全盘百万级文件秒搜（MVP 1.5）。
- **中文与代码友好匹配**：开箱支持拼音全拼/首字母、代码驼峰缩写、路径片段匹配、`.gitignore` 与构建目录自动降噪及访问频次排序。
- **本地 AI 对话统一检索**：只读索引 Codex、Antigravity / Gemini、Claude Code、Cursor 等本地 AI 工具历史会话，快速定位历史方案与命令。
- **右侧预览与键盘动作流**：全局快捷键秒呼出、右侧代码/Markdown/对话预览，一键打开 IDE、终端进入目录或复制路径。

## 快速开始

开发环境前提：Windows 10/11、Rust（rustc / cargo）、Visual Studio C++ Build Tools、Node.js（已验证支持 v26+）、WebView2 Runtime（Windows 11 默认内置）。

开发热重载启动（自动拉起 Vite 前端 + Tauri 窗口）：

```powershell
npm.cmd install
npm.cmd run tauri dev
```

构建可独立双击运行的桌面版（前端资源内嵌、无黑框控制台、无需启动 Vite）：

```powershell
npm.cmd run build
cargo build -p nasus-find --release --features custom-protocol
```

构建产物位于 `target\release\nasus-find.exe`。

## 搜索语法（支持零内存增长实时过滤）

- **布尔与排除**：空格 AND（支持 `"带空格词组"`）、竖线 OR（`makefile | *.rs`）、感叹号 NOT（`readme !node_modules`）
- **通配符与正则**：`*.rs`、`User*Service.java`、`regex:^IMG_\d+`
- **后缀与类别**：`ext:rs;ts;tsx`、`noext:`、`kind:code|doc|image|video|audio|archive|config`、`file:` / `folder:` / `p:` / `ai:`
- **大小与日期**：`size:>10mb`、`size:1mb..5mb`、`size:empty`、`dm:today`、`dm:7d`、`dm:2026-12-01..2026-12-30`
- **Windows 路径限定与智能粘贴**：`D:\projects\ matcher`、`in:nasus`、`~/Desktop/`；直接粘贴 `file:///...`、引号路径或 `:行号:列号` 自动清洗定位

## 常用快捷键

- `Alt + Space`（若被占用自动回退至 `Ctrl + Shift + Space`）：全局呼出 / 隐藏居中悬浮搜索框
- `Ctrl + /` 或 `F1`：打开 / 关闭应用内搜索语法与快捷键速查浮层（点击示例可直接填入）
- `Ctrl + ,`：打开 / 关闭索引目录与偏好设置，`F5` / `Ctrl + R`：后台重扫索引
- `↑` / `↓` 或 `Ctrl + N` / `Ctrl + P`：切换结果，`PageUp` / `PageDown`：快速翻页，`Ctrl + Tab`：循环切换顶部范围标签
- `Alt + 1` ~ `Alt + 9`：一键直接打开列表第 1--9 项，`Alt + P`：展开 / 折叠右侧预览，`Ctrl + L`：回到搜索框全选
- `Enter`：默认程序打开，`Ctrl + Enter` / `Ctrl + O`：资源管理器定位，`Ctrl + E`：IDE 打开，`Ctrl + T`：终端进入目录
- `Ctrl + C`：复制完整路径或 AI 对话，`Ctrl + Shift + C`：仅复制文件名，`Esc`：逐级返回或隐藏窗口

## 相关文档

- [项目进度与验证](ROADMAP.md)
- [系统架构设计](docs/architecture.md)

## 许可证

计划采用 MIT 许可证开源（`LICENSE` 文件待随首个可运行版本一并添加）。

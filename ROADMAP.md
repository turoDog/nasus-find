# nasus-find ROADMAP

> 本项目进度快照源；同一事项只留一个当前状态，历史「下一步」不构成授权。

## 当前阶段

MVP 1 全部功能已完工并完成首条 Git 初始提交，准备推进 MVP 1.5 紧凑内存索引与全盘 NTFS 引擎

## 进行中

- 无

## 待办

- 发布准备：补充 MIT `LICENSE` 与 GitHub Release 安装包（`npm.cmd run tauri build`）
- MVP 1.5：重构为 `parent_id` + String Arena 紧凑内存索引，并实现独立 NTFS MFT + USN Journal 轻量服务与 Named Pipe 增量同步
- MVP 2：接入 `tantivy` 支持 AI 对话正文与指定知识目录全文检索

## 阻塞与待确认

- 无

## 最近完成

- 2026-12-30 22:02：完成 Windows 搜索语法引擎与全键盘快捷键升级，支持布尔 `AND / OR / NOT`、通配符、`regex:`、多后缀/`noext:`、`kind:`、`size:`、`dm:`、Windows 盘符路径限定（避开 `d:/f:/p:` 冲突）、智能粘贴清洗、`Ctrl + /` 可点击语法速查浮层、`Alt + 1~9` 直达与 `Alt + P` 预览折叠，且索引常驻内存零新增字段
- 2026-12-30 20:19：完成自定义索引目录与高频排序（Frecency）本地持久化落地，新增 `crates/core/src/storage.rs`（`%APPDATA%\nasus-find\` 原子 JSON 落盘、路径规范化去重与损坏兜底）、`src-tauri` 动态重载目录监听与 Windows 原生目录选择器，以及版本 B 风格 `SettingsPanel.tsx` 设置面板
- 2026-12-30 20:00：完成本地 AI 会话只读检索全链路落地，新增 `crates/core/src/ai_sessions.rs`（只读适配 Antigravity / Gemini、Codex、Claude Code）、打通标题拼音/正文关键词/工具名/关联目录检索与结构化对话流预览（含代码块语法着色与一键复制）
- 2026-12-27 17:40：回退视觉至清爽银白双外观版（默认 `#f4f7fb` / `#ffffff` + `#0066ff`，保留深色一键切换），同时合入 Windows 动作快捷键（`Ctrl+E/T/O`）、代码自动换行开关与悬浮窗内 Tab 焦点闭环
- 2026-12-27 14:35：按 `gemini-frontend-design` 规范重构悬浮搜索窗界面，确立清爽银白（默认）与深空石墨双外观主题、几何取景框 SVG 图标、极细精密扫描轨、连接式范围标签栏、文件名命中高亮与轻量代码语法着色
- 2026-12-27 06:29：完成 MVP 1 脚手架与首个可运行桌面端闭环，涵盖 Cargo Workspace（`crates/core` 零 UAC 索引/拼音与驼峰打分/安全预览）、`src-tauri`（Tauri v2 悬浮窗/系统托盘/`Alt+Space` 全局快捷键/实时监听/开发者动作）与 `src/`（React + Tailwind 双栏即时预览界面）
- 2026-12-27 01:36：完成本机 Rust 1.101.0（`D:\Program Files\Rust`）与 VS 2022 C++ Build Tools（`D:\Program Files\VSBuildTools`）D 盘最小化安装与链接实测
- 2026-12-27 00:50：完成项目目录初始化、Git 仓库建立（`main` 分支）与根文档（`.gitignore`、`AGENTS.md`、`README.md`、`ROADMAP.md`、`docs/architecture.md`）落盘

## 最近验证

- 2026-12-30 22:02：搜索语法与快捷键全量验证，`cargo test --workspace`（8/8 核心单测通过，覆盖全部新增语法、非法正则降级、Windows 盘符与粘贴清洗）、`cargo clippy --workspace --all-targets -- -D warnings`（零警告）、`npm.cmd run build` 零错误、`shoot.mjs` 实机核对主界面与 `Ctrl + /` 速查浮层截图（0 报错 0 警告），并重编 `target\release\nasus-find.exe`（12.01 MB）通过 3 秒实机启动冒烟（`MainWindowTitle: nasus-find`）
- 2026-12-30 20:19：自定义索引目录与高频排序持久化全量验证，`cargo test --workspace`（7/7 核心单测通过，含原子持久化、去重、坏 JSON 兜底与重启后排序加权）、`cargo clippy --workspace --all-targets -- -D warnings`（零警告）、`npm.cmd run build` 零错误、`shoot.mjs` 实点设置按钮渲染 940×600 截图验收（0 报错 0 警告），并重编 `target\release\nasus-find.exe`（11.73 MB）通过 3 秒实机启动冒烟（`MainWindowTitle: nasus-find`）
- 2026-12-30 20:00：本地 AI 会话只读检索全量验证，`cargo test --workspace`（6/6 核心单测通过，含三大 AI 工具合成样本）、`cargo clippy --workspace --all-targets -- -D warnings`（零警告）、`npm.cmd run build` 零错误、`shoot.mjs` 实点 `AI 会话` 标签截屏核对对话流与代码块着色（0 报错 0 警告），并重编 `target\release\nasus-find.exe`（11.64 MB）通过 3 秒实机启动冒烟（`MainWindowTitle: nasus-find`）
- 2026-12-27 17:40：版本 B 回归验收，`npm.cmd run build` 零错误通过，`shoot.mjs`（940×600 `--audit`）确认 `CLS 0.0000`、60 步 Tab 焦点闭环 0 提示，并补齐搜索框占位字对比度；重编 `target\release\nasus-find.exe`（11.56 MB）通过 3 秒实机启动冒烟（`MainWindowTitle: nasus-find`）
- 2026-12-27 14:35：新界面工程与视觉验证，`npm.cmd run build`（tsc + vite，CSS 体积由 19.48 kB 降至 11.17 kB）、无头 Edge 1:1 渲染浅/深双外观截图人工核对通过，并重编 `target\release\nasus-find.exe`（11.56 MB）完成 3 秒实机启动冒烟（`MainWindowTitle: nasus-find`）
- 2026-12-27 14:00：独立发布版实测，补齐 `custom-protocol` feature 与暗色窗口底色后构建 `target\release\nasus-find.exe`（11.56 MB），核验 PE Subsystem=2（纯 GUI 无控制台）并实机启动 3 秒存活（`MainWindowTitle: nasus-find`），无 `localhost:1420` 依赖
- 2026-12-27 06:29：全量工程与视觉验证，`npm.cmd run build`（tsc + vite）、`cargo test --workspace`（5/5 核心单测通过）、`cargo clippy --workspace --all-targets -- -D warnings`（零警告）、`nasus-find.exe` 实机启动 3 秒存活冒烟通过，并通过无头 Edge 1:1 截图自检修正代码预览断词与目录大小展示；待后续实机交互体验确认快捷键手感
- 2026-12-27 01:36：本机 Rust + MSVC 工具链实测，通过 `rustc` 编译并运行临时二进制输出 `nasus-find toolchain ok`，通过（C 盘剩余 9.82 GB、D 盘剩余 22.53 GB；安装包提示重启后收尾，当前已可直接编译链接）
- 2026-12-27 00:50：项目初始化自检，通过 `Select-String` 检查占位符与 `git diff --check`，均无异常；待工程脚手架建立后补充构建与单元测试

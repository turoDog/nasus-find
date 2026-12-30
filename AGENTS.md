# nasus-find 项目规范

## 项目定位与核心功能

面向 Windows 开发者与 AI 重度用户的开源极速搜索工作台，基于 Rust + Tauri v2 构建。

- 键盘优先的居中悬浮搜索框，毫秒级混合检索本地文件、Git 项目与 AI 工具历史会话。
- 原生中文拼音首字母与代码驼峰模糊匹配，结合 `.gitignore` 降噪与访问频次排序。
- 右侧即时预览与开发者快捷动作（打开 IDE、进入终端、复制路径、定位目录）。

## 核心目录结构

```text
nasus-find/
├── docs/                  # 现行产品与架构文档
├── crates/                # 纯 Rust 引擎库与可选后台服务
│   └── core/              # 索引引擎、拼音/驼峰打分、安全预览与 AI 会话只读解析器
├── src-tauri/             # Tauri v2 桌面壳、系统托盘、全局快捷键与 IPC
└── src/                   # 前端悬浮搜索框与预览面板（Vite + React + TS + Tailwind）
```

## 文档入口

- 项目说明与使用手册：`README.md`
- 当前进度与验证快照：`ROADMAP.md`
- 系统架构与分阶段设计：`docs/architecture.md`

## 约定与注意事项

- 工具与风格：Windows PowerShell 受执行策略限制时，统一使用 `npm.cmd` / `npx.cmd` 而非 `.ps1` 包装脚本；Rust 侧遵循 `cargo fmt` 与 `cargo clippy`。
- 性能边界：全量文件与会话索引、模糊匹配和排序必须留在 Rust 内存中完成，IPC 每次按键只向前端返回 Top N 结果，严禁将全量索引传给前端。
- 权限边界：主桌面进程始终以普通用户权限运行；MVP 1 采用零 UAC 目录扫描与监听，MVP 1.5 的 NTFS MFT/USN 提权读取必须拆分为独立轻量服务进程。

## 项目红线

- 所有本地 AI 会话适配器（Codex、Antigravity / Gemini、Claude Code、Cursor 等）对用户会话目录严格只读，禁止修改、删除或写入任何文件。
- 禁止在日志、测试样本或 Git 提交中记录用户真实的私人文件路径或 AI 对话内容。

## 常用命令与验证

安装与开发启动：

```powershell
npm.cmd install
npm.cmd run tauri dev
```

日常局部改动（定向快验）：

```powershell
cargo test -p nasus-find-core
npm.cmd run build
```

跨模块核心改动或发布前（全量校验）：

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
npm.cmd run build
cargo build -p nasus-find
```

# nasus-find 系统架构设计

## 1. 设计目标与原则

- **极致响应**：全局快捷键呼出目标 < 30ms（常驻托盘 + 隐藏预热窗口），单次击键检索目标 < 15ms。
- **引擎与壳解耦**：检索核心沉淀为纯 Rust 库（`crates/core`），不依赖 Tauri UI，便于独立单元测试、复用 CLI 与接入后台服务。
- **最小权限与只读安全**：主桌面进程全程以普通用户权限运行；所有 AI 会话数据源严格只读，不改动任何外部工具文件。
- **先闭环、再提速**：先用零 UAC 工作区索引跑通开发者日常闭环（MVP 1），再用独立 NTFS MFT/USN 服务补齐全盘百万级文件秒搜（MVP 1.5）。

## 2. 规划模块划分

```text
nasus-find/
├── crates/
│   ├── core/              # 纯 Rust 引擎：索引存储、拼音/驼峰打分、降噪、AI 会话解析器
│   └── ntfs-service/      # （MVP 1.5）独立 Windows Service，读取 NTFS MFT/USN Journal
├── src-tauri/             # Tauri v2 壳：窗口管理、系统托盘、全局快捷键、IPC 桥接
└── src/                   # 前端 UI：Vite + React + TypeScript + Tailwind CSS
```

## 3. 核心数据流

### 3.1 数据源采集

- **文件源（MVP 1 降级模式）**：基于多线程目录遍历（感知 `.gitignore`）建立初始索引，由 Windows `ReadDirectoryChangesW` 持续接收增量变更。
- **文件源（MVP 1.5 全盘模式）**：`ntfs-service` 启动时扫描 NTFS MFT，后续消费 USN Journal 变更流，通过本地 Named Pipe 单向推送给主进程。
- **AI 会话源**：统一 `SessionSource` trait，按修改时间戳增量扫描本地会话文件，提取会话 ID、来源工具、标题、关联工作目录、时间与正文摘要。首发适配 Codex、Antigravity / Gemini、Claude Code、Cursor。

### 3.2 内存索引与排序

- 所有文件条目与会话条目常驻 Rust 紧凑内存结构，前端绝不持有全量索引。
- 匹配策略融合四项信号：中文拼音全拼/首字母匹配、代码驼峰与子串匹配、路径片段匹配、访问频次与最近修改时间（Frecency）。
- 默认降噪规则对 `node_modules`、`target`、`dist`、`.git`、系统缓存与临时目录降权或折叠，支持查询前缀精确切换（`f:`、`ai:`、`p:`、`ext:`）。

### 3.3 交互与预览

- 每次输入通过 Tauri Command 向 Rust 请求 Top 40 结果。
- 右侧预览面板按需异步读取当前高亮条目（限制单文件读取字节上限，防止大文件卡顿），支持代码高亮、Markdown、JSON 与 AI 对话流展示。
- 动作层通过 `Tab` 或快捷键触发：系统默认打开、IDE 打开（VS Code / Cursor / IDEA）、Windows Terminal 打开所在目录、复制绝对/相对路径、资源管理器定位。

## 4. 分阶段演进

1. **MVP 1**：工作区零 UAC 极速搜索 + 拼音/驼峰排序 + Codex / Antigravity / Claude Code 会话检索 + 右侧预览 + 开发者动作流。
2. **MVP 1.5**：独立 NTFS MFT + USN Journal 服务，支持百万级全盘秒搜与「仅工作区 / 全盘」一键切换。
3. **MVP 2**：集成 `tantivy` 支持 AI 对话正文与指定知识目录全文检索，沉淀开放数据源扩展协议。

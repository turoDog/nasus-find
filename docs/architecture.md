# nasus-find 系统架构设计

## 1. 设计目标与原则

- **极致响应**：全局快捷键呼出目标 < 30 ms（常驻托盘 + 隐藏预热窗口），百万级节点单次击键检索 < 15 ms。
- **引擎与壳解耦**：检索核心沉淀为纯 Rust 库（`crates/core`），不依赖 Tauri UI，便于独立单测、复用与接入后台服务。
- **最小权限与只读安全**：主桌面进程始终以普通用户权限运行；所有 AI 会话数据源严格只读；全盘 NTFS 读取拆分为独立轻量服务进程。
- **无感降级**：未安装或未启动全盘服务时，主进程自动退回零 UAC 工作区目录扫描与 `notify` 实时监听。

## 2. 模块划分

```text
nasus-find/
├── crates/
│   ├── core/              # 纯 Rust 引擎：紧凑内存索引、零拷贝打分、Tantivy CJK 全文引擎、Named Pipe 二进制协议、安全预览、AI 会话只读解析与持久化
│   └── ntfs-service/      # 独立 Windows Service（nasus-find-ntfs.exe）：只读 NTFS MFT / USN Journal 与 SDDL Named Pipe 推送
├── src-tauri/             # Tauri v2 壳：单实例互斥唤醒、失焦隐藏、全局快捷键、真实 IDE 探测、Named Pipe 客户端与 IPC
└── src/                   # 前端 UI：Vite + React + TS + Tailwind（双外观悬浮窗、富媒体预览、可拖拽分栏与设置面板）
```

## 3. 核心架构与数据流

### 3.1 紧凑内存索引与并发检索（`crates/core`）

- **双池分离**：百万级文件 / 目录 / Git 仓库进入紧凑 `FileIndex`，本地 AI 会话（上限 2,000 条）独立存放在 `SessionIndex`，检索时合并打分取全局 Top N，前端绝不持有全量索引。
- **32 字节节点（`CompactNode`）**：编译期断言精确 32 B（每 64 B CPU 缓存行容纳 2 项），存储 `parent_id (u32)`、`name_off / name_len`、`ext_id (u16)`、`pinyin_idx (u32)`、`size_bytes (u64)`、`modified_secs (u32)` 与类型 / 深度 / 噪声 / 工作区 / 墓碑 / 虚拟目录位标志。
- **连续池与稀疏拼音**：所有文件名紧排入无 `unsafe` 连续 UTF-8 `StringArena`；扩展名经 `ExtInterner` 驻留并预存 `CategoryKind`；仅含中文的文件名写入 `PinyinPool`（纯 ASCII 文件 0 B 开销）。
- **4 B 字符位掩码与并发扫描**：1:1 对齐的 `char_masks: Vec<u32>` 融合文件名与中文全拼的 ASCII / 数字 / 点号位掩码，单分支文本查询先在 L2 缓存内单指令跳过 95%--99.9% 不命中节点；路径过滤仅在目录层 O(|dirs|) 预计算位图；节点 >= 32,768 时经 `std::thread::scope` 分片并发打分，由定长 Top-K Min-Heap 归并；仅对最终 Top 40 回溯 `parent_id` 重建完整路径。
- **实测基准**：1,020,000 在线节点（含 2 万目录与 10 万中文拼音文件）常驻内存 **60.90 MB**，6 类典型查询实测 **1.92--13.31 ms**。

### 3.2 数据源采集与独立 NTFS 服务（`crates/ntfs-service`）

- **工作区模式（默认，零 UAC）**：`scan_roots_compact` 感知 `.gitignore` 直接建入 `FileIndex`，配合 `notify`（`ReadDirectoryChangesW`）实时增删改。
- **全盘 NTFS 模式（可选）**：`nasus-find-ntfs.exe` 仅在用户显式点击「安装全盘服务」时单次 UAC 注册为 Windows Service；只读枚举固定 NTFS 卷，经 `FSCTL_ENUM_USN_DATA` 按 4,096 条/批推送 MFT 快照（主进程 `NtfsSnapshotIngestor` 支持乱序建树并零额外 syscall 自动将含 `.git` 目录晋升为 `Project`），随后经 `FSCTL_READ_USN_JOURNAL` 按 200 ms 合并窗口持续推送增量 `UsnDeltaBatch`。
- **安全 Named Pipe 协议**：通道 `\\.\pipe\nasus-find-ntfs-v1` 使用 8 B 定长二进制帧头（`magic + version + msg_type + payload_len`），服务端配置仅允许本机 `SY / BA / AU` 访问的 SDDL 安全描述符并开启 `PIPE_REJECT_REMOTE_CLIENTS`。
- **工作区加权防淹没**：全盘模式下命中 `scan_roots` 的节点自动标记 `IS_WORKSPACE` 并加权，确保海量系统文件不会淹没日常项目代码。
- **AI 会话源**：只读适配 Antigravity / Gemini、Codex、Claude Code 本地 JSONL 会话文件，提取标题、关联目录、时间戳与正文摘要。

### 3.3 全文正文检索引擎（`crates/core/src/fts.rs` · MVP 2）

- **精准范围收敛（绝不扫全盘正文）**：只索引两类高价值正文源 -- 本地 AI 历史长对话完整正文（上限 4 MB / 会话，严格只读）与用户显式配置的知识目录（`knowledge_roots`，白名单纯文本 / Markdown / 代码后缀，单文件上限 2 MB、遵循 `.gitignore` 与 NUL 字节二进制拦截）。
- **零词典中英文混合分词（`CjkMixedTokenizer`）**：索引侧对 ASCII/数字词元转小写、对连续 CJK 字符按严格单调递增偏移产出 Unigram + Bigram；查询侧对 2 字及以上中文仅查 Bigram、单字查 Unigram，兼顾单字召回、多字精准与 `SnippetGenerator` 无噪声连续高亮，省去 MB 级中文分词词典。
- **15 MB 写缓冲用完即释与增量指纹同步**：落盘至 `%APPDATA%\nasus-find\fts-index\`，维护原子 `manifest.json`（按 `path + modified_secs + size_bytes` 对比），无变更时零写入、不创建 `IndexWriter`；仅在存在增量变更时按需创建单线程 15 MB `IndexWriter`，提交后立刻释放；后台 `notify` 监听知识目录经 1.2 s 防抖合批增量入库；异常或旧版 Schema 自动清空重建。
- **双通道检索联动**：支持显式 `fts:` / `fts:ai:` / `fts:doc:` / `content:` 前缀与顶部「正文」标签检索，返回结构化 `SnippetPart`（零 HTML 注入）高亮片段；普通 `ai:` 查询也会自动合并深层长对话正文命中与摘要，并在预览面板自动定位至命中轮次上下文。

### 3.4 预览层与桌面交互层（`src-tauri` + `src/`）

- **安全富媒体预览**：文本与代码限 64 KB 截断；Markdown 支持零 `dangerouslySetInnerHTML` 安全渲染与源码一键切换；4 MB 内图片（含 SVG）通过后端 base64 编码走 `<img>` 沙箱直出；目录返回按目录优先排序的 `DirPreviewEntry` 支持单击钻取、双击打开。
- **桌面壳行为**：基于 Win32 Named Mutex + Event 实现单实例保护与二次启动唤醒；监听 `WindowEvent::Focused(false)` 支持可配置的失焦自动隐藏（含 240 ms 防抖与原生对话框防误触守卫）；真实探测 `PATH` 与标准安装目录启动偏好 IDE（Cursor / VS Code / IDEA），全部后台辅助进程附加 `CREATE_NO_WINDOW` 消除黑框；支持动态全局快捷键重注册与零 UAC HKCU 开机自启。

## 4. 分阶段演进

1. **MVP 1（已完成）**：工作区零 UAC 极速搜索 + 拼音 / 驼峰排序 + Windows 复合搜索语法 + 本地 AI 会话只读检索 + 配置与 Frecency 持久化。
2. **MVP 1.5（已完成）**：紧凑 32 B 并发内存引擎 + 独立只读 NTFS MFT / USN 服务与双模式无感切换 + 富媒体预览与桌面端交互完善。
3. **MVP 2（已完成）**：集成 `tantivy 0.27` + 零词典 CJK Bigram/Unigram 分词、15 MB 写缓冲用完即释、AI 长对话完整正文与知识目录增量全文检索、`fts:` 片段高亮与命中上下文预览定位。

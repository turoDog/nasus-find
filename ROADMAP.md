# nasus-find ROADMAP

> 本项目进度快照源；同一事项只留一个当前状态，历史「下一步」不构成授权。

## 当前阶段

已完成 `v0.2.1` 版本升级与 Windows 完整发布打包（含全栈 4 方向性能优化、任务栏常显固定、顶栏最大化 / 还原与全局热键秒呼增强），全工作区测试、Clippy 与实机窗口冒烟验收通过；待推送至 `origin/main`、打 `v0.2.1` 标签并将安装包上传至 GitHub Releases

## 进行中

- 无

## 待办

- 推送 `main` 并打 `v0.2.1` 标签，将 `v0.2.1` 发布安装包与 `SHA256SUMS.txt` 上传至 GitHub Releases
- NTFS 真机提权联调：按需在设置页点击「安装全盘服务」验证管理员权限下真实 NTFS 卷 MFT 扫描与 USN 实时同步

## 阻塞与待确认

- 无

## 最近完成

- 2027-01-01 01:55：完成任务栏固定显示、顶栏最大化 / 还原与全局热键秒呼增强（`d29f9e3`），并升级版本号至 `v0.2.1` 同步更新 `Cargo.toml`、`Cargo.lock`、`package.json`、`package-lock.json`、`src-tauri/tauri.conf.json` 与 9 份 README 的安装包引用；产出 `v0.2.1` NSIS 安装包（`nasus-find_0.2.1_x64-setup.exe`，3.90 MB）、MSI 安装包（`nasus-find_0.2.1_x64_en-US.msi`，5.69 MB）、免安装主程序（`nasus-find.exe`，16.08 MB）、独立全盘服务（`nasus-find-ntfs.exe`，312.5 KB）及 `target/release/bundle/SHA256SUMS.txt`

- 2027-01-01 00:27：完成全栈 4 方向性能优化 -- Rust 侧新增常驻预热并行线程池 `ScanPool`、栈内联 `TopKName`、ASCII 子序列单次前置剪枝、分支条件预排序单趟扫描、非 ASCII 快筛、零克隆 `frecency_arc`、重叠根目录剪枝、AI 会话流式预筛解析、Tantivy 流式分词与 Top-K 后置摘要生成及 `UsnVolumePoller` 常驻卷句柄复用；桌面壳将核心 IPC 全量迁入 `async fn` + `spawn_blocking`、新增工作区 180 ms 批量防抖与噪声目录跳过监听并补齐 `overlay-hidden` 事件；前端实现列表/预览/高亮记忆化、检索竞态防抖、45 ms / 20 条预览 LRU 缓存、隐藏窗口暂停 `DynamicBackground` rAF（后台 0% CPU）、雪花/流星/萤火离屏 Canvas 光晕 Sprite 缓存与 `SettingsPanel`/`SyntaxHelpModal` `React.lazy` 按需分包；`Cargo.toml` 启用 `[profile.release]`（`opt-level = 3`、`lto = "thin"`、`codegen-units = 1`、`strip = true`）

- 2026-12-31 19:34：完成 `v0.2.0` 版本号升级与完整 Windows 发布构建，同步升级 `Cargo.toml`、`Cargo.lock`、`package.json`、`package-lock.json`、`src-tauri/tauri.conf.json` 与 9 份 README 的安装包引用；产出 NSIS 安装包（`nasus-find_0.2.0_x64-setup.exe`，3.78 MB）、MSI 安装包（`nasus-find_0.2.0_x64_en-US.msi`，5.86 MB）、免安装主程序（`nasus-find.exe`，16.11 MB）与独立全盘服务（`nasus-find-ntfs.exe`，311.5 KB），并备齐 SHA-256 校验码与中文发布说明

- 2026-12-31 18:58：完成指挥舱 UI 全面升级、声呐矢量品牌图标统一、3 张新 2x 展示图与 9 语言文档同步：精简锁定单行融合指挥栏 + 40 px 预览面包屑 + 40 px 底部实体动作栏；新增 `src/appearance.ts`、`src/i18n.ts`、`src/BrandMark.tsx`、`src/DynamicBackground.tsx`；实现跟随系统 / 浅色 / 深色与 8 套全界面深浅配色体系、中英双语实时切换、4 套可开关低开销动态背景（雷雨含窗面雨流与 125% DPI 全缓冲防残影清屏、初雪含双层蓬松动态雪地、星陨含自适应星点与长尾流星、萤火含侧边栏分隔线高亮光缝 + 扩张光圈爆散）；统一替换为「声呐靶心」主题响应矢量 Logo 与全套 Windows 托盘 / 安装包图标（`src-tauri/icons/*` + `build.rs` `rerun-if-changed=icons`），刷新 `docs/images/showcase-{light,dark,settings}.png` 并同步更新主 README 与 8 份多语言 README

- 2026-12-31 11:32：完成 `v0.1.0`（含 MVP 2 全文检索）正式发布打包与 README 展示图补齐，新增 3 张无隐私高清 2x 演示截图（`docs/images/showcase-{light,dark,settings}.png`，合计 640 KB）并更新 `README.md` 界面预览与 GitHub Releases 安装引导；打出完整 Release 产物（NSIS 3.89 MB、MSI 6.05 MB、免安装 `nasus-find.exe` 16.21 MB 与独立全盘服务 `nasus-find-ntfs.exe` 311.5 KB）

- 2026-12-31 03:52：完成 MVP 2 全文正文检索全链路落地，新增 `crates/core/src/fts.rs`（`tantivy 0.27.0` 仅启用纯 Rust `mmap` / `lz4-compression`、零词典 `CjkMixedTokenizer` 混合单字/二元 Bigram 分词、15 MB 单线程 `IndexWriter` 写完即释、`manifest.json` 指纹增量同步与损坏索引自愈），支持只读索引本地 AI 长对话完整正文（上限 4 MB/会话）与指定知识库目录（`knowledge_roots`，单文件上限 2 MB、遵循 `.gitignore` 与 NUL 字节二进制拦截）；扩充 `AppConfig`（`enable_fts` / `knowledge_roots`）、`ParsedQuery`（`fts:` / `fts:ai:` / `fts:doc:` / `content:`）与 `read_session_preview_with_query` 深层命中轮次定位；前端新增顶部「正文」范围标签、结果行结构化高亮片段（零 HTML 注入）、AI 预览关键词高亮、设置页全文索引状态/磁盘占用/知识库管理区与速查浮层示例

- 2026-12-31 02:43：完成桌面端交互与行为细节完善（第 1 项），新增 `src-tauri/src/platform.rs` 实现 Win32 单实例锁与二次启动唤醒、真实 IDE 探测（Cursor / VS Code / IntelliJ IDEA，修复 `cmd /C` 误报与黑框闪烁）、`WindowEvent::Focused(false)` 失焦自动隐藏（含原生弹窗防误触守卫）、动态全局快捷键切换、开机自启（HKCU Run）及完整设置面板配置项
- 2026-12-31 02:35：完成预览能力与界面质感打磨（第 2 项），升级 `crates/core/src/preview.rs` 支持 4 MB 内图片安全 base64 直出预览（含 SVG 沙箱渲染）与排序目录结构预览；前端新增 `MarkdownPreview.tsx`（渲染 / 源码切换）、`ImagePreview.tsx`、`DirectoryPreview.tsx`（单击钻取 / 双击打开）、可移除复合语法轻标签、`Alt + ↑ / ↓` 搜索历史回溯下拉与记忆式可拖拽左右分栏
- 2026-12-31 00:56：完成开发构建缓存瘦身，`src-tauri/Cargo.toml` 移除无用 `staticlib` / `cdylib` 产物类型并关闭第三方依赖调试符号，`target\debug` 全量构建体积由 9.46 GB 永久降至 1.77 GB
- 2026-12-31 00:12：完成 MVP 1.5 独立 NTFS MFT / USN 服务与二进制 Named Pipe 同步（Step 3B），新增 `crates/core/src/protocol.rs`、`crates/ntfs-service`（`FSCTL_ENUM_USN_DATA` 分批扫卷、`FSCTL_READ_USN_JOURNAL` 200 ms 去重合并、SDDL 安全 Named Pipe 与 SCM 托管）及 `src-tauri/src/ntfs_client.rs` 无感工作区降级与前端模式切换
- 2026-12-30 23:54：完成 MVP 1.5 紧凑内存索引引擎重构（Step 3A），新增 `crates/core/src/compact.rs`（32 B `CompactNode`、无 `unsafe` `StringArena`、稀疏 `PinyinPool`、`ExtInterner`、4 B `char_masks` L2 预筛与多线程分片 Top-K 并发检索），102 万在线节点常驻 60.90 MB、典型查询全线压进 1.92--13.31 ms
- 2026-12-30 22:02：完成 Windows 搜索语法引擎与全键盘快捷键升级，支持布尔 `AND / OR / NOT`、通配符、`regex:`、多后缀/`noext:`、`kind:`、`size:`、`dm:`、Windows 盘符路径限定（避开 `d:/f:/p:` 冲突）、智能粘贴清洗、`Ctrl + /` 可点击语法速查浮层、`Alt + 1~9` 直达与 `Alt + P` 预览折叠，且索引常驻内存零新增字段
- 2026-12-30 20:19：完成自定义索引目录与高频排序（Frecency）本地持久化落地，新增 `crates/core/src/storage.rs`（`%APPDATA%\nasus-find\` 原子 JSON 落盘、路径规范化去重与损坏兜底）、`src-tauri` 动态重载目录监听与 Windows 原生目录选择器，以及版本 B 风格 `SettingsPanel.tsx` 设置面板
- 2026-12-30 20:00：完成本地 AI 会话只读检索全链路落地，新增 `crates/core/src/ai_sessions.rs`（只读适配 Antigravity / Gemini、Codex、Claude Code）、打通标题拼音/正文关键词/工具名/关联目录检索与结构化对话流预览（含代码块语法着色与一键复制）
- 2026-12-27 17:40：回退视觉至清爽银白双外观版（默认 `#f4f7fb` / `#ffffff` + `#0066ff`，保留深色一键切换），同时合入 Windows 动作快捷键（`Ctrl+E/T/O`）、代码自动换行开关与悬浮窗内 Tab 焦点闭环
- 2026-12-27 14:35：按 `gemini-frontend-design` 规范重构悬浮搜索窗界面，确立清爽银白（默认）与深空石墨双外观主题、几何取景框 SVG 图标、极细精密扫描轨、连接式范围标签栏、文件名命中高亮与轻量代码语法着色
- 2026-12-27 06:29：完成 MVP 1 脚手架与首个可运行桌面端闭环，涵盖 Cargo Workspace（`crates/core` 零 UAC 索引/拼音与驼峰打分/安全预览）、`src-tauri`（Tauri v2 悬浮窗/系统托盘/`Alt+Space` 全局快捷键/实时监听/开发者动作）与 `src/`（React + Tailwind 双栏即时预览界面）
- 2026-12-27 01:36：完成本机 Rust 1.101.0（`D:\Program Files\Rust`）与 VS 2022 C++ Build Tools（`D:\Program Files\VSBuildTools`）D 盘最小化安装与链接实测
- 2026-12-27 00:50：完成项目目录初始化、Git 仓库建立（`main` 分支）与根文档（`.gitignore`、`AGENTS.md`、`README.md`、`ROADMAP.md`、`docs/architecture.md`）落盘

## 最近验证

- 2027-01-01 01:55：`v0.2.1` 发布产物与全工作区回归验收，`cargo test --workspace`（16/16 全绿，1 项百万级压测按预期 ignored）、`cargo clippy --workspace --all-targets -- -D warnings`（全 3 crate 零警告）、`npm.cmd run tauri build` 与 `cargo build -p nasus-find-ntfs --release` 全量构建通过（核验 `FileVersion=0.2.1` 与 PE `Subsystem=2` 纯 GUI 无控制台）；无头 Edge 1.25x DPI 实渲染 940×600 与 1440×860 顶栏最大化按钮核验通过；独立发布版 `nasus-find.exe` 隔离 `APPDATA` 实机冒烟通过（`alive=True`、`title=nasus-find`、`ftsOk=True`、`hasMaxBox=True`、`isToolWin=False`、最大化自动取消置顶 / 还原自动恢复置顶及单实例唤醒保持最大化），`nasus-find-ntfs.exe --help` 正常输出；注：尚未推送远程或打 `v0.2.1` 标签

- 2027-01-01 00:27：全栈性能优化全量工程、压测与实机验收，`cargo test --workspace`（16/16 全绿，含新增 3 项跳过目录过滤、重叠根目录剪枝与 4 万节点并行 `ScanPool` 定向测试）、`cargo clippy --workspace --all-targets -- -D warnings`（全 3 crate 零警告）、`npm.cmd run build`（首屏主包由 368.02 kB 降至 345.35 kB，拆出 `SettingsPanel` 27.41 kB 与 `SyntaxHelpModal` 2.56 kB）与 `cargo build -p nasus-find` 通过；102 万节点 `--release` 同机压测常驻内存保持 60.90 MB 零增长，算法优化后 `exact_ascii` 2.56--2.88 ms、`camel_case` 8.34--10.70 ms（同机提速约 2.5 倍）、`pinyin_initials` 3.11--3.56 ms、`empty_top40` 8.55--10.61 ms、`path_prefix` 16.66--20.79 ms；独立离线版 `cargo build -p nasus-find --release --features custom-protocol`（16.07 MB，PE Subsystem=2，内嵌 `dist/`）及 `nasus-find-ntfs.exe`（313.0 KB）经无头 Edge 1.25x DPI 4 场景截图核验（0 报错）与用户实机试用通过；注：尚未重打新版本 NSIS / MSI 安装包

- 2026-12-31 19:34：`v0.2.0` 发布产物与全工作区回归验收，`npm.cmd run tauri build -- -- -j 1` 与 `cargo build -p nasus-find-ntfs --release -j 1` 全量构建通过（核验 `FileVersion=0.2.0` 与 PE `Subsystem=2` 纯 GUI 无控制台）；独立发布版 `nasus-find.exe` 隔离 `APPDATA` 4 秒实机冒烟通过（`alive=True`、`title=nasus-find`、`cfgOk=True`、`ftsOk=True`），`nasus-find-ntfs.exe --help` 正常输出；`cargo test --workspace -j 1`（13/13 全绿，1 项百万级压测按预期 ignored）与 `cargo clippy --workspace --all-targets -j 1 -- -D warnings`（全 3 crate 零警告）通过；注：已打 `v0.2.0` 标签并推送至 `origin`，待在 GitHub Releases 页面上传发布安装包与 `SHA256SUMS.txt`

- 2026-12-31 18:58：指挥舱 UI 改版、声呐图标与 9 语言文档全量校验，`cargo test --workspace -j 1`（13/13 全绿，1 项百万级压测按预期 ignored）、`cargo clippy --workspace --all-targets -j 1 -- -D warnings`（全 3 crate 零警告）、`npm.cmd run build`（`tsc && vite build` 零错误，产包 368.02 kB JS / 29.03 kB CSS）、`cargo build -p nasus-find -j 1` 完整重编嵌入新托盘图标通过；9 份 README 共 117 处本地相对链接核验 0 断链；3 张新 2x 演示截图（琥珀暖卷浅色、午夜暮蓝紫深色 + 萤火光环爆散、北欧深林绿设置页）及 1.25x DPI Canvas 恢复回归经无头 Edge 实渲染并人工核验通过；注：尚未重打 `v0.2.0` NSIS / MSI 发布安装包

- 2026-12-31 11:32：`v0.1.0` 正式版发布产物与展示截图验收，`npm.cmd run tauri build -- -- -j 1` 与 `cargo build -p nasus-find-ntfs --release -j 1` 全量构建通过（产出 `nasus-find_0.1.0_x64-setup.exe` 3.89 MB、`nasus-find_0.1.0_x64_en-US.msi` 6.05 MB、`nasus-find.exe` 16.21 MB、`nasus-find-ntfs.exe` 311.5 KB 及完整 SHA-256）；独立发布版 `nasus-find.exe` 隔离 `APPDATA` 3 秒实机冒烟通过（`alive=True`、`title=nasus-find`、`ftsOk=True`）；3 张 `docs/images/showcase-*.png` 截图经无头 Edge 渲染并人工逐张核验构图与无隐私信息通过

- 2026-12-31 03:52：MVP 2 全量工程与视觉验证，`cargo test --workspace -j 1`（13/13 全绿，含 75 轮超长 AI 对话深层正文与 CJK Bigram 片段高亮、单字/英文检索、来源/后缀/排除词过滤、增量跳过与单文件增删同步、深层对话预览定位及损坏索引目录自愈）、`cargo clippy --workspace --all-targets -j 1 -- -D warnings`（全 3 crate 零警告）、`npm.cmd run build` 零错误、`cargo build -p nasus-find -j 1` 完整链接通过（debug 二进制 24.56 MB）、940×600 无头 Edge 4 场景真实渲染截图验收 0 报错（覆盖浅/深色「正文」标签高亮片段、设置页全文检索配置区与 `Ctrl+/` 速查浮层），以及 `nasus-find.exe` 隔离 `APPDATA` 实机启动 3 秒冒烟通过（`alive=True`、`title=nasus-find`、`ftsCreated=True`）；注：本次未重打 NSIS / MSI 发布安装包，待提交后按需执行 `npm.cmd run tauri build`

- 2026-12-31 02:43：第 3 / 2 / 1 项全量收尾验证，`cargo test -p nasus-find-core -p nasus-find-ntfs -j 1`（11/11 全绿，含图片/目录预览、配置兼容、NTFS 协议快照回放与原始 USN_RECORD_V2 解析）、`cargo clippy --workspace --all-targets -j 1 -- -D warnings`（全 3 crate 零警告）、`npm.cmd run build` 零错误、`cargo build -p nasus-find -p nasus-find-ntfs -j 1` 双端链接通过（`target\debug` 1.77 GB、D 盘可用 13.17 GB）、940×600 无头 Edge 6 场景实机渲染核验 0 报错，以及 `nasus-find.exe` 双开单实例冒烟通过（`p1Alive=True`、`p2SingleInstanceExited=True`、`MainWindowTitle=nasus-find`）；注：NTFS 服务 UAC 注册与 HKCU 开机自启写入未在本轮自动触发，待实机交互验证
- 2026-12-30 23:54：102 万节点紧凑索引 `--release` 压测，`cargo test -p nasus-find-core --release -j 1 -- --include-ignored --nocapture`（10/10 全绿；建索 473 ms，总内存 60.90 MB，精确文件名 1.92 ms、拼音首字母 3.63 ms、空查询 6.98 ms、目录范围 10.02 ms、驼峰 10.62 ms、无词复合语法 13.31 ms）
- 2026-12-30 22:02：搜索语法与快捷键全量验证，`cargo test --workspace`（8/8 核心单测通过，覆盖全部新增语法、非法正则降级、Windows 盘符与粘贴清洗）、`cargo clippy --workspace --all-targets -- -D warnings`（零警告）、`npm.cmd run build` 零错误、`shoot.mjs` 实机核对主界面与 `Ctrl + /` 速查浮层截图（0 报错 0 警告），并重编 `target\release\nasus-find.exe`（12.01 MB）通过 3 秒实机启动冒烟（`MainWindowTitle: nasus-find`）
- 2026-12-30 20:19：自定义索引目录与高频排序持久化全量验证，`cargo test --workspace`（7/7 核心单测通过，含原子持久化、去重、坏 JSON 兜底与重启后排序加权）、`cargo clippy --workspace --all-targets -- -D warnings`（零警告）、`npm.cmd run build` 零错误、`shoot.mjs` 实点设置按钮渲染 940×600 截图验收（0 报错 0 警告），并重编 `target\release\nasus-find.exe`（11.73 MB）通过 3 秒实机启动冒烟（`MainWindowTitle: nasus-find`）
- 2026-12-30 20:00：本地 AI 会话只读检索全量验证，`cargo test --workspace`（6/6 核心单测通过，含三大 AI 工具合成样本）、`cargo clippy --workspace --all-targets -- -D warnings`（零警告）、`npm.cmd run build` 零错误、`shoot.mjs` 实点 `AI 会话` 标签截屏核对对话流与代码块着色（0 报错 0 警告），并重编 `target\release\nasus-find.exe`（11.64 MB）通过 3 秒实机启动冒烟（`MainWindowTitle: nasus-find`）
- 2026-12-27 17:40：版本 B 回归验收，`npm.cmd run build` 零错误通过，`shoot.mjs`（940×600 `--audit`）确认 `CLS 0.0000`、60 步 Tab 焦点闭环 0 提示，并补齐搜索框占位字对比度；重编 `target\release\nasus-find.exe`（11.56 MB）通过 3 秒实机启动冒烟（`MainWindowTitle: nasus-find`）
- 2026-12-27 14:35：新界面工程与视觉验证，`npm.cmd run build`（tsc + vite，CSS 体积由 19.48 kB 降至 11.17 kB）、无头 Edge 1:1 渲染浅/深双外观截图人工核对通过，并重编 `target\release\nasus-find.exe`（11.56 MB）完成 3 秒实机启动冒烟（`MainWindowTitle: nasus-find`）
- 2026-12-27 14:00：独立发布版实测，补齐 `custom-protocol` feature 与暗色窗口底色后构建 `target\release\nasus-find.exe`（11.56 MB），核验 PE Subsystem=2（纯 GUI 无控制台）并实机启动 3 秒存活（`MainWindowTitle: nasus-find`），无 `localhost:1420` 依赖
- 2026-12-27 06:29：全量工程与视觉验证，`npm.cmd run build`（tsc + vite）、`cargo test --workspace`（5/5 核心单测通过）、`cargo clippy --workspace --all-targets -- -D warnings`（零警告）、`nasus-find.exe` 实机启动 3 秒存活冒烟通过，并通过无头 Edge 1:1 截图自检修正代码预览断词与目录大小展示；待后续实机交互体验确认快捷键手感
- 2026-12-27 01:36：本机 Rust + MSVC 工具链实测，通过 `rustc` 编译并运行临时二进制输出 `nasus-find toolchain ok`，通过（C 盘剩余 9.82 GB、D 盘剩余 22.53 GB；安装包提示重启后收尾，当前已可直接编译链接）
- 2026-12-27 00:50：项目初始化自检，通过 `Select-String` 检查占位符与 `git diff --check`，均无异常；待工程脚手架建立后补充构建与单元测试

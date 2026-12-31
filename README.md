# nasus-find

<p align="center">
  <strong>简体中文</strong> |
  <a href="docs/i18n/README.en.md">English</a> |
  <a href="docs/i18n/README.ja.md">日本語</a> |
  <a href="docs/i18n/README.ko.md">한국어</a> |
  <a href="docs/i18n/README.es.md">Español</a> |
  <a href="docs/i18n/README.de.md">Deutsch</a> |
  <a href="docs/i18n/README.ru.md">Русский</a> |
  <a href="docs/i18n/README.fr.md">Français</a> |
  <a href="docs/i18n/README.hi.md">हिन्दी</a>
</p>

面向 Windows 开发者与 AI 重度用户的开源极速搜索工作台（Rust + Tauri v2），旨在提供一个比系统搜索更快、比传统文件工具更懂开发者与 AI 工作流的本地统一入口。

> 当前状态：MVP 2 与全新指挥舱 UI 已完工（在 32 B 紧凑内存索引、独立只读 NTFS MFT / USN 服务、`tantivy 0.27` + 零词典 CJK Bigram 全文正文检索之上，完成了单行融合指挥栏、8 套全界面深浅配色、4 套氛围动态背景、声呐主题联动矢量 Logo / 托盘图标与中英双语界面）。

## 界面预览

**琥珀暖卷（浅色）-- 全文正文检索与 AI 对话流即时预览**

![琥珀暖卷浅色 -- 全文正文检索与 AI 对话预览](docs/images/showcase-light.png)

**午夜暮蓝紫（深色 + 萤火动效）-- 知识库全文高亮与 Markdown 渲染预览**

![午夜暮蓝紫深色 -- 知识库全文高亮与 Markdown 渲染预览](docs/images/showcase-dark.png)

**北欧深林绿（设置）-- 8 色主题、4 套氛围动态背景、双语与索引模式管理**

![北欧深林绿设置 -- 外观配色、动态背景与索引模式管理](docs/images/showcase-settings.png)

## 核心特性

- **紧凑并发索引引擎**：32 B `CompactNode` + 连续 UTF-8 `StringArena` + 稀疏 `PinyinPool` + 4 B 字符位掩码 L2 预筛 + 多线程分片 Top-K 检索；102 万合成节点实测常驻 **60.90 MB**，典型击键耗时 **1.92--13.31 ms**。
- **双模式极速检索（工作区 / 全盘 NTFS）**：主程序始终零 UAC 运行，默认零门槛工作区高速扫描与实时监听；按需单次提权安装 300 KB 独立服务 `nasus-find-ntfs.exe` 后，通过 SDDL 保护的二进制 Named Pipe 解锁全盘百万级文件秒搜与 200 ms 增量同步。
- **中文拼音与代码驼峰友好**：原生支持拼音全拼 / 首字母、驼峰缩写、Windows 复合搜索语法、`.gitignore` 与噪声目录自动降权及 Frecency 访问频次持久化。
- **本地 AI 对话只读检索与全文正文检索（MVP 2）**：严格只读解析 Antigravity / Gemini、Codex、Claude Code 本地会话；内置 `tantivy 0.27` + 零词典 CJK Bigram/Unigram 全文引擎，支持通过 `fts:` / `fts:ai:` / `fts:doc:` 或顶部「正文」标签秒搜 AI 超长历史对话完整正文与指定知识库目录（Markdown / 笔记 / 代码），返回高亮命中片段并在预览面板自动定位至命中对话轮次；15 MB 写缓冲用完即释、指纹增量同步，不扫描全盘正文。
- **富媒体即时预览与高效交互**：支持代码语法着色、Markdown 渲染 / 源码切换、4 MB 内图片直出预览（含 SVG 沙箱渲染）、目录排序列表单击钻取 / 双击打开、可移除复合筛选轻标签、搜索历史回溯及可拖拽记忆分栏。
- **8 套全界面主题、氛围动态背景与中英双语**：支持跟随系统 / 浅色 / 深色与 8 套全界面配色（冰川钴蓝、晴空雾蓝、青瓷松雾、朱砂暖纸、星靛雾紫、暖樱杏沙、翠影护眼、琥珀暖卷），搭配随配色联动的声呐矢量 Logo、简体中文 / English 实时切换，以及可选「雷雨（含窗面雨流）/ 初雪（含动态雪地）/ 星陨 / 萤火（含分隔线光环爆散）」4 套低开销氛围动效（默认关闭占 0 KB，窗口隐藏自动停帧）。
- **完整 Windows 桌面体验**：单实例保护与二次启动唤醒、失焦自动隐藏（含原生弹窗防误触守卫）、真实 IDE 探测（Cursor / VS Code / IntelliJ IDEA，零黑框）、自定义全局快捷键与零 UAC 开机自启。

## 下载安装与源码构建

**直接安装（推荐）**：前往本仓库 [GitHub Releases](https://github.com/turoDog/nasus-find/releases) 下载对应版本安装包：

- `nasus-find_0.2.0_x64-setup.exe`（NSIS 安装包，双击开箱即用，默认零 UAC 工作区模式）
- `nasus-find_0.2.0_x64_en-US.msi`（Windows Installer 标准 MSI 安装包）
- 如需解锁全盘百万级文件 NTFS 秒搜，可同步下载可选独立服务 `nasus-find-ntfs.exe` 放在与主程序同目录，在应用设置页点击「安装全盘服务」按需单次提权启用。

**从源码开发与构建**：开发环境前提为 Windows 10/11、Rust（rustc / cargo）、Visual Studio C++ Build Tools、Node.js（已验证 v26+）、WebView2 Runtime（Windows 11 默认内置）。

开发热重载启动（自动拉起 Vite 前端 + Tauri 窗口）：

```powershell
npm.cmd install
npm.cmd run tauri dev
```

构建独立桌面发布版（前端资源内嵌、纯 GUI 无黑框）与可选全盘 NTFS 服务：

```powershell
npm.cmd run build
cargo build -p nasus-find --release --features custom-protocol -j 1
cargo build -p nasus-find-ntfs --release -j 1
```

产物位于 `target\release\nasus-find.exe` 与 `target\release\nasus-find-ntfs.exe`（放在同目录即可在设置页按需一键安装全盘服务）。

构建 Windows 安装包（NSIS / MSI）：

```powershell
npm.cmd run tauri build
```

## 搜索语法（零内存增长实时过滤）

- **全文正文检索**：`fts:分布式锁`（AI 长对话 + 知识库文档正文检索与片段高亮）、`fts:ai: Redisson`（仅搜 AI 长对话正文）、`fts:doc: ext:md 架构`（仅搜知识库文档）、`fts:架构 !废弃`（排除词）
- **布尔与排除**：空格 AND（支持 `"带空格词组"`）、竖线 OR（`makefile | *.rs`）、感叹号 NOT（`readme !node_modules`）
- **通配符与正则**：`*.rs`、`User*Service.java`、`regex:^IMG_\d+`
- **后缀与类别**：`ext:rs;ts;tsx`、`noext:`、`kind:code|doc|image|video|audio|archive|config`、`file:` / `folder:` / `p:` / `ai:`
- **大小与日期**：`size:>10mb`、`size:1mb..5mb`、`size:empty`、`dm:today`、`dm:7d`、`dm:2026-12-01..2026-12-30`
- **Windows 路径限定与智能粘贴**：`D:\projects\ matcher`、`in:nasus`、`~/Desktop/`；直接粘贴 `file:///...`、引号路径或 `:行号:列号` 自动清洗定位

## 常用快捷键

- `Alt + Space`（可在设置页切换预设，占用自动回退）：全局呼出 / 隐藏居中悬浮搜索框
- `Ctrl + /` 或 `F1`：打开 / 关闭应用内搜索语法与快捷键速查浮层（点击示例可直接填入）
- `Ctrl + ,`：打开 / 关闭索引模式、目录与桌面偏好设置，`F5` / `Ctrl + R`：后台重扫索引
- `↑` / `↓` 或 `Ctrl + N` / `Ctrl + P`：切换结果，`PageUp` / `PageDown`：快速翻页，`Ctrl + Tab`：循环切换范围标签
- `Alt + 1` ~ `Alt + 9`：一键直接打开列表第 1--9 项，`Alt + ↑ / ↓`：回溯最近搜索历史，`Alt + P`：展开 / 折叠右侧预览，`Ctrl + L`：回到搜索框全选
- `Enter`：默认程序打开，`Ctrl + Enter` / `Ctrl + O`：资源管理器定位，`Ctrl + E`：默认 IDE 打开，`Ctrl + T`：终端进入目录
- `Ctrl + C`：复制完整路径或 AI 对话，`Ctrl + Shift + C`：仅复制文件名，`Esc`：逐级返回或隐藏窗口

## 相关文档

- [项目进度与验证](ROADMAP.md)
- [系统架构设计](docs/architecture.md)

## 许可证

本项目基于 [MIT License](LICENSE) 开源。

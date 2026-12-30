# MVP 1.5 设计方案：紧凑内存索引与独立 NTFS 全盘服务

- **状态**：已归档（Step 3A & Step 3B 已落地，正式结论已回流至 `docs/architecture.md`）
- **日期**：2026-12-30
- **关联目标**：将 `nasus-find` 索引引擎从 12 万工作区上限升级至支持 100 万级全盘文件秒搜（常驻内存 60--100 MB、击键检索 < 15 ms），同时坚持主桌面进程零 UAC 运行。

## 1. 核心目标与约束

1. **内存硬约束**：100 万文件常驻内存控制在 60--100 MB 区间（相较 MVP 1 约 950 B/条实现 > 10x 瘦身）。
2. **检索延迟硬约束**：100 万条目下常见关键词 / 拼音 / 驼峰 / 语法筛选稳定 < 15 ms。
3. **权限最小化**：Tauri 主进程（`nasus-find.exe`）始终普通用户权限运行；仅在用户主动开启全盘模式时，通过独立 Windows Service（`crates/ntfs-service`）读取 NTFS MFT / USN Journal。
4. **完全向后兼容**：保留 MVP 1 全部搜索语法、Frecency 持久化、AI 会话只读解析与零 UAC 工作区降级能力。

## 2. Step 3A：紧凑内存引擎重构（`crates/core`）

### 2.1 双池分离

- `FileIndex`：专用于本地文件 / 目录 / Git 仓库，剥离 AI 会话专用字段（`subtitle`、`search_text_lower`、`workspace_dir`）与冗余路径字符串。
- `SessionIndex`：独立承载几千条本地 AI 会话，检索时与 `FileIndex` 合并打分取全局 Top N。

### 2.2 32 字节紧凑节点（`CompactNode`）

单节点严格对齐至 32 B（每 64 B CPU 缓存行容纳 2 个节点），零堆分配：

- `size_bytes: u64`（8 B）
- `parent_id: u32`（4 B，`u32::MAX` 表示根）
- `name_off: u32`（4 B，指向 `StringArena`）
- `pinyin_idx: u32`（4 B，`u32::MAX` 表示无中文，占 0 B 拼音内存）
- `modified_secs: u32`（4 B，Unix 秒时间戳，覆盖至 2106 年）
- `name_len: u16`（2 B）
- `ext_id: u16`（2 B，经 `ExtInterner` 驻留，`0` 表示无后缀）
- `kind_flags: u8`（1 B：类型 2 bit + `HAS_NON_ASCII` / `IS_TOMBSTONE` / `IS_WORKSPACE` / `IS_VIRTUAL_DIR`）
- `depth: u8`（1 B）
- `noise_level: u8`（1 B，由父目录继承累加）
- `volume_id: u8`（1 B，关联卷元信息）

### 2.3 连续池与零拷贝检索

- **`StringArena`**：单块连续 UTF-8 `String` 字节池，O(1) 零 `unsafe` 切片读取。
- **稀疏 `PinyinPool`**：仅含中文字符的文件名写入全拼与首字母，纯 ASCII 文件零存储开销。
- **`ExtInterner`**：全局后缀驻留并预计算 `CategoryKind`，`ext:` / `kind:` / `noext:` 退化为整数比较。
- **目录位图路径求值**：不含 `/` 的普通词路径回退与目录范围过滤仅在目录节点层按父子继承求值并缓存至 125 KB BitSet，避免为百万文件拼装路径字符串；仅最终 Top N 命中项按 `parent_id` 回溯重建完整路径。
- **Top-K 局部排序**：使用定长 Min-Heap 维护前 K 项，替代全量结果集排序；Frecency 预映射为 `node_id -> u16` 避免百万次字符串哈希。
- **32-bit 字符位掩码（`char_masks: Vec<u32>`，4 B/节点）**：与 `nodes` 1:1 对齐，融合文件名与中文全拼的 ASCII/数字/点号位掩码；单分支查询在无目录命中时直接做 L2 缓存内 4 B/节点预筛，单条指令跳过 95%--99.9% 不命中节点，完全不读取 `CompactNode` 与 `StringArena`。
- **多线程并发分片扫描**：节点数 >= 32,768 时基于 `std::thread::scope`（零新增外部依赖）按核数分片并发打分，各线程维护局部 Top-K Min-Heap 后归并。
- **增量更新与整理**：软删除标记 `IS_TOMBSTONE`，碎片率过高时调用 `compact()` 后台压缩并重映射 `parent_id`。

### 2.4 百万文件实测内存与检索数据（Step 3A 已实测）

1,020,000 个在线节点（含 20,000 目录 + 100,001 条含中文拼音文件），`--release` 实测结果：

- **建索耗时**：473 ms
- **常驻内存**：**60.90 MB**（`CompactNode + char_masks` 35.02 MB、`StringArena` 21.14 MB、`PinyinPool` 3.90 MB、`dir_lookup + dir_nodes` 0.84 MB、`ExtInterner` < 0.01 MB）
- **检索耗时**：精确文件名 `1.92 ms`、拼音首字母 `3.63 ms`、空查询 Top 40 `6.98 ms`、目录前缀 `10.02 ms`、驼峰缩写 `10.62 ms`、无词复合语法全扫 `13.31 ms`（全线 < 15 ms）。

## 3. Step 3B：独立 NTFS MFT / USN 服务（`crates/ntfs-service`）

### 3.1 读取策略（已确认）

- 首版采用 **`FSCTL_ENUM_USN_DATA` + `FSCTL_READ_USN_JOURNAL`**，1--3 秒建好全盘目录树并持续消费增量变更；工作区文件优先补齐大小与时间戳，其余条目按需或后台低优先级回填。

### 3.2 Named Pipe 二进制协议（`crates/core::protocol`）

- 通道：`\\.\pipe\nasus-find-ntfs-v1`（配置本机当前用户安全 DACL，拒绝远程匿名访问）。
- 帧头：`magic (2B) + version (1B) + msg_type (1B) + payload_len (u32 LE)`。
- 消息类型：`Status`、`SnapshotBatch`（4,096 条/批）、`SnapshotEnd`、`UsnDeltaBatch`（200 ms 窗口合并）、`JournalReset`。

### 3.3 双模式融合与降级

- `AppConfig` 增加 `index_mode`（`workspace` / `full_disk`，默认 `workspace`）与 `full_disk_volumes`。
- 全盘模式下命中工作区 `scan_roots` 的节点带 `IS_WORKSPACE` 标记并加权，防止系统文件淹没项目代码。
- 服务未安装或离线时无感降级回零 UAC 工作区模式。

## 4. 验证记录

- **Step 3A（已通过）**：`cargo test -p nasus-find-core --release -j 1 -- --include-ignored --nocapture` 10/10 全绿（102 万节点 60.90 MB、全线查询 1.92--13.31 ms）。
- **Step 3B（已通过）**：`cargo test -p nasus-find-core -p nasus-find-ntfs -j 1` 11/11 全绿（含二进制协议编解码、乱序 MFT 快照回放、`.git` 仓库自动晋升、USN 增量 Create/Rename/Delete 与 200 ms 去重合并）；`cargo clippy --workspace --all-targets -j 1 -- -D warnings` 零警告；`npm.cmd run build` 零错误；`cargo build -p nasus-find -p nasus-find-ntfs -j 1` 双端链接通过；940×600 浅/深双外观实机渲染截屏自检 0 报错。
- **未验证说明**：本会话未触发 UAC 将 `nasus-find-ntfs.exe` 实际注册为系统服务，待用户按需在设置页点击「安装全盘服务」或以管理员运行 `nasus-find-ntfs.exe --install` 后做真实 NTFS 卷联调。

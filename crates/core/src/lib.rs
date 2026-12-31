pub mod ai_sessions;
pub mod compact;
pub mod engine;
pub mod fs_scanner;
pub mod fts;
pub mod matcher;
pub mod model;
pub mod preview;
pub mod protocol;
pub mod storage;

pub use ai_sessions::{
    collect_ai_session_candidates_in_home, collect_default_ai_session_candidates,
    detect_session_tool, read_ai_session_full_doc, read_session_preview,
    read_session_preview_with_query, scan_ai_sessions_in_home, scan_default_ai_sessions,
    AiSessionCandidate, AiSessionFullDoc, SessionTool,
};
pub use compact::{
    CompactNode, FileIndex, IndexMemoryStats, NodeInsertMeta, NtfsSnapshotIngestor, NO_PARENT,
};
pub use engine::{SearchEngine, DEFAULT_RESULT_LIMIT, MAX_RESULT_LIMIT};
pub use fs_scanner::{
    default_scan_roots, entry_from_path, is_skipped_dir_name, path_has_skipped_dir, scan_roots,
    scan_roots_compact,
};
pub use fts::{
    is_supported_knowledge_file, tokenize_fts_query_terms, CjkMixedTokenizer, FtsEngine, FtsStats,
    FtsSyncReport, FTS_SCHEMA_VERSION, FTS_WRITER_BUDGET_BYTES,
};
pub use matcher::{
    build_ai_session_entry, build_entry, clean_pasted_query, extract_camel_initials,
    extract_pinyin, wildcard_match, CategoryKind, FtsQuerySpec, FtsSourceFilter, ParsedQuery,
};
pub use model::{
    AiMessage, DirPreviewEntry, EngineStats, IndexedEntry, ItemKind, PreviewPayload,
    SearchResponse, SearchResult, SnippetPart,
};
pub use preview::{
    detect_image_mime, encode_base64, read_preview, DEFAULT_PREVIEW_BYTES, MAX_IMAGE_PREVIEW_BYTES,
};
pub use protocol::{
    mask_frn, read_frame, write_frame, NtfsRecord, PipeMessage, ServiceStatus, UsnDeltaKind,
    UsnDeltaRecord, VolumeInfo, FRN_MASK, NTFS_FLAG_DIR, NTFS_FLAG_HIDDEN, NTFS_FLAG_SYSTEM,
    PIPE_NAME, PROTOCOL_VERSION, SNAPSHOT_BATCH_SIZE,
};
pub use storage::{
    dedup_root_strings, default_config_dir, load_config, load_frecency, normalize_root_key,
    save_config, save_frecency, AppConfig, FrecencyStore, IndexMode, PreferredIde,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::{Path, PathBuf};
    use tempfile::tempdir;

    fn sample_engine() -> SearchEngine {
        let mut engine = SearchEngine::new();
        let entries = vec![
            build_entry(
                &PathBuf::from(r"D:\projects\demo\UserService.java"),
                ItemKind::File,
                1024,
                200,
                None,
            )
            .unwrap(),
            build_entry(
                &PathBuf::from(r"D:\projects\demo\node_modules\pkg\UserService.java"),
                ItemKind::File,
                512,
                300,
                None,
            )
            .unwrap(),
            build_entry(
                &PathBuf::from(r"D:\docs\系统架构文档.md"),
                ItemKind::File,
                2048,
                250,
                None,
            )
            .unwrap(),
            build_entry(
                &PathBuf::from(r"D:\projects\nasus-find"),
                ItemKind::Project,
                0,
                400,
                Some("Git 仓库".to_string()),
            )
            .unwrap(),
        ];
        engine.replace_entries(entries, vec![r"D:\projects".to_string()], 12);
        engine
    }

    #[test]
    fn matches_chinese_pinyin_initials_and_full() {
        let engine = sample_engine();
        let res_initials = engine.search("xtjg", 10);
        assert_eq!(res_initials.items.len(), 1);
        assert_eq!(res_initials.items[0].name, "系统架构文档.md");
        assert_eq!(res_initials.items[0].match_reason, "拼音首字母");

        let res_full = engine.search("jiagou", 10);
        assert_eq!(res_full.items.len(), 1);
        assert_eq!(res_full.items[0].name, "系统架构文档.md");
    }

    #[test]
    fn matches_camel_case_and_downranks_node_modules() {
        let engine = sample_engine();
        let res = engine.search("usj", 10);
        assert_eq!(res.items.len(), 2);
        assert_eq!(
            res.items[0].path, r"D:\projects\demo\UserService.java",
            "workspace file must outrank node_modules noise"
        );
        assert!(res.items[0].score > res.items[1].score);
    }

    #[test]
    fn supports_prefix_filters_and_frecency() {
        let mut engine = sample_engine();
        let only_projects = engine.search("p:nasus", 10);
        assert_eq!(only_projects.items.len(), 1);
        assert_eq!(only_projects.items[0].kind, ItemKind::Project);
        assert_eq!(only_projects.active_filter, "p:");

        let only_md = engine.search("ext:md", 10);
        assert_eq!(only_md.items.len(), 1);
        assert_eq!(only_md.items[0].ext.as_deref(), Some("md"));

        engine.record_open(r"D:\docs\系统架构文档.md");
        engine.record_open(r"D:\docs\系统架构文档.md");
        engine.record_open(r"D:\docs\系统架构文档.md");
        let zero_query = engine.search("", 10);
        assert_eq!(zero_query.items[0].name, "系统架构文档.md");
    }

    #[test]
    fn handles_empty_or_unmatched_queries_and_limit_bounds() {
        let engine = sample_engine();
        let miss = engine.search("definitely_not_existing_xyz_123", 10);
        assert!(miss.items.is_empty());

        let zero_limit = engine.search("", 0);
        assert_eq!(zero_limit.items.len(), 4);
    }

    #[test]
    fn scans_real_temp_workspace_and_previews_safely() {
        let tmp = tempdir().unwrap();
        let repo_dir = tmp.path().join("my-repo");
        fs::create_dir_all(repo_dir.join(".git")).unwrap();
        fs::create_dir_all(repo_dir.join("node_modules").join("dep")).unwrap();
        fs::write(repo_dir.join("README.md"), "# Hello Nasus Find\n").unwrap();
        fs::write(
            repo_dir.join("node_modules").join("dep").join("junk.js"),
            "x",
        )
        .unwrap();
        fs::write(repo_dir.join("bin.dat"), [0u8, 1, 2, 3, 4]).unwrap();

        let entries = scan_roots(&[tmp.path().to_path_buf()], 1000);
        assert!(entries
            .iter()
            .any(|e| e.kind == ItemKind::Project && e.name == "my-repo"));
        assert!(entries.iter().any(|e| e.name == "README.md"));
        assert!(!entries.iter().any(|e| e.name == "junk.js"));

        let text_preview = read_preview(&repo_dir.join("README.md"), 8);
        assert!(text_preview.truncated);
        assert!(!text_preview.binary);
        assert_eq!(text_preview.content.as_deref(), Some("# Hello "));

        let bin_preview = read_preview(&repo_dir.join("bin.dat"), 1024);
        assert!(bin_preview.binary);
        assert!(bin_preview.content.is_none());

        let missing_preview = read_preview(&repo_dir.join("missing.txt"), 1024);
        assert!(missing_preview.error.is_some());

        // Directory preview returns sorted structured dir_entries (dirs before files)
        let dir_preview = read_preview(&repo_dir, 1024);
        assert_eq!(dir_preview.kind, ItemKind::Project);
        let dir_entries = dir_preview.dir_entries.unwrap();
        assert!(dir_entries
            .iter()
            .any(|e| e.name == "README.md" && !e.is_dir));
        assert!(dir_entries
            .iter()
            .any(|e| e.name == "node_modules" && e.is_dir));
        assert!(dir_entries[0].is_dir, "directories must sort before files");

        // Image preview returns inline base64 data URL safely
        let svg_path = repo_dir.join("logo.svg");
        fs::write(&svg_path, "<svg xmlns=\"http://www.w3.org/2000/svg\"/>").unwrap();
        let img_preview = read_preview(&svg_path, 1024);
        assert_eq!(img_preview.language.as_deref(), Some("image"));
        assert!(!img_preview.binary);
        assert!(img_preview
            .image_data_url
            .as_deref()
            .unwrap()
            .starts_with("data:image/svg+xml;base64,"));

        // RFC 4648 base64 sanity check
        assert_eq!(encode_base64(b"nasus"), "bmFzdXM=");
        assert_eq!(encode_base64(b"a"), "YQ==");
        assert_eq!(encode_base64(b"ab"), "YWI=");
    }

    #[test]
    fn scans_and_previews_synthetic_ai_sessions_read_only() {
        let tmp = tempdir().unwrap();
        let home = tmp.path();

        // Synthetic Antigravity transcript
        let ag_dir = home
            .join(".gemini")
            .join("antigravity-cli")
            .join("brain")
            .join("session-demo-1")
            .join(".system_generated")
            .join("logs");
        fs::create_dir_all(&ag_dir).unwrap();
        let ag_file = ag_dir.join("transcript.jsonl");
        fs::write(
            &ag_file,
            concat!(
                "{\"type\":\"SYSTEM_MESSAGE\",\"content\":\"internal prompt\"}\n",
                "{\"type\":\"USER_INPUT\",\"created_at\":\"2026-12-30T10:00:00Z\",\"content\":\"如何优化索引内存占用？\"}\n",
                "{\"type\":\"PLANNER_RESPONSE\",\"created_at\":\"2026-12-30T10:00:05Z\",\"thinking\":\"...\"}\n",
                "{\"type\":\"PLANNER_RESPONSE\",\"created_at\":\"2026-12-30T10:00:08Z\",\"content\":\"可以使用 parent_id 与连续字节池 Arena 压缩内存。\"}\n",
                "invalid json line should be ignored\n"
            ),
        )
        .unwrap();

        // Synthetic Codex transcript
        let codex_dir = home.join(".codex").join("sessions").join("2026").join("12");
        fs::create_dir_all(&codex_dir).unwrap();
        let codex_file = codex_dir.join("rollout-demo.jsonl");
        fs::write(
            &codex_file,
            concat!(
                "{\"type\":\"session_meta\",\"payload\":{\"cwd\":\"D:\\\\sandbox\\\\demo-app\"}}\n",
                "{\"type\":\"response_item\",\"timestamp\":\"2026-12-30T11:00:00Z\",\"payload\":{\"role\":\"user\",\"content\":[{\"type\":\"input_text\",\"text\":\"Refactor Redis lock helper\"}]}}\n",
                "{\"type\":\"response_item\",\"timestamp\":\"2026-12-30T11:00:03Z\",\"payload\":{\"role\":\"assistant\",\"content\":[{\"type\":\"output_text\",\"text\":\"Use Lua script for atomic unlock.\"}]}}\n"
            ),
        )
        .unwrap();

        // Synthetic Claude Code transcript
        let claude_dir = home.join(".claude").join("projects").join("demo-proj");
        fs::create_dir_all(&claude_dir).unwrap();
        let claude_file = claude_dir.join("conv-1.jsonl");
        fs::write(
            &claude_file,
            concat!(
                "{\"type\":\"user\",\"cwd\":\"D:\\\\sandbox\\\\java-api\",\"timestamp\":\"2026-12-30T12:00:00Z\",\"message\":{\"content\":\"排查线程池拒绝策略\"}}\n",
                "{\"type\":\"assistant\",\"timestamp\":\"2026-12-30T12:00:04Z\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"建议改用 CallerRunsPolicy 并监控队列长度。\"}]}}\n"
            ),
        )
        .unwrap();

        let sessions = scan_ai_sessions_in_home(home, 50);
        assert_eq!(sessions.len(), 3);

        let mut engine = SearchEngine::new();
        engine.replace_entries(sessions, vec![], 5);
        assert_eq!(engine.stats().session_count, 3);

        // Search by body keyword
        let arena_hit = engine.search("ai:arena", 10);
        assert_eq!(arena_hit.items.len(), 1);
        assert_eq!(arena_hit.items[0].subtitle.as_deref(), Some("Antigravity"));
        assert_eq!(arena_hit.items[0].match_reason, "对话正文");

        // Search by Chinese pinyin initials on AI session title
        let py_hit = engine.search("ai:pcxcc", 10);
        assert_eq!(py_hit.items.len(), 1);
        assert_eq!(py_hit.items[0].subtitle.as_deref(), Some("Claude Code"));

        // Search Codex by workspace path & tool name
        let codex_hit = engine.search("ai:codex redis", 10);
        assert_eq!(codex_hit.items.len(), 1);
        assert_eq!(
            codex_hit.items[0].workspace_dir.as_deref(),
            Some(r"D:\sandbox\demo-app")
        );

        // Preview returns structured conversation messages
        let preview = read_session_preview(&ag_file);
        assert_eq!(preview.kind, ItemKind::AiSession);
        assert_eq!(preview.tool_source.as_deref(), Some("Antigravity"));
        let msgs = preview.messages.unwrap();
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[0].role, "user");
        assert_eq!(msgs[1].role, "assistant");

        // Missing session file handled gracefully
        let missing = read_session_preview(&home.join("not-found.jsonl"));
        assert!(missing.error.is_some());
    }

    #[test]
    fn persists_and_reloads_config_and_frecency_safely() {
        let tmp = tempdir().unwrap();
        let cfg_dir = tmp.path().join("app-config");

        let cfg = AppConfig {
            scan_roots: vec![
                r"D:\workspace\".to_string(),
                r"d:/workspace".to_string(),
                r"D:\notes".to_string(),
            ],
            enable_ai_sessions: false,
            index_mode: IndexMode::FullDisk,
            full_disk_volumes: vec!["D:".to_string()],
            shortcut: "Ctrl+Alt+Space".to_string(),
            preferred_ide: PreferredIde::Vscode,
            hide_on_blur: false,
            launch_at_startup: true,
            enable_fts: false,
            knowledge_roots: vec![r"D:\notes\".to_string(), r"d:/notes".to_string()],
        };
        save_config(&cfg_dir, &cfg).unwrap();
        let loaded_cfg = load_config(&cfg_dir);
        assert_eq!(loaded_cfg.scan_roots, vec![r"D:\workspace", r"D:\notes"]);
        assert!(!loaded_cfg.enable_ai_sessions);
        assert_eq!(loaded_cfg.index_mode, IndexMode::FullDisk);
        assert_eq!(loaded_cfg.full_disk_volumes, vec!["D:"]);
        assert_eq!(loaded_cfg.shortcut, "Ctrl+Alt+Space");
        assert_eq!(loaded_cfg.preferred_ide, PreferredIde::Vscode);
        assert!(!loaded_cfg.hide_on_blur);
        assert!(loaded_cfg.launch_at_startup);
        assert!(!loaded_cfg.enable_fts);
        assert_eq!(loaded_cfg.knowledge_roots, vec![r"D:\notes"]);

        // Legacy config.json without new desktop/FTS fields deserializes with safe defaults
        fs::write(
            cfg_dir.join("config.json"),
            r#"{"scanRoots":["D:\\legacy"],"enableAiSessions":true}"#,
        )
        .unwrap();
        let legacy = load_config(&cfg_dir);
        assert_eq!(legacy.shortcut, "Alt+Space");
        assert_eq!(legacy.preferred_ide, PreferredIde::Auto);
        assert!(legacy.hide_on_blur);
        assert!(!legacy.launch_at_startup);
        assert!(legacy.enable_fts);
        assert!(legacy.knowledge_roots.is_empty());

        // Corrupted JSON falls back cleanly without panicking
        fs::write(cfg_dir.join("config.json"), "{broken json").unwrap();
        let fallback_cfg = load_config(&cfg_dir);
        assert!(fallback_cfg.enable_ai_sessions);

        // Frecency survives restart and boosts ranking
        let mut engine1 = sample_engine();
        engine1.record_open(r"D:\docs\系统架构文档.md");
        engine1.record_open(r"D:\docs\系统架构文档.md");
        engine1.record_open(r"D:\docs\系统架构文档.md");
        save_frecency(&cfg_dir, &engine1.export_frecency()).unwrap();

        let mut engine2 = sample_engine();
        engine2.load_frecency(load_frecency(&cfg_dir));
        assert_eq!(engine2.frecency_count(), 1);
        let top = engine2.search("", 10);
        assert_eq!(top.items[0].name, "系统架构文档.md");
    }

    #[test]
    fn supports_advanced_oil_find_windows_search_syntax() {
        // Fixed reference time: 2026-12-30 12:00:00 UTC = 1798632000
        let now: u64 = 1_798_632_000;
        let today_ts = now - 3600;
        let old_ts = now - 40 * 86_400;

        let mut engine = SearchEngine::new();
        let entries = vec![
            build_entry(
                &PathBuf::from(r"D:\projects\nasus-find\README.md"),
                ItemKind::File,
                4 * 1024,
                today_ts,
                None,
            )
            .unwrap(),
            build_entry(
                &PathBuf::from(r"D:\projects\nasus-find\node_modules\pkg\README.md"),
                ItemKind::File,
                2 * 1024,
                today_ts,
                None,
            )
            .unwrap(),
            build_entry(
                &PathBuf::from(r"D:\projects\nasus-find\Makefile"),
                ItemKind::File,
                512,
                old_ts,
                None,
            )
            .unwrap(),
            build_entry(
                &PathBuf::from(r"D:\media\IMG_0042.png"),
                ItemKind::File,
                3 * 1024 * 1024,
                today_ts,
                None,
            )
            .unwrap(),
            build_entry(
                &PathBuf::from(r"D:\projects\api\UserService.java"),
                ItemKind::File,
                12 * 1024 * 1024,
                old_ts,
                None,
            )
            .unwrap(),
        ];
        engine.replace_entries(entries, vec![r"D:\projects".to_string()], 8);

        // NOT exclusion: readme !node_modules
        let excluded = engine.search_at("readme !node_modules", 10, now);
        assert_eq!(excluded.items.len(), 1);
        assert_eq!(excluded.items[0].path, r"D:\projects\nasus-find\README.md");

        // OR operator: makefile | *.png
        let or_res = engine.search_at("makefile | *.png", 10, now);
        assert_eq!(or_res.items.len(), 2);

        // Multi-extension: ext:java;png
        let multi_ext = engine.search_at("ext:java;png", 10, now);
        assert_eq!(multi_ext.items.len(), 2);

        // No extension: noext:
        let noext = engine.search_at("noext:", 10, now);
        assert_eq!(noext.items.len(), 1);
        assert_eq!(noext.items[0].name, "Makefile");

        // Semantic kind: kind:image
        let imgs = engine.search_at("kind:image", 10, now);
        assert_eq!(imgs.items.len(), 1);
        assert_eq!(imgs.items[0].name, "IMG_0042.png");

        // Size filter: size:>10mb and range size:1mb..5mb
        let big = engine.search_at("size:>10mb", 10, now);
        assert_eq!(big.items.len(), 1);
        assert_eq!(big.items[0].name, "UserService.java");
        let mid = engine.search_at("size:1mb..5mb", 10, now);
        assert_eq!(mid.items.len(), 1);
        assert_eq!(mid.items[0].name, "IMG_0042.png");

        // Date filter: dm:today
        let recent = engine.search_at("dm:today !node_modules", 10, now);
        assert_eq!(recent.items.len(), 2);

        // Regex with internal pipe (must not be split as OR)
        let re_hit = engine.search_at(r"regex:^(IMG_\d+\.png|Makefile)$", 10, now);
        assert_eq!(re_hit.items.len(), 2);
        assert!(re_hit.query_warning.is_none());

        // Invalid regex returns warning gracefully without matching everything
        let bad_re = engine.search_at("regex:[unclosed", 10, now);
        assert!(bad_re.items.is_empty());
        assert!(bad_re.query_warning.is_some());

        // Windows drive path scope
        let scoped = engine.search_at(r"D:\projects\api\ java", 10, now);
        assert_eq!(scoped.items.len(), 1);
        assert_eq!(scoped.items[0].name, "UserService.java");

        // Smart pasted path cleanup (file:/// and :line:col)
        assert_eq!(
            clean_pasted_query(r#"file:///D:/projects/nasus-find/README.md"#),
            "D:/projects/nasus-find/README.md"
        );
        assert_eq!(
            clean_pasted_query(r#""D:\projects\api\UserService.java":42:10"#),
            r"D:\projects\api\UserService.java"
        );
    }

    #[test]
    fn compact_index_handles_edge_paths_tombstones_compaction_and_workspace_boost() {
        assert_eq!(std::mem::size_of::<CompactNode>(), 32);

        let mut engine = SearchEngine::new();
        let entries = vec![
            build_entry(
                &PathBuf::from(r"D:\boot.ini"),
                ItemKind::File,
                256,
                1000,
                None,
            )
            .unwrap(),
            build_entry(
                &PathBuf::from(r"C:\Windows\System32\config.json"),
                ItemKind::File,
                1024,
                2000,
                None,
            )
            .unwrap(),
            build_entry(
                &PathBuf::from(r"D:\projects\app\config.json"),
                ItemKind::File,
                1024,
                2000,
                None,
            )
            .unwrap(),
            build_entry(
                &PathBuf::from(r"D:\projects\app\temp\delete_me.txt"),
                ItemKind::File,
                128,
                1500,
                None,
            )
            .unwrap(),
            build_entry(
                &PathBuf::from(r"\\fileserver\shared\docs\方案设计.md"),
                ItemKind::File,
                512,
                1800,
                None,
            )
            .unwrap(),
        ];
        engine.replace_entries(entries, vec![r"D:\projects\app".to_string()], 3);
        engine.set_full_disk_mode(true);

        // Drive-root file parent_dir preserves trailing backslash
        let boot = engine.search("boot.ini", 5);
        assert_eq!(boot.items.len(), 1);
        assert_eq!(boot.items[0].path, r"D:\boot.ini");
        assert_eq!(boot.items[0].parent_dir, r"D:\");

        // UNC path + Chinese pinyin works seamlessly
        let unc = engine.search("fasj", 5);
        assert_eq!(unc.items.len(), 1);
        assert_eq!(unc.items[0].path, r"\\fileserver\shared\docs\方案设计.md");

        // Workspace boost in full-disk mode puts workspace file above system file
        let cfg = engine.search("config.json", 5);
        assert_eq!(cfg.items.len(), 2);
        assert_eq!(cfg.items[0].path, r"D:\projects\app\config.json");
        assert!(cfg.items[0].score > cfg.items[1].score);

        // Record frecency (4 hits = +180 > +140 workspace bonus), delete a directory subtree,
        // compact, and verify frecency & live stats survive
        for _ in 0..4 {
            engine.record_open(r"D:\boot.ini");
        }
        engine.remove_path(&PathBuf::from(r"D:\projects\app\temp"));
        assert!(engine.search("delete_me.txt", 5).items.is_empty());
        assert_eq!(engine.stats().file_count, 4);

        engine.compact_files();
        let mem = engine.memory_usage();
        assert_eq!(mem.tombstone_nodes, 0);
        assert_eq!(mem.live_file_nodes, 4);

        // Frecency still ranks boot.ini on top for empty query after compaction
        let top = engine.search("", 5);
        assert_eq!(top.items[0].name, "boot.ini");
        assert_eq!(top.items[0].match_reason, "高频访问");

        // scan_roots_compact matches scan_roots on a real temp directory
        let tmp = tempdir().unwrap();
        let repo = tmp.path().join("compact-repo");
        fs::create_dir_all(repo.join(".git")).unwrap();
        fs::write(repo.join("main.rs"), "fn main() {}").unwrap();
        let compact_idx = scan_roots_compact(&[tmp.path().to_path_buf()], 1000);
        assert_eq!(compact_idx.project_count(), 1);
        assert_eq!(compact_idx.file_count(), 1);
    }

    #[test]
    fn replays_ntfs_binary_protocol_out_of_order_snapshot_and_usn_deltas() {
        use std::io::Cursor;

        // 1. Encode full protocol session over an in-memory binary stream (zero admin needed).
        let vol = VolumeInfo {
            volume_id: 1,
            drive_letter: 'D',
            root_frn: 5,
            journal_id: 99_001,
            next_usn: 4_000,
            entry_count: 6,
        };
        // Deliberately send files & deeper dirs BEFORE their parent dir (mimics real MFT order!)
        let batch = vec![
            NtfsRecord {
                volume_id: 1,
                frn: 500,
                parent_frn: 200,
                size_bytes: 2048,
                modified_secs: 1_798_630_000,
                flags: 0,
                name: "系统索引.rs".to_string(),
            },
            NtfsRecord {
                volume_id: 1,
                frn: 300,
                parent_frn: 200,
                size_bytes: 0,
                modified_secs: 1_798_630_000,
                flags: NTFS_FLAG_DIR,
                name: ".git".to_string(),
            },
            // Root NTFS metafile should be ignored
            NtfsRecord {
                volume_id: 1,
                frn: 10,
                parent_frn: 5,
                size_bytes: 0,
                modified_secs: 1_798_630_000,
                flags: NTFS_FLAG_SYSTEM,
                name: "$MFT".to_string(),
            },
            // Orphaned FRN whose parent doesn't exist should be skipped cleanly
            NtfsRecord {
                volume_id: 1,
                frn: 999,
                parent_frn: 8888,
                size_bytes: 100,
                modified_secs: 1_798_630_000,
                flags: 0,
                name: "orphan.tmp".to_string(),
            },
            NtfsRecord {
                volume_id: 1,
                frn: 200,
                parent_frn: 100,
                size_bytes: 0,
                modified_secs: 1_798_630_000,
                flags: NTFS_FLAG_DIR,
                name: "nasus-find".to_string(),
            },
            NtfsRecord {
                volume_id: 1,
                frn: 100,
                parent_frn: 5,
                size_bytes: 0,
                modified_secs: 1_798_630_000,
                flags: NTFS_FLAG_DIR,
                name: "projects".to_string(),
            },
        ];

        let deltas = vec![
            // Create new file via USN
            UsnDeltaRecord {
                kind: UsnDeltaKind::Upsert,
                record: NtfsRecord {
                    volume_id: 1,
                    frn: 600,
                    parent_frn: 200,
                    size_bytes: 4096,
                    modified_secs: 1_798_632_000,
                    flags: 0,
                    name: "NewFeature.ts".to_string(),
                },
            },
            // Rename existing file `系统索引.rs` -> `紧凑索引.rs`
            UsnDeltaRecord {
                kind: UsnDeltaKind::Upsert,
                record: NtfsRecord {
                    volume_id: 1,
                    frn: 500,
                    parent_frn: 200,
                    size_bytes: 2048,
                    modified_secs: 1_798_632_100,
                    flags: 0,
                    name: "紧凑索引.rs".to_string(),
                },
            },
            // Delete `NewFeature.ts`
            UsnDeltaRecord {
                kind: UsnDeltaKind::Delete,
                record: NtfsRecord {
                    volume_id: 1,
                    frn: 600,
                    parent_frn: 200,
                    size_bytes: 0,
                    modified_secs: 0,
                    flags: 0,
                    name: String::new(),
                },
            },
        ];

        let frames = vec![
            PipeMessage::SnapshotBegin(vol),
            PipeMessage::SnapshotBatch(batch),
            PipeMessage::SnapshotEnd {
                volume_id: 1,
                next_usn: 4_000,
                total_records: 6,
            },
            PipeMessage::UsnDeltaBatch(deltas),
        ];

        let mut wire = Vec::new();
        for f in &frames {
            write_frame(&mut wire, f).unwrap();
        }

        // 2. Decode binary stream and ingest into SearchEngine.
        let mut cursor = Cursor::new(&wire);
        let mut ingestor = NtfsSnapshotIngestor::new();
        let mut received_deltas = Vec::new();
        for _ in 0..frames.len() {
            match read_frame(&mut cursor).unwrap() {
                PipeMessage::SnapshotBegin(v) => ingestor.begin_volume(v),
                PipeMessage::SnapshotBatch(b) => ingestor.push_batch(b),
                PipeMessage::SnapshotEnd { .. } => {}
                PipeMessage::UsnDeltaBatch(d) => received_deltas = d,
                other => panic!("unexpected frame: {other:?}"),
            }
        }

        let file_index = ingestor.build_index();
        let mut engine = SearchEngine::new();
        engine.set_full_disk_mode(true);
        engine.set_ntfs_connected(true);
        engine.replace_compact_index(file_index, vec![], vec![r"D:\projects".to_string()], 5);

        // Verify .git promoted `nasus-find` to Project, `$MFT` & `orphan.tmp` skipped
        let proj = engine.search("p:nasus-find", 5);
        assert_eq!(proj.items.len(), 1);
        assert_eq!(proj.items[0].kind, ItemKind::Project);
        assert_eq!(proj.items[0].path, r"D:\projects\nasus-find");
        assert!(engine.search("$MFT", 5).items.is_empty());
        assert!(engine.search("orphan.tmp", 5).items.is_empty());

        // Verify initial Chinese file searchable by pinyin
        let before = engine.search("xtsy", 5);
        assert_eq!(before.items.len(), 1);
        assert_eq!(before.items[0].path, r"D:\projects\nasus-find\系统索引.rs");

        // 3. Apply live USN deltas (create + rename + delete)
        let applied = engine.apply_usn_deltas(&received_deltas);
        assert_eq!(applied, 3);
        assert!(engine.search("xtsy", 5).items.is_empty());
        assert!(engine.search("NewFeature.ts", 5).items.is_empty());
        let renamed = engine.search("jcsy", 5);
        assert_eq!(renamed.items.len(), 1);
        assert_eq!(renamed.items[0].path, r"D:\projects\nasus-find\紧凑索引.rs");
        assert_eq!(engine.stats().index_mode, "full_disk");
        assert!(engine.stats().ntfs_connected);

        // 4. Reject corrupted protocol magic cleanly without panicking
        let mut bad = Cursor::new(b"BAD_MAGIC_HEADER");
        assert!(read_frame(&mut bad).is_err());
    }

    #[test]
    #[ignore = "1M-entry memory and latency benchmark; run with --release -- --ignored --nocapture"]
    fn bench_one_million_compact_entries_memory_and_latency() {
        use std::time::Instant;

        const TOTAL_FILES: usize = 1_000_000;
        const DIR_COUNT: usize = 20_000;
        const NOW: u64 = 1_798_632_000;

        let build_started = Instant::now();
        let mut files = FileIndex::with_capacity(TOTAL_FILES + DIR_COUNT + 64, TOTAL_FILES * 22);

        let c_root = files.ensure_dir_segments(
            &[
                "C:".to_string(),
                "Windows".to_string(),
                "WinSxS".to_string(),
            ],
            0,
            false,
        );
        let d_proj =
            files.ensure_dir_segments(&["D:".to_string(), "projects".to_string()], 1, true);

        let mut dirs = Vec::with_capacity(DIR_COUNT);
        for d in 0..DIR_COUNT {
            let (parent, ws, name) = if d < 2_000 {
                (d_proj, true, format!("ws_{d}"))
            } else if d % 25 == 0 {
                (d_proj, true, format!("mod_{d}"))
            } else {
                (c_root, false, format!("pkg_{d:05}"))
            };
            let id = files.insert_child_bulk(
                parent,
                &name,
                NodeInsertMeta {
                    kind: ItemKind::Directory,
                    size_bytes: 0,
                    modified_secs: NOW - 86_400,
                    volume_id: if ws { 1 } else { 0 },
                    is_workspace: ws,
                },
            );
            dirs.push((id, ws));
        }

        let exts = [
            "rs", "ts", "tsx", "java", "json", "md", "dll", "png", "toml", "log",
        ];
        for i in 0..TOTAL_FILES {
            let (dir_id, ws) = dirs[i % DIR_COUNT];
            let ext = exts[i % exts.len()];
            let name = if i == 42 {
                "UserService.java".to_string()
            } else if i == 777 {
                "系统架构文档.md".to_string()
            } else if i % 10 == 0 {
                // ~10% realistic Chinese filenames
                format!("文档说明_{i}.{ext}")
            } else {
                format!("module_file_{i}.{ext}")
            };
            let ts = if i % 50 == 0 {
                NOW - 600
            } else {
                NOW - 10 * 86_400
            };
            let size = ((i as u64) % 4096) * 512;
            files.insert_child_bulk(
                dir_id,
                &name,
                NodeInsertMeta {
                    kind: ItemKind::File,
                    size_bytes: size,
                    modified_secs: ts,
                    volume_id: if ws { 1 } else { 0 },
                    is_workspace: ws,
                },
            );
        }

        let build_ms = build_started.elapsed().as_millis();
        let mut engine = SearchEngine::new();
        engine.set_full_disk_mode(true);
        engine.replace_compact_index(
            files,
            vec![],
            vec![r"D:\projects".to_string()],
            build_ms as u64,
        );

        let mem = engine.memory_usage();
        let total_mb = mem.total_bytes as f64 / (1024.0 * 1024.0);
        println!(
            "[1M Benchmark] build={} ms | live_nodes={} | pinyin_entries={} | total={:.2} MB (nodes={:.2}, arena={:.2}, pinyin={:.2}, dirs={:.2}, ext={:.2})",
            build_ms,
            mem.live_file_nodes,
            mem.pinyin_entries,
            total_mb,
            mem.nodes_bytes as f64 / (1024.0 * 1024.0),
            mem.arena_bytes as f64 / (1024.0 * 1024.0),
            mem.pinyin_bytes as f64 / (1024.0 * 1024.0),
            mem.dir_lookup_bytes as f64 / (1024.0 * 1024.0),
            mem.ext_bytes as f64 / (1024.0 * 1024.0),
        );

        assert!(
            mem.total_bytes < 100 * 1024 * 1024,
            "1M compact index exceeded 100 MB budget: {:.2} MB",
            total_mb
        );

        for (label, q) in [
            ("exact_ascii", "UserService.java"),
            ("camel_case", "usj"),
            ("pinyin_initials", "xtjg"),
            ("composite_syntax", "ext:rs;java dm:today"),
            ("path_prefix", r"D:\projects\ws_0\"),
            ("empty_top40", ""),
        ] {
            let res = engine.search_at(q, 40, NOW);
            println!(
                "[1M Query] {:<18} -> {:>2} hits in {:>6.2} ms (top={})",
                label,
                res.items.len(),
                res.elapsed_us as f64 / 1000.0,
                res.items.first().map(|x| x.name.as_str()).unwrap_or("-")
            );
            assert!(!res.items.is_empty(), "query `{q}` returned empty");
        }
    }

    #[test]
    fn fts_indexes_ai_long_sessions_and_knowledge_docs_with_cjk_snippets_and_incremental_sync() {
        use std::collections::HashMap;

        // Tokenizer query sanity check: CJK >=2 chars uses Bigrams, 1 char uses Unigram, ASCII lowercased
        assert_eq!(
            tokenize_fts_query_terms("分布式锁"),
            vec!["分布", "布式", "式锁"]
        );
        assert_eq!(tokenize_fts_query_terms("锁"), vec!["锁"]);
        assert_eq!(
            tokenize_fts_query_terms("Redis 分布式锁"),
            vec!["redis", "分布", "布式", "式锁"]
        );

        let tmp = tempdir().unwrap();
        let fts_dir = tmp.path().join("fts-index");
        let home_dir = tmp.path().join("fake-home");
        let notes_dir = tmp.path().join("notes");
        fs::create_dir_all(&notes_dir).unwrap();

        // 1. Create a long 75-turn AI session where target keywords live in early & deep turns
        //    (well beyond MVP 1's 2000-char in-memory excerpt).
        let ag_logs = home_dir
            .join(".gemini")
            .join("antigravity-cli")
            .join("brain")
            .join("long-session-1")
            .join(".system_generated")
            .join("logs");
        fs::create_dir_all(&ag_logs).unwrap();
        let transcript_path = ag_logs.join("transcript.jsonl");
        let mut lines = String::new();
        for turn in 0..75 {
            let text = if turn == 5 {
                "核心排查：使用 Redisson 分布式锁看门狗机制避免业务超时提前释放。".to_string()
            } else if turn == 70 {
                "线程池饱和时推荐 CallerRunsPolicy 降级回压。".to_string()
            } else {
                format!("第 {turn} 轮常规项目讨论与构建日志记录，填充足够长度以验证超长历史对话全文检索。")
            };
            lines.push_str(&format!(
                "{{\"type\":\"USER_INPUT\",\"created_at\":\"2026-12-30T10:{:02}:00Z\",\"content\":\"{}\"}}\n",
                turn % 60,
                text
            ));
        }
        fs::write(&transcript_path, &lines).unwrap();

        // 2. Create knowledge base Markdown & Rust docs + a binary file disguised as .txt
        let doc_arch = notes_dir.join("分布式架构笔记.md");
        fs::write(
            &doc_arch,
            "# 分布式架构笔记\n\n采用 Tantivy CJK Bigram 实现毫秒级本地全文检索，内存预算控制在 15 MB。\n",
        )
        .unwrap();
        let doc_old = notes_dir.join("废弃方案.md");
        fs::write(
            &doc_old,
            "# 旧版架构草案\n\n该方案已废弃，不推荐全盘正文扫描。\n",
        )
        .unwrap();
        let doc_code = notes_dir.join("lock_helper.rs");
        fs::write(
            &doc_code,
            "pub fn acquire_distributed_lock() { /* Redisson watchdog */ }\n",
        )
        .unwrap();
        // Disguised binary file with NUL byte must be safely skipped
        fs::write(notes_dir.join("corrupt.txt"), b"abc\0\x01\x02binary").unwrap();

        let fts = FtsEngine::open_or_create(&fts_dir).unwrap();
        let report1 = fts
            .sync_sources_with_home(std::slice::from_ref(&notes_dir), Some(&home_dir), 50, false)
            .unwrap();
        assert_eq!(report1.total_docs, 4);
        assert_eq!(report1.added_or_updated, 4);
        assert_eq!(report1.skipped_unchanged, 0);

        let empty_frecency = HashMap::new();

        // Search deep turn Chinese phrase inside long AI session + verify exact CJK highlight snippet
        let q_lock = ParsedQuery::parse("fts:分布式锁");
        assert!(q_lock.fts.enabled);
        let res_lock = fts.search(&q_lock.fts, &empty_frecency, 10);
        assert_eq!(res_lock.items.len(), 1);
        assert_eq!(res_lock.items[0].kind, ItemKind::AiSession);
        let snippet = res_lock.items[0]
            .snippet
            .as_ref()
            .expect("expected highlight snippet");
        assert!(
            snippet.iter().any(|p| p.hit && p.text.contains("分布式锁")),
            "expected merged CJK highlight containing 分布式锁, got {snippet:?}"
        );

        // Single CJK character search still works via Unigram index + Unigram query
        let q_single = ParsedQuery::parse("fts:锁");
        let res_single = fts.search(&q_single.fts, &empty_frecency, 10);
        assert!(!res_single.items.is_empty());

        // Deep turn ASCII identifier case-insensitive search
        let q_policy = ParsedQuery::parse("fts:callerrunspolicy");
        let res_policy = fts.search(&q_policy.fts, &empty_frecency, 10);
        assert_eq!(res_policy.items.len(), 1);
        assert_eq!(res_policy.items[0].kind, ItemKind::AiSession);

        // Source filter: fts:ai: vs fts:doc:
        let q_ai_only = ParsedQuery::parse("fts:ai: Redisson");
        let res_ai_only = fts.search(&q_ai_only.fts, &empty_frecency, 10);
        assert_eq!(res_ai_only.items.len(), 1);
        assert_eq!(res_ai_only.items[0].kind, ItemKind::AiSession);

        let q_doc_only = ParsedQuery::parse("fts:doc: Redisson");
        let res_doc_only = fts.search(&q_doc_only.fts, &empty_frecency, 10);
        assert_eq!(res_doc_only.items.len(), 1);
        assert_eq!(res_doc_only.items[0].name, "lock_helper.rs");

        // Negation & extension filtering
        let q_excl = ParsedQuery::parse("fts:架构 !废弃 ext:md");
        let res_excl = fts.search(&q_excl.fts, &empty_frecency, 10);
        assert_eq!(res_excl.items.len(), 1);
        assert_eq!(res_excl.items[0].name, "分布式架构笔记.md");

        // Empty fts: query lists recently indexed FTS docs
        let q_all = ParsedQuery::parse("fts:");
        let res_all = fts.search(&q_all.fts, &empty_frecency, 10);
        assert_eq!(res_all.items.len(), 4);

        // Incremental sync skips all unchanged files without rewriting
        let report2 = fts
            .sync_sources_with_home(std::slice::from_ref(&notes_dir), Some(&home_dir), 50, false)
            .unwrap();
        assert_eq!(report2.added_or_updated, 0);
        assert_eq!(report2.removed, 0);
        assert_eq!(report2.skipped_unchanged, 4);

        // Incremental single-file update & deletion
        let doc_new = notes_dir.join("增量笔记.md");
        fs::write(
            &doc_new,
            "# 增量测试\n\n独一无二的词元 QuantumIndexToken。\n",
        )
        .unwrap();
        fs::remove_file(&doc_old).unwrap();
        let changed = fts
            .apply_knowledge_paths(&[doc_new.clone(), doc_old.clone()])
            .unwrap();
        assert_eq!(changed, 2);
        assert_eq!(fts.doc_count(), 4);

        let q_inc = ParsedQuery::parse("fts:QuantumIndexToken");
        let res_inc = fts.search(&q_inc.fts, &empty_frecency, 10);
        assert_eq!(res_inc.items.len(), 1);
        assert_eq!(res_inc.items[0].name, "增量笔记.md");

        // Preview locates deep turn #5 inside a 75-message AI session when query is provided
        let preview = read_session_preview_with_query(&transcript_path, Some("fts:Redisson"));
        let msgs = preview.messages.expect("expected preview messages");
        assert!(
            msgs.iter().any(|m| m.content.contains("Redisson")),
            "preview must center around deep matching turn"
        );
    }

    #[test]
    fn fts_recovers_from_corrupted_index_directory_cleanly() {
        let tmp = tempdir().unwrap();
        let fts_dir = tmp.path().join("broken-fts");
        fs::create_dir_all(&fts_dir).unwrap();
        fs::write(fts_dir.join("meta.json"), "{corrupted tantivy metadata").unwrap();
        fs::write(fts_dir.join("manifest.json"), "{broken").unwrap();

        let fts = FtsEngine::open_or_create(&fts_dir).unwrap();
        assert_eq!(fts.doc_count(), 0);

        let notes = tmp.path().join("notes");
        fs::create_dir_all(&notes).unwrap();
        fs::write(notes.join("hello.md"), "恢复后的全新全文索引文档").unwrap();
        let report = fts
            .sync_sources_with_home(&[notes], None, 10, false)
            .unwrap();
        assert_eq!(report.total_docs, 1);

        let q = ParsedQuery::parse("fts:全文索引");
        let res = fts.search(&q.fts, &std::collections::HashMap::new(), 5);
        assert_eq!(res.items.len(), 1);
    }

    #[test]
    fn path_has_skipped_dir_filters_build_and_vcs_dirs() {
        assert!(path_has_skipped_dir(Path::new(
            r"D:\projects\demo\.git\objects\aa\1234"
        )));
        assert!(path_has_skipped_dir(Path::new(
            r"D:\projects\demo\node_modules\react\index.js"
        )));
        assert!(path_has_skipped_dir(Path::new(
            r"D:\projects\demo\TARGET\debug\app.exe"
        )));
        assert!(path_has_skipped_dir(Path::new(
            r"D:\projects\demo\.venv\Lib\site-packages\pkg.py"
        )));
        assert!(path_has_skipped_dir(Path::new(
            r"D:\projects\demo\__pycache__\mod.cpython-312.pyc"
        )));
        assert!(!path_has_skipped_dir(Path::new(
            r"D:\projects\demo\src\target_helper.rs"
        )));
        assert!(!path_has_skipped_dir(Path::new(
            r"D:\docs\architecture\notes.md"
        )));
    }

    #[test]
    fn scan_roots_compact_prunes_overlapping_roots_without_duplicates() {
        let tmp = tempdir().unwrap();
        let root = tmp.path().join("workspace");
        let sub = root.join("nested");
        fs::create_dir_all(&sub).unwrap();
        fs::write(root.join("top.rs"), "fn top() {}").unwrap();
        fs::write(sub.join("inner.rs"), "fn inner() {}").unwrap();

        let idx = scan_roots_compact(&[root.clone(), sub.clone()], 1_000);
        let mut engine = SearchEngine::new();
        engine.replace_compact_index(idx, Vec::new(), vec![root.to_string_lossy().to_string()], 1);

        let res = engine.search("inner.rs", 10);
        assert_eq!(res.items.len(), 1);
        assert_eq!(res.items[0].name, "inner.rs");

        let all_rs = engine.search("ext:rs", 10);
        assert_eq!(all_rs.items.len(), 2);
    }

    #[test]
    fn parallel_scan_pool_and_non_ascii_fast_path_match_accurately() {
        let mut files = FileIndex::with_capacity(40_100, 1_200_000);
        let dir_meta = NodeInsertMeta {
            kind: ItemKind::Directory,
            size_bytes: 0,
            modified_secs: 100,
            volume_id: 0,
            is_workspace: true,
        };
        let root_id = files.insert_child_bulk(NO_PARENT, "D:", dir_meta);
        let proj_id = files.insert_child_bulk(root_id, "workspace", dir_meta);
        let mut bucket_dirs = Vec::with_capacity(40);
        for b in 0..40u32 {
            bucket_dirs.push(files.insert_child_bulk(proj_id, &format!("pkg_{b:02}"), dir_meta));
        }

        // Insert 40,000 ASCII files to exercise the persistent parallel ScanPool (> 32,768 nodes)
        for i in 0..40_000u32 {
            let parent = bucket_dirs[(i % 40) as usize];
            files.insert_child_bulk(
                parent,
                &format!("module_{i:05}.rs"),
                NodeInsertMeta {
                    kind: ItemKind::File,
                    size_bytes: 1024,
                    modified_secs: 1_700_000_000 + (i % 10_000) as u64,
                    volume_id: 0,
                    is_workspace: true,
                },
            );
        }
        // Insert a couple of Chinese-named files to exercise the non-ASCII fast skip path
        files.insert_child_bulk(
            bucket_dirs[3],
            "核心检索架构设计.md",
            NodeInsertMeta {
                kind: ItemKind::File,
                size_bytes: 4096,
                modified_secs: 1_700_050_000,
                volume_id: 0,
                is_workspace: true,
            },
        );
        files.insert_child_bulk(
            bucket_dirs[7],
            "AlphaBetaController.ts",
            NodeInsertMeta {
                kind: ItemKind::File,
                size_bytes: 2048,
                modified_secs: 1_700_040_000,
                volume_id: 0,
                is_workspace: true,
            },
        );

        let mut engine = SearchEngine::new();
        engine.replace_compact_index(files, Vec::new(), vec![r"D:\workspace".to_string()], 5);

        // Repeated parallel queries via `search_parsed`
        let q_cn = ParsedQuery::parse("架构设计");
        let res_cn = engine.search_parsed(&q_cn, 10);
        assert_eq!(res_cn.items.len(), 1);
        assert_eq!(res_cn.items[0].name, "核心检索架构设计.md");

        let q_exact = ParsedQuery::parse("module_39999.rs");
        let res_exact = engine.search_parsed(&q_exact, 10);
        assert_eq!(res_exact.items.len(), 1);
        assert_eq!(res_exact.items[0].name, "module_39999.rs");

        let q_camel = ParsedQuery::parse("abc");
        let res_camel = engine.search_parsed(&q_camel, 10);
        assert!(res_camel
            .items
            .iter()
            .any(|i| i.name == "AlphaBetaController.ts"));

        // Verify frecency_arc shares data cleanly and survives subsequent mutation via Arc::make_mut
        let hit_path = res_cn.items[0].path.clone();
        engine.record_open(&hit_path);
        let snap1 = engine.frecency_arc();
        assert_eq!(snap1.len(), 1);
        engine.record_open(&hit_path);
        let snap2 = engine.frecency_arc();
        assert_eq!(snap2.values().next().copied(), Some(2));
        // Original snapshot remains immutable
        assert_eq!(snap1.values().next().copied(), Some(1));
    }
}

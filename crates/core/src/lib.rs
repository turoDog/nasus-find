pub mod ai_sessions;
pub mod engine;
pub mod fs_scanner;
pub mod matcher;
pub mod model;
pub mod preview;
pub mod storage;

pub use ai_sessions::{
    detect_session_tool, read_session_preview, scan_ai_sessions_in_home, scan_default_ai_sessions,
    SessionTool,
};
pub use engine::{SearchEngine, DEFAULT_RESULT_LIMIT, MAX_RESULT_LIMIT};
pub use fs_scanner::{default_scan_roots, entry_from_path, scan_roots};
pub use matcher::{
    build_ai_session_entry, build_entry, clean_pasted_query, extract_camel_initials,
    extract_pinyin, wildcard_match, ParsedQuery,
};
pub use model::{
    AiMessage, EngineStats, IndexedEntry, ItemKind, PreviewPayload, SearchResponse, SearchResult,
};
pub use preview::{read_preview, DEFAULT_PREVIEW_BYTES};
pub use storage::{
    dedup_root_strings, default_config_dir, load_config, load_frecency, normalize_root_key,
    save_config, save_frecency, AppConfig, FrecencyStore,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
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
            res.items[0].path,
            r"D:\projects\demo\UserService.java",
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
        fs::write(repo_dir.join("node_modules").join("dep").join("junk.js"), "x").unwrap();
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
        };
        save_config(&cfg_dir, &cfg).unwrap();
        let loaded_cfg = load_config(&cfg_dir);
        assert_eq!(loaded_cfg.scan_roots, vec![r"D:\workspace", r"D:\notes"]);
        assert!(!loaded_cfg.enable_ai_sessions);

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
}

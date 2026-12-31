use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    File,
    Directory,
    Project,
    AiSession,
}

#[derive(Debug, Clone)]
pub struct IndexedEntry {
    pub id: String,
    pub name: String,
    pub name_lower: String,
    pub pinyin_full: String,
    pub pinyin_initials: String,
    pub camel_initials: String,
    pub path: String,
    pub path_lower: String,
    pub parent_dir: String,
    pub ext: Option<String>,
    pub kind: ItemKind,
    pub size_bytes: u64,
    pub modified_secs: u64,
    pub noise_penalty: i32,
    pub subtitle: Option<String>,
    pub search_text_lower: String,
    pub workspace_dir: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SnippetPart {
    pub text: String,
    pub hit: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    pub id: String,
    pub name: String,
    pub path: String,
    pub parent_dir: String,
    pub ext: Option<String>,
    pub kind: ItemKind,
    pub size_bytes: u64,
    pub modified_secs: u64,
    pub score: i32,
    pub match_reason: String,
    pub subtitle: Option<String>,
    pub workspace_dir: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snippet: Option<Vec<SnippetPart>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResponse {
    pub items: Vec<SearchResult>,
    pub total_indexed: usize,
    pub elapsed_us: u64,
    pub active_filter: String,
    pub query_warning: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiMessage {
    pub role: String,
    pub content: String,
    pub timestamp: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirPreviewEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub ext: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewPayload {
    pub path: String,
    pub kind: ItemKind,
    pub content: Option<String>,
    pub language: Option<String>,
    pub truncated: bool,
    pub binary: bool,
    pub size_bytes: u64,
    pub modified_secs: u64,
    pub error: Option<String>,
    pub messages: Option<Vec<AiMessage>>,
    pub tool_source: Option<String>,
    pub workspace_dir: Option<String>,
    pub image_data_url: Option<String>,
    pub dir_entries: Option<Vec<DirPreviewEntry>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineStats {
    pub total_entries: usize,
    pub file_count: usize,
    pub directory_count: usize,
    pub project_count: usize,
    pub session_count: usize,
    pub roots: Vec<String>,
    pub indexing: bool,
    pub last_indexed_ms: u64,
    pub index_mode: String,
    pub ntfs_connected: bool,
    #[serde(default)]
    pub fts_enabled: bool,
    #[serde(default)]
    pub fts_doc_count: usize,
    #[serde(default)]
    pub fts_indexing: bool,
    #[serde(default)]
    pub fts_last_indexed_ms: u64,
}

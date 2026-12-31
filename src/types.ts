export type ItemKind = "file" | "directory" | "project" | "ai_session";
export type IndexMode = "workspace" | "full_disk";
export type PreferredIde = "auto" | "cursor" | "vscode" | "idea";

export interface SnippetPart {
  text: string;
  hit: boolean;
}

export interface SearchResult {
  id: string;
  name: string;
  path: string;
  parentDir: string;
  ext: string | null;
  kind: ItemKind;
  sizeBytes: number;
  modifiedSecs: number;
  score: number;
  matchReason: string;
  subtitle: string | null;
  workspaceDir: string | null;
  snippet?: SnippetPart[] | null;
}

export interface SearchResponse {
  items: SearchResult[];
  totalIndexed: number;
  elapsedUs: number;
  activeFilter: string;
  queryWarning?: string | null;
}

export interface AiMessage {
  role: "user" | "assistant" | string;
  content: string;
  timestamp: string | null;
}

export interface DirPreviewEntry {
  name: string;
  path: string;
  isDir: boolean;
  sizeBytes: number;
  ext: string | null;
}

export interface PreviewPayload {
  path: string;
  kind: ItemKind;
  content: string | null;
  language: string | null;
  truncated: boolean;
  binary: boolean;
  sizeBytes: number;
  modifiedSecs: number;
  error: string | null;
  messages: AiMessage[] | null;
  toolSource: string | null;
  workspaceDir: string | null;
  imageDataUrl?: string | null;
  dirEntries?: DirPreviewEntry[] | null;
}

export interface EngineStats {
  totalEntries: number;
  fileCount: number;
  directoryCount: number;
  projectCount: number;
  sessionCount: number;
  roots: string[];
  indexing: boolean;
  lastIndexedMs: number;
  indexMode: IndexMode;
  ntfsConnected: boolean;
  ftsEnabled: boolean;
  ftsDocCount: number;
  ftsIndexing: boolean;
  ftsLastIndexedMs: number;
}

export interface NtfsServiceSnapshot {
  connected: boolean;
  serviceVersion: string | null;
  volumes: string[];
  binaryFound: boolean;
  message: string;
}

export interface AppConfig {
  scanRoots: string[];
  enableAiSessions: boolean;
  indexMode: IndexMode;
  fullDiskVolumes: string[];
  shortcut: string;
  preferredIde: PreferredIde;
  hideOnBlur: boolean;
  launchAtStartup: boolean;
  enableFts: boolean;
  knowledgeRoots: string[];
}

export interface SettingsSnapshot {
  config: AppConfig;
  configDir: string;
  frecencyCount: number;
  ntfsService: NtfsServiceSnapshot;
  ftsDocCount: number;
  ftsIndexDir: string;
  ftsIndexBytes: number;
  ftsIndexing: boolean;
}

export type DeveloperAction = "open" | "reveal" | "terminal" | "ide" | "record_copy";

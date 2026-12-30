export type ItemKind = "file" | "directory" | "project" | "ai_session";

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
}

export interface AppConfig {
  scanRoots: string[];
  enableAiSessions: boolean;
}

export interface SettingsSnapshot {
  config: AppConfig;
  configDir: string;
  frecencyCount: number;
}

export type DeveloperAction = "open" | "reveal" | "terminal" | "ide" | "record_copy";

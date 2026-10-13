export type StrategyStatus =
  | "UNORGANIZED"
  | "CANDIDATE"
  | "REVIEWING"
  | "VALIDATED"
  | "REJECTED"
  | "ARCHIVED";

export type Direction = "LONG" | "SHORT" | "BOTH" | "UNKNOWN";

export interface Strategy {
  id: number;
  file_path: string;
  file_name: string;
  display_name: string;
  symbol: string | null;
  timeframe: string | null;
  direction: Direction | null;
  instrument: string | null;
  broker: string | null;
  instrument_name: string | null;
  instrument_base: string | null;
  engine: string | null;
  entry_indicators: string | null;
  exit_indicators: string | null;
  money_management: string | null;
  lot_size: number | null;
  global_sl: number | null;
  global_pt: number | null;
  logic_blocks: string[];
  status: StrategyStatus;
  file_hash: string | null;
  file_size: number | null;
  created_at: number;
  updated_at: number;
  last_seen_at: number;
  notes: string;
}

export interface SourceFolder {
  id: number;
  path: string;
  name: string;
  recursive: boolean;
  enabled: boolean;
  last_scan_at: number | null;
}

export interface SharedRepositoryStatus {
  hub_url: string;
  token_configured: boolean;
}

export interface SharedArtifact {
  id: string;
  filename: string;
  category: "cfx_project" | "sqx_strategy";
  file_type: string;
  file_size_bytes: number;
  sha256: string;
  created_at: string;
  symbol: string;
  timeframe: string;
  direction: string;
  objective: string;
  profit_factor: number;
  win_rate: number;
  trades: number;
  sharpe: number;
  drawdown_pct: number;
  tags: string;
}

export interface ScanSummary {
  added: number;
  updated: number;
  scanned: number;
}

/** Progreso de un escaneo de carpeta fuente (evento `scan-progress`). */
export interface ScanProgress {
  folder_id: number;
  folder_name: string;
  processed: number;
  total: number;
}

export interface VirtualFolder {
  id: number;
  name: string;
  parent_id: number | null;
  sort_order: number;
  created_at: number;
}

export interface Collection {
  id: number;
  name: string;
  icon: string | null;
  sort_order: number;
  created_at: number;
}

export interface Tag {
  id: number;
  name: string;
}

export interface StatusCount {
  status: StrategyStatus;
  count: number;
}

export interface FolderCount {
  folder_id: number | null;
  count: number;
}

export interface CollectionCount {
  collection_id: number;
  count: number;
}

export interface LibraryStats {
  total: number;
  by_status: StatusCount[];
}

export interface LibraryFacets {
  instruments: string[];
  brokers: string[];
}

export interface DuplicateGroup {
  hash: string;
  count: number;
  strategies: StrategyListItem[];
}

export type SortKey =
  | "name"
  | "symbol"
  | "timeframe"
  | "status"
  | "created_at"
  | "last_seen_at"
  | "file_size";

export type SortDir = "asc" | "desc";

export interface StrategyListItem {
  strategy: Strategy;
  folder_id: number | null;
  tags: string[];
}

export interface StrategyHistoryEntry {
  id: number;
  strategy_id: number;
  action: string;
  detail: string | null;
  created_at: number;
}

// ---------------------------------------------------------------------------
// Proyectos personalizados (.cfx)
// ---------------------------------------------------------------------------

export type ProjectTaskType =
  | "BUILD"
  | "RETEST"
  | "OPTIMIZE"
  | "CLEAR_DATABANKS"
  | "SAVE_TO_FILES"
  | "GO_TO_TASK"
  | "OTHER";

export type ProjectVersionSource = "IMPORT" | "SCAN" | "SAFETY";

export interface CustomProjectFolder {
  id: number;
  path: string;
  name: string;
  recursive: boolean;
  enabled: boolean;
  last_scan_at: number | null;
}

export interface CustomProject {
  id: number;
  folder_id: number;
  file_path: string;
  file_name: string;
  display_name: string;
  sqx_version: string | null;
  task_count: number;
  active_task_count: number;
  file_hash: string | null;
  file_size: number | null;
  created_at: number;
  updated_at: number;
  last_seen_at: number;
  notes: string;
  is_favorite: boolean;
}

export interface ProjectTaskInfo {
  id: number;
  project_id: number;
  position: number;
  task_type: ProjectTaskType;
  name: string;
  title: string | null;
  active: boolean;
  sample_name: string | null;
  task_xml_file: string;
}

export interface ProjectDatabank {
  id: number;
  project_id: number;
  position: number;
  name: string;
  view: string | null;
  sync_type: string | null;
}

export interface ProjectVersion {
  id: number;
  project_id: number;
  version_no: number;
  file_hash: string;
  size_bytes: number;
  source: ProjectVersionSource;
  created_at: number;
}

export interface ProjectHistoryEntry {
  id: number;
  project_id: number;
  action: string;
  detail: string | null;
  created_at: number;
}

export interface TaskDetail {
  task_xml_file: string;
  task_type: string;
  key_values: [string, string][];
  notes_html: string | null;
}

export interface CustomProjectDetail {
  project: CustomProject;
  folder_name: string;
  tags: string[];
  tasks: ProjectTaskInfo[];
  databanks: ProjectDatabank[];
  versions: ProjectVersion[];
  task_details: TaskDetail[];
  task_detail_error: string | null;
}

export interface ProjectListItem {
  project: CustomProject;
  folder_name: string;
  tags: string[];
}

export interface CustomProjectCounts {
  total: number;
  favorites: number;
}

export const PROJECT_TASK_TYPE_LABEL: Record<ProjectTaskType, string> = {
  BUILD: "Build",
  RETEST: "Retest",
  OPTIMIZE: "Optimize",
  CLEAR_DATABANKS: "Limpiar databanks",
  SAVE_TO_FILES: "Guardar a archivos",
  GO_TO_TASK: "Ir a tarea",
  OTHER: "Otra",
};

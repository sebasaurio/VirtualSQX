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
  /** Fitness que SQX reportó al generar la estrategia (0..1, del settings.xml). */
  fitness_is: number | null;
  fitness_fs: number | null;
  fitness_oos: number | null;
  /** Métricas que SQX guardó en el .sqx (RecoveryFactor canónico, resto SQX_*). */
  sqx_metrics: BacktestMetric[];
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

// ---------------------------------------------------------------------------
// Backtests (reportes de MetaTrader)
// ---------------------------------------------------------------------------

export type BacktestSource = "MT4" | "MT5" | "UNKNOWN";
export type Verdict = "PENDING" | "APPROVED" | "REJECTED";

export interface BacktestMetric {
  key: string;
  value: number;
  raw: string;
}

export interface BacktestResult {
  id: number;
  strategy_id: number | null;
  custom_project_id: number | null;
  source: BacktestSource;
  symbol: string | null;
  timeframe: string | null;
  model: string | null;
  test_from: string | null;
  test_to: string | null;
  deposit: number | null;
  metrics: BacktestMetric[];
  raw_labels: [string, string][];
  file_path: string;
  file_name: string;
  file_hash: string | null;
  verdict: Verdict;
  notes: string;
  imported_at: number;
}

export interface BacktestListItem {
  result: BacktestResult;
  strategy_name: string | null;
  project_name: string | null;
  tags: string[];
}

export interface BacktestMark {
  id: number;
  result_id: number;
  metric_key: string;
  is_good: boolean;
  note: string | null;
  created_at: number;
}

export interface BacktestTarget {
  metric_key: string;
  operator: string;
  value: number;
}

export interface CriterionEvaluation {
  criterion: string;
  metric_key: string | null;
  value: string | null;
  passes: boolean | null;
}

export interface BacktestDetail {
  result: BacktestResult;
  strategy_name: string | null;
  project_name: string | null;
  tags: string[];
  marks: BacktestMark[];
  criteria: CriterionEvaluation[];
}

export interface ComparisonColumn {
  result_id: number;
  label: string;
  imported_at: number;
  symbol: string | null;
  timeframe: string | null;
  strategy_name: string | null;
  project_name: string | null;
  verdict: Verdict;
  /** Fitness SQX (IS/FS/OOS) de la estrategia vinculada. */
  fitness_is: number | null;
  fitness_fs: number | null;
  fitness_oos: number | null;
}

export interface ComparisonCell {
  value: number | null;
  raw: string | null;
  is_good: boolean | null;
  meets_target: boolean | null;
  /** Cumple el criterio de aceptación del .cfx vinculado (si hay). */
  meets_criterion: boolean | null;
}

export interface ComparisonRow {
  metric_key: string;
  label: string;
  cells: ComparisonCell[];
  best_index: number | null;
  /** Criterio de aceptación SQX para esta métrica (si hay). */
  sqx_criterion: string | null;
}

export interface BacktestComparison {
  columns: ComparisonColumn[];
  rows: ComparisonRow[];
  targets: BacktestTarget[];
  /** Estrategias vinculadas a los reportes, con lo que SQX reportó de cada una. */
  sqx_strategies: SqxStrategyReference[];
}

export interface SqxMetricView {
  key: string;
  label: string;
  value: number;
  raw: string;
}

export interface SqxStrategyReference {
  strategy_id: number;
  strategy_name: string;
  fitness_is: number | null;
  fitness_fs: number | null;
  fitness_oos: number | null;
  metrics: SqxMetricView[];
}

export interface BacktestImportSummary {
  added: number;
  skipped: number;
  failed: [string, string][];
}

export const BACKTEST_METRIC_KEYS = [
  "NET_PROFIT",
  "GROSS_PROFIT",
  "GROSS_LOSS",
  "PROFIT_FACTOR",
  "EXPECTED_PAYOFF",
  "RECOVERY_FACTOR",
  "SHARPE_RATIO",
  "ABSOLUTE_DRAWDOWN",
  "MAXIMAL_DRAWDOWN",
  "RELATIVE_DRAWDOWN",
  "TOTAL_TRADES",
  "PROFIT_TRADES",
  "LOSS_TRADES",
  "SHORT_TRADES",
  "LONG_TRADES",
  "LARGEST_PROFIT_TRADE",
  "LARGEST_LOSS_TRADE",
  "AVERAGE_PROFIT_TRADE",
  "AVERAGE_LOSS_TRADE",
  "MAX_CONSECUTIVE_WINS",
  "MAX_CONSECUTIVE_LOSSES",
] as const;

export const BACKTEST_METRIC_LABELS: Record<string, string> = {
  NET_PROFIT: "Beneficio neto total",
  GROSS_PROFIT: "Beneficio bruto",
  GROSS_LOSS: "Pérdida bruta",
  PROFIT_FACTOR: "Factor de beneficio",
  EXPECTED_PAYOFF: "Recompensa esperada",
  RECOVERY_FACTOR: "Factor de recuperación",
  SHARPE_RATIO: "Ratio de Sharpe",
  ABSOLUTE_DRAWDOWN: "Drawdown absoluto",
  MAXIMAL_DRAWDOWN: "Drawdown máximo",
  RELATIVE_DRAWDOWN: "Drawdown relativo",
  TOTAL_TRADES: "Total de operaciones",
  PROFIT_TRADES: "Operaciones ganadoras",
  LOSS_TRADES: "Operaciones perdedoras",
  SHORT_TRADES: "Operaciones cortas",
  LONG_TRADES: "Operaciones largas",
  LARGEST_PROFIT_TRADE: "Mayor operación ganadora",
  LARGEST_LOSS_TRADE: "Mayor operación perdedora",
  AVERAGE_PROFIT_TRADE: "Ganancia media por operación",
  AVERAGE_LOSS_TRADE: "Pérdida media por operación",
  MAX_CONSECUTIVE_WINS: "Racha máxima de ganancias",
  MAX_CONSECUTIVE_LOSSES: "Racha máxima de pérdidas",
};

/** Métricas cuyo mejor valor es el menor (drawdowns, pérdidas). */
export const BACKTEST_LOWER_BETTER = new Set([
  "GROSS_LOSS",
  "ABSOLUTE_DRAWDOWN",
  "MAXIMAL_DRAWDOWN",
  "RELATIVE_DRAWDOWN",
  "LARGEST_LOSS_TRADE",
  "AVERAGE_LOSS_TRADE",
  "MAX_CONSECUTIVE_LOSSES",
]);

export function backtestMetricLabel(key: string): string {
  return BACKTEST_METRIC_LABELS[key] ?? key;
}

export const VERDICT_LABEL: Record<Verdict, string> = {
  PENDING: "Sin evaluar",
  APPROVED: "Aprobado",
  REJECTED: "Rechazado",
};

export const SOURCE_LABEL: Record<BacktestSource, string> = {
  MT4: "MetaTrader 4",
  MT5: "MetaTrader 5",
  UNKNOWN: "Desconocido",
};

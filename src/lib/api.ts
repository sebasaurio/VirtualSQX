import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { writeTextFile } from "@tauri-apps/plugin-fs";
import type {
  BacktestComparison,
  BacktestDetail,
  BacktestImportSummary,
  BacktestListItem,
  BacktestTarget,
  Collection,
  CollectionCount,
  CustomProject,
  CustomProjectCounts,
  CustomProjectDetail,
  CustomProjectFolder,
  DuplicateGroup,
  FolderCount,
  LibraryFacets,
  LibraryStats,
  ProjectHistoryEntry,
  ProjectListItem,
  ProjectVersion,
  ScanSummary,
  SourceFolder,
  StrategyHistoryEntry,
  StrategyListItem,
  StrategyStatus,
  SharedArtifact,
  SharedRepositoryStatus,
  Tag,
  VirtualFolder,
  Verdict,
} from "../types";

/** Invoca un comando de Tauri y desnormaliza el error a un mensaje legible. */
async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (err) {
    const message =
      typeof err === "string" ? err : err instanceof Error ? err.message : String(err);
    throw new Error(message);
  }
}

export const api = {
  sharedRepositoryStatus: () => call<SharedRepositoryStatus>("shared_repository_status"),

  saveSharedRepositoryConfig: (hubUrl: string, apiToken?: string, clearToken = false) =>
    call<SharedRepositoryStatus>("save_shared_repository_config", {
      hubUrl,
      apiToken: apiToken ?? null,
      clearToken,
    }),

  listSharedArtifacts: (query?: string) =>
    call<SharedArtifact[]>("list_shared_artifacts", { query: query || null }),

  importSharedArtifact: (artifact: SharedArtifact) =>
    call<string>("import_shared_artifact", { artifact }),

  listSourceFolders: () => call<SourceFolder[]>("list_source_folders"),

  addSourceFolder: (path: string, recursive = false) =>
    call<SourceFolder>("add_source_folder", { path, recursive }),

  scanSourceFolder: (folderId: number) =>
    call<ScanSummary>("scan_source_folder", { folderId }),

  scanAllSourceFolders: () => call<ScanSummary>("scan_all_source_folders"),

  removeSourceFolder: (folderId: number) =>
    call<void>("remove_source_folder", { folderId }),

  removeUnorganized: () => call<number>("remove_unorganized_strategies"),

  libraryStats: () => call<LibraryStats>("library_stats"),

  listDuplicates: () => call<DuplicateGroup[]>("list_duplicates"),

  listRecent: (limit: number) => call<StrategyListItem[]>("list_recent_strategies", { limit }),

  libraryCounts: () =>
    call<[FolderCount[], CollectionCount[]]>("library_counts"),

  libraryFacets: () => call<LibraryFacets>("library_facets"),

  listOrphans: () => call<StrategyListItem[]>("list_orphan_strategies"),

  removeStrategy: (strategyId: number) => call<void>("remove_strategy", { strategyId }),

  exportBackup: (destPath: string) =>
    call<void>("export_backup", { destPath }),

  exportConfig: (destPath: string) => call<void>("export_config", { destPath }),

  importConfig: (srcPath: string) => call<void>("import_config", { srcPath }),

  appDataPath: () => call<string>("app_data_path"),

  openDataDir: () => call<void>("open_data_dir"),

  startWatching: () => call<void>("start_watching"),

  stopWatching: () => call<void>("stop_watching"),

  isWatching: () => call<boolean>("is_watching"),

  listStrategies: (opts: {
    folderId?: number | null;
    status?: StrategyStatus | null;
    search?: string;
    instrument?: string | null;
    broker?: string | null;
  } = {}) =>
    call<StrategyListItem[]>("list_strategies", {
      folderId: opts.folderId ?? null,
      status: opts.status ?? null,
      search: opts.search?.length ? opts.search : null,
      instrument: opts.instrument?.length ? opts.instrument : null,
      broker: opts.broker?.length ? opts.broker : null,
    }),

  moveStrategyToFolder: (strategyId: number, folderId: number | null) =>
    call<void>("move_strategy_to_folder", { strategyId, folderId }),

  setStrategyStatus: (strategyId: number, status: StrategyStatus) =>
    call<void>("set_strategy_status", { strategyId, status }),

  setStrategyNotes: (strategyId: number, notes: string) =>
    call<void>("set_strategy_notes", { strategyId, notes }),

  setStatusBatch: (strategyIds: number[], status: StrategyStatus) =>
    call<void>("set_status_batch", { strategyIds, status }),

  moveStrategiesToFolder: (strategyIds: number[], folderId: number | null) =>
    call<void>("move_strategies_to_folder", { strategyIds, folderId }),

  listVirtualFolders: () => call<VirtualFolder[]>("list_virtual_folders"),

  createVirtualFolder: (name: string, parentId: number | null = null) =>
    call<VirtualFolder>("create_virtual_folder", { name, parentId }),

  renameVirtualFolder: (folderId: number, newName: string) =>
    call<VirtualFolder>("rename_virtual_folder", { folderId, newName }),

  moveVirtualFolder: (folderId: number, direction: -1 | 1) =>
    call<void>("move_virtual_folder", { folderId, direction }),

  deleteVirtualFolder: (folderId: number) =>
    call<void>("delete_virtual_folder", { folderId }),

  listCollections: () => call<Collection[]>("list_collections"),

  listStrategyHistory: (strategyId: number) =>
    call<StrategyHistoryEntry[]>("list_strategy_history", { strategyId }),

  createCollection: (name: string, icon: string | null = null) =>
    call<Collection>("create_collection", { name, icon }),

  renameCollection: (collectionId: number, name: string) =>
    call<Collection>("rename_collection", { collectionId, name }),

  moveCollection: (collectionId: number, direction: -1 | 1) =>
    call<void>("move_collection", { collectionId, direction }),

  deleteCollection: (collectionId: number) =>
    call<void>("delete_collection", { collectionId }),

  addStrategyToCollection: (collectionId: number, strategyId: number) =>
    call<void>("add_strategy_to_collection", { collectionId, strategyId }),

  removeStrategyFromCollection: (collectionId: number, strategyId: number) =>
    call<void>("remove_strategy_from_collection", { collectionId, strategyId }),

  listCollectionStrategies: (
    collectionId: number,
    opts: { status?: StrategyStatus | null; search?: string } = {},
  ) =>
    call<StrategyListItem[]>("list_collection_strategies", {
      collectionId,
      status: opts.status ?? null,
      search: opts.search?.length ? opts.search : null,
    }),

  listTags: () => call<Tag[]>("list_tags"),

  addTagToStrategy: (strategyId: number, name: string) =>
    call<Tag>("add_tag_to_strategy", { strategyId, name }),

  removeTagFromStrategy: (strategyId: number, name: string) =>
    call<void>("remove_tag_from_strategy", { strategyId, name }),

  deleteTag: (tagId: number) => call<void>("delete_tag", { tagId }),

  listTagStrategies: (tagId: number, opts: { status?: StrategyStatus | null; search?: string } = {}) =>
    call<StrategyListItem[]>("list_tag_strategies", {
      tagId,
      status: opts.status ?? null,
      search: opts.search?.length ? opts.search : null,
    }),

  openStrategyFile: (filePath: string) =>
    call<void>("open_strategy_file", { filePath }),

  revealStrategyInExplorer: (filePath: string) =>
    call<void>("reveal_strategy_in_explorer", { filePath }),

  /** Abre el diálogo nativo para elegir una carpeta física. */
  async pickFolder(): Promise<string | null> {
    const picked = await open({
      directory: true,
      multiple: false,
      title: "Seleccionar carpeta de estrategias SQX",
    });
    return picked === null ? null : String(picked);
  },

  /** Pide una ruta de destino para el backup. */
  async saveBackupDialog(): Promise<string | null> {
    const picked = await save({
      defaultPath: "sqx-organizer-backup.sqlite",
      filters: [{ name: "Base de datos SQLite", extensions: ["sqlite", "db"] }],
      title: "Guardar copia de seguridad",
    });
    return picked === null ? null : String(picked);
  },

  /** Pide una ruta de destino para un archivo CSV y lo escribe. */
  async saveCsv(filename: string, contents: string): Promise<string | null> {
    const picked = await save({
      defaultPath: filename,
      filters: [{ name: "Hoja de cálculo (CSV)", extensions: ["csv"] }],
      title: "Exportar estrategias",
    });
    if (picked === null) return null;
    await writeTextFile(String(picked), contents);
    return String(picked);
  },

  /** Pide una ruta de destino para exportar el esquema de organización. */
  async saveConfigDialog(): Promise<string | null> {
    const picked = await save({
      defaultPath: "sqx-organizer-config.json",
      filters: [{ name: "Configuración JSON", extensions: ["json"] }],
      title: "Exportar esquema de organización",
    });
    return picked === null ? null : String(picked);
  },

  /** Pide un archivo de configuración para importar. */
  async pickConfigDialog(): Promise<string | null> {
    const picked = await open({
      filters: [{ name: "Configuración JSON", extensions: ["json"] }],
      title: "Importar esquema de organización",
    });
    return picked === null ? null : String(picked);
  },

  listCustomProjectFolders: () => call<CustomProjectFolder[]>("list_custom_project_folders"),

  addCustomProjectFolder: (path: string, recursive = true) =>
    call<CustomProjectFolder>("add_custom_project_folder", { path, recursive }),

  scanCustomProjectFolder: (folderId: number) =>
    call<ScanSummary>("scan_custom_project_folder", { folderId }),

  scanAllCustomProjectFolders: () => call<ScanSummary>("scan_all_custom_project_folders"),

  removeCustomProjectFolder: (folderId: number) =>
    call<void>("remove_custom_project_folder", { folderId }),

  listCustomProjects: () => call<ProjectListItem[]>("list_custom_projects"),

  customProjectCounts: () => call<CustomProjectCounts>("custom_project_counts"),

  getCustomProjectDetail: (projectId: number) =>
    call<CustomProjectDetail | null>("get_custom_project_detail", { projectId }),

  setCustomProjectNotes: (projectId: number, notes: string) =>
    call<void>("set_custom_project_notes", { projectId, notes }),

  setCustomProjectFavorite: (projectId: number, favorite: boolean) =>
    call<void>("set_custom_project_favorite", { projectId, favorite }),

  addCustomProjectTag: (projectId: number, name: string) =>
    call<Tag>("add_custom_project_tag", { projectId, name }),

  removeCustomProjectTag: (projectId: number, name: string) =>
    call<void>("remove_custom_project_tag", { projectId, name }),

  removeCustomProject: (projectId: number) =>
    call<void>("remove_custom_project", { projectId }),

  listCustomProjectVersions: (projectId: number) =>
    call<ProjectVersion[]>("list_custom_project_versions", { projectId }),

  restoreCustomProjectVersion: (projectId: number, versionId: number) =>
    call<void>("restore_custom_project_version", { projectId, versionId }),

  duplicateCustomProject: (projectId: number) =>
    call<CustomProject>("duplicate_custom_project", { projectId }),

  listCustomProjectHistory: (projectId: number) =>
    call<ProjectHistoryEntry[]>("list_custom_project_history", { projectId }),

  openCustomProjectFile: (filePath: string) =>
    call<void>("open_custom_project_file", { filePath }),

  revealCustomProjectFile: (filePath: string) =>
    call<void>("reveal_custom_project_file", { filePath }),

  startWatchingProjects: () => call<void>("start_watching_projects"),

  isWatchingProjects: () => call<boolean>("is_watching_projects"),

  importBacktestReports: (
    filePaths: string[],
    strategyId: number | null,
    customProjectId: number | null,
  ) =>
    call<BacktestImportSummary>("import_backtest_reports", {
      filePaths,
      strategyId,
      customProjectId,
    }),

  listBacktestResults: () => call<BacktestListItem[]>("list_backtest_results"),

  getBacktestDetail: (resultId: number) =>
    call<BacktestDetail | null>("get_backtest_detail", { resultId }),

  removeBacktestResult: (resultId: number) =>
    call<void>("remove_backtest_result", { resultId }),

  setBacktestVerdict: (resultId: number, verdict: Verdict) =>
    call<void>("set_backtest_verdict", { resultId, verdict }),

  setBacktestNotes: (resultId: number, notes: string) =>
    call<void>("set_backtest_notes", { resultId, notes }),

  linkBacktestStrategy: (resultId: number, strategyId: number | null) =>
    call<void>("link_backtest_strategy", { resultId, strategyId }),

  linkBacktestProject: (resultId: number, customProjectId: number | null) =>
    call<void>("link_backtest_project", { resultId, customProjectId }),

  markBacktestMetric: (
    resultId: number,
    metricKey: string,
    isGood: boolean | null,
    note: string | null,
  ) => call<void>("mark_backtest_metric", { resultId, metricKey, isGood, note }),

  addBacktestTag: (resultId: number, name: string) =>
    call<Tag>("add_backtest_tag", { resultId, name }),

  removeBacktestTag: (resultId: number, name: string) =>
    call<void>("remove_backtest_tag", { resultId, name }),

  getBacktestComparison: (resultIds: number[]) =>
    call<BacktestComparison>("get_backtest_comparison", { resultIds }),

  listBacktestTargets: () => call<BacktestTarget[]>("list_backtest_targets"),

  setBacktestTarget: (metricKey: string, operator: string, value: number) =>
    call<void>("set_backtest_target", { metricKey, operator, value }),

  removeBacktestTarget: (metricKey: string) =>
    call<void>("remove_backtest_target", { metricKey }),

  /** Pide uno o más reportes HTML de MetaTrader para importar. */
  async pickReportFiles(): Promise<string[] | null> {
    const picked = await open({
      multiple: true,
      filters: [
        { name: "Reporte HTML de MetaTrader", extensions: ["html", "htm"] },
        { name: "Todos los archivos", extensions: ["*"] },
      ],
      title: "Seleccionar reportes de backtest",
    });
    if (picked === null) return null;
    return Array.isArray(picked) ? picked.map(String) : [String(picked)];
  },
};
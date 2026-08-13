import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  Collection,
  ScanSummary,
  SourceFolder,
  StrategyListItem,
  StrategyStatus,
  VirtualFolder,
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
  listSourceFolders: () => call<SourceFolder[]>("list_source_folders"),

  addSourceFolder: (path: string, recursive = false) =>
    call<SourceFolder>("add_source_folder", { path, recursive }),

  scanSourceFolder: (folderId: number) =>
    call<ScanSummary>("scan_source_folder", { folderId }),

  listStrategies: (opts: {
    folderId?: number | null;
    status?: StrategyStatus;
    search?: string;
  } = {}) =>
    call<StrategyListItem[]>("list_strategies", {
      folderId: opts.folderId ?? null,
      status: opts.status ?? null,
      search: opts.search?.length ? opts.search : null,
    }),

  moveStrategyToFolder: (strategyId: number, folderId: number | null) =>
    call<void>("move_strategy_to_folder", { strategyId, folderId }),

  setStrategyStatus: (strategyId: number, status: StrategyStatus) =>
    call<void>("set_strategy_status", { strategyId, status }),

  listVirtualFolders: () => call<VirtualFolder[]>("list_virtual_folders"),

  createVirtualFolder: (name: string, parentId: number | null = null) =>
    call<VirtualFolder>("create_virtual_folder", { name, parentId }),

  renameVirtualFolder: (folderId: number, newName: string) =>
    call<VirtualFolder>("rename_virtual_folder", { folderId, newName }),

  deleteVirtualFolder: (folderId: number) =>
    call<void>("delete_virtual_folder", { folderId }),

  listCollections: () => call<Collection[]>("list_collections"),

  createCollection: (name: string, icon: string | null = null) =>
    call<Collection>("create_collection", { name, icon }),

  renameCollection: (collectionId: number, name: string) =>
    call<Collection>("rename_collection", { collectionId, name }),

  deleteCollection: (collectionId: number) =>
    call<void>("delete_collection", { collectionId }),

  addStrategyToCollection: (collectionId: number, strategyId: number) =>
    call<void>("add_strategy_to_collection", { collectionId, strategyId }),

  removeStrategyFromCollection: (collectionId: number, strategyId: number) =>
    call<void>("remove_strategy_from_collection", { collectionId, strategyId }),

  listCollectionStrategies: (
    collectionId: number,
    opts: { status?: StrategyStatus; search?: string } = {},
  ) =>
    call<StrategyListItem[]>("list_collection_strategies", {
      collectionId,
      status: opts.status ?? null,
      search: opts.search?.length ? opts.search : null,
    }),

  /** Abre el diálogo nativo para elegir una carpeta física. */
  async pickFolder(): Promise<string | null> {
    const picked = await open({
      directory: true,
      multiple: false,
      title: "Seleccionar carpeta de estrategias SQX",
    });
    return picked === null ? null : String(picked);
  },
};
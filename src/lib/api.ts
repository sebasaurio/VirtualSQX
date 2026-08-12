import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type { ScanSummary, SourceFolder, Strategy, StrategyStatus } from "../types";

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

  listStrategies: (opts: { status?: StrategyStatus; search?: string } = {}) =>
    call<Strategy[]>("list_strategies", {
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
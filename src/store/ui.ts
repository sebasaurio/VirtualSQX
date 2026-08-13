import { create } from "zustand";
import type { StrategyStatus } from "../types";

interface UiState {
  search: string;
  /** Carpeta virtual seleccionada; `null` = Unorganized. */
  folderId: number | null;
  /** Colección seleccionada; `null` = ninguna. Tiene prioridad sobre folderId. */
  collectionId: number | null;
  /** Tag seleccionado; `null` = ninguno. Tiene prioridad sobre los anteriores. */
  tagId: number | null;
  /** Filtro de estado; `null` = todos. */
  status: StrategyStatus | null;
  /** Vista de duplicados activa. Excluye carpeta/colección/tag. */
  duplicates: boolean;
  /** Vista de recientes activa. Excluye carpeta/colección/tag/duplicados. */
  recent: boolean;
  /** Vista de huérfanos (archivos que ya no existen) activa. */
  orphans: boolean;
  setSearch: (value: string) => void;
  setFolderId: (value: number | null) => void;
  setCollectionId: (value: number | null) => void;
  setTagId: (value: number | null) => void;
  setStatus: (value: StrategyStatus | null) => void;
  setDuplicates: (value: boolean) => void;
  setRecent: (value: boolean) => void;
  setOrphans: (value: boolean) => void;
}

export const useUiStore = create<UiState>((set) => ({
  search: "",
  folderId: null,
  collectionId: null,
  tagId: null,
  status: null,
  duplicates: false,
  recent: false,
  orphans: false,
  setSearch: (search) => set({ search }),
  setFolderId: (folderId) =>
    set({ folderId, collectionId: null, tagId: null, duplicates: false, recent: false, orphans: false }),
  setCollectionId: (collectionId) =>
    set({ collectionId, folderId: null, tagId: null, duplicates: false, recent: false, orphans: false }),
  setTagId: (tagId) =>
    set({ tagId, folderId: null, collectionId: null, duplicates: false, recent: false, orphans: false }),
  setStatus: (status) => set({ status }),
  setDuplicates: (duplicates) =>
    set({ duplicates, folderId: null, collectionId: null, tagId: null, recent: false, orphans: false }),
  setRecent: (recent) =>
    set({ recent, folderId: null, collectionId: null, tagId: null, duplicates: false, orphans: false }),
  setOrphans: (orphans) =>
    set({ orphans, folderId: null, collectionId: null, tagId: null, duplicates: false, recent: false }),
}));
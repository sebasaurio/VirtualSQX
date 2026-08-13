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
  setSearch: (value: string) => void;
  setFolderId: (value: number | null) => void;
  setCollectionId: (value: number | null) => void;
  setTagId: (value: number | null) => void;
  setStatus: (value: StrategyStatus | null) => void;
}

export const useUiStore = create<UiState>((set) => ({
  search: "",
  folderId: null,
  collectionId: null,
  tagId: null,
  status: null,
  setSearch: (search) => set({ search }),
  setFolderId: (folderId) => set({ folderId, collectionId: null, tagId: null }),
  setCollectionId: (collectionId) => set({ collectionId, folderId: null, tagId: null }),
  setTagId: (tagId) => set({ tagId, folderId: null, collectionId: null }),
  setStatus: (status) => set({ status }),
}));
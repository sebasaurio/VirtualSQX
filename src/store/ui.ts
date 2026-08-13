import { create } from "zustand";

interface UiState {
  search: string;
  /** Carpeta virtual seleccionada; `null` = Unorganized. */
  folderId: number | null;
  /** Colección seleccionada; `null` = ninguna. Tiene prioridad sobre folderId. */
  collectionId: number | null;
  setSearch: (value: string) => void;
  setFolderId: (value: number | null) => void;
  setCollectionId: (value: number | null) => void;
}

export const useUiStore = create<UiState>((set) => ({
  search: "",
  folderId: null,
  collectionId: null,
  setSearch: (search) => set({ search }),
  setFolderId: (folderId) => set({ folderId, collectionId: null }),
  setCollectionId: (collectionId) => set({ collectionId, folderId: null }),
}));
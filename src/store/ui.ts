import { create } from "zustand";

interface UiState {
  search: string;
  /** Carpeta virtual seleccionada; `null` = Unorganized. */
  folderId: number | null;
  setSearch: (value: string) => void;
  setFolderId: (value: number | null) => void;
}

export const useUiStore = create<UiState>((set) => ({
  search: "",
  folderId: null,
  setSearch: (search) => set({ search }),
  setFolderId: (folderId) => set({ folderId }),
}));
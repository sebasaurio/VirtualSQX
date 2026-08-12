import { create } from "zustand";

interface UiState {
  search: string;
  status: "UNORGANIZED" | "ALL" | null;
  setSearch: (value: string) => void;
  setStatus: (value: UiState["status"]) => void;
}

export const useUiStore = create<UiState>((set) => ({
  search: "",
  status: "UNORGANIZED",
  setSearch: (search) => set({ search }),
  setStatus: (status) => set({ status }),
}));
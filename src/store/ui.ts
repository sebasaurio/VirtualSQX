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
  /** Filtro por instrumento (valor exacto); `null` = todos. */
  instrument: string | null;
  /** Filtro por broker (valor exacto); `null` = todos. */
  broker: string | null;
  /** Vista de duplicados activa. Excluye carpeta/colección/tag. */
  duplicates: boolean;
  /** Vista de recientes activa. Excluye carpeta/colección/tag/duplicados. */
  recent: boolean;
  /** Vista de huérfanos (archivos que ya no existen) activa. */
  orphans: boolean;
  /** Vista de proyectos personalizados activa. Excluye el resto. */
  projectsView: boolean;
  /** Proyecto seleccionado en el panel de detalle. */
  selectedProjectId: number | null;
  setSearch: (value: string) => void;
  setFolderId: (value: number | null) => void;
  setCollectionId: (value: number | null) => void;
  setTagId: (value: number | null) => void;
  setStatus: (value: StrategyStatus | null) => void;
  setInstrument: (value: string | null) => void;
  setBroker: (value: string | null) => void;
  setDuplicates: (value: boolean) => void;
  setRecent: (value: boolean) => void;
  setOrphans: (value: boolean) => void;
  setProjectsView: (value: boolean) => void;
  setSelectedProjectId: (value: number | null) => void;
}

export const useUiStore = create<UiState>((set) => ({
  search: "",
  folderId: null,
  collectionId: null,
  tagId: null,
  status: null,
  instrument: null,
  broker: null,
  duplicates: false,
  recent: false,
  orphans: false,
  projectsView: false,
  selectedProjectId: null,
  setSearch: (search) => set({ search }),
  setFolderId: (folderId) =>
    set({ folderId, collectionId: null, tagId: null, duplicates: false, recent: false, orphans: false, projectsView: false, selectedProjectId: null }),
  setCollectionId: (collectionId) =>
    set({ collectionId, folderId: null, tagId: null, duplicates: false, recent: false, orphans: false, projectsView: false, selectedProjectId: null }),
  setTagId: (tagId) =>
    set({ tagId, folderId: null, collectionId: null, duplicates: false, recent: false, orphans: false, projectsView: false, selectedProjectId: null }),
  setStatus: (status) => set({ status }),
  setInstrument: (instrument) => set({ instrument }),
  setBroker: (broker) => set({ broker }),
  setDuplicates: (duplicates) =>
    set({ duplicates, folderId: null, collectionId: null, tagId: null, recent: false, orphans: false, projectsView: false, selectedProjectId: null }),
  setRecent: (recent) =>
    set({ recent, folderId: null, collectionId: null, tagId: null, duplicates: false, orphans: false, projectsView: false, selectedProjectId: null }),
  setOrphans: (orphans) =>
    set({ orphans, folderId: null, collectionId: null, tagId: null, duplicates: false, recent: false, projectsView: false, selectedProjectId: null }),
  setProjectsView: (projectsView) =>
    set({ projectsView, folderId: null, collectionId: null, tagId: null, duplicates: false, recent: false, orphans: false, selectedProjectId: null }),
  setSelectedProjectId: (selectedProjectId) => set({ selectedProjectId }),
}));
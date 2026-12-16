import { useEffect, useMemo, useRef, useState } from "react";
import { DndContext, DragOverlay, KeyboardSensor, PointerSensor, useSensor, useSensors } from "@dnd-kit/core";
import type { DragEndEvent, DragStartEvent } from "@dnd-kit/core";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { listen } from "@tauri-apps/api/event";
import { AlertTriangle, Columns3, Download, LayoutGrid, Rows3, Settings, Trash2, X } from "lucide-react";
import { useDebouncedValue } from "./hooks/useDebouncedValue";
import { usePersistedState } from "./hooks/usePersistedState";
import { api } from "./lib/api";
import { useUiStore } from "./store/ui";
import { BacktestDetailPanel } from "./components/BacktestDetailPanel";
import { BacktestsView } from "./components/BacktestsView";
import { DuplicatesView } from "./components/DuplicatesView";
import { FacetFilters } from "./components/FacetFilters";
import { OrphansView } from "./components/OrphansView";
import { ProjectDetailPanel } from "./components/ProjectDetailPanel";
import { ProjectsView } from "./components/ProjectsView";
import { SearchBar } from "./components/SearchBar";
import { SelectionToolbar } from "./components/SelectionToolbar";
import { SettingsModal } from "./components/SettingsModal";
import { SortControl } from "./components/SortControl";
import { StrategyBoard } from "./components/StrategyBoard";
import { Sidebar } from "./components/Sidebar";
import { StatusFilter } from "./components/StatusFilter";
import { STATUS_META } from "./components/StatusFilter";
import { StrategyDetailPanel } from "./components/StrategyDetailPanel";
import { StrategyList } from "./components/StrategyList";
import { StrategyCard } from "./components/StrategyCard";
import type {
  Collection,
  ScanProgress,
  SortDir,
  SortKey,
  Strategy,
  StrategyListItem,
  StrategyStatus,
  Tag,
  Verdict,
  VirtualFolder,
} from "./types";

export default function App() {
  const queryClient = useQueryClient();
  const searchRef = useRef<HTMLInputElement>(null);
  const search = useUiStore((s) => s.search);
  const folderId = useUiStore((s) => s.folderId);
  const collectionId = useUiStore((s) => s.collectionId);
  const tagId = useUiStore((s) => s.tagId);
  const status = useUiStore((s) => s.status);
  const instrument = useUiStore((s) => s.instrument);
  const broker = useUiStore((s) => s.broker);
  const duplicates = useUiStore((s) => s.duplicates);
  const recent = useUiStore((s) => s.recent);
  const orphans = useUiStore((s) => s.orphans);
  const projectsView = useUiStore((s) => s.projectsView);
  const selectedProjectId = useUiStore((s) => s.selectedProjectId);
  const backtestsView = useUiStore((s) => s.backtestsView);
  const selectedBacktestId = useUiStore((s) => s.selectedBacktestId);
  const setFolderId = useUiStore((s) => s.setFolderId);
  const setCollectionId = useUiStore((s) => s.setCollectionId);
  const setRecent = useUiStore((s) => s.setRecent);
  const setOrphans = useUiStore((s) => s.setOrphans);
  const setTagId = useUiStore((s) => s.setTagId);
  const setStatus = useUiStore((s) => s.setStatus);
  const setInstrument = useUiStore((s) => s.setInstrument);
  const setBroker = useUiStore((s) => s.setBroker);
  const setDuplicates = useUiStore((s) => s.setDuplicates);
  const setProjectsView = useUiStore((s) => s.setProjectsView);
  const setSelectedProjectId = useUiStore((s) => s.setSelectedProjectId);
  const setBacktestsView = useUiStore((s) => s.setBacktestsView);
  const setSelectedBacktestId = useUiStore((s) => s.setSelectedBacktestId);
  const debouncedSearch = useDebouncedValue(search);
  const [scanningId, setScanningId] = useState<number | null>(null);
  const [scanningAll, setScanningAll] = useState(false);
  const [scanningProjectId, setScanningProjectId] = useState<number | null>(null);
  const [scanningAllProjects, setScanningAllProjects] = useState(false);
  const [watching, setWatching] = useState(false);
  const [activeDrag, setActiveDrag] = useState<Strategy | null>(null);
  const [selectMode, setSelectMode] = useState(false);
  const [selectedIds, setSelectedIds] = useState<Set<number>>(new Set());
  const [sortBy, setSortBy] = usePersistedState<SortKey>("sqx.prefs.strategies.sortBy", "name");
  const [sortDir, setSortDir] = usePersistedState<SortDir>("sqx.prefs.strategies.sortDir", "asc");
  const [viewMode, setViewMode] = usePersistedState<"grid" | "list" | "board">(
    "sqx.prefs.strategies.viewMode",
    "grid",
  );
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [selectedStrategyId, setSelectedStrategyId] = useState<number | null>(null);
  const [scanProgress, setScanProgress] = useState<ScanProgress | null>(null);
  const [addingFolder, setAddingFolder] = useState(false);
  const [operationError, setOperationError] = useState<string | null>(null);

  const reportOperationError = (error: unknown) => {
    setOperationError(error instanceof Error ? error.message : String(error));
  };

  const runOperation = async (operation: () => Promise<unknown>) => {
    try {
      await operation();
    } catch (error) {
      reportOperationError(error);
    }
  };

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.ctrlKey && e.key.toLowerCase() === "f") {
        e.preventDefault();
        searchRef.current?.focus();
        searchRef.current?.select();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const sensors = useSensors(
    useSensor(PointerSensor, { activationConstraint: { distance: 5 } }),
    useSensor(KeyboardSensor),
  );

  const virtualFoldersQuery = useQuery({
    queryKey: ["virtual_folders"],
    queryFn: api.listVirtualFolders,
  });

  const sourceFoldersQuery = useQuery({
    queryKey: ["source_folders"],
    queryFn: api.listSourceFolders,
  });

  const collectionsQuery = useQuery({
    queryKey: ["collections"],
    queryFn: api.listCollections,
  });

  const tagsQuery = useQuery({
    queryKey: ["tags"],
    queryFn: api.listTags,
  });

  const statsQuery = useQuery({
    queryKey: ["library_stats"],
    queryFn: api.libraryStats,
  });

  const duplicatesQuery = useQuery({
    queryKey: ["duplicates"],
    queryFn: api.listDuplicates,
  });

  const recentQuery = useQuery({
    queryKey: ["recent"],
    queryFn: () => api.listRecent(20),
  });

  const orphansQuery = useQuery({
    queryKey: ["orphans"],
    queryFn: api.listOrphans,
  });

  const countsQuery = useQuery({
    queryKey: ["counts"],
    queryFn: api.libraryCounts,
  });

  const facetsQuery = useQuery({
    queryKey: ["facets"],
    queryFn: api.libraryFacets,
  });

  const projectFoldersQuery = useQuery({
    queryKey: ["project_folders"],
    queryFn: api.listCustomProjectFolders,
  });

  const projectCountsQuery = useQuery({
    queryKey: ["project_counts"],
    queryFn: api.customProjectCounts,
  });

  const projectsQuery = useQuery({
    queryKey: ["projects"],
    queryFn: api.listCustomProjects,
    enabled: projectsView,
  });

  const backtestsQuery = useQuery({
    queryKey: ["backtest_results"],
    queryFn: api.listBacktestResults,
  });

  const strategiesQuery = useQuery({
    queryKey: [
      "strategies",
      tagId,
      collectionId,
      folderId,
      debouncedSearch,
      status,
      instrument,
      broker,
      duplicates,
    ],
    queryFn: () => {
      if (duplicates) return [];
      if (tagId != null) return api.listTagStrategies(tagId, { status, search: debouncedSearch });
      if (collectionId != null)
        return api.listCollectionStrategies(collectionId, { status, search: debouncedSearch });
      return api.listStrategies({
        folderId,
        status,
        search: debouncedSearch,
        instrument,
        broker,
      });
    },
  });

  const invalidateAll = () => {
    queryClient.invalidateQueries({ queryKey: ["strategies"] });
    queryClient.invalidateQueries({ queryKey: ["virtual_folders"] });
    queryClient.invalidateQueries({ queryKey: ["source_folders"] });
    queryClient.invalidateQueries({ queryKey: ["collections"] });
    queryClient.invalidateQueries({ queryKey: ["tags"] });
    queryClient.invalidateQueries({ queryKey: ["library_stats"] });
    queryClient.invalidateQueries({ queryKey: ["duplicates"] });
    queryClient.invalidateQueries({ queryKey: ["recent"] });
    queryClient.invalidateQueries({ queryKey: ["counts"] });
    queryClient.invalidateQueries({ queryKey: ["orphans"] });
    queryClient.invalidateQueries({ queryKey: ["facets"] });
    queryClient.invalidateQueries({ queryKey: ["backtest_results"] });
    queryClient.invalidateQueries({ queryKey: ["backtest_comparison"] });
    queryClient.invalidateQueries({ queryKey: ["backtest_detail"] });
  };

  useEffect(() => {
    let active = true;
    const cleanups: Array<() => void> = [];
    const registerListener = (listener: Promise<() => void>) => {
      listener
        .then((cleanup) => {
          if (active) cleanups.push(cleanup);
          else cleanup();
        })
        .catch(() => undefined);
    };

    api
      .startWatching()
      .then(() => {
        if (active) setWatching(true);
      })
      .catch(() => {
        if (active) setWatching(false);
      });
    registerListener(listen("library-changed", () => {
      queryClient.invalidateQueries();
    }));
    registerListener(listen("projects-changed", () => {
      queryClient.invalidateQueries({ queryKey: ["projects"] });
      queryClient.invalidateQueries({ queryKey: ["project_folders"] });
      queryClient.invalidateQueries({ queryKey: ["project_detail"] });
    }));
    registerListener(listen<ScanProgress>("scan-progress", (event) => {
      setScanProgress(event.payload);
    }));
    registerListener(listen("scan-done", () => {
      setScanProgress(null);
    }));
    return () => {
      active = false;
      cleanups.forEach((cleanup) => cleanup());
    };
  }, [queryClient]);

  useEffect(() => {
    const handleOperationError = (event: Event) => {
      const detail = (event as CustomEvent<string>).detail;
      reportOperationError(detail || "Ocurrió un error inesperado.");
    };
    window.addEventListener("sqx-operation-error", handleOperationError);
    return () => window.removeEventListener("sqx-operation-error", handleOperationError);
  }, []);

  const addFolderMutation = useMutation({
    mutationFn: async () => {
      const path = await api.pickFolder();
      if (!path) return null;
      // SQX guarda las estrategias en subcarpetas: el scan se hace recursivo.
      setAddingFolder(true);
      try {
        return await api.addSourceFolder(path, true);
      } finally {
        setAddingFolder(false);
      }
    },
    onSuccess: (folder) => {
      if (!folder) return;
      api.startWatching();
      invalidateAll();
    },
  });

  const scanMutation = useMutation({
    mutationFn: async (id: number) => {
      setScanningId(id);
      try {
        return await api.scanSourceFolder(id);
      } finally {
        setScanningId(null);
      }
    },
    onSuccess: invalidateAll,
  });

  const scanAllMutation = useMutation({
    mutationFn: async () => {
      setScanningAll(true);
      try {
        return await api.scanAllSourceFolders();
      } finally {
        setScanningAll(false);
      }
    },
    onSuccess: invalidateAll,
  });

  const deleteSourceFolderMutation = useMutation({
    mutationFn: (id: number) => api.removeSourceFolder(id),
    onSuccess: () => {
      api.startWatching();
      invalidateAll();
    },
  });

  const exportBackup = () =>
    runOperation(async () => {
      const picked = await api.saveBackupDialog();
      if (picked) await api.exportBackup(picked);
    });

  const exportCsv = async () => {
    const folderMap = new Map(folders.map(f => [f.id, f.name]));
    const rows = sortedItems.map((item) => ({
      nombre: item.strategy.display_name,
      simbolo: item.strategy.symbol ?? "",
      timeframe: item.strategy.timeframe ?? "",
      direccion: item.strategy.direction ?? "",
      instrumento: item.strategy.instrument ?? "",
      instrumento_nombre: item.strategy.instrument_name ?? "",
      broker: item.strategy.broker ?? "",
      motor: item.strategy.engine ?? "",
      entradas: item.strategy.entry_indicators ?? "",
      salidas: item.strategy.exit_indicators ?? "",
      gestion: item.strategy.money_management ?? "",
      lote: item.strategy.lot_size?.toString() ?? "",
      bloques: item.strategy.logic_blocks.join(" | "),
      estado: STATUS_META[item.strategy.status]?.label ?? item.strategy.status,
      carpeta:
        item.folder_id == null
          ? "Unorganized"
          : (folderMap.get(item.folder_id) ?? ""),
      tags: item.tags.join(" | "),
      notas: item.strategy.notes,
      archivo: item.strategy.file_path,
    }));
    const escape = (value: string) => {
      // Evita que Excel/LibreOffice interpreten datos importados como fórmulas.
      const safeValue = /^[\u0000-\u0020]*[=+@-]/.test(value) ? `'${value}` : value;
      return `"${safeValue.split('"').join('""')}"`;
    };
    const header = [
      "nombre",
      "simbolo",
      "timeframe",
      "direccion",
      "instrumento",
      "instrumento_nombre",
      "broker",
      "motor",
      "entradas",
      "salidas",
      "gestion",
      "lote",
      "bloques",
      "estado",
      "carpeta",
      "tags",
      "notas",
      "archivo",
    ];
    const lines = [header.join(","), ...rows.map((r) => header.map((h) => escape(r[h as keyof typeof r])).join(","))];
    await runOperation(() =>
      api.saveCsv(`${folderName.replace(/[^\w-]+/g, "_")}-estrategias.csv`, lines.join("\r\n")),
    );
  };

  const moveMutation = useMutation({
    mutationFn: ({ strategyId, to }: { strategyId: number; to: number | null }) =>
      api.moveStrategyToFolder(strategyId, to),
    onSuccess: invalidateAll,
  });

  const addToCollectionMutation = useMutation({
    mutationFn: ({ collectionId, strategyId }: { collectionId: number; strategyId: number }) =>
      api.addStrategyToCollection(collectionId, strategyId),
    onSuccess: invalidateAll,
  });

  const removeFromCollectionMutation = useMutation({
    mutationFn: ({ collectionId, strategyId }: { collectionId: number; strategyId: number }) =>
      api.removeStrategyFromCollection(collectionId, strategyId),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ["strategies"] }),
  });

  const statusMutation = useMutation({
    mutationFn: ({ strategyId, status }: { strategyId: number; status: StrategyStatus }) =>
      api.setStrategyStatus(strategyId, status),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["strategies"] });
      queryClient.invalidateQueries({ queryKey: ["library_stats"] });
    },
  });

  const notesMutation = useMutation({
    mutationFn: ({ strategyId, notes }: { strategyId: number; notes: string }) =>
      api.setStrategyNotes(strategyId, notes),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["strategies"] });
      queryClient.invalidateQueries({ queryKey: ["duplicates"] });
    },
  });

  const batchStatusMutation = useMutation({
    mutationFn: ({ status, idsOverride }: { status: StrategyStatus; idsOverride?: number[] }) =>
      api.setStatusBatch(idsOverride ?? [...selectedIds], status),
    onSuccess: () => {
      setSelectedIds(new Set());
      invalidateAll();
    },
  });

  const batchMoveMutation = useMutation({
    mutationFn: ({ folderId }: { folderId: number | null }) =>
      api.moveStrategiesToFolder([...selectedIds], folderId),
    onSuccess: () => {
      setSelectedIds(new Set());
      invalidateAll();
    },
  });

  const batchAddToCollectionMutation = useMutation({
    mutationFn: ({ collectionId }: { collectionId: number }) =>
      Promise.all(
        [...selectedIds].map((id) => api.addStrategyToCollection(collectionId, id)),
      ),
    onSuccess: () => {
      setSelectedIds(new Set());
      invalidateAll();
    },
  });

  const addTagMutation = useMutation({
    mutationFn: ({ strategyId, name }: { strategyId: number; name: string }) =>
      api.addTagToStrategy(strategyId, name),
    onSuccess: invalidateAll,
  });

  const removeTagMutation = useMutation({
    mutationFn: ({ strategyId, name }: { strategyId: number; name: string }) =>
      api.removeTagFromStrategy(strategyId, name),
    onSuccess: invalidateAll,
  });

  const deleteTagMutation = useMutation({
    mutationFn: (tagId: number) => api.deleteTag(tagId),
    onSuccess: () => {
      const state = useUiStore.getState();
      if (state.tagId === tagId) setTagId(null);
      invalidateAll();
    },
  });

  const removeStrategyMutation = useMutation({
    mutationFn: (strategyId: number) => api.removeStrategy(strategyId),
    onSuccess: invalidateAll,
  });

  const deleteUnorganizedMutation = useMutation({
    mutationFn: () => api.removeUnorganized(),
    onSuccess: invalidateAll,
  });

  const invalidateProjects = () => {
    queryClient.invalidateQueries({ queryKey: ["projects"] });
    queryClient.invalidateQueries({ queryKey: ["project_counts"] });
    queryClient.invalidateQueries({ queryKey: ["project_folders"] });
    queryClient.invalidateQueries({ queryKey: ["project_detail"] });
    queryClient.invalidateQueries({ queryKey: ["project_history"] });
  };

  const addProjectFolderMutation = useMutation({
    mutationFn: async () => {
      const path = await api.pickFolder();
      if (!path) return null;
      setScanningAllProjects(true);
      try {
        return await api.addCustomProjectFolder(path, true);
      } finally {
        setScanningAllProjects(false);
      }
    },
    onSuccess: (folder) => {
      if (!folder) return;
      api.startWatchingProjects();
      invalidateProjects();
    },
  });

  const scanProjectFolderMutation = useMutation({
    mutationFn: async (id: number) => {
      setScanningProjectId(id);
      try {
        return await api.scanCustomProjectFolder(id);
      } finally {
        setScanningProjectId(null);
      }
    },
    onSuccess: invalidateProjects,
  });

  const scanAllProjectFoldersMutation = useMutation({
    mutationFn: async () => {
      setScanningAllProjects(true);
      try {
        return await api.scanAllCustomProjectFolders();
      } finally {
        setScanningAllProjects(false);
      }
    },
    onSuccess: invalidateProjects,
  });

  const deleteProjectFolderMutation = useMutation({
    mutationFn: (id: number) => api.removeCustomProjectFolder(id),
    onSuccess: () => {
      api.startWatchingProjects();
      invalidateProjects();
    },
  });

  const duplicateProjectMutation = useMutation({
    mutationFn: (projectId: number) => api.duplicateCustomProject(projectId),
    onSuccess: invalidateProjects,
  });

  const restoreVersionMutation = useMutation({
    mutationFn: ({ projectId, versionId }: { projectId: number; versionId: number }) =>
      api.restoreCustomProjectVersion(projectId, versionId),
    onSuccess: invalidateProjects,
  });

  const projectNotesMutation = useMutation({
    mutationFn: ({ projectId, notes }: { projectId: number; notes: string }) =>
      api.setCustomProjectNotes(projectId, notes),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["project_detail"] });
      queryClient.invalidateQueries({ queryKey: ["projects"] });
    },
  });

  const removeProjectMutation = useMutation({
    mutationFn: (projectId: number) => api.removeCustomProject(projectId),
    onSuccess: () => {
      if (useUiStore.getState().selectedProjectId != null) setSelectedProjectId(null);
      invalidateProjects();
    },
  });

  const favoriteProjectMutation = useMutation({
    mutationFn: ({ id, favorite }: { id: number; favorite: boolean }) =>
      api.setCustomProjectFavorite(id, favorite),
    onSuccess: invalidateProjects,
  });

  const addProjectTagMutation = useMutation({
    mutationFn: ({ id, name }: { id: number; name: string }) =>
      api.addCustomProjectTag(id, name),
    onSuccess: invalidateProjects,
  });

  const removeProjectTagMutation = useMutation({
    mutationFn: ({ id, name }: { id: number; name: string }) =>
      api.removeCustomProjectTag(id, name),
    onSuccess: invalidateProjects,
  });

  const invalidateBacktests = () => {
    queryClient.invalidateQueries({ queryKey: ["backtest_results"] });
    queryClient.invalidateQueries({ queryKey: ["backtest_comparison"] });
    queryClient.invalidateQueries({ queryKey: ["backtest_detail"] });
  };

  const importBacktestMutation = useMutation({
    mutationFn: async () => {
      const files = await api.pickReportFiles();
      if (!files || files.length === 0) return null;
      return api.importBacktestReports(files, null, null);
    },
    onSuccess: (summary) => {
      if (!summary) return;
      invalidateBacktests();
      const msgs: string[] = [];
      if (summary.added > 0) msgs.push(`${summary.added} reporte(s) importado(s).`);
      if (summary.skipped > 0)
        msgs.push(`${summary.skipped} ya estaban en la biblioteca (se omitieron).`);
      for (const [path, reason] of summary.failed) {
        msgs.push(`${path}: ${reason}`);
      }
      if (msgs.length > 0) window.alert(msgs.join("\n"));
    },
  });

  const removeBacktestMutation = useMutation({
    mutationFn: (resultId: number) => api.removeBacktestResult(resultId),
    onSuccess: () => {
      if (useUiStore.getState().selectedBacktestId != null) setSelectedBacktestId(null);
      invalidateBacktests();
    },
  });

  const backtestVerdictMutation = useMutation({
    mutationFn: ({ id, verdict }: { id: number; verdict: Verdict }) =>
      api.setBacktestVerdict(id, verdict),
    onSuccess: invalidateBacktests,
  });

  const backtestNotesMutation = useMutation({
    mutationFn: ({ id, notes }: { id: number; notes: string }) =>
      api.setBacktestNotes(id, notes),
    onSuccess: invalidateBacktests,
  });

  const linkBacktestStrategyMutation = useMutation({
    mutationFn: ({ id, strategyId }: { id: number; strategyId: number | null }) =>
      api.linkBacktestStrategy(id, strategyId),
    onSuccess: invalidateBacktests,
  });

  const linkBacktestProjectMutation = useMutation({
    mutationFn: ({ id, customProjectId }: { id: number; customProjectId: number | null }) =>
      api.linkBacktestProject(id, customProjectId),
    onSuccess: invalidateBacktests,
  });

  const markBacktestMetricMutation = useMutation({
    mutationFn: ({
      id,
      metricKey,
      isGood,
    }: {
      id: number;
      metricKey: string;
      isGood: boolean | null;
    }) => api.markBacktestMetric(id, metricKey, isGood, null),
    onSuccess: invalidateBacktests,
  });

  const addBacktestTagMutation = useMutation({
    mutationFn: ({ id, name }: { id: number; name: string }) =>
      api.addBacktestTag(id, name),
    onSuccess: invalidateBacktests,
  });

  const removeBacktestTagMutation = useMutation({
    mutationFn: ({ id, name }: { id: number; name: string }) =>
      api.removeBacktestTag(id, name),
    onSuccess: invalidateBacktests,
  });

  const unorganizedCount =
    statsQuery.data?.by_status.find((c) => c.status === "UNORGANIZED")?.count ?? 0;

  const handleDragStart = (event: DragStartEvent) => {
    const strategy = event.active.data.current?.strategy as Strategy | undefined;
    setActiveDrag(strategy ?? null);
  };

  const handleDragEnd = (event: DragEndEvent) => {
    setActiveDrag(null);
    if (selectMode) return;
    const strategyId = event.active.data.current?.strategyId as number | undefined;
    if (strategyId == null) return;

    const over = event.over?.data.current ?? {};
    const statusTarget = over.status as StrategyStatus | undefined;
    const collection = over.collectionId as number | undefined;
    const folder = over.folderId as number | null | undefined;

    if (statusTarget !== undefined) {
      statusMutation.mutate({ strategyId, status: statusTarget });
    } else if (collection !== undefined) {
      addToCollectionMutation.mutate({ collectionId: collection, strategyId });
    } else if (folder !== undefined) {
      moveMutation.mutate({ strategyId, to: folder });
    }
  };

  const toggleSelectMode = () => {
    setSelectMode((m) => !m);
    setSelectedIds(new Set());
  };

  const toggleSelect = (id: number) => {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const folders: VirtualFolder[] = virtualFoldersQuery.data ?? [];
  const collections: Collection[] = collectionsQuery.data ?? [];
  const tags: Tag[] = tagsQuery.data ?? [];
  const folderName = useMemo(() => {
    if (duplicates) return "Duplicados";
    if (recent) return "Recientes";
    if (orphans) return "Huérfanos";
    if (tagId != null) {
      return `#${tags.find((t) => t.id === tagId)?.name ?? "tag"}`;
    }
    if (collectionId != null) {
      return collections.find((c) => c.id === collectionId)?.name ?? "Colección";
    }
    if (folderId === null) return "Unorganized";
    return folders.find((f) => f.id === folderId)?.name ?? "Carpeta";
  }, [folders, collections, tags, folderId, collectionId, tagId, duplicates, recent, orphans]);

  const items: StrategyListItem[] = strategiesQuery.data ?? [];
  const duplicateGroups = duplicatesQuery.data ?? [];
  const duplicatesCount = duplicateGroups.reduce((acc, g) => acc + g.count, 0);
  const recentItems = recentQuery.data ?? [];
  const orphanItems = orphansQuery.data ?? [];

  // Búsqueda de texto aplicada también a las vistas que no usan SQL
  // (Recientes, Huérfanos, Duplicados).
  const matchesSearch = (item: StrategyListItem, q: string): boolean => {
    if (!q) return true;
    const s = item.strategy;
    const haystack = [
      s.display_name,
      s.file_name,
      s.symbol,
      s.timeframe,
      s.instrument,
      s.instrument_name,
      s.instrument_base,
      s.broker,
      s.engine,
      s.entry_indicators,
      s.exit_indicators,
      s.money_management,
      ...s.logic_blocks,
      ...item.tags,
    ]
      .filter(Boolean)
      .join(" ")
      .toLowerCase();
    return haystack.includes(q.toLowerCase());
  };
  const visibleRecent = recentItems.filter((i) => matchesSearch(i, debouncedSearch));
  const visibleOrphans = orphanItems.filter((i) => matchesSearch(i, debouncedSearch));
  const visibleGroups = duplicateGroups
    .map((g) => ({ ...g, strategies: g.strategies.filter((i) => matchesSearch(i, debouncedSearch)) }))
    .filter((g) => g.strategies.length > 0);

  const sortedItems = useMemo(() => {
    const arr = [...items];
    const dir = sortDir === "asc" ? 1 : -1;
    arr.sort((a, b) => {
      const sa = a.strategy;
      const sb = b.strategy;
      let cmp = 0;
      switch (sortBy) {
        case "name":
          cmp = sa.display_name.localeCompare(sb.display_name, "es", { numeric: true });
          break;
        case "symbol":
          cmp = (sa.symbol ?? "").localeCompare(sb.symbol ?? "");
          break;
        case "timeframe":
          cmp = (sa.timeframe ?? "").localeCompare(sb.timeframe ?? "");
          break;
        case "status":
          cmp = sa.status.localeCompare(sb.status);
          break;
        case "created_at":
          cmp = sa.created_at - sb.created_at;
          break;
        case "last_seen_at":
          cmp = sa.last_seen_at - sb.last_seen_at;
          break;
        case "file_size":
          cmp = (sa.file_size ?? 0) - (sb.file_size ?? 0);
          break;
      }
      return cmp * dir;
    });
    return arr;
  }, [items, sortBy, sortDir]);

  const selectedItem =
    selectedStrategyId != null
      ? [...sortedItems, ...recentItems].find((i) => i.strategy.id === selectedStrategyId)
      : undefined;

  const scanning =
    scanProgress !== null ||
    addingFolder ||
    scanMutation.isPending ||
    scanAllMutation.isPending;

  return (
    <DndContext
      sensors={sensors}
      onDragStart={handleDragStart}
      onDragEnd={handleDragEnd}
      onDragCancel={() => setActiveDrag(null)}
    >
      <div className="flex h-screen flex-col bg-surface text-foreground">
        {operationError && (
          <div
            role="alert"
            className="fixed right-4 top-14 z-[60] flex w-[min(28rem,calc(100vw-2rem))] items-start gap-2 rounded-md border border-red-400/40 bg-surface-2 p-3 text-sm text-foreground shadow-lg"
          >
            <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-red-400" />
            <div className="min-w-0 flex-1">
              <p className="font-medium">No se completó la operación</p>
              <p className="mt-0.5 break-words text-xs text-muted">{operationError}</p>
              <p className="mt-1 text-xs text-muted">Comprueba la ruta y los permisos, y vuelve a intentarlo.</p>
            </div>
            <button
              type="button"
              className="rounded p-1 text-muted hover:text-foreground"
              aria-label="Cerrar aviso de error"
              onClick={() => setOperationError(null)}
            >
              <X className="h-4 w-4" />
            </button>
          </div>
        )}
        <header className="grid h-12 shrink-0 grid-cols-[minmax(0,1fr)_minmax(0,20rem)_minmax(0,1fr)] items-center gap-3 border-b border-border px-3 sm:gap-4 sm:px-4">
          <div className="font-semibold tracking-tight">SQX Organizer</div>
          <SearchBar ref={searchRef} />
          <div className="flex justify-end">
            <button
              className="rounded-md p-1.5 text-muted transition hover:text-accent"
              aria-label="Abrir configuración"
              title="Configuración"
              onClick={() => setSettingsOpen(true)}
            >
              <Settings className="h-4 w-4" />
            </button>
          </div>
        </header>

        <div className="flex min-h-0 flex-1">
          <Sidebar
            folders={folders}
            collections={collections}
            tags={tags}
            sourceFolders={sourceFoldersQuery.data ?? []}
            selectedFolderId={folderId}
            selectedCollectionId={collectionId}
            selectedTagId={tagId}
            onSelectFolder={setFolderId}
            onSelectCollection={setCollectionId}
            onSelectTag={setTagId}
            duplicates={duplicates}
            onSelectDuplicates={() => setDuplicates(true)}
            duplicatesCount={duplicatesCount}
            recent={recent}
            onSelectRecent={() => setRecent(true)}
            orphans={orphans}
            onSelectOrphans={() => setOrphans(true)}
            orphansCount={orphanItems.length}
            projectsView={projectsView}
            onSelectProjects={() => setProjectsView(true)}
            projectFolders={projectFoldersQuery.data ?? []}
            projectsCount={projectCountsQuery.data?.total ?? 0}
            favoriteProjectsCount={projectCountsQuery.data?.favorites ?? 0}
            backtestsView={backtestsView}
            onSelectBacktests={() => {
              setSelectedStrategyId(null);
              setBacktestsView(true);
            }}
            backtestsCount={backtestsQuery.data?.length ?? 0}
            onAddProjectFolder={addProjectFolderMutation.mutateAsync}
            onScanProjectFolder={scanProjectFolderMutation.mutate}
            onScanAllProjectFolders={() => scanAllProjectFoldersMutation.mutate()}
            onDeleteProjectFolder={(folderId) => {
              if (
                window.confirm(
                  "¿Quitar esta carpeta de proyectos? Se borrarán de la biblioteca sus proyectos. " +
                    "No se borra ningún archivo .cfx de tu disco.",
                )
              ) {
                deleteProjectFolderMutation.mutate(folderId);
              }
            }}
            projectScanningId={scanningProjectId}
            projectScanningAll={scanningAllProjects}
            onCreateFolder={(name, parentId) =>
              runOperation(async () => {
                await api.createVirtualFolder(name, parentId);
                invalidateAll();
              })
            }
            onRenameFolder={(folderId, newName) =>
              runOperation(async () => {
                await api.renameVirtualFolder(folderId, newName);
                invalidateAll();
              })
            }
            onDeleteFolder={(folderId) =>
              runOperation(async () => {
                await api.deleteVirtualFolder(folderId);
                if (useUiStore.getState().folderId === folderId) setFolderId(null);
                invalidateAll();
              })
            }
            onMoveFolder={(folderId, direction) =>
              void runOperation(async () => {
                await api.moveVirtualFolder(folderId, direction);
                invalidateAll();
              })
            }
            onCreateCollection={(name) =>
              runOperation(async () => {
                await api.createCollection(name);
                invalidateAll();
              })
            }
            onRenameCollection={(collectionId, name) =>
              runOperation(async () => {
                await api.renameCollection(collectionId, name);
                invalidateAll();
              })
            }
            onDeleteCollection={(collectionId) =>
              runOperation(async () => {
                await api.deleteCollection(collectionId);
                if (useUiStore.getState().collectionId === collectionId) setCollectionId(null);
                invalidateAll();
              })
            }
            onMoveCollection={(collectionId, direction) =>
              void runOperation(async () => {
                await api.moveCollection(collectionId, direction);
                invalidateAll();
              })
            }
            onDeleteTag={(tagId) => deleteTagMutation.mutate(tagId)}
            onAddSourceFolder={addFolderMutation.mutateAsync}
            onScan={scanMutation.mutate}
            onScanAll={() => scanAllMutation.mutate()}
            onDeleteSourceFolder={(folderId) => {
              if (
                window.confirm(
                  "¿Quitar esta carpeta fuente? Se borrarán de la biblioteca sus estrategias. " +
                    "No se borra ningún archivo .sqx de tu disco.",
                )
              ) {
                deleteSourceFolderMutation.mutate(folderId);
              }
            }}
            onExportBackup={exportBackup}
            scanningId={scanningId}
            scanningAll={scanningAll}
            stats={statsQuery.data}
            counts={countsQuery.data}
            watching={watching}
            onToggleWatching={() => {
              if (watching) {
                void runOperation(async () => {
                  await api.stopWatching();
                  setWatching(false);
                });
              } else {
                void runOperation(async () => {
                  await api.startWatching();
                  setWatching(true);
                });
              }
            }}
          />
          {scanning && (
            <div className="fixed inset-x-0 bottom-0 z-50 border-t border-border bg-surface/95 px-4 py-2 backdrop-blur">
              <div className="mb-1 flex items-center justify-between gap-3 text-xs text-muted">
                <span className="flex min-w-0 items-center gap-2">
                  <span className="h-3 w-3 shrink-0 animate-spin rounded-full border border-accent border-t-transparent" />
                  <span className="truncate">
                    {scanProgress
                      ? `Cargando estrategias de «${scanProgress.folder_name}»…`
                      : "Cargando estrategias…"}
                  </span>
                </span>
                {scanProgress && (
                  <span className="shrink-0 tabular-nums">
                    {scanProgress.processed} / {scanProgress.total}
                  </span>
                )}
              </div>
              <div className="h-1.5 overflow-hidden rounded-full bg-surface-2">
                {scanProgress ? (
                  <div
                    className="h-full rounded-full bg-accent transition-[width] duration-200 ease-out"
                    style={{
                      width: `${
                        scanProgress.total > 0
                          ? Math.min(100, (scanProgress.processed / scanProgress.total) * 100)
                          : 100
                      }%`,
                    }}
                  />
                ) : (
                  <div className="h-full w-full animate-pulse rounded-full bg-accent" />
                )}
              </div>
            </div>
          )}
          <main className="min-w-0 flex-1 overflow-y-auto p-4">
            {strategiesQuery.isError && (
              <div className="mb-3 rounded-md border border-red-400/40 bg-red-400/10 px-3 py-2 text-sm text-red-400">
                {(strategiesQuery.error as Error).message}
              </div>
            )}
            {projectsView && projectsQuery.isError && (
              <div role="alert" className="mb-3 rounded-md border border-red-400/40 bg-red-400/10 px-3 py-2 text-sm text-red-400">
                No se pudieron cargar los proyectos: {(projectsQuery.error as Error).message}
              </div>
            )}
            {backtestsView && backtestsQuery.isError && (
              <div className="mb-3 rounded-md border border-red-400/40 bg-red-400/10 px-3 py-2 text-sm text-red-400">
                Error al cargar los reportes: {(backtestsQuery.error as Error).message}
              </div>
            )}
            <header className="mb-3 flex items-baseline justify-between">
              <h2 className="text-sm font-semibold">
                {backtestsView ? "Backtests" : projectsView ? "Proyectos" : folderName}
                {debouncedSearch && (
                  <span className="ml-2 font-normal text-muted">— «{debouncedSearch}»</span>
                )}
              </h2>
              <div className="flex items-center gap-3">
                {!duplicates && !orphans && !projectsView && !backtestsView && (
                  <button
                    onClick={toggleSelectMode}
                    className={`rounded-md px-2 py-1 text-xs transition ${
                      selectMode
                        ? "bg-accent/15 text-accent"
                        : "text-muted hover:bg-surface-2 hover:text-foreground"
                    }`}
                  >
                    {selectMode ? "Salir de selección" : "Seleccionar"}
                  </button>
                )}
                {folderId === null && !duplicates && !recent && !orphans && !projectsView && !backtestsView && unorganizedCount > 0 && (
                  <button
                    onClick={() => {
                      if (
                        window.confirm(
                          `¿Borrar de la biblioteca las ${unorganizedCount} estrategias no organizadas? ` +
                            "No se borra ningún archivo .sqx de tu disco.",
                        )
                      ) {
                        deleteUnorganizedMutation.mutate();
                      }
                    }}
                    className="flex items-center gap-1 rounded-md border border-red-400/40 px-2 py-1 text-xs text-red-400/90 transition hover:bg-red-400/10"
                    title="Borrar todas las estrategias no organizadas de la biblioteca"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                    Borrar no organizadas ({unorganizedCount})
                  </button>
                )}
                {!duplicates && !projectsView && !backtestsView && (
                  <SortControl
                    sortBy={sortBy}
                    sortDir={sortDir}
                    onChange={(key, dir) => {
                      setSortBy(key);
                      setSortDir(dir);
                    }}
                  />
                )}
                {!duplicates && !projectsView && !backtestsView && (
                  <button
                    onClick={exportCsv}
                    className="rounded-md px-2 py-1 text-xs text-muted transition hover:bg-surface-2 hover:text-foreground"
                    title="Exportar la vista actual a CSV"
                  >
                    <Download className="h-4 w-4" />
                  </button>
                )}
                {!duplicates && !projectsView && !backtestsView && (
                  <div className="flex items-center rounded-md border border-border">
                    <button
                      onClick={() => setViewMode("grid")}
                      aria-label="Vista de tarjetas"
                      aria-pressed={viewMode === "grid"}
                      className={`rounded-l-md px-2 py-1 transition ${
                        viewMode === "grid"
                          ? "bg-surface-2 text-accent"
                          : "text-muted hover:text-foreground"
                      }`}
                      title="Vista de tarjetas"
                    >
                      <LayoutGrid className="h-4 w-4" />
                    </button>
                    <button
                      onClick={() => setViewMode("list")}
                      aria-label="Vista de lista compacta"
                      aria-pressed={viewMode === "list"}
                      className={`border-l border-border px-2 py-1 transition ${
                        viewMode === "list"
                          ? "bg-surface-2 text-accent"
                          : "text-muted hover:text-foreground"
                      }`}
                      title="Vista de lista compacta"
                    >
                      <Rows3 className="h-4 w-4" />
                    </button>
                    <button
                      onClick={() => setViewMode("board")}
                      aria-label="Tablero por estado"
                      aria-pressed={viewMode === "board"}
                      className={`rounded-r-md border-l border-border px-2 py-1 transition ${
                        viewMode === "board"
                          ? "bg-surface-2 text-accent"
                          : "text-muted hover:text-foreground"
                      }`}
                      title="Tablero por estado"
                    >
                      <Columns3 className="h-4 w-4" />
                    </button>
                  </div>
                )}
                <span className="text-xs text-muted">
                  {backtestsView
                    ? `${backtestsQuery.data?.length ?? "…"} reportes`
                    : projectsView
                      ? `${projectsQuery.data?.length ?? "…"} proyectos`
                      : duplicates
                      ? `${visibleGroups.reduce((a, g) => a + g.count, 0)} estrategias`
                      : orphans
                        ? `${visibleOrphans.length} huérfanos`
                        : recent
                          ? `${visibleRecent.length} estrategias`
                          : instrument || broker
                            ? `${strategiesQuery.data?.length ?? "…"} de ${
                                statsQuery.data?.total ?? "…"
                              } estrategias`
                            : `${strategiesQuery.data?.length ?? "…"} estrategias`}
                </span>
              </div>
            </header>
            {selectMode && !duplicates && !projectsView && !backtestsView && (
              <div className="mb-3">
                <SelectionToolbar
                  count={selectedIds.size}
                  folders={folders}
                  collections={collections}
                  onToggleSelectMode={toggleSelectMode}
                  onClear={() => setSelectedIds(new Set())}
                  onSetStatus={(status) => batchStatusMutation.mutate({ status })}
                  onMoveToFolder={(folderId) => batchMoveMutation.mutate({ folderId })}
                  onAddToCollection={(collectionId) =>
                    batchAddToCollectionMutation.mutate({ collectionId })
                  }
                  statusDisabled={batchStatusMutation.isPending}
                  moveDisabled={batchMoveMutation.isPending}
                />
              </div>
            )}
            {!duplicates && !recent && !orphans && !projectsView && !backtestsView && (
              <div className="mb-3 space-y-2">
                {viewMode !== "board" && (
                  <StatusFilter
                    selected={status}
                    onChange={setStatus}
                    counts={statsQuery.data}
                  />
                )}
                {tagId == null && collectionId == null && (
                  <FacetFilters
                    facets={facetsQuery.data}
                    instrument={instrument}
                    broker={broker}
                    onInstrument={setInstrument}
                    onBroker={setBroker}
                    filteredCount={strategiesQuery.data?.length}
                    totalCount={statsQuery.data?.total}
                  />
                )}
              </div>
            )}
            {backtestsView ? (
              <BacktestsView
                items={backtestsQuery.data ?? []}
                search={debouncedSearch}
                onOpenDetail={setSelectedBacktestId}
                onImport={() => importBacktestMutation.mutate()}
                importing={importBacktestMutation.isPending}
                onRemove={(resultId) => removeBacktestMutation.mutate(resultId)}
                onSetVerdict={(resultId, verdict) =>
                  backtestVerdictMutation.mutate({ id: resultId, verdict })
                }
              />
            ) : projectsView ? (
              <ProjectsView
                items={projectsQuery.data ?? []}
                isLoading={projectsQuery.isLoading}
                search={debouncedSearch}
                onOpen={setSelectedProjectId}
                onDuplicate={(projectId) => duplicateProjectMutation.mutate(projectId)}
                onOpenFile={(filePath) => void runOperation(() => api.openCustomProjectFile(filePath))}
                onRevealFile={(filePath) => void runOperation(() => api.revealCustomProjectFile(filePath))}
                onRemove={(projectId) => removeProjectMutation.mutate(projectId)}
                onToggleFavorite={(id, favorite) =>
                  favoriteProjectMutation.mutate({ id, favorite })
                }
                onAddTag={(id, name) => addProjectTagMutation.mutate({ id, name })}
                onRemoveTag={(id, name) => removeProjectTagMutation.mutate({ id, name })}
              />
            ) : orphans ? (
              <OrphansView
                items={visibleOrphans}
                onRemove={(strategyId) => removeStrategyMutation.mutate(strategyId)}
              />
            ) : duplicates ? (
              <DuplicatesView
                groups={visibleGroups}
                tags={tags}
                onSetStatus={(strategyId, status) =>
                  statusMutation.mutate({ strategyId, status })
                }
                onAddTag={(strategyId, name) => addTagMutation.mutate({ strategyId, name })}
                onRemoveTag={(strategyId, name) => removeTagMutation.mutate({ strategyId, name })}
                onOpenFile={(filePath) => void runOperation(() => api.openStrategyFile(filePath))}
                onRevealFile={(filePath) => void runOperation(() => api.revealStrategyInExplorer(filePath))}
                onSetNotes={(strategyId, notes) => notesMutation.mutate({ strategyId, notes })}
                onArchiveDuplicates={(group) => {
                  const [, ...copies] = group.strategies;
                  batchStatusMutation.mutate({
                    status: "ARCHIVED",
                    idsOverride: copies.map((c) => c.strategy.id),
                  });
                }}
              />
            ) : viewMode === "board" ? (
              <StrategyBoard
                items={recent ? visibleRecent : sortedItems}
                tags={tags}
                onSetStatus={(strategyId, status) =>
                  statusMutation.mutate({ strategyId, status })
                }
                onAddTag={(strategyId, name) => addTagMutation.mutate({ strategyId, name })}
                onRemoveTag={(strategyId, name) => removeTagMutation.mutate({ strategyId, name })}
                onOpenFile={(filePath) => void runOperation(() => api.openStrategyFile(filePath))}
                onRevealFile={(filePath) => void runOperation(() => api.revealStrategyInExplorer(filePath))}
                onSetNotes={(strategyId, notes) => notesMutation.mutate({ strategyId, notes })}
                onOpenDetail={setSelectedStrategyId}
              />
            ) : (
              <StrategyList
                items={recent ? visibleRecent : sortedItems}
                tags={tags}
                isLoading={recent ? recentQuery.isLoading : strategiesQuery.isLoading}
                search={debouncedSearch}
                pageKey={[
                  tagId,
                  collectionId,
                  folderId,
                  status,
                  instrument,
                  broker,
                  debouncedSearch,
                  sortBy,
                  sortDir,
                  viewMode,
                ].join("|")}
                compact={viewMode === "list"}
                onSetStatus={(strategyId, status) =>
                  statusMutation.mutate({ strategyId, status })
                }
                onRemoveFromCollection={
                  collectionId != null
                    ? (strategyId) =>
                        removeFromCollectionMutation.mutate({ collectionId, strategyId })
                    : undefined
                }
                onAddTag={(strategyId, name) => addTagMutation.mutate({ strategyId, name })}
                onRemoveTag={(strategyId, name) => removeTagMutation.mutate({ strategyId, name })}
                onOpenFile={(filePath) => void runOperation(() => api.openStrategyFile(filePath))}
                onRevealFile={(filePath) => void runOperation(() => api.revealStrategyInExplorer(filePath))}
                onSetNotes={(strategyId, notes) => notesMutation.mutate({ strategyId, notes })}
                selectMode={selectMode}
                selectedIds={selectedIds}
                onToggleSelect={toggleSelect}
                onOpenDetail={setSelectedStrategyId}
              />
            )}
          </main>
          {selectedItem && (
            <StrategyDetailPanel
              item={selectedItem}
              onClose={() => setSelectedStrategyId(null)}
              onSetStatus={(strategyId, status) =>
                statusMutation.mutate({ strategyId, status })
              }
              onAddTag={(strategyId, name) => addTagMutation.mutate({ strategyId, name })}
              onRemoveTag={(strategyId, name) => removeTagMutation.mutate({ strategyId, name })}
              onSetNotes={(strategyId, notes) => notesMutation.mutate({ strategyId, notes })}
              onOpenFile={(filePath) => void runOperation(() => api.openStrategyFile(filePath))}
              onRevealFile={(filePath) => void runOperation(() => api.revealStrategyInExplorer(filePath))}
            />
          )}
          {selectedBacktestId != null && (
            <BacktestDetailPanel
              resultId={selectedBacktestId}
              strategies={items}
              projects={projectsQuery.data ?? []}
              onClose={() => setSelectedBacktestId(null)}
              onSetVerdict={(id, verdict) => backtestVerdictMutation.mutate({ id, verdict })}
              onSetNotes={(id, notes) => backtestNotesMutation.mutate({ id, notes })}
              onLinkStrategy={(id, strategyId) =>
                linkBacktestStrategyMutation.mutate({ id, strategyId })
              }
              onLinkProject={(id, customProjectId) =>
                linkBacktestProjectMutation.mutate({ id, customProjectId })
              }
              onMark={(id, metricKey, isGood) =>
                markBacktestMetricMutation.mutate({ id, metricKey, isGood })
              }
              onAddTag={(id, name) => addBacktestTagMutation.mutate({ id, name })}
              onRemoveTag={(id, name) => removeBacktestTagMutation.mutate({ id, name })}
              onRemove={(id) => removeBacktestMutation.mutate(id)}
            />
          )}
          {selectedProjectId != null && (
            <ProjectDetailPanel
              projectId={selectedProjectId}
              onClose={() => setSelectedProjectId(null)}
              onRestore={(projectId, versionId) =>
                restoreVersionMutation.mutate({ projectId, versionId })
              }
              onDuplicate={(projectId) => duplicateProjectMutation.mutate(projectId)}
              onOpenFile={(filePath) => void runOperation(() => api.openCustomProjectFile(filePath))}
              onRevealFile={(filePath) => void runOperation(() => api.revealCustomProjectFile(filePath))}
              onNotesChange={(projectId, notes) => projectNotesMutation.mutate({ projectId, notes })}
              onRemove={(projectId) => removeProjectMutation.mutate(projectId)}
              onToggleFavorite={(projectId, favorite) =>
                favoriteProjectMutation.mutate({ id: projectId, favorite })
              }
              onAddTag={(projectId, name) => addProjectTagMutation.mutate({ id: projectId, name })}
              onRemoveTag={(projectId, name) =>
                removeProjectTagMutation.mutate({ id: projectId, name })
              }
            />
          )}
        </div>
      </div>
      <DragOverlay dropAnimation={null}>
        {activeDrag ? (
          <div className="opacity-80">
            <StrategyCard strategy={activeDrag} tags={[]} allTags={tags} />
          </div>
        ) : null}
      </DragOverlay>
      {settingsOpen && (
        <SettingsModal
          onClose={() => setSettingsOpen(false)}
          onExportBackup={exportBackup}
          onImportedConfig={invalidateAll}
        />
      )}
    </DndContext>
  );
}

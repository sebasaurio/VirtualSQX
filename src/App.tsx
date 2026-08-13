import { useMemo, useState } from "react";
import { DndContext, DragOverlay, PointerSensor, useSensor, useSensors } from "@dnd-kit/core";
import type { DragEndEvent, DragStartEvent } from "@dnd-kit/core";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Settings } from "lucide-react";
import { useDebouncedValue } from "./hooks/useDebouncedValue";
import { api } from "./lib/api";
import { useUiStore } from "./store/ui";
import { SearchBar } from "./components/SearchBar";
import { Sidebar } from "./components/Sidebar";
import { StrategyList } from "./components/StrategyList";
import { StrategyCard } from "./components/StrategyCard";
import type { Strategy, StrategyListItem, StrategyStatus, VirtualFolder } from "./types";

export default function App() {
  const queryClient = useQueryClient();
  const search = useUiStore((s) => s.search);
  const folderId = useUiStore((s) => s.folderId);
  const setFolderId = useUiStore((s) => s.setFolderId);
  const debouncedSearch = useDebouncedValue(search);
  const [scanningId, setScanningId] = useState<number | null>(null);
  const [activeDrag, setActiveDrag] = useState<Strategy | null>(null);

  const sensors = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 5 } }));

  const virtualFoldersQuery = useQuery({
    queryKey: ["virtual_folders"],
    queryFn: api.listVirtualFolders,
  });

  const sourceFoldersQuery = useQuery({
    queryKey: ["source_folders"],
    queryFn: api.listSourceFolders,
  });

  const strategiesQuery = useQuery({
    queryKey: ["strategies", folderId, debouncedSearch],
    queryFn: () =>
      api.listStrategies({ folderId, search: debouncedSearch }),
  });

  const invalidateAll = () => {
    queryClient.invalidateQueries({ queryKey: ["strategies"] });
    queryClient.invalidateQueries({ queryKey: ["virtual_folders"] });
    queryClient.invalidateQueries({ queryKey: ["source_folders"] });
  };

  const addFolderMutation = useMutation({
    mutationFn: async () => {
      const path = await api.pickFolder();
      if (!path) return null;
      return api.addSourceFolder(path, false);
    },
    onSuccess: (folder) => {
      if (!folder) return;
      queryClient.invalidateQueries({ queryKey: ["source_folders"] });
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

  const moveMutation = useMutation({
    mutationFn: ({ strategyId, to }: { strategyId: number; to: number | null }) =>
      api.moveStrategyToFolder(strategyId, to),
    onSuccess: invalidateAll,
  });

  const statusMutation = useMutation({
    mutationFn: ({ strategyId, status }: { strategyId: number; status: StrategyStatus }) =>
      api.setStrategyStatus(strategyId, status),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ["strategies"] }),
  });

  const handleDragStart = (event: DragStartEvent) => {
    const strategy = event.active.data.current?.strategy as Strategy | undefined;
    setActiveDrag(strategy ?? null);
  };

  const handleDragEnd = (event: DragEndEvent) => {
    setActiveDrag(null);
    const strategyId = event.active.data.current?.strategyId as number | undefined;
    const to = event.over?.data.current?.folderId as number | null | undefined;
    if (strategyId == null || to === undefined) return;
    moveMutation.mutate({ strategyId, to });
  };

  const folders: VirtualFolder[] = virtualFoldersQuery.data ?? [];
  const folderName = useMemo(() => {
    if (folderId === null) return "Unorganized";
    return folders.find((f) => f.id === folderId)?.name ?? "Carpeta";
  }, [folders, folderId]);

  const items: StrategyListItem[] = strategiesQuery.data ?? [];

  return (
    <DndContext
      sensors={sensors}
      onDragStart={handleDragStart}
      onDragEnd={handleDragEnd}
      onDragCancel={() => setActiveDrag(null)}
    >
      <div className="flex h-screen flex-col bg-surface text-foreground">
        <header className="flex h-12 shrink-0 items-center gap-4 border-b border-border px-4">
          <div className="font-semibold tracking-tight">SQX Organizer</div>
          <div className="flex-1" />
          <SearchBar />
          <button className="rounded-md p-1.5 text-muted transition hover:text-accent" title="Configuración">
            <Settings className="h-4 w-4" />
          </button>
        </header>

        <div className="flex min-h-0 flex-1">
          <Sidebar
            folders={folders}
            sourceFolders={sourceFoldersQuery.data ?? []}
            selectedFolderId={folderId}
            onSelectFolder={setFolderId}
            onCreateFolder={(name, parentId) =>
              api.createVirtualFolder(name, parentId).then(() => invalidateAll())
            }
            onRenameFolder={(folderId, newName) =>
              api.renameVirtualFolder(folderId, newName).then(() => invalidateAll())
            }
            onDeleteFolder={(folderId) =>
              api.deleteVirtualFolder(folderId).then(() => {
                if (useUiStore.getState().folderId === folderId) setFolderId(null);
                invalidateAll();
              })
            }
            onAddSourceFolder={addFolderMutation.mutateAsync}
            onScan={scanMutation.mutate}
            scanningId={scanningId}
          />

          <main className="min-w-0 flex-1 overflow-y-auto p-4">
            {strategiesQuery.isError && (
              <div className="mb-3 rounded-md border border-red-400/40 bg-red-400/10 px-3 py-2 text-sm text-red-400">
                {(strategiesQuery.error as Error).message}
              </div>
            )}
            <header className="mb-3 flex items-baseline justify-between">
              <h2 className="text-sm font-semibold">
                {folderName}
                {debouncedSearch && (
                  <span className="ml-2 font-normal text-muted">— «{debouncedSearch}»</span>
                )}
              </h2>
              <span className="text-xs text-muted">
                {strategiesQuery.data?.length ?? "…"} estrategias
              </span>
            </header>
            <StrategyList
              items={items}
              isLoading={strategiesQuery.isLoading}
              search={debouncedSearch}
              onSetStatus={(strategyId, status) =>
                statusMutation.mutate({ strategyId, status })
              }
            />
          </main>
        </div>
      </div>
      <DragOverlay dropAnimation={null}>
        {activeDrag ? (
          <div className="opacity-80">
            <StrategyCard strategy={activeDrag} />
          </div>
        ) : null}
      </DragOverlay>
    </DndContext>
  );
}

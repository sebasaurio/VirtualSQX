import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Settings } from "lucide-react";
import { useDebouncedValue } from "./hooks/useDebouncedValue";
import { api } from "./lib/api";
import { useUiStore } from "./store/ui";
import { SearchBar } from "./components/SearchBar";
import { Sidebar } from "./components/Sidebar";
import { StrategyList } from "./components/StrategyList";

export default function App() {
  const queryClient = useQueryClient();
  const search = useUiStore((s) => s.search);
  const status = useUiStore((s) => s.status);
  const debouncedSearch = useDebouncedValue(search);
  const [scanningId, setScanningId] = useState<number | null>(null);

  const foldersQuery = useQuery({
    queryKey: ["source_folders"],
    queryFn: api.listSourceFolders,
  });

  const strategiesQuery = useQuery({
    queryKey: ["strategies", status, debouncedSearch],
    queryFn: () =>
      api.listStrategies({
        status: status === "ALL" ? undefined : status ?? undefined,
        search: debouncedSearch,
      }),
    enabled: status !== null,
  });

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
    mutationFn: async (folderId: number) => {
      setScanningId(folderId);
      try {
        return await api.scanSourceFolder(folderId);
      } finally {
        setScanningId(null);
      }
    },
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["source_folders"] });
      queryClient.invalidateQueries({ queryKey: ["strategies"] });
    },
  });

  return (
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
          folders={foldersQuery.data ?? []}
          onAddFolder={addFolderMutation.mutateAsync}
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
              {status === "ALL" ? "Todas" : "Unorganized"}
              {search && (
                <span className="ml-2 font-normal text-muted">— «{search}»</span>
              )}
            </h2>
            <span className="text-xs text-muted">
              {strategiesQuery.data?.length ?? "…"} estrategias
            </span>
          </header>
          <StrategyList
            strategies={strategiesQuery.data ?? []}
            isLoading={strategiesQuery.isLoading}
            search={debouncedSearch}
          />
        </main>
      </div>
    </div>
  );
}
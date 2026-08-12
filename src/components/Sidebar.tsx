import { FolderOpen, Inbox, Plus, RefreshCw } from "lucide-react";
import { useQueryClient } from "@tanstack/react-query";
import type { SourceFolder } from "../types";

function formatRelative(ts: number | null): string {
  if (!ts) return "nunca";
  const secs = Math.max(0, Math.floor(Date.now() / 1000 - ts));
  if (secs < 60) return "hace <1m";
  if (secs < 3600) return `hace ${Math.floor(secs / 60)}m`;
  if (secs < 86400) return `hace ${Math.floor(secs / 3600)}h`;
  return `hace ${Math.floor(secs / 86400)}d`;
}

interface SourceFolderListItemProps {
  folder: SourceFolder;
  onScan: (id: number) => void;
  scanning: boolean;
}

function SourceFolderListItem({ folder, onScan, scanning }: SourceFolderListItemProps) {
  return (
    <li className="group rounded-md px-2 py-1.5 text-sm text-foreground/80 hover:bg-surface-2">
      <div className="flex items-center gap-2">
        <FolderOpen className="h-3.5 w-3.5 shrink-0 text-muted" />
        <span className="truncate font-medium">{folder.name}</span>
      </div>
      <div className="mt-0.5 flex items-center justify-between gap-2 pl-5.5">
        <span className="truncate text-xs text-muted" title={folder.path}>
          {folder.path}
        </span>
        <button
          className="shrink-0 rounded p-1 text-muted opacity-0 transition hover:text-accent group-hover:opacity-100 disabled:opacity-30"
          title="Escanear carpeta"
          disabled={scanning}
          onClick={() => onScan(folder.id)}
        >
          {scanning ? <RefreshCw className="h-3.5 w-3.5 animate-spin" /> : <RefreshCw className="h-3.5 w-3.5" />}
        </button>
      </div>
      <div className="pl-5.5 text-xs text-muted/70">Último scan: {formatRelative(folder.last_scan_at)}</div>
    </li>
  );
}

interface SidebarProps {
  folders: SourceFolder[];
  onAddFolder: () => Promise<unknown>;
  onScan: (id: number) => void;
  scanningId: number | null;
}

export function Sidebar({ folders, onAddFolder, onScan, scanningId }: SidebarProps) {
  const queryClient = useQueryClient();

  return (
    <aside className="flex w-64 shrink-0 flex-col border-r border-border bg-surface">
      <nav className="flex-1 overflow-y-auto p-3">
        <div className="mb-1 flex items-center gap-2 rounded-md bg-surface-2 px-2 py-1.5 text-sm font-medium text-foreground">
          <Inbox className="h-4 w-4 text-accent" />
          <span>Unorganized</span>
        </div>

        <div className="mt-4 mb-1 flex items-center justify-between px-1">
          <span className="text-xs font-semibold uppercase tracking-wide text-muted">
            Carpetas fuente
          </span>
          <button
            className="rounded p-1 text-muted transition hover:text-accent"
            title="Añadir carpeta SQX"
            onClick={onAddFolder}
          >
            <Plus className="h-4 w-4" />
          </button>
        </div>

        {folders.length === 0 ? (
          <p className="px-1.5 py-2 text-xs leading-relaxed text-muted">
            Sin carpetas. Añade la carpeta donde SQX genera las estrategias.
          </p>
        ) : (
          <ul className="space-y-1">
            {folders.map((folder) => (
              <SourceFolderListItem
                key={folder.id}
                folder={folder}
                onScan={onScan}
                scanning={scanningId === folder.id}
              />
            ))}
          </ul>
        )}
      </nav>

      <div className="border-t border-border p-3">
        <button
          onClick={() => queryClient.invalidateQueries()}
          className="w-full rounded-md border border-border px-3 py-1.5 text-xs font-medium text-muted transition hover:border-accent hover:text-accent"
        >
          Refrescar biblioteca
        </button>
      </div>
    </aside>
  );
}
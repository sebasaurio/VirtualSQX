import { SquareCheck, X } from "lucide-react";
import type { Collection, StrategyStatus, VirtualFolder } from "../types";
import { STATUS_META } from "./StatusFilter";

const STATUS_ORDER: StrategyStatus[] = [
  "UNORGANIZED",
  "CANDIDATE",
  "REVIEWING",
  "VALIDATED",
  "REJECTED",
  "ARCHIVED",
];

interface SelectionToolbarProps {
  count: number;
  folders: VirtualFolder[];
  collections: Collection[];
  onToggleSelectMode: () => void;
  onClear: () => void;
  onSetStatus: (status: StrategyStatus) => void;
  onMoveToFolder: (folderId: number | null) => void;
  onAddToCollection: (collectionId: number) => void;
  statusDisabled?: boolean;
  moveDisabled?: boolean;
}

export function SelectionToolbar({
  count,
  folders,
  collections,
  onToggleSelectMode,
  onClear,
  onSetStatus,
  onMoveToFolder,
  onAddToCollection,
  statusDisabled,
  moveDisabled,
}: SelectionToolbarProps) {
  return (
    <div className="flex items-center gap-2 border-b border-border bg-surface-2/60 px-4 py-2">
      <button
        onClick={onToggleSelectMode}
        className={`flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium transition ${
          count > 0
            ? "bg-accent/15 text-accent hover:bg-accent/25"
            : "text-muted hover:text-accent"
        }`}
      >
        {count > 0 ? <SquareCheck className="h-3.5 w-3.5" /> : <X className="h-3.5 w-3.5" />}
        {count > 0 ? `${count} seleccionadas` : "Salir de selección"}
      </button>
      {count > 0 && (
        <>
          <div className="h-4 w-px bg-border" />
          <div className="flex items-center gap-2">
            <span className="text-xs text-muted">Estado:</span>
            <select
              className="rounded-md border border-border bg-surface-2 px-2 py-1 text-xs text-foreground outline-none focus:border-accent"
              value=""
              disabled={statusDisabled}
              onChange={(e) => {
                const s = e.target.value as StrategyStatus;
                if (s) onSetStatus(s);
              }}
            >
              <option value="">—</option>
              {STATUS_ORDER.map((s) => (
                <option key={s} value={s}>
                  {STATUS_META[s].label}
                </option>
              ))}
            </select>
          </div>
          <div className="flex items-center gap-2">
            <span className="text-xs text-muted">Mover a:</span>
            <select
              className="rounded-md border border-border bg-surface-2 px-2 py-1 text-xs text-foreground outline-none focus:border-accent"
              value=""
              disabled={moveDisabled}
              onChange={(e) => {
                const v = e.target.value;
                onMoveToFolder(v === "unorg" ? null : Number(v));
              }}
            >
              <option value="">—</option>
              <option value="unorg">Unorganized</option>
              {folders.map((f) => (
                <option key={f.id} value={f.id}>
                  {f.name}
                </option>
              ))}
            </select>
          </div>
          <div className="flex items-center gap-2">
            <span className="text-xs text-muted">Colección:</span>
            <select
              className="rounded-md border border-border bg-surface-2 px-2 py-1 text-xs text-foreground outline-none focus:border-accent"
              value=""
              disabled={collections.length === 0}
              onChange={(e) => {
                const v = Number(e.target.value);
                if (v) onAddToCollection(v);
              }}
            >
              <option value="">—</option>
              {collections.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.name}
                </option>
              ))}
            </select>
          </div>
          <button
            onClick={onClear}
            className="ml-auto flex items-center gap-1 rounded-md px-2 py-1 text-xs text-muted transition hover:text-foreground"
          >
            <X className="h-3.5 w-3.5" />
            Limpiar
          </button>
        </>
      )}
    </div>
  );
}
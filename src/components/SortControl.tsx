import { ArrowDownAZ, ArrowUpAZ, ArrowDownWideNarrow } from "lucide-react";
import type { SortDir, SortKey } from "../types";

export const SORT_LABELS: Record<SortKey, string> = {
  name: "Nombre",
  symbol: "Símbolo",
  timeframe: "Timeframe",
  status: "Estado",
  created_at: "Fecha de creación",
  last_seen_at: "Última vista",
  file_size: "Tamaño",
};

interface SortControlProps {
  sortBy: SortKey;
  sortDir: SortDir;
  onChange: (key: SortKey, dir: SortDir) => void;
}

export function SortControl({ sortBy, sortDir, onChange }: SortControlProps) {
  return (
    <div className="flex items-center gap-1">
      <select
        value={sortBy}
        onChange={(e) => onChange(e.target.value as SortKey, sortDir)}
        className="rounded-md border border-border bg-surface-2 px-2 py-1 text-xs text-muted outline-none focus:border-accent"
        title="Ordenar por"
      >
        {(Object.keys(SORT_LABELS) as SortKey[]).map((k) => (
          <option key={k} value={k}>
            {SORT_LABELS[k]}
          </option>
        ))}
      </select>
      <button
        onClick={() => onChange(sortBy, sortDir === "asc" ? "desc" : "asc")}
        className="rounded-md p-1 text-muted transition hover:text-accent"
        title={sortDir === "asc" ? "Ascendente" : "Descendente"}
      >
        {sortDir === "asc" ? (
          <ArrowUpAZ className="h-4 w-4" />
        ) : (
          <ArrowDownAZ className="h-4 w-4" />
        )}
      </button>
      {sortBy === "file_size" && <ArrowDownWideNarrow className="h-3.5 w-3.5 text-muted" />}
    </div>
  );
}
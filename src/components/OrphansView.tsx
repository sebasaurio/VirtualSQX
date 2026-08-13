import { FileX, Trash2 } from "lucide-react";
import type { StrategyListItem } from "../types";

interface OrphansViewProps {
  items: StrategyListItem[];
  onRemove: (strategyId: number) => void;
}

export function OrphansView({ items, onRemove }: OrphansViewProps) {
  if (items.length === 0) {
    return (
      <div className="flex flex-col items-center gap-3 py-16 text-center">
        <FileX className="h-10 w-10 text-muted/40" />
        <p className="text-sm text-muted">
          Sin huérfanos. Aquí aparecerían registros cuyo archivo ya no existe en disco.
        </p>
      </div>
    );
  }

  return (
    <div className="space-y-1.5">
      {items.map((item) => (
        <div
          key={item.strategy.id}
          className="flex items-center gap-3 rounded-lg border border-border bg-surface-2/60 px-3 py-2"
        >
          <FileX className="h-4 w-4 shrink-0 text-muted" />
          <div className="min-w-0 flex-1">
            <div className="truncate text-sm">{item.strategy.display_name}</div>
            <div className="truncate font-mono text-xs text-muted">
              {item.strategy.file_path}
            </div>
          </div>
          <button
            onClick={() => {
              if (window.confirm(`¿Quitar «${item.strategy.display_name}» de la biblioteca?`)) {
                onRemove(item.strategy.id);
              }
            }}
            className="flex shrink-0 items-center gap-1 rounded-md border border-border px-2 py-1 text-xs text-muted transition hover:border-red-400/50 hover:text-red-400"
            title="Quitar de la biblioteca (no borra el archivo)"
          >
            <Trash2 className="h-3 w-3" />
            Quitar
          </button>
        </div>
      ))}
    </div>
  );
}
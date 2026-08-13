import { Inbox } from "lucide-react";
import type { StrategyListItem, StrategyStatus, Tag } from "../types";
import { StrategyCard } from "./StrategyCard";
import { StrategyListRow } from "./StrategyListRow";

interface StrategyListProps {
  items: StrategyListItem[];
  tags: Tag[];
  isLoading: boolean;
  search: string;
  /** Vista compacta (filas en columnas) en lugar de tarjetas. */
  compact?: boolean;
  onSetStatus?: (strategyId: number, status: StrategyStatus) => void;
  onRemoveFromCollection?: (strategyId: number) => void;
  onAddTag?: (strategyId: number, name: string) => void;
  onRemoveTag?: (strategyId: number, name: string) => void;
  onOpenFile?: (filePath: string) => void;
  onRevealFile?: (filePath: string) => void;
  onSetNotes?: (strategyId: number, notes: string) => void;
  onOpenDetail?: (strategyId: number) => void;
  selectMode?: boolean;
  selectedIds?: Set<number>;
  onToggleSelect?: (strategyId: number) => void;
}

export function StrategyList({
  items,
  tags,
  isLoading,
  search,
  compact,
  onSetStatus,
  onRemoveFromCollection,
  onAddTag,
  onRemoveTag,
  onOpenFile,
  onRevealFile,
  onSetNotes,
  onOpenDetail,
  selectMode,
  selectedIds,
  onToggleSelect,
}: StrategyListProps) {
  if (isLoading) {
    return <p className="px-1 py-6 text-sm text-muted">Cargando biblioteca…</p>;
  }

  if (items.length === 0) {
    return (
      <div className="flex flex-col items-center gap-3 py-16 text-center">
        <Inbox className="h-10 w-10 text-muted/40" />
        <p className="text-sm text-muted">
          {search
            ? "Sin resultados para la búsqueda."
            : "No hay estrategias aquí. Arrastra estrategias desde otra carpeta."}
        </p>
      </div>
    );
  }

  return (
    <div className="space-y-1.5">
      {items.map((item) => {
        const common = {
          key: item.strategy.id,
          strategy: item.strategy,
          tags: item.tags,
          onSetStatus: onSetStatus
            ? (status: StrategyStatus) => onSetStatus(item.strategy.id, status)
            : undefined,
          onOpenFile: onOpenFile ? () => onOpenFile(item.strategy.file_path) : undefined,
          onRevealFile: onRevealFile
            ? () => onRevealFile(item.strategy.file_path)
            : undefined,
          onOpenDetail: onOpenDetail
            ? () => onOpenDetail(item.strategy.id)
            : undefined,
          selectMode,
          selected: selectedIds?.has(item.strategy.id),
          onToggleSelect: onToggleSelect
            ? () => onToggleSelect(item.strategy.id)
            : undefined,
        };
        if (compact) {
          return <StrategyListRow {...common} />;
        }
        return (
          <StrategyCard
            {...common}
            allTags={tags}
            onRemoveFromCollection={
              onRemoveFromCollection
                ? () => onRemoveFromCollection(item.strategy.id)
                : undefined
            }
            onAddTag={onAddTag ? (name) => onAddTag(item.strategy.id, name) : undefined}
            onRemoveTag={
              onRemoveTag ? (name) => onRemoveTag(item.strategy.id, name) : undefined
            }
            onSetNotes={
              onSetNotes ? (notes) => onSetNotes(item.strategy.id, notes) : undefined
            }
          />
        );
      })}
    </div>
  );
}
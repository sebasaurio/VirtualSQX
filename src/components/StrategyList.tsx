import { Inbox } from "lucide-react";
import type { StrategyListItem, StrategyStatus } from "../types";
import { StrategyCard } from "./StrategyCard";

interface StrategyListProps {
  items: StrategyListItem[];
  isLoading: boolean;
  search: string;
  onSetStatus?: (strategyId: number, status: StrategyStatus) => void;
  onRemoveFromCollection?: (strategyId: number) => void;
}

export function StrategyList({
  items,
  isLoading,
  search,
  onSetStatus,
  onRemoveFromCollection,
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
      {items.map((item) => (
        <StrategyCard
          key={item.strategy.id}
          strategy={item.strategy}
          onSetStatus={
            onSetStatus
              ? (status) => onSetStatus(item.strategy.id, status)
              : undefined
          }
          onRemoveFromCollection={
            onRemoveFromCollection
              ? () => onRemoveFromCollection(item.strategy.id)
              : undefined
          }
        />
      ))}
    </div>
  );
}
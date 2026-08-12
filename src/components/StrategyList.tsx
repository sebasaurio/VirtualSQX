import { Inbox } from "lucide-react";
import type { Strategy } from "../types";
import { StrategyCard } from "./StrategyCard";

interface StrategyListProps {
  strategies: Strategy[];
  isLoading: boolean;
  search: string;
}

export function StrategyList({ strategies, isLoading, search }: StrategyListProps) {
  if (isLoading) {
    return <p className="px-1 py-6 text-sm text-muted">Cargando biblioteca…</p>;
  }

  if (strategies.length === 0) {
    return (
      <div className="flex flex-col items-center gap-3 py-16 text-center">
        <Inbox className="h-10 w-10 text-muted/40" />
        <p className="text-sm text-muted">
          {search
            ? "Sin resultados para la búsqueda."
            : "No hay estrategias. Añade una carpeta fuente y escanéala."}
        </p>
      </div>
    );
  }

  return (
    <div className="space-y-1.5">
      {strategies.map((strategy) => (
        <StrategyCard key={strategy.id} strategy={strategy} />
      ))}
    </div>
  );
}
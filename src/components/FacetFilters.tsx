import { X } from "lucide-react";
import type { LibraryFacets } from "../types";

interface FacetFiltersProps {
  facets: LibraryFacets | undefined;
  instrument: string | null;
  broker: string | null;
  onInstrument: (v: string | null) => void;
  onBroker: (v: string | null) => void;
}

const selectClass =
  "rounded-md border border-border bg-surface-2 px-2 py-1 text-xs text-foreground outline-none transition focus:border-accent/50";

export function FacetFilters({
  facets,
  instrument,
  broker,
  onInstrument,
  onBroker,
}: FacetFiltersProps) {
  const active = instrument != null || broker != null;
  return (
    <div className="flex items-center gap-2">
      <select
        className={selectClass}
        value={instrument ?? ""}
        onChange={(e) => onInstrument(e.target.value || null)}
        title="Filtrar por instrumento"
      >
        <option value="">Instrumento: todos</option>
        {(facets?.instruments ?? []).map((v) => (
          <option key={v} value={v}>
            {v}
          </option>
        ))}
      </select>
      <select
        className={selectClass}
        value={broker ?? ""}
        onChange={(e) => onBroker(e.target.value || null)}
        title="Filtrar por broker"
      >
        <option value="">Broker: todos</option>
        {(facets?.brokers ?? []).map((v) => (
          <option key={v} value={v}>
            {v}
          </option>
        ))}
      </select>
      {active && (
        <button
          className="flex items-center gap-1 rounded-md px-2 py-1 text-xs text-muted transition hover:bg-surface-2 hover:text-foreground"
          onClick={() => {
            onInstrument(null);
            onBroker(null);
          }}
          title="Quitar filtros"
        >
          <X className="h-3 w-3" />
          Quitar
        </button>
      )}
    </div>
  );
}
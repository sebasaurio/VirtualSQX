import { X } from "lucide-react";
import type { LibraryStats, StrategyStatus } from "../types";

export const STATUS_META: Record<StrategyStatus, { label: string; dot: string }> = {
  UNORGANIZED: { label: "Sin organizar", dot: "bg-zinc-400" },
  CANDIDATE: { label: "Candidata", dot: "bg-sky-400" },
  REVIEWING: { label: "En revisión", dot: "bg-amber-400" },
  VALIDATED: { label: "Validada", dot: "bg-emerald-400" },
  REJECTED: { label: "Descartada", dot: "bg-rose-400" },
  ARCHIVED: { label: "Archivada", dot: "bg-slate-500" },
};

export const STATUS_ORDER: StrategyStatus[] = [
  "UNORGANIZED",
  "CANDIDATE",
  "REVIEWING",
  "VALIDATED",
  "REJECTED",
  "ARCHIVED",
];

interface StatusFilterProps {
  selected: StrategyStatus | null;
  onChange: (status: StrategyStatus | null) => void;
  counts?: LibraryStats;
}

export function StatusFilter({ selected, onChange, counts }: StatusFilterProps) {
  const countFor = (status: StrategyStatus): number =>
    counts?.by_status.find((c) => c.status === status)?.count ?? 0;

  return (
    <div className="flex flex-wrap items-center gap-1.5">
      <button
        onClick={() => onChange(null)}
        className={`rounded-full border px-2.5 py-0.5 text-xs font-medium transition ${
          selected === null
            ? "border-accent bg-accent/10 text-accent"
            : "border-border text-muted hover:border-accent/50 hover:text-accent"
        }`}
      >
        Todas ({counts?.total ?? "…"})
      </button>
      {STATUS_ORDER.map((status) => {
        const meta = STATUS_META[status];
        const active = selected === status;
        return (
          <button
            key={status}
            onClick={() => onChange(active ? null : status)}
            className={`flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-xs font-medium transition ${
              active
                ? "border-accent bg-accent/10 text-accent"
                : "border-border text-muted hover:border-accent/50 hover:text-accent"
            }`}
            title={meta.label}
          >
            <span className={`h-1.5 w-1.5 rounded-full ${meta.dot}`} />
            {meta.label} ({countFor(status)})
          </button>
        );
      })}
      {selected && (
        <button
          onClick={() => onChange(null)}
          className="rounded-full p-1 text-muted transition hover:text-foreground"
          title="Quitar filtro de estado"
        >
          <X className="h-3 w-3" />
        </button>
      )}
    </div>
  );
}
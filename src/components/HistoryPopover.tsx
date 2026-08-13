import { useQuery } from "@tanstack/react-query";
import { Clock, History as HistoryIcon, X } from "lucide-react";
import { useState } from "react";
import { api } from "../lib/api";
import type { StrategyHistoryEntry } from "../types";

function formatTime(ts: number): string {
  const secs = Math.max(0, Math.floor(Date.now() / 1000 - ts));
  if (secs < 60) return "hace <1m";
  if (secs < 3600) return `hace ${Math.floor(secs / 60)}m`;
  if (secs < 86400) return `hace ${Math.floor(secs / 3600)}h`;
  if (secs < 86400 * 7) return `hace ${Math.floor(secs / 86400)}d`;
  const d = new Date(ts * 1000);
  return `${d.toLocaleDateString("es")} ${d.toLocaleTimeString("es", {
    hour: "2-digit",
    minute: "2-digit",
  })}`;
}

function label(entry: StrategyHistoryEntry): { text: string; tone: string } {
  const detail = entry.detail;
  switch (entry.action) {
    case "status":
      return { text: `Estado → ${detail ?? ""}`, tone: "text-accent" };
    case "folder":
      return { text: `Movida a carpeta: ${detail ?? ""}`, tone: "text-foreground/80" };
    case "collection_add":
      return { text: `Añadida a colección: ${detail ?? ""}`, tone: "text-yellow-400/80" };
    case "collection_remove":
      return { text: `Quitada de colección: ${detail ?? ""}`, tone: "text-yellow-400/80" };
    case "tag_add":
      return { text: `Tag añadido: #${detail ?? ""}`, tone: "text-accent" };
    case "tag_remove":
      return { text: `Tag quitado: #${detail ?? ""}`, tone: "text-muted" };
    case "notes":
      return { text: "Notas actualizadas", tone: "text-muted" };
    case "seen":
      return { text: "Abierta en SQX", tone: "text-muted" };
    default:
      return { text: entry.action, tone: "text-muted" };
  }
}

interface HistoryButtonProps {
  strategyId: number;
}

export function HistoryButton({ strategyId }: HistoryButtonProps) {
  const [open, setOpen] = useState(false);

  const history = useQuery({
    queryKey: ["history", strategyId],
    queryFn: () => api.listStrategyHistory(strategyId),
    enabled: open,
  });

  return (
    <div className="relative">
      <button
        className="rounded p-0.5 text-muted transition hover:text-accent"
        title="Historial de la estrategia"
        onClick={() => setOpen((o) => !o)}
      >
        <HistoryIcon className="h-3.5 w-3.5" />
      </button>

      {open && (
        <>
          <div className="fixed inset-0 z-10" onClick={() => setOpen(false)} />
          <div className="absolute right-0 top-7 z-20 w-72 rounded-md border border-border bg-surface-2 p-2 shadow-lg">
            <div className="mb-1.5 flex items-center justify-between">
              <span className="flex items-center gap-1.5 text-xs font-semibold text-foreground">
                <Clock className="h-3.5 w-3.5 text-muted" />
                Historial
              </span>
              <button
                className="rounded p-0.5 text-muted transition hover:text-foreground"
                onClick={() => setOpen(false)}
              >
                <X className="h-3.5 w-3.5" />
              </button>
            </div>
            <div className="max-h-60 overflow-y-auto">
              {history.isLoading ? (
                <p className="px-1 py-2 text-xs text-muted">Cargando…</p>
              ) : history.data && history.data.length > 0 ? (
                <ul className="space-y-1">
                  {history.data.map((entry) => {
                    const { text, tone } = label(entry);
                    return (
                      <li
                        key={entry.id}
                        className="flex items-start justify-between gap-2 rounded px-1.5 py-1 text-xs"
                      >
                        <span className={`min-w-0 break-words ${tone}`}>{text}</span>
                        <span className="shrink-0 text-[10px] text-muted/70">
                          {formatTime(entry.created_at)}
                        </span>
                      </li>
                    );
                  })}
                </ul>
              ) : (
                <p className="px-1 py-2 text-xs text-muted">Sin eventos registrados.</p>
              )}
            </div>
          </div>
        </>
      )}
    </div>
  );
}

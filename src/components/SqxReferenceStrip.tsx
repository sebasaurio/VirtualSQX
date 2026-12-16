import { FlaskConical } from "lucide-react";
import type { SqxStrategyReference } from "../types";

interface SqxReferenceStripProps {
  strategies: SqxStrategyReference[];
}

function fmtFitness(n: number | null | undefined): string {
  if (n == null || !isFinite(n)) return "—";
  return new Intl.NumberFormat("es", { maximumFractionDigits: 3 }).format(n);
}

/** Referencia SQX de las estrategias vinculadas: lo que SQX reportó en el
 * `.sqx` (fitness IS/FS/OOS + métricas), para comparar contra MetaTrader sin
 * necesidad de vincular ningún proyecto. */
export function SqxReferenceStrip({ strategies }: SqxReferenceStripProps) {
  if (strategies.length === 0) return null;

  return (
    <div className="rounded-md border border-accent/30 bg-accent/5 p-2">
      <div className="mb-1.5 flex items-center gap-1.5 px-1 text-xs font-semibold text-foreground">
        <FlaskConical className="h-3.5 w-3.5 text-accent" />
        Referencia SQX
        <span className="font-normal text-muted">
          (datos del .sqx · sin proyecto vinculado)
        </span>
      </div>
      <div className="grid grid-cols-1 gap-1.5 lg:grid-cols-2">
        {strategies.map((s) => {
          const rf = s.metrics.find((m) => m.key === "RECOVERY_FACTOR");
          const rest = s.metrics.filter((m) => m.key !== "RECOVERY_FACTOR");
          return (
            <div
              key={s.strategy_id}
              className="rounded-md border border-border bg-surface px-2.5 py-1.5"
            >
              <div className="truncate text-xs font-semibold text-accent">
                {s.strategy_name}
              </div>
              <div className="mt-0.5 flex flex-wrap gap-x-3 gap-y-0.5 text-xs text-foreground/90">
                <span title="Fitness que SQX reportó al generar la estrategia">
                  IS {fmtFitness(s.fitness_is)} · FS {fmtFitness(s.fitness_fs)} ·
                  OOS {fmtFitness(s.fitness_oos)}
                </span>
                {rf && (
                  <span title={`Recovery Factor SQX (${rf.raw})`}>
                    RF <strong>{rf.raw}</strong>
                  </span>
                )}
              </div>
              {rest.length > 0 && (
                <details className="mt-1">
                  <summary className="cursor-pointer text-[11px] text-muted hover:text-accent">
                    {rest.length} métricas SQX más
                  </summary>
                  <dl className="mt-1 grid grid-cols-2 gap-x-3 text-[11px] text-foreground/80 sm:grid-cols-3">
                    {rest.map((m) => (
                      <div key={m.key} className="flex justify-between gap-1">
                        <dt className="truncate text-muted" title={m.key}>
                          {m.label}
                        </dt>
                        <dd className="shrink-0 tabular-nums" title={m.key}>
                          {m.raw}
                        </dd>
                      </div>
                    ))}
                  </dl>
                </details>
              )}
            </div>
          );
        })}
      </div>
    </div>
  );
}

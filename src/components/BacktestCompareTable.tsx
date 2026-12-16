import { useState } from "react";
import { Check, Target, ThumbsDown, ThumbsUp, X } from "lucide-react";
import type {
  BacktestComparison,
  BacktestTarget,
  ComparisonRow,
} from "../types";

interface BacktestCompareTableProps {
  comparison: BacktestComparison | undefined;
  loading: boolean;
  onMark: (resultId: number, metricKey: string, isGood: boolean | null) => void;
  onSetTarget: (metricKey: string, operator: string, value: number) => void;
  onRemoveTarget: (metricKey: string) => void;
}

function fmt(n: number | null | undefined): string {
  if (n == null || !isFinite(n)) return "—";
  return new Intl.NumberFormat("es", {
    maximumFractionDigits: 2,
  }).format(n);
}

/** Fitness (0..1) de SQX con decimales cortos. */
function fmt2(n: number | null | undefined): string {
  if (n == null || !isFinite(n)) return "—";
  return new Intl.NumberFormat("es", {
    maximumFractionDigits: 3,
  }).format(n);
}

/** Muestra el objetivo de una métrica como texto (p.ej. "> 1.5"). */
function targetText(t: BacktestTarget | undefined): string | null {
  if (!t) return null;
  return `${t.operator} ${fmt(t.value)}`;
}

interface TargetEditorProps {
  row: ComparisonRow;
  target: BacktestTarget | undefined;
  onSet: (metricKey: string, operator: string, value: number) => void;
  onRemove: (metricKey: string) => void;
}

function TargetEditor({ row, target, onSet, onRemove }: TargetEditorProps) {
  const [editing, setEditing] = useState(false);
  const [op, setOp] = useState(target?.operator ?? ">");
  const [val, setVal] = useState(target ? String(target.value) : "");

  if (!editing) {
    const text = targetText(target);
    return (
      <div className="flex items-center justify-center gap-1">
        {text && (
          <button
            onClick={() => onRemove(row.metric_key)}
            className="text-xs text-muted underline decoration-dotted hover:text-red-400"
            title="Quitar objetivo"
          >
            {text}
          </button>
        )}
        <button
          onClick={() => {
            setOp(target?.operator ?? ">");
            setVal(target ? String(target.value) : "");
            setEditing(true);
          }}
          className="rounded p-0.5 text-muted transition hover:text-accent"
          title="Editar objetivo"
        >
          <Target className="h-3 w-3" />
        </button>
      </div>
    );
  }

  const commit = () => {
    const n = parseFloat(val.replace(",", "."));
    if (!isNaN(n)) onSet(row.metric_key, op, n);
    setEditing(false);
  };

  return (
    <div className="flex items-center justify-center gap-1">
      <select
        value={op}
        onChange={(e) => setOp(e.target.value)}
        className="w-12 rounded border border-border bg-surface-2 px-1 py-0.5 text-xs text-foreground"
      >
        <option value=">">&gt;</option>
        <option value=">=">&gt;=</option>
        <option value="<">&lt;</option>
        <option value="<=">&lt;=</option>
        <option value="==">=</option>
      </select>
      <input
        autoFocus
        value={val}
        onChange={(e) => setVal(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter") commit();
          if (e.key === "Escape") setEditing(false);
        }}
        className="w-20 rounded border border-border bg-surface-2 px-1.5 py-0.5 text-xs text-foreground"
      />
      <button
        onClick={commit}
        className="rounded p-0.5 text-green-500 hover:text-green-400"
        title="Guardar"
      >
        <Check className="h-3 w-3" />
      </button>
    </div>
  );
}

export function BacktestCompareTable({
  comparison,
  loading,
  onMark,
  onSetTarget,
  onRemoveTarget,
}: BacktestCompareTableProps) {
  if (loading && !comparison) {
    return <p className="py-8 text-center text-sm text-muted">Calculando comparativa…</p>;
  }
  if (!comparison || comparison.columns.length === 0) {
    return (
      <div className="rounded-md border border-dashed border-border p-6 text-center text-sm text-muted">
        Pulsa el icono de balanza de un reporte para añadirlo a la comparativa.
      </div>
    );
  }

  return (
    <div className="overflow-x-auto rounded-md border border-border">
      <table className="w-full border-collapse text-xs">
        <thead>
          <tr className="bg-surface-2">
            <th className="sticky left-0 border-b border-r border-border bg-surface-2 px-2 py-1.5 text-left font-semibold text-foreground">
              Métrica
            </th>
            {comparison.columns.map((col) => (
              <th
                key={col.result_id}
                className="min-w-[110px] border-b border-l border-border px-2 py-1.5 text-center font-semibold text-foreground"
              >
                <div className="truncate" title={col.label}>
                  {col.symbol ?? "?"}
                  {col.timeframe ? ` ${col.timeframe}` : ""}
                </div>
                <div className="mt-0.5 text-[10px] font-normal text-muted">
                  {col.strategy_name ?? col.project_name ?? "sin vínculo"}
                </div>
                {(col.fitness_is != null || col.fitness_oos != null) && (
                  <div
                    className="mt-0.5 text-[10px] font-normal text-accent"
                    title="Fitness que SQX reportó para la estrategia vinculada"
                  >
                    SQX
                    {col.fitness_is != null && ` IS ${fmt2(col.fitness_is)}`}
                    {col.fitness_fs != null && ` FS ${fmt2(col.fitness_fs)}`}
                    {col.fitness_oos != null && ` OOS ${fmt2(col.fitness_oos)}`}
                  </div>
                )}
              </th>
            ))}
            <th className="min-w-[120px] border-b border-l border-border px-2 py-1.5 text-center font-semibold text-foreground">
              Meta
            </th>
          </tr>
        </thead>
        <tbody>
          {comparison.rows.map((row) => {
            const target = comparison.targets.find((t) => t.metric_key === row.metric_key);
            return (
              <tr key={row.metric_key} className="odd:bg-surface">
                <td className="sticky left-0 border-r border-border bg-inherit px-2 py-1 font-medium text-foreground/90">
                  {row.label}
                </td>
                {row.cells.map((cell, i) => {
                  const isBest = row.best_index === i;
                  const bg = cell.is_good === true
                    ? "bg-green-500/10"
                    : cell.is_good === false
                      ? "bg-red-500/10"
                      : "bg-inherit";
                  return (
                    <td
                      key={i}
                      className={`border-l border-border px-1.5 py-1 text-right ${bg}`}
                    >
                      <div className="flex items-center justify-end gap-1">
                        {cell.meets_target != null &&
                          (cell.meets_target ? (
                            <Check
                              className="h-3 w-3 shrink-0 text-green-500"
                              aria-label="cumple objetivo"
                            />
                          ) : (
                            <X
                              className="h-3 w-3 shrink-0 text-red-500"
                              aria-label="no cumple objetivo"
                            />
                          ))}
                        {cell.meets_criterion != null &&
                          (cell.meets_criterion ? (
                            <Check
                              className="h-3 w-3 shrink-0 text-sky-400"
                              aria-label="cumple criterio SQX"
                            />
                          ) : (
                            <X
                              className="h-3 w-3 shrink-0 text-amber-400"
                              aria-label="no cumple criterio SQX"
                            />
                          ))}
                        <span
                          className={
                            isBest
                              ? "font-bold text-accent"
                              : "text-foreground/90"
                          }
                          title={cell.raw ?? undefined}
                        >
                          {fmt(cell.value)}
                          {isBest && <span className="ml-0.5 text-[9px] text-accent">★</span>}
                        </span>
                      </div>
                      <div className="mt-0.5 flex items-center justify-end gap-0.5">
                        <button
                          onClick={() => onMark(comparison.columns[i].result_id, row.metric_key, cell.is_good === true ? null : true)}
                          className={`rounded p-0.5 transition ${
                            cell.is_good === true
                              ? "text-green-500"
                              : "text-muted/40 hover:text-green-500"
                          }`}
                          title="Marcar como bueno"
                        >
                          <ThumbsUp className="h-3 w-3" />
                        </button>
                        <button
                          onClick={() => onMark(comparison.columns[i].result_id, row.metric_key, cell.is_good === false ? null : false)}
                          className={`rounded p-0.5 transition ${
                            cell.is_good === false
                              ? "text-red-500"
                              : "text-muted/40 hover:text-red-500"
                          }`}
                          title="Marcar como malo"
                        >
                          <ThumbsDown className="h-3 w-3" />
                        </button>
                      </div>
                    </td>
                  );
                })}
                <td className="border-l border-border px-1.5 py-1 text-center text-muted">
                  {row.sqx_criterion && (
                    <div
                      className="mb-1 truncate text-[11px] text-sky-400/90"
                      title={`Criterio SQX: ${row.sqx_criterion}`}
                    >
                      SQX: {row.sqx_criterion}
                    </div>
                  )}
                  <TargetEditor
                    row={row}
                    target={target}
                    onSet={onSetTarget}
                    onRemove={onRemoveTarget}
                  />
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
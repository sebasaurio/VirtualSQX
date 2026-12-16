import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import {
  Calendar,
  Check,
  FileText,
  Link2,
  Plus,
  ThumbsDown,
  ThumbsUp,
  Trash2,
  X,
} from "lucide-react";
import { api } from "../lib/api";
import {
  SOURCE_LABEL,
  VERDICT_LABEL,
  backtestMetricLabel,
  type BacktestMark,
  type ProjectListItem,
  type StrategyListItem,
  type Verdict,
} from "../types";

interface BacktestDetailPanelProps {
  resultId: number;
  strategies: StrategyListItem[];
  projects: ProjectListItem[];
  onClose: () => void;
  onSetVerdict: (id: number, verdict: Verdict) => void;
  onSetNotes: (id: number, notes: string) => void;
  onLinkStrategy: (id: number, strategyId: number | null) => void;
  onLinkProject: (id: number, projectId: number | null) => void;
  onMark: (id: number, metricKey: string, isGood: boolean | null) => void;
  onAddTag: (id: number, name: string) => void;
  onRemoveTag: (id: number, name: string) => void;
  onRemove: (id: number) => void;
}

function formatDate(ts: number): string {
  return new Date(ts * 1000).toLocaleString("es", {
    dateStyle: "medium",
    timeStyle: "short",
  });
}

function MarkButton({
  mark,
  isGood,
  active,
  onClick,
}: {
  mark?: BacktestMark;
  isGood: boolean;
  active: boolean;
  onClick: () => void;
}) {
  const Icon = isGood ? ThumbsUp : ThumbsDown;
  return (
    <button
      onClick={(e) => {
        e.stopPropagation();
        onClick();
      }}
      className={`rounded p-1 transition ${
        active
          ? isGood
            ? "bg-green-500/15 text-green-500"
            : "bg-red-500/15 text-red-500"
          : "text-muted/40 hover:text-foreground"
      }`}
      title={`Marcar como ${isGood ? "bueno" : "malo"}`}
    >
      <Icon className="h-3.5 w-3.5" />
      {mark?.note && <span className="ml-0.5 text-[9px]">●</span>}
    </button>
  );
}

export function BacktestDetailPanel({
  resultId,
  strategies,
  projects,
  onClose,
  onSetVerdict,
  onSetNotes,
  onLinkStrategy,
  onLinkProject,
  onMark,
  onAddTag,
  onRemoveTag,
  onRemove,
}: BacktestDetailPanelProps) {
  const [notesDraft, setNotesDraft] = useState<string | null>(null);
  const [tagInput, setTagInput] = useState("");

  const { data: detail } = useQuery({
    queryKey: ["backtest_detail", resultId],
    queryFn: () => api.getBacktestDetail(resultId),
  });

  if (!detail) {
    return (
      <aside className="w-80 shrink-0 border-l border-border bg-surface">
        <div className="flex items-center justify-between border-b border-border p-3">
          <span className="text-sm font-semibold text-foreground">Reporte</span>
          <button onClick={onClose} className="rounded p-1 text-muted hover:text-foreground">
            <X className="h-4 w-4" />
          </button>
        </div>
        <p className="p-4 text-sm text-muted">Cargando…</p>
      </aside>
    );
  }

  const { result, marks, criteria, tags, strategy_name, project_name } = detail;
  const notes = notesDraft ?? result.notes;
  const markFor = (metricKey: string) =>
    marks.find((m) => m.metric_key === metricKey);

  const addTag = () => {
    const name = tagInput.trim();
    if (name) onAddTag(result.id, name);
    setTagInput("");
  };

  return (
    <aside className="flex w-[22rem] shrink-0 flex-col border-l border-border bg-surface">
      <div className="flex items-center justify-between border-b border-border p-3">
        <div className="min-w-0">
          <div className="truncate text-sm font-semibold text-foreground">
            {result.symbol ?? "Reporte"}
            {result.timeframe ? ` · ${result.timeframe}` : ""}
          </div>
          <div className="text-xs text-muted">
            {SOURCE_LABEL[result.source]} · {formatDate(result.imported_at)}
          </div>
        </div>
        <button onClick={onClose} className="rounded p-1 text-muted hover:text-foreground">
          <X className="h-4 w-4" />
        </button>
      </div>

      <div className="flex-1 space-y-4 overflow-y-auto p-3">
        {/* Veredicto */}
        <div>
          <label className="mb-1 block text-xs font-semibold uppercase tracking-wide text-muted">
            Veredicto
          </label>
          <div className="flex gap-1">
            {(["PENDING", "APPROVED", "REJECTED"] as Verdict[]).map((v) => (
              <button
                key={v}
                onClick={() => onSetVerdict(result.id, v)}
                className={`flex-1 rounded-md border px-2 py-1 text-xs transition ${
                  result.verdict === v
                    ? v === "APPROVED"
                      ? "border-green-500/50 bg-green-500/10 text-green-500"
                      : v === "REJECTED"
                        ? "border-red-500/50 bg-red-500/10 text-red-500"
                        : "border-border bg-surface-2 text-foreground"
                    : "border-border text-muted hover:text-foreground"
                }`}
              >
                {VERDICT_LABEL[v]}
              </button>
            ))}
          </div>
        </div>

        {/* Vínculos */}
        <div className="space-y-2">
          <label className="mb-1 block text-xs font-semibold uppercase tracking-wide text-muted">
            Vínculos
          </label>
          <div className="flex items-center gap-1.5 text-xs">
            <Link2 className="h-3.5 w-3.5 shrink-0 text-muted" />
            <select
              value={result.strategy_id ?? ""}
              onChange={(e) =>
                onLinkStrategy(
                  result.id,
                  e.target.value === "" ? null : Number(e.target.value),
                )
              }
              className="min-w-0 flex-1 rounded border border-border bg-surface-2 px-1.5 py-1 text-xs text-foreground"
              title="Estrategia vinculada"
            >
              <option value="">Sin estrategia</option>
              {strategies.map((s) => (
                <option key={s.strategy.id} value={s.strategy.id}>
                  {s.strategy.display_name}
                </option>
              ))}
            </select>
          </div>
          <div className="flex items-center gap-1.5 text-xs">
            <Link2 className="h-3.5 w-3.5 shrink-0 text-muted" />
            <select
              value={result.custom_project_id ?? ""}
              onChange={(e) =>
                onLinkProject(
                  result.id,
                  e.target.value === "" ? null : Number(e.target.value),
                )
              }
              className="min-w-0 flex-1 rounded border border-border bg-surface-2 px-1.5 py-1 text-xs text-foreground"
              title="Proyecto .cfx vinculado"
            >
              <option value="">Sin proyecto</option>
              {projects.map((p) => (
                <option key={p.project.id} value={p.project.id}>
                  {p.project.display_name}
                </option>
              ))}
            </select>
          </div>
          {strategy_name && (
            <p className="text-xs text-accent">Estrategia: {strategy_name}</p>
          )}
          {project_name && (
            <p className="text-xs text-accent">Proyecto: {project_name}</p>
          )}
        </div>

        {/* Metadatos */}
        {(result.model || result.deposit != null || result.test_from) && (
          <div>
            <label className="mb-1 block text-xs font-semibold uppercase tracking-wide text-muted">
              Datos del test
            </label>
            <dl className="space-y-0.5 text-xs text-foreground/90">
              {result.model && (
                <div className="flex justify-between gap-2">
                  <dt className="text-muted">Modelo</dt>
                  <dd className="text-right">{result.model}</dd>
                </div>
              )}
              {result.deposit != null && (
                <div className="flex justify-between gap-2">
                  <dt className="text-muted">Depósito inicial</dt>
                  <dd className="text-right">{result.deposit}</dd>
                </div>
              )}
              {(result.test_from || result.test_to) && (
                <div className="flex justify-between gap-2">
                  <dt className="text-muted">Período</dt>
                  <dd className="flex items-center gap-1 text-right">
                    <Calendar className="h-3 w-3" />
                    {result.test_from ?? "?"} → {result.test_to ?? "?"}
                  </dd>
                </div>
              )}
            </dl>
          </div>
        )}

        {/* Métricas con marcas */}
        {result.metrics.length > 0 && (
          <div>
            <label className="mb-1 block text-xs font-semibold uppercase tracking-wide text-muted">
              Métricas
            </label>
            <ul className="space-y-1">
              {result.metrics.map((m) => {
                const mark = markFor(m.key);
                return (
                  <li
                    key={m.key}
                    className="flex items-center justify-between gap-2 rounded-md border border-border px-2 py-1"
                  >
                    <div className="min-w-0">
                      <div className="truncate text-xs text-foreground/90">
                        {backtestMetricLabel(m.key)}
                      </div>
                      <div className="text-xs font-medium text-foreground">
                        {m.raw}
                      </div>
                      {mark?.note && (
                        <div className="truncate text-[10px] text-muted">
                          {mark.note}
                        </div>
                      )}
                    </div>
                    <div className="flex shrink-0 items-center gap-0.5">
                      <MarkButton
                        mark={mark}
                        isGood={true}
                        active={mark?.is_good === true}
                        onClick={() =>
                          onMark(result.id, m.key, mark?.is_good === true ? null : true)
                        }
                      />
                      <MarkButton
                        mark={mark}
                        isGood={false}
                        active={mark?.is_good === false}
                        onClick={() =>
                          onMark(result.id, m.key, mark?.is_good === false ? null : false)
                        }
                      />
                    </div>
                  </li>
                );
              })}
            </ul>
          </div>
        )}

        {/* Criterios evaluados */}
        {criteria.length > 0 && (
          <div>
            <label className="mb-1 block text-xs font-semibold uppercase tracking-wide text-muted">
              Criterios del proyecto SQX
            </label>
            <ul className="space-y-1">
              {criteria.map((c, i) => (
                <li
                  key={i}
                  className={`flex items-center justify-between gap-2 rounded-md border px-2 py-1 text-xs ${
                    c.passes === true
                      ? "border-green-500/30 bg-green-500/5 text-foreground"
                      : c.passes === false
                        ? "border-red-500/30 bg-red-500/5 text-foreground"
                        : "border-border text-muted"
                  }`}
                >
                  <div className="min-w-0">
                    <div className="truncate font-medium">{c.criterion}</div>
                    {c.value && (
                      <div className="truncate text-[10px] text-muted">
                        reporte: {c.value}
                      </div>
                    )}
                  </div>
                  {c.passes != null &&
                    (c.passes ? (
                      <Check className="h-3.5 w-3.5 shrink-0 text-green-500" />
                    ) : (
                      <X className="h-3.5 w-3.5 shrink-0 text-red-500" />
                    ))}
                  {c.passes == null && (
                    <span className="shrink-0 text-[10px] text-muted">
                      sin métrica
                    </span>
                  )}
                </li>
              ))}
            </ul>
          </div>
        )}

        {/* Etiquetas crudas */}
        {result.raw_labels.length > 0 && (
          <details>
            <summary className="cursor-pointer text-xs font-semibold uppercase tracking-wide text-muted">
              Todo lo extraído del reporte
            </summary>
            <dl className="mt-1 space-y-0.5 text-xs text-foreground/80">
              {result.raw_labels.map(([label, value]) => (
                <div key={label} className="flex justify-between gap-2">
                  <dt className="truncate text-muted">{label}</dt>
                  <dd className="truncate text-right">{value}</dd>
                </div>
              ))}
            </dl>
          </details>
        )}

        {/* Tags */}
        <div>
          <label className="mb-1 block text-xs font-semibold uppercase tracking-wide text-muted">
            Tags
          </label>
          <div className="mb-1 flex flex-wrap gap-1">
            {tags.map((t) => (
              <span
                key={t}
                className="inline-flex items-center gap-1 rounded-full bg-surface-2 px-2 py-0.5 text-[11px] text-foreground/80"
              >
                #{t}
                <button
                  onClick={() => onRemoveTag(result.id, t)}
                  className="text-muted hover:text-red-400"
                >
                  <X className="h-3 w-3" />
                </button>
              </span>
            ))}
          </div>
          <div className="flex items-center gap-1">
            <input
              value={tagInput}
              onChange={(e) => setTagInput(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") addTag();
              }}
              placeholder="nuevo tag…"
              className="min-w-0 flex-1 rounded border border-border bg-surface-2 px-2 py-1 text-xs text-foreground"
            />
            <button
              onClick={addTag}
              className="rounded border border-border p-1 text-muted transition hover:text-accent"
            >
              <Plus className="h-3.5 w-3.5" />
            </button>
          </div>
        </div>

        {/* Notas */}
        <div>
          <label className="mb-1 flex items-center gap-1 text-xs font-semibold uppercase tracking-wide text-muted">
            <FileText className="h-3.5 w-3.5" /> Notas
          </label>
          <textarea
            value={notes}
            onChange={(e) => setNotesDraft(e.target.value)}
            onBlur={() => {
              if (notesDraft != null) {
                onSetNotes(result.id, notesDraft);
                setNotesDraft(null);
              }
            }}
            rows={3}
            placeholder="Observaciones sobre este backtest…"
            className="w-full resize-none rounded border border-border bg-surface-2 px-2 py-1 text-xs text-foreground"
          />
        </div>
      </div>

      <div className="border-t border-border p-3">
        <button
          onClick={() => {
            if (window.confirm(`¿Quitar el reporte «${result.file_name}»?`)) {
              onRemove(result.id);
            }
          }}
          className="flex w-full items-center justify-center gap-1.5 rounded-md border border-red-500/30 px-2 py-1.5 text-xs text-red-400 transition hover:bg-red-500/10"
        >
          <Trash2 className="h-3.5 w-3.5" />
          Quitar de la biblioteca
        </button>
      </div>
    </aside>
  );
}
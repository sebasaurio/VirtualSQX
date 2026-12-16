import {
  Calendar,
  Check,
  Clock,
  ExternalLink,
  FileText,
  FolderSearch,
  HardDrive,
  Info,
  Plus,
  Tag as TagIcon,
  X,
} from "lucide-react";
import { useState } from "react";
import type { ReactNode } from "react";
import type { StrategyListItem, StrategyStatus } from "../types";
import { STATUS_META, STATUS_ORDER } from "./StatusFilter";
import { HistoryTimeline } from "./HistoryPopover";

function fmtDate(ts: number): string {
  if (!ts) return "—";
  return new Date(ts * 1000).toLocaleString("es", {
    year: "numeric",
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

function fmtSize(bytes: number | null): string {
  if (bytes == null) return "—";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

/** Número corto (p.ej. fitness SQX 0..1). */
function fmtNum(n: number): string {
  return new Intl.NumberFormat("es", { maximumFractionDigits: 3 }).format(n);
}

const DIRECTION_LABEL: Record<string, string> = {
  LONG: "Long",
  SHORT: "Short",
  BOTH: "Both",
  UNKNOWN: "—",
};

function Row({ label, value }: { label: string; value: ReactNode }) {
  return (
    <div className="flex items-baseline justify-between gap-3 py-1">
      <span className="shrink-0 text-xs text-muted">{label}</span>
      <span className="min-w-0 break-all text-right text-xs text-foreground/80">{value}</span>
    </div>
  );
}

interface StrategyDetailPanelProps {
  item: StrategyListItem;
  onClose: () => void;
  onSetStatus: (strategyId: number, status: StrategyStatus) => void;
  onAddTag: (strategyId: number, name: string) => void;
  onRemoveTag: (strategyId: number, name: string) => void;
  onSetNotes: (strategyId: number, notes: string) => void;
  onOpenFile: (filePath: string) => void;
  onRevealFile: (filePath: string) => void;
}

export function StrategyDetailPanel({
  item,
  onClose,
  onSetStatus,
  onAddTag,
  onRemoveTag,
  onSetNotes,
  onOpenFile,
  onRevealFile,
}: StrategyDetailPanelProps) {
  const strategy = item.strategy;
  const [newTag, setNewTag] = useState("");
  const [editingNotes, setEditingNotes] = useState(false);
  const [draftNotes, setDraftNotes] = useState(strategy.notes);

  const commitNotes = () => {
    setEditingNotes(false);
    const trimmed = draftNotes.trim();
    if (trimmed !== strategy.notes.trim()) onSetNotes(strategy.id, trimmed);
  };

  return (
    <aside className="flex w-80 shrink-0 flex-col border-l border-border bg-surface max-[1100px]:w-64">
      <div className="flex items-start justify-between gap-2 border-b border-border px-3 py-2.5">
        <div className="min-w-0">
          <div className="truncate text-sm font-semibold">{strategy.display_name}</div>
          <div className="mt-0.5 truncate font-mono text-[11px] text-muted">
            {strategy.file_name}
          </div>
        </div>
        <button
          className="rounded p-1 text-muted transition hover:text-foreground"
          onClick={onClose}
          title="Cerrar"
        >
          <X className="h-4 w-4" />
        </button>
      </div>

      <div className="flex-1 overflow-y-auto p-3">
        {/* Estado */}
        <div className="mb-3">
          <div className="mb-1 flex items-center gap-1.5 text-xs font-medium text-muted">
            <Info className="h-3 w-3" />
            Estado
          </div>
          <div className="flex flex-wrap gap-1">
            {STATUS_ORDER.map((s) => (
              <button
                key={s}
                onClick={() => onSetStatus(strategy.id, s)}
                className={`rounded-full border px-2 py-0.5 text-[11px] font-medium transition ${
                  strategy.status === s
                    ? "border-accent bg-accent/10 text-accent"
                    : "border-border text-muted hover:border-accent/50 hover:text-accent"
                }`}
                title={STATUS_META[s].label}
              >
                {STATUS_META[s].label}
              </button>
            ))}
          </div>
        </div>

        {/* Metadatos */}
        <div className="mb-3 rounded-md border border-border bg-surface-2/40 px-2.5 py-1.5">
          <Row label="Símbolo" value={strategy.symbol ?? "—"} />
          <Row label="Timeframe" value={strategy.timeframe ?? "—"} />
          <Row
            label="Dirección"
            value={
              strategy.direction
                ? DIRECTION_LABEL[strategy.direction] ?? "—"
                : "—"
            }
          />
          <Row label="Instrumento" value={strategy.instrument ?? "—"} />
          <Row
            label="Nombre"
            value={strategy.instrument_name ?? strategy.instrument_base ?? "—"}
          />
          <Row label="Broker" value={strategy.broker ?? "—"} />
          <Row label="Motor" value={strategy.engine ?? "—"} />
          <Row
            label="Entradas"
            value={strategy.entry_indicators ?? "—"}
          />
          <Row
            label="Salidas"
            value={strategy.exit_indicators ?? "—"}
          />
          <Row
            label="Gestión"
            value={
              strategy.money_management
                ? `${strategy.money_management}${strategy.lot_size != null ? ` · ${strategy.lot_size} lote` : ""}`
                : "—"
            }
          />
          {(strategy.global_sl != null && strategy.global_sl > 0) ||
          (strategy.global_pt != null && strategy.global_pt > 0) ? (
            <Row
              label="SL / PT"
              value={`${strategy.global_sl ?? 0} / ${strategy.global_pt ?? 0}`}
            />
          ) : null}
          {(strategy.fitness_is != null ||
            strategy.fitness_fs != null ||
            strategy.fitness_oos != null) && (
            <Row
              label="Fitness SQX"
              value={[
                strategy.fitness_is != null ? `IS ${fmtNum(strategy.fitness_is)}` : null,
                strategy.fitness_fs != null ? `FS ${fmtNum(strategy.fitness_fs)}` : null,
                strategy.fitness_oos != null ? `OOS ${fmtNum(strategy.fitness_oos)}` : null,
              ]
                .filter(Boolean)
                .join(" · ")}
            />
          )}
          <Row label="Tamaño" value={fmtSize(strategy.file_size)} />
          <Row label="Creada" value={fmtDate(strategy.created_at)} />
          <Row label="Vista por última vez" value={fmtDate(strategy.last_seen_at)} />
        </div>

        {/* Firma de bloques */}
        {strategy.logic_blocks.length > 0 && (
          <div className="mb-3">
            <div className="mb-1 flex items-center gap-1.5 text-xs font-medium text-muted">
              <TagIcon className="h-3 w-3" />
              Bloques de lógica
            </div>
            <div className="flex flex-wrap gap-1">
              {strategy.logic_blocks.map((b) => (
                <span
                  key={b}
                  className="rounded-full bg-surface px-2 py-0.5 text-[10px] text-muted"
                  title={b}
                >
                  {b}
                </span>
              ))}
            </div>
          </div>
        )}

{/* Datos SQX (del .sqx: fitness + métricas) */}
        {strategy.sqx_metrics.length > 0 && (
          <div className="mb-3">
            <div className="mb-1 flex items-center gap-1.5 text-xs font-medium text-muted">
              <Info className="h-3 w-3" />
              Datos SQX
            </div>
            <dl className="space-y-0.5 rounded-md border border-border bg-surface-2/40 px-2.5 py-1.5 text-xs">
              {strategy.sqx_metrics.map((m) => (
                <div key={m.key} className="flex justify-between gap-2">
                  <dt className="truncate text-muted" title={m.key}>
                    {m.key === "RECOVERY_FACTOR" ? "Recovery Factor" : m.key.replace(/^SQX_/, "")}
                  </dt>
                  <dd className="shrink-0 tabular-nums text-foreground/90" title={m.key}>
                    {m.raw}
                  </dd>
                </div>
              ))}
            </dl>
          </div>
        )}

        {/* Acciones */}
        <div className="mb-3 flex gap-2">
          <button
            onClick={() => onOpenFile(strategy.file_path)}
            className="flex flex-1 items-center justify-center gap-1.5 rounded-md border border-border px-2 py-1.5 text-xs text-muted transition hover:border-accent hover:text-accent"
          >
            <ExternalLink className="h-3.5 w-3.5" />
            Abrir
          </button>
          <button
            onClick={() => onRevealFile(strategy.file_path)}
            className="flex flex-1 items-center justify-center gap-1.5 rounded-md border border-border px-2 py-1.5 text-xs text-muted transition hover:border-accent hover:text-accent"
          >
            <FolderSearch className="h-3.5 w-3.5" />
            Explorador
          </button>
        </div>

        {/* Tags */}
        <div className="mb-3">
          <div className="mb-1 flex items-center gap-1.5 text-xs font-medium text-muted">
            <TagIcon className="h-3 w-3" />
            Tags
          </div>
          <div className="flex flex-wrap items-center gap-1">
            {item.tags.map((t) => (
              <span
                key={t}
                className="flex items-center gap-1 rounded-full bg-surface px-2 py-0.5 text-[11px] text-accent"
              >
                #{t}
                <button
                  className="text-muted transition hover:text-red-400"
                  title="Quitar tag"
                  onClick={() => onRemoveTag(strategy.id, t)}
                >
                  <X className="h-2.5 w-2.5" />
                </button>
              </span>
            ))}
            <span className="flex items-center gap-1 rounded-full border border-dashed border-border px-2 py-0.5 text-[11px] text-muted">
              <Plus className="h-2.5 w-2.5" />
              <input
                value={newTag}
                onChange={(e) => setNewTag(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && newTag.trim()) {
                    onAddTag(strategy.id, newTag.trim());
                    setNewTag("");
                  }
                }}
                placeholder="tag..."
                className="w-14 bg-transparent text-[11px] text-foreground outline-none placeholder:text-muted"
              />
              {newTag.trim() && (
                <button
                  className="text-accent"
                  onClick={() => {
                    onAddTag(strategy.id, newTag.trim());
                    setNewTag("");
                  }}
                >
                  <Check className="h-2.5 w-2.5" />
                </button>
              )}
            </span>
          </div>
        </div>

        {/* Notas */}
        <div className="mb-3">
          <div className="mb-1 flex items-center gap-1.5 text-xs font-medium text-muted">
            <FileText className="h-3 w-3" />
            Notas
          </div>
          {editingNotes ? (
            <div className="flex items-start gap-1 rounded-md border border-border bg-surface p-1.5">
              <textarea
                autoFocus
                value={draftNotes}
                onChange={(e) => setDraftNotes(e.target.value)}
                onBlur={commitNotes}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) commitNotes();
                  if (e.key === "Escape") {
                    setEditingNotes(false);
                    setDraftNotes(strategy.notes);
                  }
                }}
                placeholder="Notas sobre esta estrategia (Ctrl+Enter para guardar)…"
                className="min-h-14 w-full resize-y bg-transparent text-xs text-foreground outline-none placeholder:text-muted"
              />
              <button
                className="rounded p-0.5 text-accent"
                title="Guardar (Ctrl+Enter)"
                onMouseDown={(e) => e.preventDefault()}
                onClick={commitNotes}
              >
                <Check className="h-3 w-3" />
              </button>
            </div>
          ) : (
            <button
              onClick={() => {
                setDraftNotes(strategy.notes);
                setEditingNotes(true);
              }}
              className="block w-full rounded-md border border-border bg-surface-2/40 px-2 py-1.5 text-left text-xs text-muted transition hover:border-accent/40"
            >
              {strategy.notes || <span className="italic">Añadir nota…</span>}
            </button>
          )}
        </div>

        {/* Historial */}
        <div>
          <div className="mb-1 flex items-center gap-1.5 text-xs font-medium text-muted">
            <Clock className="h-3 w-3" />
            Historial
          </div>
          <div className="max-h-56 overflow-y-auto rounded-md border border-border bg-surface-2/40 p-1">
            <HistoryTimeline strategyId={strategy.id} />
          </div>
        </div>
      </div>

      <div className="flex items-center gap-1.5 border-t border-border px-3 py-2 text-[10px] text-muted/60">
        <HardDrive className="h-3 w-3" />
        <span className="truncate font-mono" title={strategy.file_path}>
          {strategy.file_path}
        </span>
        <Calendar className="ml-auto h-3 w-3" />
      </div>
    </aside>
  );
}

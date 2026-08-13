import {
  Check,
  ChevronDown,
  ExternalLink,
  FolderSearch,
  Info,
  MessageSquare,
  Square,
  SquareCheck,
} from "lucide-react";
import { useState } from "react";
import type { Strategy, StrategyStatus } from "../types";
import { HistoryButton } from "./HistoryPopover";

const STATUS_STYLES: Record<StrategyStatus, string> = {
  UNORGANIZED: "bg-surface-2 text-muted border-border",
  CANDIDATE: "bg-surface-2 text-accent border-accent/40",
  REVIEWING: "bg-surface-2 text-yellow-400 border-yellow-400/40",
  VALIDATED: "bg-surface-2 text-green-400 border-green-400/40",
  REJECTED: "bg-surface-2 text-red-400 border-red-400/40",
  ARCHIVED: "bg-surface-2 text-muted border-border",
};

const STATUS_OPTIONS: StrategyStatus[] = [
  "UNORGANIZED",
  "CANDIDATE",
  "REVIEWING",
  "VALIDATED",
  "REJECTED",
  "ARCHIVED",
];

const DIRECTION_LABEL: Record<string, string> = {
  LONG: "Long",
  SHORT: "Short",
  BOTH: "Both",
  UNKNOWN: "—",
};

function formatSize(bytes: number | null): string | null {
  if (bytes == null) return null;
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

interface StrategyListRowProps {
  strategy: Strategy;
  tags: string[];
  onSetStatus?: (status: StrategyStatus) => void;
  onOpenFile?: () => void;
  onRevealFile?: () => void;
  onOpenDetail?: () => void;
  selectMode?: boolean;
  selected?: boolean;
  onToggleSelect?: () => void;
}

export function StrategyListRow({
  strategy,
  tags,
  onSetStatus,
  onOpenFile,
  onRevealFile,
  onOpenDetail,
  selectMode,
  selected,
  onToggleSelect,
}: StrategyListRowProps) {
  const meta = [
    strategy.symbol,
    strategy.timeframe,
    strategy.direction && DIRECTION_LABEL[strategy.direction],
  ]
    .filter(Boolean)
    .join(" · ");

  const size = formatSize(strategy.file_size);
  const [menuOpen, setMenuOpen] = useState(false);

  return (
    <div
      onClick={selectMode ? onToggleSelect : undefined}
      onDoubleClick={onOpenFile}
      className={`grid grid-cols-[minmax(0,1fr)_minmax(0,1fr)_auto_auto_auto] items-center gap-3 rounded-md border border-border/60 bg-surface-2/40 px-3 py-1.5 transition ${
        selectMode ? "cursor-pointer" : "hover:border-accent/40"
      } ${selected ? "border-accent/60 bg-accent/5" : ""}`}
    >
      {selectMode && (
        <button
          className="shrink-0 rounded p-0.5 text-muted transition hover:text-accent"
          aria-label={selected ? "Deseleccionar" : "Seleccionar"}
          onClick={(e) => {
            e.stopPropagation();
            onToggleSelect?.();
          }}
        >
          {selected ? (
            <SquareCheck className="h-4 w-4 text-accent" />
          ) : (
            <Square className="h-4 w-4" />
          )}
        </button>
      )}
      <div className="min-w-0">
        <div className="truncate text-sm text-foreground">
          {strategy.display_name}
          {strategy.notes && (
            <MessageSquare className="ml-1.5 inline h-3 w-3 text-muted" />
          )}
        </div>
        {tags.length > 0 && (
          <div className="mt-0.5 truncate text-[11px] text-accent">
            {tags.slice(0, 3).map((t) => `#${t}`).join(" ")}
          </div>
        )}
      </div>
      <div className="min-w-0 truncate text-xs text-muted">
        {meta || <span className="text-muted/50">—</span>}
        {strategy.instrument && (
          <span className="text-muted/50"> · {strategy.instrument}</span>
        )}
        {strategy.broker && (
          <span className="text-muted/50"> · {strategy.broker}</span>
        )}
      </div>
      <div className="text-xs text-muted/70">{size ?? "—"}</div>
      <div className="flex items-center gap-1">
        {onRevealFile && (
          <button
            className="rounded p-0.5 text-muted transition hover:text-accent"
            title="Mostrar en el Explorador"
            onClick={onRevealFile}
          >
            <FolderSearch className="h-3.5 w-3.5" />
          </button>
        )}
        {onOpenFile && (
          <button
            className="rounded p-0.5 text-muted transition hover:text-accent"
            title="Abrir archivo"
            onClick={onOpenFile}
          >
            <ExternalLink className="h-3.5 w-3.5" />
          </button>
        )}
        <HistoryButton strategyId={strategy.id} />
        {onOpenDetail && (
          <button
            className="rounded p-0.5 text-muted transition hover:text-accent"
            title="Detalles de la estrategia"
            onClick={onOpenDetail}
          >
            <Info className="h-3.5 w-3.5" />
          </button>
        )}
        <div className="relative">
          <button
            onClick={() => onSetStatus && setMenuOpen((o) => !o)}
            className={`flex items-center gap-1 rounded-full border px-2 py-0.5 text-[11px] font-medium transition ${
              STATUS_STYLES[strategy.status]
            } ${onSetStatus ? "cursor-pointer hover:brightness-125" : "cursor-default"}`}
            title={onSetStatus ? "Cambiar estado" : strategy.status}
          >
            {strategy.status}
            {onSetStatus && <ChevronDown className="h-3 w-3" />}
          </button>

          {menuOpen && (
            <>
              <div className="fixed inset-0 z-10" onClick={() => setMenuOpen(false)} />
              <div className="absolute right-0 top-7 z-20 w-40 rounded-md border border-border bg-surface-2 py-1 shadow-lg">
                {STATUS_OPTIONS.map((s) => (
                  <button
                    key={s}
                    onClick={() => {
                      setMenuOpen(false);
                      onSetStatus?.(s);
                    }}
                    className="flex w-full items-center justify-between gap-2 px-3 py-1.5 text-left text-xs text-foreground/80 transition hover:bg-surface hover:text-foreground"
                  >
                    <span>{s}</span>
                    {s === strategy.status && <Check className="h-3 w-3 text-accent" />}
                  </button>
                ))}
              </div>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
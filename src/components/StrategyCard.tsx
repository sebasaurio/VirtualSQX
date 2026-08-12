import type { Strategy } from "../types";

const STATUS_STYLES: Record<Strategy["status"], string> = {
  UNORGANIZED: "bg-surface-2 text-muted border-border",
  CANDIDATE: "bg-surface-2 text-accent border-accent/40",
  REVIEWING: "bg-surface-2 text-yellow-400 border-yellow-400/40",
  VALIDATED: "bg-surface-2 text-green-400 border-green-400/40",
  REJECTED: "bg-surface-2 text-red-400 border-red-400/40",
  ARCHIVED: "bg-surface-2 text-muted border-border",
};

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

export function StrategyCard({ strategy }: { strategy: Strategy }) {
  const meta = [strategy.symbol, strategy.timeframe, strategy.direction && DIRECTION_LABEL[strategy.direction]]
    .filter(Boolean)
    .join(" · ");

  const size = formatSize(strategy.file_size);

  return (
    <div className="flex items-center gap-3 rounded-lg border border-border bg-surface-2/60 px-3 py-2.5 transition hover:border-accent/40">
      <div className="min-w-0 flex-1">
        <div className="truncate text-sm font-medium text-foreground">
          {strategy.display_name}
        </div>
        {meta && <div className="mt-0.5 truncate text-xs text-muted">{meta}</div>}
        <div className="mt-1 flex items-center gap-2 text-xs text-muted/80">
          <span className="truncate text-muted/60" title={strategy.file_path}>
            {strategy.file_path}
          </span>
          {size && <span className="shrink-0">{size}</span>}
        </div>
      </div>
      <span
        className={`shrink-0 rounded-full border px-2 py-0.5 text-[11px] font-medium ${STATUS_STYLES[strategy.status]}`}
      >
        {strategy.status}
      </span>
    </div>
  );
}
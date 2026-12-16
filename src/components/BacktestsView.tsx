import { useMemo, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Activity,
  CalendarClock,
  FileUp,
  GitCompareArrows,
  Maximize2,
  Scale,
  Trash2,
  X,
} from "lucide-react";
import { api } from "../lib/api";
import { useUiStore } from "../store/ui";
import {
  SOURCE_LABEL,
  VERDICT_LABEL,
  type BacktestListItem,
  type Verdict,
} from "../types";
import { BacktestCompareTable } from "./BacktestCompareTable";
import { SqxReferenceStrip } from "./SqxReferenceStrip";

interface BacktestsViewProps {
  items: BacktestListItem[];
  search: string;
  onOpenDetail: (id: number) => void;
  onImport: () => void;
  importing: boolean;
  onRemove: (id: number) => void;
  onSetVerdict: (id: number, verdict: Verdict) => void;
}

function fmt(n: number | null | undefined): string {
  if (n == null || !isFinite(n)) return "—";
  return new Intl.NumberFormat("es", { maximumFractionDigits: 2 }).format(n);
}

function formatDate(ts: number): string {
  return new Date(ts * 1000).toLocaleString("es", {
    dateStyle: "medium",
    timeStyle: "short",
  });
}

function metricValue(result: BacktestListItem["result"], key: string): number | null {
  return result.metrics.find((m) => m.key === key)?.value ?? null;
}

const VERDICT_STYLE: Record<Verdict, string> = {
  PENDING: "border-border bg-surface-2 text-muted",
  APPROVED: "border-green-500/40 bg-green-500/10 text-green-500",
  REJECTED: "border-red-500/40 bg-red-500/10 text-red-500",
};

function BacktestRow({
  item,
  checked,
  onToggleCompare,
  onOpen,
  onRemove,
  onSetVerdict,
}: {
  item: BacktestListItem;
  checked: boolean;
  onToggleCompare: () => void;
  onOpen: () => void;
  onRemove: () => void;
  onSetVerdict: (verdict: Verdict) => void;
}) {
  const { result, tags } = item;
  const netProfit = metricValue(result, "NET_PROFIT");
  const pf = metricValue(result, "PROFIT_FACTOR");
  const dd = metricValue(result, "MAXIMAL_DRAWDOWN");

  return (
    <div className="group flex cursor-pointer items-center gap-3 rounded-md border border-border bg-surface px-3 py-2 transition hover:border-accent/50 hover:bg-surface-2/60">
      <button
        onClick={(e) => {
          e.stopPropagation();
          onToggleCompare();
        }}
        title={checked ? "Quitar de la comparativa" : "Añadir a la comparativa"}
        className={`shrink-0 rounded-md border p-1.5 transition ${
          checked
            ? "border-accent/60 bg-accent/15 text-accent"
            : "border-border text-muted hover:border-accent/50 hover:text-accent"
        }`}
      >
        <Scale className="h-3.5 w-3.5" />
      </button>
      <Activity className="h-4 w-4 shrink-0 text-accent" />
      <div className="min-w-0 flex-1" onClick={onOpen}>
        <div className="flex items-center gap-2">
          <span className="truncate text-sm font-medium text-foreground">
            {result.symbol ?? "?"}
            {result.timeframe ? ` · ${result.timeframe}` : ""}
          </span>
          <span className="shrink-0 rounded bg-surface-2 px-1.5 py-0.5 text-[10px] font-semibold text-muted">
            {SOURCE_LABEL[result.source]}
          </span>
          {result.strategy_id != null && (
            <span className="shrink-0 truncate text-[11px] text-accent">
              {item.strategy_name ?? "estrategia"}
            </span>
          )}
          {result.custom_project_id != null && (
            <span className="shrink-0 truncate text-[11px] text-accent/70">
              {item.project_name ?? "proyecto"}
            </span>
          )}
        </div>
        <div className="flex items-center gap-2 text-xs text-muted">
          <span className="truncate">{result.file_name}</span>
          <span className="inline-flex items-center gap-0.5">
            <CalendarClock className="h-3 w-3" />
            {formatDate(result.imported_at)}
          </span>
          {tags.length > 0 && (
            <span className="truncate text-muted/70">
              {tags.map((t) => `#${t}`).join(" ")}
            </span>
          )}
        </div>
      </div>
      <div className="hidden shrink-0 items-center gap-4 text-xs text-foreground/90 md:flex">
        <div className="text-right">
          <div className="text-muted">Neto</div>
          <div className={netProfit != null && netProfit > 0 ? "text-green-500" : netProfit != null && netProfit < 0 ? "text-red-500" : ""}>
            {fmt(netProfit)}
          </div>
        </div>
        <div className="text-right">
          <div className="text-muted">PF</div>
          <div>{fmt(pf)}</div>
        </div>
        <div className="text-right">
          <div className="text-muted">DD máx</div>
          <div>{fmt(dd)}</div>
        </div>
        <select
          value={result.verdict}
          onClick={(e) => e.stopPropagation()}
          onChange={(e) => onSetVerdict(e.target.value as Verdict)}
          className={`rounded border px-1.5 py-0.5 text-[11px] ${VERDICT_STYLE[result.verdict]}`}
        >
          {(Object.keys(VERDICT_LABEL) as Verdict[]).map((v) => (
            <option key={v} value={v}>
              {VERDICT_LABEL[v]}
            </option>
          ))}
        </select>
      </div>
      <div className="flex shrink-0 items-center gap-1">
        <button
          onClick={(e) => {
            e.stopPropagation();
            onRemove();
          }}
          className="rounded p-1 text-muted transition hover:text-red-400"
          title="Quitar de la biblioteca (no borra el archivo)"
        >
          <Trash2 className="h-3.5 w-3.5" />
        </button>
      </div>
    </div>
  );
}

export function BacktestsView({
  items,
  search,
  onOpenDetail,
  onImport,
  importing,
  onRemove,
  onSetVerdict,
}: BacktestsViewProps) {
  const queryClient = useQueryClient();
  const compareIds = useUiStore((s) => s.compareIds);
  const setCompareIds = useUiStore((s) => s.setCompareIds);
  const [expanded, setExpanded] = useState(false);

  const q = search.trim().toLowerCase();
  const visible = useMemo(() => {
    if (!q) return items;
    return items.filter((item) => {
      const r = item.result;
      const haystack = [
        r.symbol,
        r.timeframe,
        r.file_name,
        item.strategy_name,
        item.project_name,
        r.source,
        ...item.tags,
      ]
        .filter(Boolean)
        .join(" ")
        .toLowerCase();
      return haystack.includes(q);
    });
  }, [items, q]);

  const comparisonQuery = useQuery({
    queryKey: ["backtest_comparison", compareIds],
    queryFn: () => api.getBacktestComparison(compareIds),
    enabled: compareIds.length > 0,
  });

  const invalidate = () => {
    queryClient.invalidateQueries({ queryKey: ["backtest_results"] });
    queryClient.invalidateQueries({ queryKey: ["backtest_comparison"] });
    queryClient.invalidateQueries({ queryKey: ["backtest_detail"] });
  };

  const markMutation = useMutation({
    mutationFn: (args: { resultId: number; metricKey: string; isGood: boolean | null }) =>
      api.markBacktestMetric(args.resultId, args.metricKey, args.isGood, null),
    onSuccess: invalidate,
  });

  const targetMutation = useMutation({
    mutationFn: (args: { metricKey: string; operator: string; value: number }) =>
      api.setBacktestTarget(args.metricKey, args.operator, args.value),
    onSuccess: invalidate,
  });

  const removeTargetMutation = useMutation({
    mutationFn: (metricKey: string) => api.removeBacktestTarget(metricKey),
    onSuccess: invalidate,
  });

  const toggleCompare = (id: number) => {
    if (compareIds.includes(id)) {
      setCompareIds(compareIds.filter((c) => c !== id));
    } else {
      setCompareIds([...compareIds, id]);
    }
  };

  const compared = comparisonQuery.data;

  const compareTable = (
    <BacktestCompareTable
      comparison={compared}
      loading={comparisonQuery.isLoading}
      onMark={(resultId, metricKey, isGood) =>
        markMutation.mutate({ resultId, metricKey, isGood })
      }
      onSetTarget={(metricKey, operator, value) =>
        targetMutation.mutate({ metricKey, operator, value })
      }
      onRemoveTarget={(metricKey) => removeTargetMutation.mutate(metricKey)}
    />
  );

  return (
    <div className="space-y-3">
      <div className="flex items-center justify-between gap-2">
        <span className="text-xs text-muted">
          {items.length} reporte{items.length === 1 ? "" : "s"} importado
          {items.length === 1 ? "" : "s"}
        </span>
        <button
          onClick={onImport}
          disabled={importing}
          className="flex items-center gap-1.5 rounded-md border border-accent/40 bg-accent/10 px-2.5 py-1.5 text-xs font-medium text-accent transition hover:bg-accent/20 disabled:opacity-40"
        >
          <FileUp className="h-3.5 w-3.5" />
          Importar reportes…
        </button>
      </div>

      {compareIds.length > 0 && (
        <div className="rounded-md border border-accent/30 bg-surface-2/40 p-2">
          <div className="mb-1.5 flex items-center justify-between px-1">
            <span className="flex items-center gap-1.5 text-xs font-semibold text-foreground">
              <GitCompareArrows className="h-3.5 w-3.5 text-accent" />
              Comparativa ({compareIds.length})
            </span>
            <span className="flex items-center gap-1">
              <button
                onClick={() => setExpanded(true)}
                className="rounded p-0.5 text-muted transition hover:text-accent"
                title="Ver en grande (pantalla completa)"
              >
                <Maximize2 className="h-3.5 w-3.5" />
              </button>
              <button
                onClick={() => setCompareIds([])}
                className="rounded p-0.5 text-muted transition hover:text-red-400"
                title="Limpiar selección"
              >
                <Trash2 className="h-3 w-3" />
              </button>
            </span>
          </div>
          <SqxReferenceStrip strategies={compared?.sqx_strategies ?? []} />
          {compared && compared.sqx_strategies.length > 0 && <div className="h-1.5" />}
          {compareTable}
        </div>
      )}

      {expanded && compareIds.length > 0 && (
        <div className="fixed inset-0 z-50 flex flex-col bg-background/95 p-4 backdrop-blur-sm">
          <div className="mb-2 flex items-center justify-between">
            <span className="flex items-center gap-1.5 text-sm font-semibold text-foreground">
              <GitCompareArrows className="h-4 w-4 text-accent" />
              Comparativa ({compareIds.length})
            </span>
            <button
              onClick={() => setExpanded(false)}
              className="flex items-center gap-1.5 rounded-md border border-border px-2 py-1 text-xs text-muted transition hover:text-foreground"
            >
              <X className="h-3.5 w-3.5" />
              Cerrar
            </button>
          </div>
          <div className="mb-2">
            <SqxReferenceStrip strategies={compared?.sqx_strategies ?? []} />
          </div>
          <div className="min-h-0 flex-1 overflow-auto">{compareTable}</div>
        </div>
      )}

      {visible.length === 0 ? (
        <div className="flex flex-col items-center gap-2 py-16 text-muted">
          <Activity className="h-8 w-8" />
          <p className="text-sm">
            {q
              ? "Ningún reporte coincide."
              : "Importa los reportes HTML que genera el Strategy Tester de MetaTrader («Save as Report»)."}
          </p>
        </div>
      ) : (
        <div className="space-y-1.5">
          {visible.map((item) => (
            <BacktestRow
              key={item.result.id}
              item={item}
              checked={compareIds.includes(item.result.id)}
              onToggleCompare={() => toggleCompare(item.result.id)}
              onOpen={() => onOpenDetail(item.result.id)}
              onRemove={() => onRemove(item.result.id)}
              onSetVerdict={(verdict) => onSetVerdict(item.result.id, verdict)}
            />
          ))}
        </div>
      )}
    </div>
  );
}
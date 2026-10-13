import { ChevronLeft, ChevronRight } from "lucide-react";

interface PaginationControlsProps {
  from: number;
  to: number;
  total: number;
  page: number;
  pages: number;
  onPageChange: (page: number) => void;
}

export function PaginationControls({
  from,
  to,
  total,
  page,
  pages,
  onPageChange,
}: PaginationControlsProps) {
  if (total <= 100) return null;

  return (
    <nav
      aria-label="Paginación de resultados"
      className="flex flex-wrap items-center justify-between gap-2 py-2 text-xs text-muted"
    >
      <span aria-live="polite">
        Mostrando {from}–{to} de {total}
      </span>
      <div className="flex items-center gap-1">
        <button
          type="button"
          onClick={() => onPageChange(Math.max(0, page - 1))}
          disabled={page === 0}
          className="inline-flex min-h-9 items-center gap-1 rounded-md border border-border px-2 text-foreground transition hover:border-accent/50 disabled:cursor-not-allowed disabled:opacity-40"
        >
          <ChevronLeft className="h-4 w-4" />
          Anterior
        </button>
        <span className="min-w-16 text-center tabular-nums">
          {page + 1} / {pages}
        </span>
        <button
          type="button"
          onClick={() => onPageChange(Math.min(pages - 1, page + 1))}
          disabled={page >= pages - 1}
          className="inline-flex min-h-9 items-center gap-1 rounded-md border border-border px-2 text-foreground transition hover:border-accent/50 disabled:cursor-not-allowed disabled:opacity-40"
        >
          Siguiente
          <ChevronRight className="h-4 w-4" />
        </button>
      </div>
    </nav>
  );
}

import { forwardRef } from "react";
import { Search } from "lucide-react";
import { useUiStore } from "../store/ui";

export const SearchBar = forwardRef<HTMLInputElement>(function SearchBar(_, ref) {
  const search = useUiStore((s) => s.search);
  const setSearch = useUiStore((s) => s.setSearch);

  return (
    <div className="relative">
      <Search className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-muted" />
      <input
        ref={ref}
        value={search}
        onChange={(e) => setSearch(e.target.value)}
        aria-label="Buscar estrategias y proyectos"
        placeholder="Buscar por nombre, símbolo, timeframe...  (Ctrl+F)"
        className="w-full rounded-md border border-border bg-surface-2 py-1.5 pl-9 pr-3 text-sm text-foreground outline-none placeholder:text-muted focus:border-accent"
      />
    </div>
  );
});

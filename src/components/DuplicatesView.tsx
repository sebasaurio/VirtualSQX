import { Archive, Copy } from "lucide-react";
import type { DuplicateGroup, StrategyStatus, Tag } from "../types";
import { StrategyCard } from "./StrategyCard";

interface DuplicatesViewProps {
  groups: DuplicateGroup[];
  tags: Tag[];
  onSetStatus: (strategyId: number, status: StrategyStatus) => void;
  onAddTag: (strategyId: number, name: string) => void;
  onRemoveTag: (strategyId: number, name: string) => void;
  onOpenFile: (filePath: string) => void;
  onRevealFile: (filePath: string) => void;
  onSetNotes: (strategyId: number, notes: string) => void;
  /** Archiva todas las copias del grupo menos la que se conserva. */
  onArchiveDuplicates: (group: DuplicateGroup) => void;
}

export function DuplicatesView({
  groups,
  tags,
  onSetStatus,
  onAddTag,
  onRemoveTag,
  onOpenFile,
  onRevealFile,
  onSetNotes,
  onArchiveDuplicates,
}: DuplicatesViewProps) {
  if (groups.length === 0) {
    return (
      <div className="flex flex-col items-center gap-3 py-16 text-center">
        <Copy className="h-10 w-10 text-muted/40" />
        <p className="text-sm text-muted">
          Sin duplicados. Las estrategias con el mismo contenido (mismo hash) aparecen aquí.
        </p>
      </div>
    );
  }

  return (
    <div className="space-y-4">
      {groups.map((group) => (
        <section
          key={group.hash}
          className="rounded-lg border border-border bg-surface-2/40 p-3"
        >
          <header className="mb-2 flex items-center gap-2 text-xs text-muted">
            <Copy className="h-3.5 w-3.5" />
            <span>
              {group.count} estrategias idénticas · hash{" "}
              <code className="text-muted/70">{group.hash.slice(0, 12)}…</code>
            </span>
            {group.count > 1 && (
              <button
                onClick={() => onArchiveDuplicates(group)}
                className="ml-auto flex items-center gap-1 rounded-md border border-border px-2 py-0.5 text-[11px] text-muted transition hover:border-accent/50 hover:text-accent"
                title="Conserva la primera y archiva el resto"
              >
                <Archive className="h-3 w-3" />
                Archivar {group.count - 1} copias
              </button>
            )}
          </header>
          <div className="space-y-1.5">
            {group.strategies.map((item) => (
              <StrategyCard
                key={item.strategy.id}
                strategy={item.strategy}
                tags={item.tags}
                allTags={tags}
                onSetStatus={(status) => onSetStatus(item.strategy.id, status)}
                onAddTag={(name) => onAddTag(item.strategy.id, name)}
                onRemoveTag={(name) => onRemoveTag(item.strategy.id, name)}
                onOpenFile={() => onOpenFile(item.strategy.file_path)}
                onRevealFile={() => onRevealFile(item.strategy.file_path)}
                onSetNotes={(notes) => onSetNotes(item.strategy.id, notes)}
              />
            ))}
          </div>
        </section>
      ))}
    </div>
  );
}
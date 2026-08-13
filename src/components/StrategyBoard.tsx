import { useDroppable } from "@dnd-kit/core";
import type { StrategyListItem, StrategyStatus, Tag } from "../types";
import { STATUS_META, STATUS_ORDER } from "./StatusFilter";
import { StrategyCard } from "./StrategyCard";

interface StrategyBoardProps {
  items: StrategyListItem[];
  tags: Tag[];
  onSetStatus?: (strategyId: number, status: StrategyStatus) => void;
  onAddTag?: (strategyId: number, name: string) => void;
  onRemoveTag?: (strategyId: number, name: string) => void;
  onOpenFile?: (filePath: string) => void;
  onRevealFile?: (filePath: string) => void;
  onSetNotes?: (strategyId: number, notes: string) => void;
  onOpenDetail?: (strategyId: number) => void;
  selectMode?: boolean;
  selectedIds?: Set<number>;
  onToggleSelect?: (strategyId: number) => void;
}

function BoardColumn({
  status,
  items,
  ...rest
}: {
  status: StrategyStatus;
  items: StrategyListItem[];
} & Omit<
  StrategyBoardProps,
  "items" | "selectMode" | "selectedIds" | "onToggleSelect"
>) {
  const { setNodeRef, isOver } = useDroppable({
    id: `board-${status}`,
    data: { status },
  });

  return (
    <div
      ref={setNodeRef}
      className={`flex w-72 shrink-0 flex-col rounded-lg border ${
        isOver ? "border-accent/60 bg-accent/5" : "border-border bg-surface-2/30"
      }`}
    >
      <div className="flex items-center gap-2 border-b border-border px-3 py-2">
        <span className={`h-2 w-2 rounded-full ${STATUS_META[status].dot}`} />
        <span className="text-xs font-semibold text-foreground/90">
          {STATUS_META[status].label}
        </span>
        <span className="ml-auto rounded-full bg-surface-2 px-1.5 py-0.5 text-[10px] font-semibold text-muted">
          {items.length}
        </span>
      </div>
      <div className="flex-1 space-y-1.5 overflow-y-auto p-1.5">
        {items.map((item) => (
          <StrategyCard
            key={item.strategy.id}
            strategy={item.strategy}
            tags={item.tags}
            allTags={rest.tags}
            onSetStatus={
              rest.onSetStatus
                ? (s) => rest.onSetStatus!(item.strategy.id, s)
                : undefined
            }
            onAddTag={rest.onAddTag ? (name) => rest.onAddTag!(item.strategy.id, name) : undefined}
            onRemoveTag={
              rest.onRemoveTag ? (name) => rest.onRemoveTag!(item.strategy.id, name) : undefined
            }
            onOpenFile={
              rest.onOpenFile ? () => rest.onOpenFile!(item.strategy.file_path) : undefined
            }
            onRevealFile={
              rest.onRevealFile
                ? () => rest.onRevealFile!(item.strategy.file_path)
                : undefined
            }
            onOpenDetail={
              rest.onOpenDetail ? () => rest.onOpenDetail!(item.strategy.id) : undefined
            }
            onSetNotes={
              rest.onSetNotes ? (notes) => rest.onSetNotes!(item.strategy.id, notes) : undefined
            }
            selectMode={false}
          />
        ))}
        {items.length === 0 && (
          <p className="px-2 py-4 text-center text-xs text-muted/60">
            Arrastra estrategias aquí
          </p>
        )}
      </div>
    </div>
  );
}

export function StrategyBoard(props: StrategyBoardProps) {
  const { items } = props;

  return (
    <div className="flex h-full gap-2 overflow-x-auto pb-2">
      {STATUS_ORDER.map((status) => (
        <BoardColumn
          key={status}
          status={status}
          items={items.filter((i) => i.strategy.status === status)}
          tags={props.tags}
          onSetStatus={props.onSetStatus}
          onAddTag={props.onAddTag}
          onRemoveTag={props.onRemoveTag}
          onOpenFile={props.onOpenFile}
          onRevealFile={props.onRevealFile}
          onSetNotes={props.onSetNotes}
          onOpenDetail={props.onOpenDetail}
        />
      ))}
    </div>
  );
}
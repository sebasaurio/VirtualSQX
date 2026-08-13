import { useDraggable } from "@dnd-kit/core";
import {
  Check,
  ChevronDown,
  ExternalLink,
  FolderSearch,
  GripVertical,
  Info,
  MessageSquare,
  Plus,
  Square,
  SquareCheck,
  X,
} from "lucide-react";
import { useState } from "react";
import type { Strategy, StrategyStatus, Tag } from "../types";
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

interface StrategyCardProps {
  strategy: Strategy;
  tags: string[];
  allTags: Tag[];
  onSetStatus?: (status: StrategyStatus) => void;
  onRemoveFromCollection?: () => void;
  onAddTag?: (name: string) => void;
  onRemoveTag?: (name: string) => void;
  onOpenFile?: () => void;
  onRevealFile?: () => void;
  onSetNotes?: (notes: string) => void;
  /** Abre el panel de detalle de la estrategia. */
  onOpenDetail?: () => void;
  /** Modo selección: muestra checkbox y permite elegir sin arrastrar. */
  selectMode?: boolean;
  selected?: boolean;
  onToggleSelect?: () => void;
}

export function StrategyCard({
  strategy,
  tags,
  allTags,
  onSetStatus,
  onRemoveFromCollection,
  onAddTag,
  onRemoveTag,
  onOpenFile,
  onRevealFile,
  onSetNotes,
  onOpenDetail,
  selectMode,
  selected,
  onToggleSelect,
}: StrategyCardProps) {
  const meta = [strategy.symbol, strategy.timeframe, strategy.direction && DIRECTION_LABEL[strategy.direction]]
    .filter(Boolean)
    .join(" · ");

  const instBroker = [strategy.instrument, strategy.broker && `Broker: ${strategy.broker}`]
    .filter(Boolean)
    .join(" · ");

  const size = formatSize(strategy.file_size);
  const [menuOpen, setMenuOpen] = useState(false);
  const [tagMenuOpen, setTagMenuOpen] = useState(false);
  const [newTag, setNewTag] = useState("");
  const [editingNotes, setEditingNotes] = useState(false);
  const [draftNotes, setDraftNotes] = useState(strategy.notes);

  const { attributes, listeners, setNodeRef, transform, isDragging } = useDraggable({
    id: `strategy-${strategy.id}`,
    data: { strategyId: strategy.id, strategy },
  });

  const style = transform
    ? { transform: `translate3d(${transform.x}px, ${transform.y}px, 0)` }
    : undefined;

  const availableTags = allTags.filter((t) => !tags.includes(t.name));

  const commitNotes = () => {
    setEditingNotes(false);
    const trimmed = draftNotes.trim();
    if (trimmed !== strategy.notes.trim()) onSetNotes?.(trimmed);
  };

  return (
    <div
      ref={setNodeRef}
      style={style}
      onClick={selectMode ? onToggleSelect : undefined}
      onDoubleClick={onOpenFile}
      className={`flex items-center gap-3 rounded-lg border border-border bg-surface-2/60 px-3 py-2.5 transition ${
        isDragging ? "opacity-40" : "hover:border-accent/40"
      } ${selectMode ? "cursor-pointer" : ""} ${selected ? "border-accent/60 bg-accent/5" : ""}`}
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
      <button
        {...attributes}
        {...listeners}
        aria-label="Mover estrategia"
        className="shrink-0 cursor-grab rounded p-1 text-muted transition hover:text-accent active:cursor-grabbing"
      >
        <GripVertical className="h-4 w-4" />
      </button>
      <div className="min-w-0 flex-1">
        <div className="truncate text-sm font-medium text-foreground">
          {strategy.display_name}
        </div>
        {meta && <div className="mt-0.5 truncate text-xs text-muted">{meta}</div>}
        {instBroker && (
          <div className="mt-0.5 truncate text-xs text-muted/70">{instBroker}</div>
        )}

        {(tags.length > 0 || onAddTag) && (
          <div className="mt-1 flex flex-wrap items-center gap-1">
            {tags.map((tag) => (
              <span
                key={tag}
                className="flex items-center gap-1 rounded-full bg-surface px-2 py-0.5 text-[11px] text-accent"
              >
                #{tag}
                {onRemoveTag && (
                  <button
                    className="text-muted transition hover:text-red-400"
                    title="Quitar tag"
                    onClick={() => onRemoveTag(tag)}
                  >
                    <X className="h-2.5 w-2.5" />
                  </button>
                )}
              </span>
            ))}
            {onAddTag && (
              <div className="relative">
                <button
                  className="flex items-center gap-0.5 rounded-full border border-dashed border-border px-2 py-0.5 text-[11px] text-muted transition hover:border-accent/50 hover:text-accent"
                  onClick={() => setTagMenuOpen((o) => !o)}
                >
                  <Plus className="h-2.5 w-2.5" />
                  Tag
                </button>
                {tagMenuOpen && (
                  <>
                    <div className="fixed inset-0 z-10" onClick={() => setTagMenuOpen(false)} />
                    <div className="absolute left-0 top-7 z-20 w-44 rounded-md border border-border bg-surface-2 p-1.5 shadow-lg">
                      {availableTags.length > 0 && (
                        <div className="mb-1 max-h-32 overflow-y-auto">
                          {availableTags.map((t) => (
                            <button
                              key={t.id}
                              onClick={() => {
                                setTagMenuOpen(false);
                                onAddTag(t.name);
                              }}
                              className="block w-full rounded px-2 py-1 text-left text-xs text-foreground/80 transition hover:bg-surface hover:text-foreground"
                            >
                              #{t.name}
                            </button>
                          ))}
                        </div>
                      )}
                      <div className="flex items-center gap-1 border-t border-border pt-1.5">
                        <input
                          value={newTag}
                          onChange={(e) => setNewTag(e.target.value)}
                          onKeyDown={(e) => {
                            if (e.key === "Enter" && newTag.trim()) {
                              setTagMenuOpen(false);
                              onAddTag(newTag.trim());
                              setNewTag("");
                            }
                          }}
                          placeholder="Nuevo tag..."
                          className="min-w-0 flex-1 bg-transparent text-xs text-foreground outline-none placeholder:text-muted"
                        />
                        <button
                          className="rounded p-0.5 text-accent"
                          onClick={() => {
                            if (newTag.trim()) {
                              setTagMenuOpen(false);
                              onAddTag(newTag.trim());
                              setNewTag("");
                            }
                          }}
                        >
                          <Check className="h-3 w-3" />
                        </button>
                      </div>
                    </div>
                  </>
                )}
              </div>
            )}
          </div>
        )}

        {onSetNotes && (
          <div className="mt-1.5">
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
                  className="min-h-10 w-full resize-y bg-transparent text-xs text-foreground outline-none placeholder:text-muted"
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
                className="flex items-center gap-1.5 text-[11px] text-muted transition hover:text-accent"
                onClick={() => {
                  setDraftNotes(strategy.notes);
                  setEditingNotes(true);
                }}
                title="Editar notas"
              >
                <MessageSquare className="h-3 w-3 shrink-0" />
                {strategy.notes ? (
                  <span className="max-w-xs truncate italic">{strategy.notes}</span>
                ) : (
                  "Añadir nota"
                )}
              </button>
            )}
          </div>
        )}

        <div className="mt-1 flex items-center gap-2 text-xs text-muted/80">
          <span className="truncate text-muted/60" title={strategy.file_path}>
            {strategy.file_path}
          </span>
          {size && <span className="shrink-0">{size}</span>}
          {onRevealFile && (
            <button
              className="shrink-0 rounded p-0.5 text-muted transition hover:text-accent"
              title="Mostrar en el Explorador"
              onClick={onRevealFile}
            >
              <FolderSearch className="h-3 w-3" />
            </button>
          )}
          {onOpenFile && (
            <button
              className="shrink-0 rounded p-0.5 text-muted transition hover:text-accent"
              title="Abrir archivo"
              onClick={onOpenFile}
            >
              <ExternalLink className="h-3 w-3" />
            </button>
          )}
          <HistoryButton strategyId={strategy.id} />
          {onOpenDetail && (
            <button
              className="shrink-0 rounded p-0.5 text-muted transition hover:text-accent"
              title="Detalles de la estrategia"
              onClick={onOpenDetail}
            >
              <Info className="h-3 w-3" />
            </button>
          )}
        </div>
      </div>

      {onRemoveFromCollection && (
        <button
          className="shrink-0 rounded p-1 text-muted transition hover:bg-red-400/10 hover:text-red-400"
          title="Quitar de la colección"
          onClick={onRemoveFromCollection}
        >
          <X className="h-4 w-4" />
        </button>
      )}

      <div className="relative shrink-0">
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
            <div className="absolute right-0 top-8 z-20 w-40 rounded-md border border-border bg-surface-2 py-1 shadow-lg">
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
  );
}
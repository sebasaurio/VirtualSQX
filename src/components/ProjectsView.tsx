import { Boxes, Copy, FileUp, LayoutGrid, Play, Plus, Rows3, Star, Trash2 } from "lucide-react";
import { usePersistedState } from "../hooks/usePersistedState";
import type { ProjectListItem } from "../types";
import { ProjectCard } from "./ProjectCard";

interface ProjectsViewProps {
  items: ProjectListItem[];
  search: string;
  onOpen: (id: number) => void;
  onDuplicate: (id: number) => void;
  onOpenFile: (filePath: string) => void;
  onRevealFile: (filePath: string) => void;
  onRemove: (id: number) => void;
  onToggleFavorite: (id: number, favorite: boolean) => void;
  onAddTag: (id: number, name: string) => void;
  onRemoveTag: (id: number, name: string) => void;
}

function formatSize(bytes: number | null): string {
  if (bytes == null) return "";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function ProjectListRow({
  item,
  onOpen,
  onDuplicate,
  onOpenFile,
  onRevealFile,
  onRemove,
  onToggleFavorite,
  onAddTag,
}: {
  item: ProjectListItem;
  onOpen: (id: number) => void;
  onDuplicate: (id: number) => void;
  onOpenFile: (filePath: string) => void;
  onRevealFile: (filePath: string) => void;
  onRemove: (id: number) => void;
  onToggleFavorite: (id: number, favorite: boolean) => void;
  onAddTag: (id: number, name: string) => void;
}) {
  const { project, tags } = item;

  const addTag = () => {
    const name = window.prompt("Nombre del tag");
    if (name && name.trim()) onAddTag(project.id, name.trim());
  };

  return (
    <div
      onClick={() => onOpen(project.id)}
      className="group flex cursor-pointer items-center gap-3 rounded-md border border-border bg-surface px-3 py-2 transition hover:border-accent/50 hover:bg-surface-2/60"
    >
      <button
        className={`shrink-0 rounded p-1 transition ${
          project.is_favorite ? "text-yellow-400" : "text-muted/40 hover:text-yellow-400"
        }`}
        title={project.is_favorite ? "Quitar de favoritos" : "Marcar como favorito"}
        onClick={(e) => {
          e.stopPropagation();
          onToggleFavorite(project.id, !project.is_favorite);
        }}
      >
        <Star className={`h-4 w-4 ${project.is_favorite ? "fill-current" : ""}`} />
      </button>
      <Boxes className="h-4 w-4 shrink-0 text-accent" />
      <div className="min-w-0 flex-1">
        <div className="truncate text-sm font-medium text-foreground">{project.display_name}</div>
        <div className="truncate text-xs text-muted">
          {project.file_name} · {item.folder_name}
          {tags.length > 0 && (
            <span className="ml-2 text-muted/70">
              {tags.map((t) => `#${t}`).join(" ")}
            </span>
          )}
        </div>
      </div>
      <div className="hidden shrink-0 items-center gap-3 text-xs text-muted lg:flex">
        {project.sqx_version && <span>SQX {project.sqx_version}</span>}
        <span>
          {project.active_task_count}/{project.task_count} activas
        </span>
        <span>{formatSize(project.file_size)}</span>
      </div>
      <div className="flex shrink-0 items-center gap-1">
        <button
          className="rounded p-1 text-muted transition hover:text-accent"
          title="Duplicar proyecto"
          onClick={(e) => {
            e.stopPropagation();
            onDuplicate(project.id);
          }}
        >
          <Copy className="h-3.5 w-3.5" />
        </button>
        <button
          className="rounded p-1 text-muted transition hover:text-accent"
          title="Abrir en SQX"
          onClick={(e) => {
            e.stopPropagation();
            onOpenFile(project.file_path);
          }}
        >
          <Play className="h-3.5 w-3.5" />
        </button>
        <button
          className="rounded p-1 text-muted transition hover:text-accent"
          title="Mostrar en el Explorador"
          onClick={(e) => {
            e.stopPropagation();
            onRevealFile(project.file_path);
          }}
        >
          <FileUp className="h-3.5 w-3.5" />
        </button>
        <button
          className="rounded p-1 text-muted transition hover:text-accent"
          title="Añadir tag"
          onClick={(e) => {
            e.stopPropagation();
            addTag();
          }}
        >
          <Plus className="h-3.5 w-3.5" />
        </button>
        <button
          className="rounded p-1 text-muted transition hover:text-red-400"
          title="Quitar de la biblioteca (no borra el archivo)"
          onClick={(e) => {
            e.stopPropagation();
            if (window.confirm(`¿Quitar «${project.display_name}» de la biblioteca?`)) {
              onRemove(project.id);
            }
          }}
        >
          <Trash2 className="h-3.5 w-3.5" />
        </button>
      </div>
    </div>
  );
}

export function ProjectsView({
  items,
  search,
  onOpen,
  onDuplicate,
  onOpenFile,
  onRevealFile,
  onRemove,
  onToggleFavorite,
  onAddTag,
  onRemoveTag,
}: ProjectsViewProps) {
  const [viewMode, setViewMode] = usePersistedState<"grid" | "list">(
    "sqx.prefs.projects.viewMode",
    "grid",
  );
  const [favoritesOnly, setFavoritesOnly] = usePersistedState<boolean>(
    "sqx.prefs.projects.favoritesOnly",
    false,
  );

  const q = search.trim().toLowerCase();
  const favoriteCount = items.filter((item) => item.project.is_favorite).length;
  const visible = items.filter((item) => {
    if (favoritesOnly && !item.project.is_favorite) return false;
    if (!q) return true;
    const s = item.project;
    const haystack = [s.display_name, s.file_name, s.sqx_version, item.folder_name, ...item.tags]
      .filter(Boolean)
      .join(" ")
      .toLowerCase();
    return haystack.includes(q);
  });

  return (
    <div className="space-y-3">
      <div className="flex items-center justify-end gap-2">
        <button
          onClick={() => setFavoritesOnly((f) => !f)}
          className={`flex items-center gap-1.5 rounded-md border px-2 py-1 text-xs transition ${
            favoritesOnly
              ? "border-yellow-400/40 bg-yellow-400/10 text-yellow-400"
              : "border-border text-muted hover:border-accent hover:text-accent"
          }`}
          title="Mostrar solo favoritos"
        >
          <Star className={`h-3.5 w-3.5 ${favoritesOnly ? "fill-current" : ""}`} />
          Favoritos
          {favoriteCount > 0 && (
            <span
              className={`rounded-full px-1.5 py-0.5 text-[10px] font-semibold ${
                favoritesOnly
                  ? "bg-yellow-400/20 text-yellow-400"
                  : "bg-surface-2 text-muted"
              }`}
            >
              {favoriteCount}
            </span>
          )}
        </button>
        <div className="flex items-center rounded-md border border-border">
          <button
            onClick={() => setViewMode("grid")}
            className={`rounded-l-md px-2 py-1 transition ${
              viewMode === "grid"
                ? "bg-surface-2 text-accent"
                : "text-muted hover:text-foreground"
            }`}
            title="Vista de tarjetas"
          >
            <LayoutGrid className="h-4 w-4" />
          </button>
          <button
            onClick={() => setViewMode("list")}
            className={`rounded-r-md border-l border-border px-2 py-1 transition ${
              viewMode === "list"
                ? "bg-surface-2 text-accent"
                : "text-muted hover:text-foreground"
            }`}
            title="Vista de lista"
          >
            <Rows3 className="h-4 w-4" />
          </button>
        </div>
      </div>

      {visible.length === 0 ? (
        <div className="flex flex-col items-center gap-2 py-16 text-muted">
          <Boxes className="h-8 w-8" />
          <p className="text-sm">
            {q || favoritesOnly
              ? "Ningún proyecto coincide."
              : "Añade una carpeta de proyectos (.cfx) en el panel lateral para verlos aquí."}
          </p>
        </div>
      ) : viewMode === "grid" ? (
        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
          {visible.map((item) => (
            <ProjectCard
              key={item.project.id}
              item={item}
              onOpen={onOpen}
              onDuplicate={onDuplicate}
              onOpenFile={onOpenFile}
              onRevealFile={onRevealFile}
              onRemove={onRemove}
              onToggleFavorite={onToggleFavorite}
              onAddTag={onAddTag}
              onRemoveTag={onRemoveTag}
            />
          ))}
        </div>
      ) : (
        <div className="space-y-1.5">
          {visible.map((item) => (
            <ProjectListRow
              key={item.project.id}
              item={item}
              onOpen={onOpen}
              onDuplicate={onDuplicate}
              onOpenFile={onOpenFile}
              onRevealFile={onRevealFile}
              onRemove={onRemove}
              onToggleFavorite={onToggleFavorite}
              onAddTag={onAddTag}
            />
          ))}
        </div>
      )}
    </div>
  );
}
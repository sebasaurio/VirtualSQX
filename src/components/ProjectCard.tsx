import { Boxes, Copy, FileUp, FolderOpen, Play, Plus, Star, Trash2, X } from "lucide-react";
import type { ProjectListItem } from "../types";

interface ProjectCardProps {
  item: ProjectListItem;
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

export function ProjectCard({
  item,
  onOpen,
  onDuplicate,
  onOpenFile,
  onRevealFile,
  onRemove,
  onToggleFavorite,
  onAddTag,
  onRemoveTag,
}: ProjectCardProps) {
  const { project, tags } = item;

  const addTag = () => {
    const name = window.prompt("Nombre del tag");
    if (name && name.trim()) onAddTag(project.id, name.trim());
  };

  return (
    <article
      className="group flex flex-col gap-2 rounded-lg border border-border bg-surface p-3 transition hover:border-accent/50 hover:bg-surface-2/60"
    >
      <div className="flex items-start gap-2">
        <Boxes className="mt-0.5 h-4 w-4 shrink-0 text-accent" />
        <div className="min-w-0 flex-1">
          <button
            type="button"
            onClick={() => onOpen(project.id)}
            aria-label={`Abrir detalle de ${project.display_name}`}
            className="block max-w-full truncate text-left text-sm font-medium text-foreground hover:text-accent focus-visible:rounded-sm"
          >
            {project.display_name}
          </button>
          <div className="truncate text-xs text-muted" title={project.file_name}>
            {project.file_name}
          </div>
        </div>
        <button
          className={`shrink-0 rounded p-1 transition ${
            project.is_favorite ? "text-yellow-400" : "text-muted/40 hover:text-yellow-400"
          }`}
          aria-label={project.is_favorite ? "Quitar de favoritos" : "Marcar como favorito"}
          aria-pressed={project.is_favorite}
          title={project.is_favorite ? "Quitar de favoritos" : "Marcar como favorito"}
          onClick={(e) => {
            e.stopPropagation();
            onToggleFavorite(project.id, !project.is_favorite);
          }}
        >
          <Star className={`h-4 w-4 ${project.is_favorite ? "fill-current" : ""}`} />
        </button>
      </div>
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted">
        {project.sqx_version && <span>SQX {project.sqx_version}</span>}
        <span>
          {project.task_count} tareas / {project.active_task_count} activas
        </span>
        <span>{formatSize(project.file_size)}</span>
      </div>
      <div className="truncate text-xs text-muted/70" title={item.folder_name}>
        {item.folder_name}
      </div>
      {tags.length > 0 && (
        <div className="flex flex-wrap gap-1">
          {tags.map((tag) => (
            <span
              key={tag}
              className="group/tag inline-flex items-center gap-1 rounded-md bg-surface-2 px-1.5 py-0.5 text-[10px] font-medium text-muted"
            >
              #{tag}
              <button
                className="inline-flex min-h-6 min-w-6 items-center justify-center text-muted/60 hover:text-red-400"
                title={`Quitar tag ${tag}`}
                aria-label={`Quitar tag ${tag}`}
                onClick={(e) => {
                  e.stopPropagation();
                  onRemoveTag(project.id, tag);
                }}
              >
                <X className="h-3 w-3" />
              </button>
            </span>
          ))}
        </div>
      )}
      <div className="mt-auto flex items-center gap-1 border-t border-border pt-2">
        <button
          className="rounded p-1 text-muted transition hover:text-accent"
          aria-label="Abrir detalle del proyecto"
          title="Abrir detalle"
          onClick={(e) => {
            e.stopPropagation();
            onOpen(project.id);
          }}
        >
          <FolderOpen className="h-3.5 w-3.5" />
        </button>
        <button
          className="rounded p-1 text-muted transition hover:text-accent"
          aria-label="Duplicar proyecto"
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
          aria-label="Abrir proyecto en SQX"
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
          aria-label="Mostrar proyecto en el Explorador"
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
          className="ml-auto rounded p-1 text-muted transition hover:text-red-400"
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
    </article>
  );
}

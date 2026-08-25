import { Boxes, Copy, FileUp, FolderOpen, Play, Trash2 } from "lucide-react";
import { PROJECT_TASK_TYPE_LABEL, type ProjectListItem } from "../types";

interface ProjectCardProps {
  item: ProjectListItem;
  onOpen: (id: number) => void;
  onDuplicate: (id: number) => void;
  onOpenFile: (filePath: string) => void;
  onRevealFile: (filePath: string) => void;
  onRemove: (id: number) => void;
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
}: ProjectCardProps) {
  const { project } = item;
  return (
    <div
      onClick={() => onOpen(project.id)}
      className="group flex cursor-pointer flex-col gap-2 rounded-lg border border-border bg-surface p-3 transition hover:border-accent/50 hover:bg-surface-2/60"
    >
      <div className="flex items-start gap-2">
        <Boxes className="mt-0.5 h-4 w-4 shrink-0 text-accent" />
        <div className="min-w-0 flex-1">
          <div className="truncate text-sm font-medium text-foreground">{project.display_name}</div>
          <div className="truncate text-xs text-muted" title={project.file_name}>
            {project.file_name}
          </div>
        </div>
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
      <div className="mt-auto flex items-center gap-1 border-t border-border pt-2">
        <button
          className="rounded p-1 text-muted transition hover:text-accent"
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
    </div>
  );
}

export function ProjectTaskBadges({ taskType }: { taskType: string }) {
  return (
    <span className="rounded-full bg-surface-2 px-1.5 py-0.5 text-[10px] font-semibold text-muted">
      {PROJECT_TASK_TYPE_LABEL[taskType as keyof typeof PROJECT_TASK_TYPE_LABEL] ?? taskType}
    </span>
  );
}
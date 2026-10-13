import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import {
  Boxes,
  ChevronDown,
  Copy,
  FileUp,
  History,
  Play,
  RotateCcw,
  Star,
  Trash2,
  X,
} from "lucide-react";
import { api } from "../lib/api";
import { sanitizeHtml } from "../lib/sanitize";
import {
  PROJECT_TASK_TYPE_LABEL,
  type CustomProjectDetail,
  type ProjectTaskInfo,
  type ProjectVersion,
  type TaskDetail,
} from "../types";

interface ProjectDetailPanelProps {
  projectId: number;
  onClose: () => void;
  onRestore: (projectId: number, versionId: number) => void;
  onDuplicate: (projectId: number) => void;
  onOpenFile: (filePath: string) => void;
  onRevealFile: (filePath: string) => void;
  onNotesChange: (projectId: number, notes: string) => void;
  onRemove: (projectId: number) => void;
  onToggleFavorite: (projectId: number, favorite: boolean) => void;
  onAddTag: (projectId: number, name: string) => void;
  onRemoveTag: (projectId: number, name: string) => void;
}

const SOURCE_LABEL: Record<string, string> = {
  IMPORT: "Importado",
  SCAN: "Cambio detectado",
  SAFETY: "Backup previo",
};

function formatDate(ts: number): string {
  return new Date(ts * 1000).toLocaleString("es", {
    dateStyle: "medium",
    timeStyle: "short",
  });
}

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

// ---------------------------------------------------------------------------
// Agrupación de la configuración extraída por secciones legibles
// ---------------------------------------------------------------------------

interface TaskSection {
  name: string;
  items: [string, string][];
}

const LABEL_TO_SECTION: Record<string, string> = {
  "Símbolo": "Backtest",
  "Datos": "Backtest",
  "Motor": "Backtest",
  "Slippage": "Backtest",
  "Spread": "Backtest",
  "Gestión de dinero": "Dinero y riesgo",
  "Capital inicial": "Dinero y riesgo",
  "Max drawdown": "Dinero y riesgo",
  "Ranking": "Ranking",
  "Máx. estrategias": "Ranking",
  "Cross-checks activos": "Criterios",
  "Criterios de aceptación": "Criterios",
  "Broker": "Recursos",
  "Instrumentos": "Recursos",
  "Lado de mercado": "Construcción",
  "Mejorar databank": "Construcción",
  "Condiciones": "Construcción",
  "Período": "Construcción",
  "Bloques": "Construcción",
  "Categorías": "Construcción",
  "Máx. optimizaciones": "Optimización",
  "Pct a pasar": "Optimización",
  "Resultados": "Optimización",
  "Estabilidad": "Optimización",
  "Qué parametrizar": "Optimización",
  "Databank input": "Optimización",
  "Databank output": "Optimización",
  "Directorio SQX": "Salida",
  "Directorio MT5 (código)": "Salida",
  "Guardar .sqx": "Salida",
  "Guardar código": "Salida",
  "Magic number": "Salida",
  "Databank entrada": "Salida",
  "Ir a tarea": "Flujo",
  "Databanks a limpiar": "Limpieza",
};

const SECTION_ORDER = [
  "Backtest",
  "Dinero y riesgo",
  "Ranking",
  "Criterios",
  "Recursos",
  "Construcción",
  "Optimización",
  "Salida",
  "Flujo",
  "Limpieza",
  "Otros",
];

function sectionOf(label: string): string {
  return LABEL_TO_SECTION[label] ?? "Otros";
}

function groupSections(keyValues: [string, string][]): TaskSection[] {
  const map = new Map<string, [string, string][]>();
  for (const item of keyValues) {
    const sec = sectionOf(item[0]);
    if (!map.has(sec)) map.set(sec, []);
    map.get(sec)!.push(item);
  }
  const names = SECTION_ORDER.filter((n) => map.has(n));
  for (const extra of Array.from(map.keys())) {
    if (!SECTION_ORDER.includes(extra) && !names.includes(extra)) names.push(extra);
  }
  return names.map((name) => ({ name, items: map.get(name)! }));
}

/** Exportado para tests. */
export { groupSections };

// ---------------------------------------------------------------------------
// Fila de tarea con detalle expandible
// ---------------------------------------------------------------------------

function findValue(keyValues: [string, string][], label: string): string | undefined {
  return keyValues.find(([k]) => k === label)?.[1];
}

/** Etiquetas cuyo valor es una lista y se muestran como chips. */
const CHIP_LABELS = new Set([
  "Cross-checks activos",
  "Categorías",
  "Instrumentos",
]);

/** Renderiza un valor según su etiqueta (lista, criterios o texto plano). */
/** Etiquetas con valores largos que deben ocupar todo el ancho (no van en columnas). */
const WIDE_LABELS = new Set([
  "Criterios de aceptación",
  "Cross-checks activos",
  "Categorías",
  "Instrumentos",
  "Directorio SQX",
  "Directorio MT5 (código)",
  "Databanks a limpiar",
  "Qué parametrizar",
]);

function FieldValue({ label, value }: { label: string; value: string }) {
  if (label === "Criterios de aceptación") {
    const items = value
      .split(" · ")
      .map((s) => s.trim())
      .filter(Boolean);
    return (
      <ul className="space-y-1">
        {items.map((item, i) => (
          <li key={i} className="flex items-start gap-1.5">
            <span className="mt-0.5 text-accent">›</span>
            <span>{item}</span>
          </li>
        ))}
      </ul>
    );
  }
  if (CHIP_LABELS.has(label)) {
    const items = value
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean);
    return (
      <div className="flex flex-wrap gap-1">
        {items.map((item, i) => (
          <span
            key={i}
            className="rounded-md bg-surface-2 px-2 py-0.5 text-[11px] text-foreground/80"
          >
            {item}
          </span>
        ))}
      </div>
    );
  }
  return <span>{value}</span>;
}

function TaskDetailBody({ td }: { td: TaskDetail }) {
  const symbol = findValue(td.key_values, "Símbolo");
  const data = findValue(td.key_values, "Datos");
  const motor = findValue(td.key_values, "Motor");

  // Campos ya mostrados en la tarjeta de identidad: no se repiten en las secciones.
  const summarized = new Set<string>();
  if (symbol) summarized.add("Símbolo");
  if (data) summarized.add("Datos");
  if (motor) summarized.add("Motor");
  const sections = groupSections(
    td.key_values.filter(([k]) => !summarized.has(k)),
  );

  if (sections.length === 0 && !td.notes_html && !symbol && !data && !motor) {
    return null;
  }

  return (
    <div className="space-y-3 border-t border-border bg-surface-2/20 px-3 py-3">
      {(symbol || data || motor) && (
        <div className="rounded-lg border border-accent/20 bg-accent/5 px-3 py-2.5">
          {symbol && (
            <div className="text-xs font-semibold text-foreground">{symbol}</div>
          )}
          <div className="mt-1 flex flex-wrap gap-x-4 gap-y-0.5 text-[11px] text-muted">
            {data && <span>{data}</span>}
            {motor && <span>{motor}</span>}
          </div>
        </div>
      )}

      {sections.map((sec) => (
        <div key={sec.name}>
          <div className="mb-1.5 flex items-center gap-2">
            <span className="h-3 w-1 rounded-full bg-accent" />
            <span className="text-[11px] font-semibold uppercase tracking-wide text-foreground/80">
              {sec.name}
            </span>
          </div>
          <div
            className={`overflow-hidden rounded-lg border border-border ${
              sec.items.length > 1 ? "grid grid-cols-2 gap-px bg-border" : "bg-surface"
            }`}
          >
            {sec.items.map(([k, v], i) => {
              const isLast = i === sec.items.length - 1;
              const fillsOddGap = isLast && sec.items.length > 1 && sec.items.length % 2 === 1;
              return (
                <div
                  key={k}
                  className={`bg-surface px-3 py-2 ${
                    WIDE_LABELS.has(k) || fillsOddGap ? "col-span-2" : ""
                  }`}
                >
                  <div className="text-[11px] font-medium text-muted">{k}</div>
                  <div className="mt-0.5 text-xs leading-relaxed text-foreground/85">
                    <FieldValue label={k} value={v} />
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      ))}

      {td.notes_html && (
        <div className="rounded-lg border border-border bg-surface p-3">
          <div className="mb-1.5 flex items-center gap-2">
            <span className="h-3 w-1 rounded-full bg-accent" />
            <span className="text-[11px] font-semibold uppercase tracking-wide text-foreground/80">
              Notas del Builder
            </span>
          </div>
          <div
            className="text-[11px] leading-relaxed text-foreground/70"
            dangerouslySetInnerHTML={{ __html: sanitizeHtml(td.notes_html) }}
          />
        </div>
      )}
    </div>
  );
}

function TaskRow({
  task,
  td,
  open,
  onToggle,
}: {
  task: ProjectTaskInfo;
  td?: TaskDetail;
  open: boolean;
  onToggle: () => void;
}) {
  return (
    <div
      className={`overflow-hidden rounded-md border transition ${
        open ? "border-accent/40" : "border-border"
      } bg-surface`}
    >
      <button
        onClick={onToggle}
        className="flex w-full items-center gap-2 px-3 py-2 text-left"
      >
        <span
          className={`h-2 w-2 shrink-0 rounded-full ${
            task.active ? "bg-emerald-400" : "bg-muted/40"
          }`}
        />
        <span className="min-w-0 flex-1">
          <span className="block truncate text-sm font-medium text-foreground">
            {task.title ?? task.name}
          </span>
          <span className="block truncate text-xs text-muted">{task.name}</span>
        </span>
        <span
          className={`rounded-full px-2 py-0.5 text-[10px] font-semibold ${
            task.active
              ? "bg-emerald-400/10 text-emerald-400"
              : "bg-surface-2 text-muted"
          }`}
        >
          {PROJECT_TASK_TYPE_LABEL[task.task_type] ?? task.task_type}
        </span>
        <ChevronDown
          className={`h-4 w-4 shrink-0 text-muted transition-transform ${
            open ? "rotate-180" : ""
          }`}
        />
      </button>
      {open && (
        <div className="border-t border-border">
          <div className="px-3 py-2 text-xs text-muted">
            <div className="flex flex-wrap gap-x-4 gap-y-0.5">
              <span>
                Archivo: <span className="text-foreground/80">{task.task_xml_file}</span>
              </span>
              {task.sample_name && (
                <span>
                  Muestra: <span className="text-foreground/80">{task.sample_name}</span>
                </span>
              )}
            </div>
          </div>
          {td && <TaskDetailBody td={td} />}
        </div>
      )}
    </div>
  );
}

function VersionRow({
  version,
  onRestore,
}: {
  version: ProjectVersion;
  onRestore: () => void;
}) {
  const [confirm, setConfirm] = useState(false);
  return (
    <div className="flex items-center gap-2 rounded-md border border-border bg-surface px-3 py-2">
      <div className="min-w-0 flex-1">
        <div className="text-sm font-medium text-foreground">Versión {version.version_no}</div>
        <div className="truncate text-xs text-muted">
          {formatDate(version.created_at)} · {SOURCE_LABEL[version.source] ?? version.source} ·{" "}
          {formatSize(version.size_bytes)}
        </div>
        <div className="truncate font-mono text-[10px] text-muted/60" title={version.file_hash}>
          {version.file_hash.slice(0, 16)}…
        </div>
      </div>
      {confirm ? (
        <div className="flex items-center gap-1">
          <button
            className="rounded-md bg-accent/15 px-2 py-1 text-xs font-medium text-accent transition hover:bg-accent/25"
            onClick={onRestore}
          >
            Confirmar
          </button>
          <button
            className="rounded-md px-2 py-1 text-xs text-muted transition hover:text-foreground"
            onClick={() => setConfirm(false)}
          >
            Cancelar
          </button>
        </div>
      ) : (
        <button
          className="flex items-center gap-1 rounded-md border border-border px-2 py-1 text-xs text-muted transition hover:border-accent hover:text-accent"
          title="Restaurar esta versión (con snapshot de seguridad previo)"
          onClick={() => setConfirm(true)}
        >
          <RotateCcw className="h-3.5 w-3.5" />
          Restaurar
        </button>
      )}
    </div>
  );
}

export function ProjectDetailPanel({
  projectId,
  onClose,
  onRestore,
  onDuplicate,
  onOpenFile,
  onRevealFile,
  onNotesChange,
  onRemove,
  onToggleFavorite,
  onAddTag,
  onRemoveTag,
}: ProjectDetailPanelProps) {
  const [tab, setTab] = useState<"resumen" | "pipeline" | "historial" | "notas">("pipeline");
  const [notes, setNotes] = useState<string>("");
  const [openTaskIds, setOpenTaskIds] = useState<Set<number>>(new Set());

  const toggleTask = (id: number) => {
    setOpenTaskIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const detailQuery = useQuery({
    queryKey: ["project_detail", projectId],
    queryFn: () => api.getCustomProjectDetail(projectId),
  });

  const historyQuery = useQuery({
    queryKey: ["project_history", projectId],
    queryFn: () => api.listCustomProjectHistory(projectId),
  });

  const detail: CustomProjectDetail | null | undefined = detailQuery.data;
  const project = detail?.project;
  const history = historyQuery.data ?? [];

  if (detailQuery.isLoading) {
    return (
      <aside className="flex w-96 shrink-0 flex-col border-l border-border bg-surface max-[1100px]:w-80">
        <div className="p-4 text-sm text-muted">Cargando proyecto…</div>
      </aside>
    );
  }

  if (!project) {
    return (
      <aside className="flex w-96 shrink-0 flex-col border-l border-border bg-surface max-[1100px]:w-80">
        <div className="flex items-center justify-between p-4">
          <span className="text-sm text-muted">Proyecto no encontrado</span>
          <button className="rounded p-1 text-muted hover:text-foreground" onClick={onClose}>
            <X className="h-4 w-4" />
          </button>
        </div>
      </aside>
    );
  }

  const handleNotesSave = () => {
    if (notes !== project.notes) {
      onNotesChange(project.id, notes);
    }
  };

  return (
    <aside className="flex w-96 shrink-0 flex-col border-l border-border bg-surface max-[1100px]:w-80">
      <header className="flex items-start gap-2 border-b border-border p-4">
        <Boxes className="mt-0.5 h-4 w-4 shrink-0 text-accent" />
        <div className="min-w-0 flex-1">
          <div className="truncate text-sm font-semibold text-foreground">
            {project.display_name}
          </div>
          <div className="truncate text-xs text-muted" title={project.file_path}>
            {project.file_path}
          </div>
          <div className="mt-1 flex flex-wrap gap-x-2 gap-y-0.5 text-[11px] text-muted">
            {project.sqx_version && (
              <span className="rounded bg-surface-2 px-1.5 py-0.5">SQX {project.sqx_version}</span>
            )}
            <span className="rounded bg-surface-2 px-1.5 py-0.5">
              {project.active_task_count}/{project.task_count} tareas activas
            </span>
            <span className="rounded bg-surface-2 px-1.5 py-0.5">
              {detail?.versions.length ?? 0} versiones
            </span>
          </div>
        </div>
        <div className="flex shrink-0 items-center">
          <button
            className={`rounded p-1 transition ${
              project.is_favorite ? "text-yellow-400" : "text-muted hover:text-yellow-400"
            }`}
            title={project.is_favorite ? "Quitar de favoritos" : "Marcar como favorito"}
            onClick={() => onToggleFavorite(project.id, !project.is_favorite)}
          >
            <Star className={`h-4 w-4 ${project.is_favorite ? "fill-current" : ""}`} />
          </button>
          <button
            className="rounded p-1 text-muted transition hover:text-foreground"
            onClick={onClose}
            title="Cerrar"
          >
            <X className="h-4 w-4" />
          </button>
        </div>
      </header>

      <div className="flex items-center gap-1 border-b border-border p-2">
        <button
          className={`rounded-md px-2 py-1 text-xs transition ${
            tab === "pipeline" ? "bg-surface-2 text-accent" : "text-muted hover:text-foreground"
          }`}
          onClick={() => setTab("pipeline")}
        >
          Pipeline
        </button>
        <button
          className={`rounded-md px-2 py-1 text-xs transition ${
            tab === "resumen" ? "bg-surface-2 text-accent" : "text-muted hover:text-foreground"
          }`}
          onClick={() => setTab("resumen")}
        >
          Resumen
        </button>
        <button
          className={`rounded-md px-2 py-1 text-xs transition ${
            tab === "historial" ? "bg-surface-2 text-accent" : "text-muted hover:text-foreground"
          }`}
          onClick={() => setTab("historial")}
        >
          Historial
        </button>
        <button
          className={`rounded-md px-2 py-1 text-xs transition ${
            tab === "notas" ? "bg-surface-2 text-accent" : "text-muted hover:text-foreground"
          }`}
          onClick={() => setTab("notas")}
        >
          Notas
        </button>
      </div>

      <div className="flex-1 overflow-y-auto p-3">
        {tab === "pipeline" && (
          <div className="space-y-2">
            <div className="mb-1 flex items-center justify-between">
              <h3 className="text-xs font-semibold uppercase tracking-wide text-muted">
                Tareas (en orden)
              </h3>
              <div className="flex items-center gap-1">
                <button
                  className="rounded-md px-2 py-1 text-[11px] text-muted transition hover:bg-surface-2 hover:text-foreground"
                  title="Expandir todas las tareas"
                  onClick={() =>
                    detail &&
                    setOpenTaskIds(new Set(detail.tasks.map((t) => t.id)))
                  }
                >
                  Expandir todo
                </button>
                <button
                  className="rounded-md px-2 py-1 text-[11px] text-muted transition hover:bg-surface-2 hover:text-foreground"
                  title="Colapsar todas las tareas"
                  onClick={() => setOpenTaskIds(new Set())}
                >
                  Colapsar todo
                </button>
              </div>
            </div>
            {detail?.task_detail_error && (
              <p role="alert" className="mb-2 rounded-md border border-amber-400/30 bg-amber-400/10 p-2 text-xs text-amber-200">
                {detail.task_detail_error}
              </p>
            )}
            {detail && detail.tasks.length > 0 ? (
              <div className="space-y-1.5">
                {detail.tasks.map((task) => {
                  const td = detail.task_details.find(
                    (d) => d.task_xml_file === task.task_xml_file,
                  );
                  return (
                    <TaskRow
                      key={task.id}
                      task={task}
                      td={td}
                      open={openTaskIds.has(task.id)}
                      onToggle={() => toggleTask(task.id)}
                    />
                  );
                })}
              </div>
            ) : (
              <p className="text-xs text-muted">Sin tareas.</p>
            )}
          </div>
        )}

        {tab === "resumen" && (
          <div className="space-y-3">
            <div>
              <h3 className="mb-1 text-xs font-semibold uppercase tracking-wide text-muted">
                Tags
              </h3>
              {detail && detail.tags.length > 0 && (
                <div className="flex flex-wrap gap-1">
                  {detail.tags.map((tag) => (
                    <span
                      key={tag}
                      className="inline-flex items-center gap-1 rounded-md bg-surface-2 px-1.5 py-0.5 text-[10px] font-medium text-muted"
                    >
                      #{tag}
                      <button
                        className="text-muted/60 hover:text-red-400"
                        title={`Quitar tag ${tag}`}
                        onClick={() => onRemoveTag(project.id, tag)}
                      >
                        <X className="h-3 w-3" />
                      </button>
                    </span>
                  ))}
                </div>
              )}
              <button
                onClick={() => {
                  const name = window.prompt("Nombre del tag");
                  if (name && name.trim()) onAddTag(project.id, name.trim());
                }}
                className="mt-1 rounded-md border border-border px-2 py-1 text-xs text-muted transition hover:border-accent hover:text-accent"
              >
                + Añadir tag
              </button>
            </div>
            {detail && detail.databanks.length > 0 && (
              <div>
                <h3 className="mb-1 text-xs font-semibold uppercase tracking-wide text-muted">
                  Databanks
                </h3>
                <div className="space-y-1">
                  {detail.databanks.map((db) => (
                    <div
                      key={db.id}
                      className="flex items-center justify-between gap-2 rounded-md bg-surface-2/50 px-2 py-1 text-xs"
                    >
                      <span className="min-w-0 truncate text-foreground/80">{db.name}</span>
                      <span className="shrink-0 text-muted">{db.sync_type ?? "—"}</span>
                    </div>
                  ))}
                </div>
              </div>
            )}
            <div className="flex flex-col gap-2">
              <button
                onClick={() => onDuplicate(project.id)}
                className="flex items-center justify-center gap-1.5 rounded-md border border-border px-3 py-1.5 text-xs font-medium text-muted transition hover:border-accent hover:text-accent"
              >
                <Copy className="h-3.5 w-3.5" />
                Duplicar proyecto
              </button>
              <button
                onClick={() => onOpenFile(project.file_path)}
                className="flex items-center justify-center gap-1.5 rounded-md border border-border px-3 py-1.5 text-xs font-medium text-muted transition hover:border-accent hover:text-accent"
              >
                <Play className="h-3.5 w-3.5" />
                Abrir en SQX
              </button>
              <button
                onClick={() => onRevealFile(project.file_path)}
                className="flex items-center justify-center gap-1.5 rounded-md border border-border px-3 py-1.5 text-xs font-medium text-muted transition hover:border-accent hover:text-accent"
              >
                <FileUp className="h-3.5 w-3.5" />
                Mostrar en el Explorador
              </button>
              <button
                onClick={() => {
                  if (window.confirm(`¿Quitar «${project.display_name}» de la biblioteca?`)) {
                    onRemove(project.id);
                  }
                }}
                className="flex items-center justify-center gap-1.5 rounded-md border border-red-400/40 px-3 py-1.5 text-xs font-medium text-red-400/90 transition hover:bg-red-400/10"
              >
                <Trash2 className="h-3.5 w-3.5" />
                Quitar de la biblioteca
              </button>
            </div>
          </div>
        )}

        {tab === "historial" && (
          <div className="space-y-2">
            <h3 className="mb-1 text-xs font-semibold uppercase tracking-wide text-muted">
              Versiones guardadas
            </h3>
            {detail && detail.versions.length > 0 ? (
              detail.versions.map((version) => (
                <VersionRow
                  key={version.id}
                  version={version}
                  onRestore={() => onRestore(project.id, version.id)}
                />
              ))
            ) : (
              <p className="text-xs text-muted">Sin versiones guardadas.</p>
            )}
            {history.length > 0 && (
              <div className="mt-4">
                <h3 className="mb-1 flex items-center gap-1 text-xs font-semibold uppercase tracking-wide text-muted">
                  <History className="h-3 w-3" />
                  Eventos
                </h3>
                <div className="space-y-1">
                  {history.map((h) => (
                    <div key={h.id} className="flex justify-between gap-2 text-xs">
                      <span className="min-w-0 flex-1 truncate text-foreground/80">
                        {h.action}
                        {h.detail && <span className="text-muted"> — {h.detail}</span>}
                      </span>
                      <span className="shrink-0 text-muted/70">{formatDate(h.created_at)}</span>
                    </div>
                  ))}
                </div>
              </div>
            )}
          </div>
        )}

        {tab === "notas" && (
          <div className="space-y-2">
            <textarea
              value={notes || project.notes}
              onChange={(e) => setNotes(e.target.value)}
              placeholder="Notas libres sobre este proyecto…"
              className="min-h-32 w-full resize-y rounded-md border border-border bg-surface-2/50 p-2 text-sm text-foreground outline-none placeholder:text-muted focus:border-accent"
            />
            <button
              onClick={handleNotesSave}
              disabled={notes === project.notes}
              className="w-full rounded-md border border-border px-3 py-1.5 text-xs font-medium text-muted transition hover:border-accent hover:text-accent disabled:opacity-40"
            >
              Guardar notas
            </button>
          </div>
        )}
      </div>
    </aside>
  );
}

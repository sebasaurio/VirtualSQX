import { useEffect, useMemo, useState } from "react";
import { useDroppable } from "@dnd-kit/core";
import { useQueryClient } from "@tanstack/react-query";
import { getVersion } from "@tauri-apps/api/app";
import {
  Activity,
  Boxes,
  Check,
  ChevronDown,
  ChevronUp,
  Clock,
  Copy,
  Eye,
  EyeOff,
  FileX,
  Folder as FolderIcon,
  FolderOpen,
  Inbox,
  Layers,
  Pencil,
  Plus,
  RefreshCw,
  Star,
  Tag as TagIcon,
  Trash2,
  X,
} from "lucide-react";
import type {
  Collection,
  CollectionCount,
  CustomProjectFolder,
  FolderCount,
  LibraryStats,
  SourceFolder,
  Tag,
  VirtualFolder,
} from "../types";

function formatRelative(ts: number | null): string {
  if (!ts) return "nunca";
  const secs = Math.max(0, Math.floor(Date.now() / 1000 - ts));
  if (secs < 60) return "hace <1m";
  if (secs < 3600) return `hace ${Math.floor(secs / 60)}m`;
  if (secs < 86400) return `hace ${Math.floor(secs / 3600)}h`;
  return `hace ${Math.floor(secs / 86400)}d`;
}

const STATUS_LABELS: Record<string, string> = {
  UNORGANIZED: "Sin organizar",
  CANDIDATE: "Candidata",
  REVIEWING: "En revisión",
  VALIDATED: "Validada",
  REJECTED: "Descartada",
  ARCHIVED: "Archivada",
};

function statusLabel(status: string): string {
  return STATUS_LABELS[status] ?? status;
}

// ---------------------------------------------------------------------------
// Fila de carpeta virtual (seleccionable + droppable + renombrable/borrable)
// ---------------------------------------------------------------------------

interface VirtualFolderRowProps {
  folder: VirtualFolder;
  depth: number;
  selected: boolean;
  onSelect: () => void;
  onRename: (newName: string) => void;
  onDelete: () => void;
  renaming: boolean;
  renameValue: string;
  setRenameValue: (v: string) => void;
  commitRename: () => void;
  cancelRename: () => void;
  onMove: (direction: -1 | 1) => void;
  count: number;
}

function VirtualFolderRow({
  folder,
  depth,
  selected,
  onSelect,
  onRename,
  onDelete,
  onMove,
  count,
  renaming,
  renameValue,
  setRenameValue,
  commitRename,
  cancelRename,
}: VirtualFolderRowProps) {
  const { setNodeRef, isOver } = useDroppable({
    id: `folder-${folder.id}`,
    data: { folderId: folder.id },
  });

  if (renaming) {
    return (
      <div
        ref={setNodeRef}
        style={{ paddingLeft: `${8 + depth * 14}px` }}
        className="flex items-center gap-1 rounded-md bg-surface-2 px-1.5 py-1"
      >
        <FolderIcon className="h-3.5 w-3.5 shrink-0 text-muted" />
        <input
          autoFocus
          value={renameValue}
          onChange={(e) => setRenameValue(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") commitRename();
            if (e.key === "Escape") cancelRename();
          }}
          className="min-w-0 flex-1 bg-transparent text-sm text-foreground outline-none"
        />
        <button className="rounded p-0.5 text-accent" onClick={commitRename} title="Guardar">
          <Check className="h-3.5 w-3.5" />
        </button>
        <button className="rounded p-0.5 text-muted hover:text-foreground" onClick={cancelRename} title="Cancelar">
          <X className="h-3.5 w-3.5" />
        </button>
      </div>
    );
  }

  return (
    <div
      ref={setNodeRef}
      style={{ paddingLeft: `${8 + depth * 14}px` }}
      className={`group flex items-center gap-1 rounded-md px-1.5 py-1 text-sm transition ${
        selected
          ? "bg-surface-2 font-medium text-accent"
          : isOver
            ? "bg-surface-2/80 text-foreground"
            : "text-foreground/80"
      }`}
    >
      <button
        type="button"
        onClick={onSelect}
        aria-current={selected ? "page" : undefined}
        className={`flex min-w-0 flex-1 items-center gap-2 rounded-md px-1.5 py-1.5 text-left transition focus-visible:outline-offset-0 ${
          isOver ? "ring-1 ring-inset ring-accent/60" : "hover:bg-surface-2"
        }`}
      >
        <FolderIcon className={`h-3.5 w-3.5 shrink-0 ${selected ? "text-accent" : "text-muted"}`} />
        <span className="min-w-0 flex-1 truncate">{folder.name}</span>
        <span className="rounded-full bg-surface-2 px-1.5 py-0.5 text-[10px] font-semibold text-muted">
          {count}
        </span>
      </button>
      <span className="flex shrink-0 items-center gap-0.5 opacity-0 transition-opacity group-hover:opacity-100 group-focus-within:opacity-100 max-[700px]:opacity-100">
        <button
          className="rounded p-1.5 text-muted transition hover:text-accent"
          aria-label={`Subir carpeta ${folder.name}`}
          title="Subir"
          onClick={() => onMove(-1)}
        >
          <ChevronUp className="h-3.5 w-3.5" />
        </button>
        <button
          className="rounded p-1.5 text-muted transition hover:text-accent"
          aria-label={`Bajar carpeta ${folder.name}`}
          title="Bajar"
          onClick={() => onMove(1)}
        >
          <ChevronDown className="h-3.5 w-3.5" />
        </button>
        <button
          className="rounded p-1.5 text-muted transition hover:text-accent"
          aria-label={`Renombrar carpeta ${folder.name}`}
          title="Renombrar"
          onClick={() => {
            setRenameValue(folder.name);
            onRename(folder.name);
          }}
        >
          <Pencil className="h-3.5 w-3.5" />
        </button>
        <button
          className="rounded p-1.5 text-muted transition hover:text-red-400"
          aria-label={`Eliminar carpeta ${folder.name}`}
          title="Eliminar carpeta"
          onClick={onDelete}
        >
          <Trash2 className="h-3.5 w-3.5" />
        </button>
      </span>
    </div>
  );
}

// ---------------------------------------------------------------------------
// Sección de carpetas fuente
// ---------------------------------------------------------------------------

interface SourceFolderListItemProps {
  folder: SourceFolder;
  onScan: (id: number) => void;
  onDelete: (id: number) => void;
  scanning: boolean;
}

function SourceFolderListItem({ folder, onScan, onDelete, scanning }: SourceFolderListItemProps) {
  return (
    <li className="group rounded-md px-2 py-1.5 text-sm text-foreground/80 hover:bg-surface-2">
      <div className="flex items-center gap-2">
        <FolderOpen className="h-3.5 w-3.5 shrink-0 text-muted" />
        <span className="truncate font-medium">{folder.name}</span>
        <span className="ml-auto hidden shrink-0 items-center gap-0.5 group-hover:flex">
          <button
            className="rounded p-1 text-muted transition hover:text-red-400"
            title="Quitar carpeta fuente (no borra archivos)"
            onClick={() => onDelete(folder.id)}
          >
            <Trash2 className="h-3 w-3" />
          </button>
        </span>
      </div>
      <div className="mt-0.5 flex items-center justify-between gap-2 pl-5.5">
        <span className="truncate text-xs text-muted" title={folder.path}>
          {folder.path}
        </span>
        <button
          className="shrink-0 rounded p-1 text-muted opacity-0 transition hover:text-accent group-hover:opacity-100 disabled:opacity-30"
          title="Escanear carpeta"
          disabled={scanning}
          onClick={() => onScan(folder.id)}
        >
          {scanning ? (
            <RefreshCw className="h-3.5 w-3.5 animate-spin" />
          ) : (
            <RefreshCw className="h-3.5 w-3.5" />
          )}
        </button>
      </div>
      <div className="pl-5.5 text-xs text-muted/70">
        Último scan: {formatRelative(folder.last_scan_at)}
      </div>
    </li>
  );
}

// ---------------------------------------------------------------------------
// Sección de carpetas fuente de proyectos
// ---------------------------------------------------------------------------

interface ProjectFolderListItemProps {
  folder: CustomProjectFolder;
  onScan: (id: number) => void;
  onDelete: (id: number) => void;
  scanning: boolean;
}

function ProjectFolderListItem({ folder, onScan, onDelete, scanning }: ProjectFolderListItemProps) {
  return (
    <li className="group rounded-md px-2 py-1.5 text-sm text-foreground/80 hover:bg-surface-2">
      <div className="flex items-center gap-2">
        <Boxes className="h-3.5 w-3.5 shrink-0 text-muted" />
        <span className="truncate font-medium">{folder.name}</span>
        <span className="ml-auto hidden shrink-0 items-center gap-0.5 group-hover:flex">
          <button
            className="rounded p-1 text-muted transition hover:text-red-400"
            title="Quitar carpeta de proyectos (no borra archivos)"
            onClick={() => onDelete(folder.id)}
          >
            <Trash2 className="h-3 w-3" />
          </button>
        </span>
      </div>
      <div className="mt-0.5 flex items-center justify-between gap-2 pl-5.5">
        <span className="truncate text-xs text-muted" title={folder.path}>
          {folder.path}
        </span>
        <button
          className="shrink-0 rounded p-1 text-muted opacity-0 transition hover:text-accent group-hover:opacity-100 disabled:opacity-30"
          title="Escanear carpeta de proyectos"
          disabled={scanning}
          onClick={() => onScan(folder.id)}
        >
          <RefreshCw className={`h-3.5 w-3.5 ${scanning ? "animate-spin" : ""}`} />
        </button>
      </div>
      <div className="pl-5.5 text-xs text-muted/70">
        Último scan: {formatRelative(folder.last_scan_at)}
      </div>
    </li>
  );
}

// ---------------------------------------------------------------------------
// Fila de colección (seleccionable + droppable + renombrable/borrable)
// ---------------------------------------------------------------------------

interface CollectionRowProps {
  collection: Collection;
  selected: boolean;
  onSelect: () => void;
  onRename: (newName: string) => void;
  onDelete: () => void;
  onMove: (direction: -1 | 1) => void;
  count: number;
  renaming: boolean;
  renameValue: string;
  setRenameValue: (v: string) => void;
  commitRename: () => void;
  cancelRename: () => void;
}

function CollectionRow({
  collection,
  selected,
  onSelect,
  onRename,
  onDelete,
  onMove,
  count,
  renaming,
  renameValue,
  setRenameValue,
  commitRename,
  cancelRename,
}: CollectionRowProps) {
  const { setNodeRef, isOver } = useDroppable({
    id: `collection-${collection.id}`,
    data: { collectionId: collection.id },
  });

  if (renaming) {
    return (
      <div
        ref={setNodeRef}
        className="flex items-center gap-1 rounded-md bg-surface-2 px-1.5 py-1"
      >
        <Star className="h-3.5 w-3.5 shrink-0 text-yellow-400/80" />
        <input
          autoFocus
          value={renameValue}
          onChange={(e) => setRenameValue(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") commitRename();
            if (e.key === "Escape") cancelRename();
          }}
          className="min-w-0 flex-1 bg-transparent text-sm text-foreground outline-none"
        />
        <button className="rounded p-0.5 text-accent" onClick={commitRename} title="Guardar">
          <Check className="h-3.5 w-3.5" />
        </button>
        <button
          className="rounded p-0.5 text-muted hover:text-foreground"
          onClick={cancelRename}
          title="Cancelar"
        >
          <X className="h-3.5 w-3.5" />
        </button>
      </div>
    );
  }

  return (
    <div
      ref={setNodeRef}
      className={`group flex items-center gap-1 rounded-md px-1.5 py-1 text-sm transition ${
        selected
          ? "bg-surface-2 font-medium text-accent"
          : isOver
            ? "bg-surface-2/80 text-foreground"
            : "text-foreground/80"
      }`}
    >
      <button
        type="button"
        onClick={onSelect}
        aria-current={selected ? "page" : undefined}
        className={`flex min-w-0 flex-1 items-center gap-2 rounded-md px-1.5 py-1.5 text-left transition focus-visible:outline-offset-0 ${
          isOver ? "ring-1 ring-inset ring-accent/60" : "hover:bg-surface-2"
        }`}
      >
        <Star className={`h-3.5 w-3.5 shrink-0 ${selected ? "text-yellow-400" : "text-yellow-400/70"}`} />
        <span className="min-w-0 flex-1 truncate">{collection.name}</span>
        <span className="rounded-full bg-surface-2 px-1.5 py-0.5 text-[10px] font-semibold text-muted">
          {count}
        </span>
      </button>
      <span className="flex shrink-0 items-center gap-0.5 opacity-0 transition-opacity group-hover:opacity-100 group-focus-within:opacity-100 max-[700px]:opacity-100">
        <button
          className="rounded p-1.5 text-muted transition hover:text-accent"
          aria-label={`Subir colección ${collection.name}`}
          title="Subir"
          onClick={() => onMove(-1)}
        >
          <ChevronUp className="h-3.5 w-3.5" />
        </button>
        <button
          className="rounded p-1.5 text-muted transition hover:text-accent"
          aria-label={`Bajar colección ${collection.name}`}
          title="Bajar"
          onClick={() => onMove(1)}
        >
          <ChevronDown className="h-3.5 w-3.5" />
        </button>
        <button
          className="rounded p-1.5 text-muted transition hover:text-accent"
          aria-label={`Renombrar colección ${collection.name}`}
          title="Renombrar"
          onClick={() => {
            setRenameValue(collection.name);
            onRename(collection.name);
          }}
        >
          <Pencil className="h-3.5 w-3.5" />
        </button>
        <button
          className="rounded p-1.5 text-muted transition hover:text-red-400"
          aria-label={`Eliminar colección ${collection.name}`}
          title="Eliminar colección"
          onClick={onDelete}
        >
          <Trash2 className="h-3.5 w-3.5" />
        </button>
      </span>
    </div>
  );
}

// ---------------------------------------------------------------------------
// Sidebar
// ---------------------------------------------------------------------------

interface SidebarProps {
  folders: VirtualFolder[];
  collections: Collection[];
  tags: Tag[];
  sourceFolders: SourceFolder[];
  selectedFolderId: number | null;
  selectedCollectionId: number | null;
  selectedTagId: number | null;
  onSelectFolder: (id: number | null) => void;
  onSelectCollection: (id: number | null) => void;
  onSelectTag: (id: number | null) => void;
  duplicates: boolean;
  onSelectDuplicates: () => void;
  duplicatesCount: number;
  recent: boolean;
  onSelectRecent: () => void;
  orphans: boolean;
  onSelectOrphans: () => void;
  orphansCount: number;
  projectsView: boolean;
  onSelectProjects: () => void;
  projectFolders: CustomProjectFolder[];
  projectsCount: number;
  favoriteProjectsCount: number;
  backtestsView: boolean;
  onSelectBacktests: () => void;
  backtestsCount: number;
  onAddProjectFolder: () => Promise<unknown>;
  onScanProjectFolder: (id: number) => void;
  onScanAllProjectFolders: () => void;
  onDeleteProjectFolder: (id: number) => void;
  projectScanningId: number | null;
  projectScanningAll: boolean;
  onCreateFolder: (name: string, parentId: number | null) => Promise<unknown>;
  onRenameFolder: (folderId: number, newName: string) => Promise<unknown>;
  onDeleteFolder: (folderId: number) => Promise<unknown>;
  onMoveFolder: (folderId: number, direction: -1 | 1) => void;
  onCreateCollection: (name: string) => Promise<unknown>;
  onRenameCollection: (collectionId: number, newName: string) => Promise<unknown>;
  onDeleteCollection: (collectionId: number) => Promise<unknown>;
  onMoveCollection: (collectionId: number, direction: -1 | 1) => void;
  onDeleteTag: (tagId: number) => void;
  onAddSourceFolder: () => Promise<unknown>;
  onScan: (id: number) => void;
  onScanAll: () => void;
  onDeleteSourceFolder: (id: number) => void;
  onExportBackup: () => void;
  scanningId: number | null;
  scanningAll: boolean;
  stats: LibraryStats | undefined;
  counts: [FolderCount[], CollectionCount[]] | undefined;
  watching: boolean;
  onToggleWatching: () => void;
}

interface TreeNode {
  folder: VirtualFolder;
  children: TreeNode[];
}

export function Sidebar({
  folders,
  collections,
  tags,
  sourceFolders,
  selectedFolderId,
  selectedCollectionId,
  selectedTagId,
  onSelectFolder,
  onSelectCollection,
  onSelectTag,
  duplicates,
  onSelectDuplicates,
  duplicatesCount,
  recent,
  onSelectRecent,
  orphans,
  onSelectOrphans,
  orphansCount,
  projectsView,
  onSelectProjects,
  projectFolders,
  projectsCount,
  favoriteProjectsCount,
  backtestsView,
  onSelectBacktests,
  backtestsCount,
  onAddProjectFolder,
  onScanProjectFolder,
  onScanAllProjectFolders,
  onDeleteProjectFolder,
  projectScanningId,
  projectScanningAll,
  onCreateFolder,
  onRenameFolder,
  onDeleteFolder,
  onMoveFolder,
  onCreateCollection,
  onRenameCollection,
  onDeleteCollection,
  onMoveCollection,
  onDeleteTag,
  onAddSourceFolder,
  onScan,
  onScanAll,
  onDeleteSourceFolder,
  onExportBackup,
  scanningId,
  scanningAll,
  stats,
  counts,
  watching,
  onToggleWatching,
}: SidebarProps) {
  const queryClient = useQueryClient();

  const [version, setVersion] = useState("");
  useEffect(() => {
    getVersion()
      .then((v) => setVersion(v))
      .catch(() => setVersion(""));
  }, []);

  const [creating, setCreating] = useState(false);
  const [newName, setNewName] = useState("");
  const [renamingId, setRenamingId] = useState<number | null>(null);
  const [renameValue, setRenameValue] = useState("");

  const [creatingCollection, setCreatingCollection] = useState(false);
  const [newCollectionName, setNewCollectionName] = useState("");
  const [renamingCollectionId, setRenamingCollectionId] = useState<number | null>(null);

  const tree = useMemo<TreeNode[]>(() => {
    const nodes = new Map<number, TreeNode>();
    for (const f of folders) nodes.set(f.id, { folder: f, children: [] });
    const roots: TreeNode[] = [];
    for (const node of nodes.values()) {
      const parent = node.folder.parent_id != null ? nodes.get(node.folder.parent_id) : undefined;
      if (parent) parent.children.push(node);
      else roots.push(node);
    }
    return roots;
  }, [folders]);

  const parentId = selectedFolderId != null && folders.some((f) => f.id === selectedFolderId)
    ? selectedFolderId
    : null;

  const unorganizedDroppable = useDroppable({ id: "folder-unorganized", data: { folderId: null } });
  const unorganizedStyle = unorganizedDroppable.isOver
    ? "ring-1 ring-inset ring-accent/50"
    : "";

  const folderCounts = counts?.[0] ?? [];
  const collectionCounts = counts?.[1] ?? [];
  const countForFolder = (id: number | null) =>
    folderCounts.find((c) => c.folder_id === id)?.count ?? 0;
  const countForCollection = (id: number) =>
    collectionCounts.find((c) => c.collection_id === id)?.count ?? 0;

  const renderNode = (node: TreeNode, depth: number) => (
    <div key={node.folder.id} className="space-y-0.5">
      <VirtualFolderRow
        folder={node.folder}
        depth={depth}
        selected={selectedFolderId === node.folder.id}
        onSelect={() => onSelectFolder(node.folder.id)}
        onRename={() => setRenamingId(node.folder.id)}
        onDelete={() => {
          if (window.confirm(`¿Eliminar la carpeta «${node.folder.name}»?`)) {
            onDeleteFolder(node.folder.id);
          }
        }}
        onMove={(direction) => onMoveFolder(node.folder.id, direction)}
        count={countForFolder(node.folder.id)}
        renaming={renamingId === node.folder.id}
        renameValue={renameValue}
        setRenameValue={setRenameValue}
        commitRename={() => {
          const name = renameValue.trim();
          if (name) onRenameFolder(node.folder.id, name);
          setRenamingId(null);
        }}
        cancelRename={() => setRenamingId(null)}
      />
      {node.children.map((child) => renderNode(child, depth + 1))}
    </div>
  );

  return (
    <aside className="flex w-64 shrink-0 flex-col border-r border-border bg-surface max-[1100px]:w-56">
      <nav className="flex-1 overflow-y-auto p-3">
        {/* Sección: Estrategias */}
        <div className="mb-2 flex items-center gap-2 px-1">
          <Layers className="h-4 w-4 text-accent" />
          <span className="text-xs font-bold uppercase tracking-wider text-foreground/80">
            Estrategias
          </span>
        </div>

        {/* Unorganized: siempre visible, target de drop */}
        <button
          type="button"
          ref={unorganizedDroppable.setNodeRef}
          onClick={() => onSelectFolder(null)}
          aria-current={selectedFolderId === null ? "page" : undefined}
          className={`mb-1 flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-sm font-medium transition ${
            selectedFolderId === null
              ? "bg-surface-2 text-accent"
              : `text-foreground hover:bg-surface-2 ${unorganizedStyle}`
          }`}
        >
          <Inbox className="h-4 w-4 text-accent" />
          <span>Unorganized</span>
          <span className="ml-auto rounded-full bg-surface-2 px-1.5 py-0.5 text-[10px] font-semibold text-muted">
            {countForFolder(null)}
          </span>
        </button>

        {/* Carpetas virtuales */}
        <div className="mt-4 mb-1 flex items-center justify-between px-1">
          <span className="text-xs font-semibold uppercase tracking-wide text-muted">
            Carpetas
          </span>
          <button
            className="rounded p-1 text-muted transition hover:text-accent"
            title="Nueva carpeta"
            onClick={() => {
              setCreating((c) => !c);
              setNewName("");
            }}
          >
            <Plus className="h-4 w-4" />
          </button>
        </div>

        {/* Recientes: estrategias vistas más recientemente */}
        <div
          onClick={onSelectRecent}
          className={`mb-1 flex cursor-pointer items-center gap-2 rounded-md px-2 py-1.5 text-sm transition ${
            recent
              ? "bg-surface-2 font-medium text-accent"
              : "text-foreground/80 hover:bg-surface-2"
          }`}
        >
          <Clock className={`h-4 w-4 ${recent ? "text-accent" : "text-muted"}`} />
          <span className="min-w-0 flex-1 truncate">Recientes</span>
        </div>

        {/* Huérfanos: registros cuyo archivo ya no existe */}
        <div
          onClick={onSelectOrphans}
          className={`mb-1 flex cursor-pointer items-center gap-2 rounded-md px-2 py-1.5 text-sm transition ${
            orphans
              ? "bg-surface-2 font-medium text-accent"
              : "text-foreground/80 hover:bg-surface-2"
          }`}
        >
          <FileX className={`h-4 w-4 ${orphans ? "text-accent" : "text-muted"}`} />
          <span className="min-w-0 flex-1 truncate">Huérfanos</span>
          {orphansCount > 0 && (
            <span className="rounded-full bg-surface-2 px-1.5 py-0.5 text-[10px] font-semibold text-muted">
              {orphansCount}
            </span>
          )}
        </div>

        {/* Duplicados: vista de estrategias con el mismo contenido */}
        <div
          onClick={onSelectDuplicates}
          className={`mb-1 flex cursor-pointer items-center gap-2 rounded-md px-2 py-1.5 text-sm transition ${
            duplicates
              ? "bg-surface-2 font-medium text-accent"
              : "text-foreground/80 hover:bg-surface-2"
          }`}
        >
          <Copy className={`h-4 w-4 ${duplicates ? "text-accent" : "text-muted"}`} />
          <span className="min-w-0 flex-1 truncate">Duplicados</span>
          {duplicatesCount > 0 && (
            <span className="rounded-full bg-surface-2 px-1.5 py-0.5 text-[10px] font-semibold text-muted">
              {duplicatesCount}
            </span>
          )}
        </div>

        {creating && (
          <div className="mb-1 flex items-center gap-1 rounded-md bg-surface-2 px-1.5 py-1">
            <FolderIcon className="h-3.5 w-3.5 shrink-0 text-muted" />
            <input
              autoFocus
              value={newName}
              onChange={(e) => setNewName(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  const name = newName.trim();
                  if (name) onCreateFolder(name, parentId);
                  setCreating(false);
                }
                if (e.key === "Escape") setCreating(false);
              }}
              placeholder="Nombre de la carpeta"
              className="min-w-0 flex-1 bg-transparent text-sm text-foreground outline-none placeholder:text-muted"
            />
            <button
              className="rounded p-0.5 text-accent"
              onClick={() => {
                const name = newName.trim();
                if (name) onCreateFolder(name, parentId);
                setCreating(false);
              }}
              title="Crear"
            >
              <Check className="h-3.5 w-3.5" />
            </button>
            <button
              className="rounded p-0.5 text-muted hover:text-foreground"
              onClick={() => setCreating(false)}
              title="Cancelar"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        )}

        {folders.length === 0 && !creating ? (
          <p className="px-1.5 py-2 text-xs leading-relaxed text-muted">
            Crea carpetas y arrastra estrategias a ellas. Los archivos físicos nunca se mueven.
          </p>
        ) : (
          <div className="space-y-0.5">{tree.map((node) => renderNode(node, 0))}</div>
        )}

        {/* Colecciones */}
        <div className="mt-4 mb-1 flex items-center justify-between px-1">
          <span className="text-xs font-semibold uppercase tracking-wide text-muted">
            Colecciones
          </span>
          <button
            className="rounded p-1 text-muted transition hover:text-accent"
            title="Nueva colección"
            onClick={() => {
              setCreatingCollection((c) => !c);
              setNewCollectionName("");
            }}
          >
            <Plus className="h-4 w-4" />
          </button>
        </div>

        {creatingCollection && (
          <div className="mb-1 flex items-center gap-1 rounded-md bg-surface-2 px-1.5 py-1">
            <Star className="h-3.5 w-3.5 shrink-0 text-yellow-400/80" />
            <input
              autoFocus
              value={newCollectionName}
              onChange={(e) => setNewCollectionName(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  const name = newCollectionName.trim();
                  if (name) onCreateCollection(name);
                  setCreatingCollection(false);
                }
                if (e.key === "Escape") setCreatingCollection(false);
              }}
              placeholder="Nombre de la colección"
              className="min-w-0 flex-1 bg-transparent text-sm text-foreground outline-none placeholder:text-muted"
            />
            <button
              className="rounded p-0.5 text-accent"
              onClick={() => {
                const name = newCollectionName.trim();
                if (name) onCreateCollection(name);
                setCreatingCollection(false);
              }}
              title="Crear"
            >
              <Check className="h-3.5 w-3.5" />
            </button>
            <button
              className="rounded p-0.5 text-muted hover:text-foreground"
              onClick={() => setCreatingCollection(false)}
              title="Cancelar"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        )}

        {collections.length === 0 && !creatingCollection ? (
          <p className="px-1.5 py-2 text-xs leading-relaxed text-muted">
            Sin colecciones. Arrastra estrategias aquí para agruparlas.
          </p>
        ) : (
          <div className="space-y-0.5">
            {collections.map((collection) => (
              <CollectionRow
                key={collection.id}
                collection={collection}
                selected={selectedCollectionId === collection.id}
                onSelect={() => onSelectCollection(collection.id)}
                onRename={() => setRenamingCollectionId(collection.id)}
                onDelete={() => {
                  if (window.confirm(`¿Eliminar la colección «${collection.name}»?`)) {
                    onDeleteCollection(collection.id);
                  }
                }}
                onMove={(direction) => onMoveCollection(collection.id, direction)}
                count={countForCollection(collection.id)}
                renaming={renamingCollectionId === collection.id}
                renameValue={renameValue}
                setRenameValue={setRenameValue}
                commitRename={() => {
                  const name = renameValue.trim();
                  if (name) onRenameCollection(collection.id, name);
                  setRenamingCollectionId(null);
                }}
                cancelRename={() => setRenamingCollectionId(null)}
              />
            ))}
          </div>
        )}

        {/* Tags */}
        <div className="mt-4 mb-1 flex items-center justify-between px-1">
          <span className="text-xs font-semibold uppercase tracking-wide text-muted">
            Tags
          </span>
        </div>

        {tags.length === 0 ? (
          <p className="px-1.5 py-2 text-xs leading-relaxed text-muted">
            Sin tags. Añádelos desde las tarjetas de estrategia (botón + Tag).
          </p>
        ) : (
          <div className="space-y-0.5">
            {tags.map((tag) => (
              <div
                key={tag.id}
                onClick={() => onSelectTag(tag.id)}
                className={`group flex cursor-pointer items-center gap-2 rounded-md px-1.5 py-1.5 text-sm transition ${
                  selectedTagId === tag.id
                    ? "bg-surface-2 font-medium text-accent"
                    : "text-foreground/80 hover:bg-surface-2"
                }`}
              >
                <TagIcon className="h-3.5 w-3.5 shrink-0 text-muted" />
                <span className="min-w-0 flex-1 truncate">#{tag.name}</span>
                <button
                  className="hidden shrink-0 rounded p-0.5 text-muted transition group-hover:block hover:text-red-400"
                  title="Eliminar tag"
                  onClick={(e) => {
                    e.stopPropagation();
                    if (window.confirm(`¿Eliminar el tag «${tag.name}»?`)) {
                      onDeleteTag(tag.id);
                    }
                  }}
                >
                  <Trash2 className="h-3 w-3" />
                </button>
              </div>
            ))}
          </div>
        )}

        {/* Carpetas fuente */}
        <div className="mt-4 mb-1 flex items-center justify-between px-1">
          <span className="text-xs font-semibold uppercase tracking-wide text-muted">
            Carpetas fuente
          </span>
          <span className="flex items-center gap-0.5">
            <button
              className="rounded p-1 text-muted transition hover:text-accent disabled:opacity-30"
              title="Escanear todas las carpetas"
              disabled={scanningAll}
              onClick={onScanAll}
            >
              {scanningAll ? (
                <RefreshCw className="h-4 w-4 animate-spin" />
              ) : (
                <RefreshCw className="h-4 w-4" />
              )}
            </button>
            <button
              className="rounded p-1 text-muted transition hover:text-accent"
              title="Añadir carpeta SQX"
              onClick={onAddSourceFolder}
            >
              <Plus className="h-4 w-4" />
            </button>
          </span>
        </div>

        {sourceFolders.length === 0 ? (
          <p className="px-1.5 py-2 text-xs leading-relaxed text-muted">
            Sin carpetas. Añade la carpeta donde SQX genera las estrategias.
          </p>
        ) : (
          <ul className="space-y-1">
            {sourceFolders.map((folder) => (
              <SourceFolderListItem
                key={folder.id}
                folder={folder}
                onScan={onScan}
                onDelete={onDeleteSourceFolder}
                scanning={scanningId === folder.id}
              />
            ))}
          </ul>
        )}

        {/* Sección: Proyectos */}
        <div className="mt-5 border-t border-border pt-3">
          <div className="mb-2 flex items-center gap-2 px-1">
            <Boxes className="h-4 w-4 text-accent" />
            <span className="text-xs font-bold uppercase tracking-wider text-foreground/80">
              Proyectos
            </span>
          </div>

          <div
            onClick={onSelectProjects}
            className={`mb-2 flex cursor-pointer items-center gap-2 rounded-md px-2 py-1.5 text-sm font-medium transition ${
              projectsView
                ? "bg-surface-2 text-accent"
                : "text-foreground/80 hover:bg-surface-2"
            }`}
          >
            <Boxes className={`h-4 w-4 ${projectsView ? "text-accent" : "text-muted"}`} />
            <span className="min-w-0 flex-1 truncate">Todos los proyectos</span>
          </div>
        </div>

        {/* Sección: Backtests */}
        <div className="mt-5 border-t border-border pt-3">
          <div className="mb-2 flex items-center gap-2 px-1">
            <Activity className="h-4 w-4 text-accent" />
            <span className="text-xs font-bold uppercase tracking-wider text-foreground/80">
              Backtests
            </span>
          </div>

          <div
            onClick={onSelectBacktests}
            className={`mb-2 flex cursor-pointer items-center gap-2 rounded-md px-2 py-1.5 text-sm font-medium transition ${
              backtestsView
                ? "bg-surface-2 text-accent"
                : "text-foreground/80 hover:bg-surface-2"
            }`}
          >
            <Activity className={`h-4 w-4 ${backtestsView ? "text-accent" : "text-muted"}`} />
            <span className="min-w-0 flex-1 truncate">Reportes de MetaTrader</span>
            {backtestsCount > 0 && (
              <span className="rounded-full bg-surface-2 px-1.5 py-0.5 text-[10px] font-semibold text-muted">
                {backtestsCount}
              </span>
            )}
          </div>
        </div>

        {/* Carpetas de proyectos (.cfx) */}
        <div className="mt-2 mb-1 flex items-center justify-between px-1">
          <span className="text-xs font-semibold uppercase tracking-wide text-muted">
            Carpetas de proyectos
          </span>
          <span className="flex items-center gap-0.5">
            <button
              className="rounded p-1 text-muted transition hover:text-accent disabled:opacity-30"
              title="Escanear todas las carpetas de proyectos"
              disabled={projectScanningAll}
              onClick={onScanAllProjectFolders}
            >
              <RefreshCw className={`h-4 w-4 ${projectScanningAll ? "animate-spin" : ""}`} />
            </button>
            <button
              className="rounded p-1 text-muted transition hover:text-accent"
              title="Añadir carpeta de proyectos (.cfx)"
              onClick={onAddProjectFolder}
            >
              <Plus className="h-4 w-4" />
            </button>
          </span>
        </div>

        {projectFolders.length === 0 ? (
          <p className="px-1.5 py-2 text-xs leading-relaxed text-muted">
            Sin carpetas. Añade donde SQX guarda los proyectos (.cfx), por ejemplo
            D:\Trading\CustomProjects.
          </p>
        ) : (
          <ul className="space-y-1">
            {projectFolders.map((folder) => (
              <ProjectFolderListItem
                key={folder.id}
                folder={folder}
                onScan={onScanProjectFolder}
                onDelete={onDeleteProjectFolder}
                scanning={projectScanningId === folder.id}
              />
            ))}
          </ul>
        )}
      </nav>

      <div className="space-y-2 border-t border-border p-3">
        {stats && (
          <div className="text-xs text-muted">
            <div className="flex items-center justify-between">
              <span className="font-medium text-foreground/80">
                {stats.total} estrategias
              </span>
            </div>
            <div className="mt-1 flex flex-wrap gap-x-2 gap-y-0.5">
              {stats.by_status
                .filter((c) => c.count > 0)
                .map((c) => (
                  <span key={c.status}>
                    {statusLabel(c.status)}: {c.count}
                  </span>
                ))}
            </div>
          </div>
        )}
        <div className="flex items-center justify-between text-xs text-muted">
          <span className="font-medium text-foreground/80">{projectsCount} proyectos</span>
          <span className="inline-flex items-center gap-1">
            <Star className="h-3 w-3 text-yellow-400/80" />
            {favoriteProjectsCount} favoritos
          </span>
        </div>
        <div className="flex flex-col gap-2">
          <button
            onClick={onExportBackup}
            className="w-full rounded-md border border-border px-3 py-1.5 text-xs font-medium text-muted transition hover:border-accent hover:text-accent"
            title="Exportar copia de seguridad de la biblioteca"
          >
            Exportar backup
          </button>
          <div className="flex gap-2">
            <button
              onClick={onToggleWatching}
              className={`flex flex-1 items-center justify-center gap-1.5 overflow-hidden rounded-md border px-2 py-1.5 text-xs font-medium transition ${
                watching
                  ? "border-accent/40 text-accent"
                  : "border-border text-muted hover:border-accent hover:text-accent"
              }`}
              title={watching ? "Detener vigilancia automática" : "Activar vigilancia automática"}
            >
              {watching ? (
                <Eye className="h-3.5 w-3.5 shrink-0" />
              ) : (
                <EyeOff className="h-3.5 w-3.5 shrink-0" />
              )}
              <span className="truncate">{watching ? "Vigilando" : "Vigilancia: no"}</span>
            </button>
            <button
              onClick={() => queryClient.invalidateQueries()}
              className="flex flex-1 items-center justify-center gap-1.5 overflow-hidden rounded-md border border-border px-2 py-1.5 text-xs font-medium text-muted transition hover:border-accent hover:text-accent"
              title="Recargar la biblioteca desde la base de datos"
            >
              <RefreshCw className="h-3.5 w-3.5 shrink-0" />
              <span className="truncate">Refrescar</span>
            </button>
          </div>
          <div className="flex items-center justify-between border-t border-border pt-2 text-[10px] text-muted/60">
            <span>SQX Organizer</span>
            <span>v{version}</span>
          </div>
        </div>
      </div>
    </aside>
  );
}

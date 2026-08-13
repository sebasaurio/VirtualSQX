import { useQuery } from "@tanstack/react-query";
import { getVersion } from "@tauri-apps/api/app";
import { FileDown, FileUp, FolderOpen, X } from "lucide-react";
import { api } from "../lib/api";

interface SettingsModalProps {
  onClose: () => void;
  onExportBackup: () => void;
  onImportedConfig: () => void;
}

export function SettingsModal({ onClose, onExportBackup, onImportedConfig }: SettingsModalProps) {
  const dataPath = useQuery({
    queryKey: ["app-data-path"],
    queryFn: () => api.appDataPath(),
    staleTime: Infinity,
  });
  const version = useQuery({
    queryKey: ["app-version"],
    queryFn: () => getVersion(),
    staleTime: Infinity,
  });

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4"
      onClick={onClose}
    >
      <div
        className="w-full max-w-md rounded-xl border border-border bg-surface p-4 shadow-xl"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="mb-3 flex items-center justify-between">
          <h3 className="text-sm font-semibold">Ajustes</h3>
          <button
            onClick={onClose}
            className="rounded p-1 text-muted transition hover:text-foreground"
            title="Cerrar"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="space-y-3 text-sm">
          <div>
            <div className="mb-1 text-xs font-medium text-muted">Base de datos</div>
            <div className="break-all rounded-md border border-border bg-surface-2 px-2 py-1.5 font-mono text-xs text-foreground/80">
              {dataPath.data ?? "…"}
            </div>
            <button
              onClick={() => api.openDataDir()}
              className="mt-1.5 flex items-center gap-1.5 rounded-md border border-border px-2.5 py-1 text-xs text-muted transition hover:border-accent/50 hover:text-accent"
            >
              <FolderOpen className="h-3.5 w-3.5" />
              Abrir carpeta de datos
            </button>
          </div>

          <div className="border-t border-border pt-3">
            <div className="mb-1 text-xs font-medium text-muted">Copia de seguridad</div>
            <button
              onClick={onExportBackup}
              className="flex items-center gap-1.5 rounded-md border border-border px-2.5 py-1 text-xs text-muted transition hover:border-accent/50 hover:text-accent"
            >
              <FolderOpen className="h-3.5 w-3.5" />
              Exportar backup de la base de datos
            </button>
          </div>

          <div className="border-t border-border pt-3">
            <div className="mb-1 text-xs font-medium text-muted">Esquema de organización</div>
            <div className="flex gap-2">
              <button
                onClick={async () => {
                  const path = await api.saveConfigDialog();
                  if (path) await api.exportConfig(path);
                }}
                className="flex items-center gap-1.5 rounded-md border border-border px-2.5 py-1 text-xs text-muted transition hover:border-accent/50 hover:text-accent"
              >
                <FileDown className="h-3.5 w-3.5" />
                Exportar
              </button>
              <button
                onClick={async () => {
                  const path = await api.pickConfigDialog();
                  if (path) {
                    await api.importConfig(path);
                    onImportedConfig();
                  }
                }}
                className="flex items-center gap-1.5 rounded-md border border-border px-2.5 py-1 text-xs text-muted transition hover:border-accent/50 hover:text-accent"
              >
                <FileUp className="h-3.5 w-3.5" />
                Importar
              </button>
            </div>
            <p className="mt-1 text-[11px] text-muted/70">
              Carpetas, colecciones y tags (idempotente por nombre).
            </p>
          </div>

          <div className="border-t border-border pt-3 text-xs text-muted">
            SQX Strategy Organizer · v{version.data ?? "…"}
          </div>
        </div>
      </div>
    </div>
  );
}
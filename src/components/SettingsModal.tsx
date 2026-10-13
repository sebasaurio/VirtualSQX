import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { getVersion } from "@tauri-apps/api/app";
import { FileDown, FileUp, FolderOpen, RefreshCw, X } from "lucide-react";
import { api } from "../lib/api";

interface SettingsModalProps {
  onClose: () => void;
  onExportBackup: () => void;
  onImportedConfig: () => void;
}

export function SettingsModal({ onClose, onExportBackup, onImportedConfig }: SettingsModalProps) {
  const queryClient = useQueryClient();
  const [hubUrl, setHubUrl] = useState("");
  const [apiToken, setApiToken] = useState("");
  const [connectionMessage, setConnectionMessage] = useState<string | null>(null);
  const [connectionError, setConnectionError] = useState<string | null>(null);
  const [browseRepository, setBrowseRepository] = useState(false);
  const [repositorySearch, setRepositorySearch] = useState("");
  const [importingId, setImportingId] = useState<string | null>(null);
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
  const sharedRepository = useQuery({
    queryKey: ["shared_repository_status"],
    queryFn: api.sharedRepositoryStatus,
  });
  const sharedArtifacts = useQuery({
    queryKey: ["shared_artifacts"],
    queryFn: () => api.listSharedArtifacts(),
    enabled: browseRepository && !!sharedRepository.data?.token_configured && !!sharedRepository.data?.hub_url,
    staleTime: 30_000,
  });
  const importArtifact = useMutation({
    mutationFn: api.importSharedArtifact,
    onMutate: (artifact) => setImportingId(artifact.id),
    onSuccess: (path) => {
      setConnectionError(null);
      setConnectionMessage(`Importado y agregado a la biblioteca: ${path}`);
      onImportedConfig();
      void queryClient.invalidateQueries({ queryKey: ["projects"] });
    },
    onError: (error) => {
      setConnectionMessage(null);
      setConnectionError((error as Error).message);
    },
    onSettled: () => setImportingId(null),
  });
  useEffect(() => {
    if (sharedRepository.data) setHubUrl(sharedRepository.data.hub_url);
  }, [sharedRepository.data]);
  const saveConnection = useMutation({
    mutationFn: ({ clearToken = false }: { clearToken?: boolean } = {}) =>
      api.saveSharedRepositoryConfig(hubUrl, apiToken || undefined, clearToken),
    onSuccess: (status) => {
      setApiToken("");
      setConnectionError(null);
      setConnectionMessage(status.token_configured ? "Conexión configurada." : "URL guardada; falta el token API.");
      if (!status.token_configured) setBrowseRepository(false);
      queryClient.setQueryData(["shared_repository_status"], status);
      void queryClient.invalidateQueries({ queryKey: ["shared_artifacts"] });
    },
    onError: (error) => {
      setConnectionMessage(null);
      setConnectionError((error as Error).message);
    },
  });
  const visibleArtifacts = (sharedArtifacts.data ?? []).filter((item) =>
    `${item.filename} ${item.symbol} ${item.timeframe} ${item.objective}`
      .toLowerCase()
      .includes(repositorySearch.trim().toLowerCase()),
  );
  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4"
      onClick={onClose}
    >
      <div
        className="max-h-[88vh] w-full max-w-2xl overflow-y-auto rounded-xl border border-border bg-surface p-4 shadow-xl"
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
            <div className="mb-1 text-xs font-medium text-muted">Repositorio compartido SQXTools</div>
            <label className="mb-2 block text-xs text-muted">
              URL del Hub
              <input
                value={hubUrl}
                onChange={(event) => setHubUrl(event.target.value)}
                placeholder="https://sqxtools.example.com"
                className="mt-1 w-full rounded-md border border-border bg-surface-2 px-2.5 py-2 text-sm text-foreground outline-none focus:border-accent"
              />
            </label>
            <label className="mb-2 block text-xs text-muted">
              Token API del Hub
              <input
                type="password"
                value={apiToken}
                onChange={(event) => setApiToken(event.target.value)}
                placeholder={sharedRepository.data?.token_configured ? "Configurado para esta sesión" : "Token de solo lectura"}
                autoComplete="new-password"
                className="mt-1 w-full rounded-md border border-border bg-surface-2 px-2.5 py-2 text-sm text-foreground outline-none focus:border-accent"
              />
            </label>
            <div className="flex flex-wrap items-center gap-2">
              <button
                disabled={saveConnection.isPending}
                onClick={() => saveConnection.mutate({})}
                className="rounded-md bg-accent px-2.5 py-1.5 text-xs font-medium text-white disabled:opacity-50"
              >
                Guardar conexión
              </button>
              {sharedRepository.data?.token_configured && (
                <button
                  disabled={saveConnection.isPending}
                  onClick={() => saveConnection.mutate({ clearToken: true })}
                  className="rounded-md border border-border px-2.5 py-1.5 text-xs text-muted hover:text-foreground"
                >
                  Desconectar token
                </button>
              )}
              <span className="text-[11px] text-muted">
                {sharedRepository.data?.token_configured ? "Token activo" : "Sin token"}
              </span>
            </div>
            <p className="mt-2 text-[11px] leading-relaxed text-muted/80">
              VirtualSQX solo lee el catálogo y descarga artefactos de SQXTools. El token vive en memoria hasta cerrar la app. También puedes definir SQXTOOLS_HUB_TOKEN al iniciar. No uses claves de Supabase ni credenciales R2.
            </p>
            {connectionMessage && <p role="status" className="mt-2 break-all text-xs text-emerald-400">{connectionMessage}</p>}
            {connectionError && <p role="alert" className="mt-2 text-xs text-red-400">{connectionError}</p>}
            <div className="mt-3 border-t border-border pt-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <div className="text-xs font-medium text-foreground">Catálogo compartido</div>
                  <p className="mt-0.5 text-[11px] text-muted">Proyectos CFX y estrategias SQX guardados por SQXTools.</p>
                </div>
                <div className="flex items-center gap-2">
                  <button
                    disabled={!sharedRepository.data?.token_configured || !hubUrl}
                    onClick={() => setBrowseRepository((open) => !open)}
                    className="flex items-center gap-1.5 rounded-md border border-border px-2.5 py-1.5 text-xs text-muted transition hover:border-accent/50 hover:text-accent disabled:opacity-40"
                  >
                    <RefreshCw className={`h-3.5 w-3.5 ${sharedArtifacts.isFetching ? "animate-spin" : ""}`} />
                    {browseRepository ? "Ocultar catálogo" : "Ver catálogo"}
                  </button>
                </div>
              </div>
              {browseRepository && (
                <div className="mt-3">
                  <input
                    value={repositorySearch}
                    onChange={(event) => setRepositorySearch(event.target.value)}
                    placeholder="Filtrar por nombre, símbolo o timeframe"
                    className="mb-2 w-full rounded-md border border-border bg-surface-2 px-2.5 py-2 text-sm text-foreground outline-none focus:border-accent"
                  />
                  {!sharedRepository.data?.token_configured ? (
                    <p className="py-5 text-center text-xs text-muted">Configura un token API para consultar el catálogo.</p>
                  ) : sharedArtifacts.isLoading ? (
                    <p className="py-5 text-center text-xs text-muted">Consultando el catálogo…</p>
                  ) : sharedArtifacts.isError ? (
                    <p role="alert" className="rounded-md bg-red-400/10 px-3 py-2 text-xs text-red-400">
                      No se pudo cargar el catálogo: {(sharedArtifacts.error as Error).message}
                    </p>
                  ) : (
                    <div className="max-h-64 divide-y divide-border overflow-y-auto rounded-md border border-border">
                      {visibleArtifacts.map((item) => (
                          <div key={item.id} className="flex items-center gap-3 px-3 py-2.5">
                            <div className="min-w-0 flex-1">
                              <div className="truncate text-xs font-medium text-foreground" title={item.filename}>{item.filename}</div>
                              <div className="mt-0.5 truncate text-[11px] text-muted">
                                {item.category === "cfx_project" ? "Proyecto CFX" : "Estrategia SQX"}
                                {item.symbol ? ` · ${item.symbol}` : ""}{item.timeframe ? ` · ${item.timeframe}` : ""}
                                {item.file_size_bytes ? ` · ${(item.file_size_bytes / 1024 / 1024).toFixed(1)} MB` : ""}
                              </div>
                            </div>
                            <button
                              disabled={importingId !== null}
                              onClick={() => importArtifact.mutate(item)}
                              className="shrink-0 rounded-md border border-border px-2.5 py-1.5 text-xs text-muted transition hover:border-accent/50 hover:text-accent disabled:opacity-40"
                            >
                              {importingId === item.id ? "Importando…" : "Importar"}
                            </button>
                          </div>
                        ))}
                      {(sharedArtifacts.data ?? []).length === 0 && (
                        <p className="px-3 py-5 text-center text-xs text-muted">No hay artefactos compartidos en SQXTools.</p>
                      )}
                      {(sharedArtifacts.data ?? []).length > 0 && visibleArtifacts.length === 0 && (
                        <p className="px-3 py-5 text-center text-xs text-muted">No hay resultados para «{repositorySearch}».</p>
                      )}
                    </div>
                  )}
                  <p className="mt-2 text-[11px] text-muted/80">
                    La importación valida el SHA-256 y agrega el archivo a la biblioteca local. La publicación sube el archivo al Vault de SQXTools y registra sus metadatos en el catálogo compartido. Límite por archivo: 32 MB.
                  </p>
                </div>
              )}
            </div>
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

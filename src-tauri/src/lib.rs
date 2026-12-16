// Tauri commands para SQX Strategy Organizer.
// La UI solo habla con estos comandos; el filesystem vive en Rust.

mod logger;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use sqx_application::ports::{
    BacktestRepository, CollectionRepository, CustomProjectFolderRepository,
    CustomProjectRepository, DuplicateGroup, FolderWatcherPort,
    HasherPort, LibraryStats, SourceFolderRepository,
    StrategyListItem, StrategyRepository, TagRepository,
    VirtualFolderRepository,
};
use sqx_application::use_cases::{self, AutoTag, BacktestImportSummary, ScanSummary};
use sqx_domain::backtest_result::{BacktestTarget, Verdict};
use sqx_domain::collections::Collection;
use sqx_domain::custom_project::CustomProjectFolder;
use sqx_domain::source_folder::SourceFolder;
use sqx_domain::strategy::StrategyStatus;
use sqx_domain::tags::Tag;
use sqx_domain::virtual_folder::VirtualFolder;
use sqx_infrastructure::{
    CfxParserImpl, MtReportParserImpl, NotifyFolderWatcher,
    Sha256Hasher, SqliteBacktestRepository, SqliteCollectionRepository,
    SqliteCustomProjectFolderRepository, SqliteCustomProjectRepository, SqliteSourceFolderRepository,
    SqliteStore, SqliteStrategyHistoryRepository, SqliteStrategyRepository,
    SqliteTagRepository, SqliteVirtualFolderRepository, SqxParserImpl,
    WindowsFileSystem, containing_folder,
};
use sqx_shared::Result;
use tauri::{Emitter, Manager, State};

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct SharedRepositoryConfig {
    hub_url: String,
    api_token: String,
}

#[derive(Clone, serde::Serialize)]
struct SharedRepositoryStatus {
    hub_url: String,
    token_configured: bool,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct SharedArtifact {
    id: String,
    filename: String,
    category: String,
    file_type: String,
    file_size_bytes: u64,
    #[serde(default)]
    sha256: String,
    created_at: String,
    symbol: String,
    timeframe: String,
    direction: String,
    objective: String,
    profit_factor: f64,
    win_rate: f64,
    trades: i64,
    sharpe: f64,
    drawdown_pct: f64,
    tags: String,
}

fn shared_config(store: &mut SqliteStore) -> Result<SharedRepositoryConfig> {
    store.conn().query_row(
        "SELECT hub_url FROM shared_repository_config WHERE id = 1",
        [],
        |row| Ok(SharedRepositoryConfig { hub_url: row.get(0)?, api_token: String::new() }),
    ).map_err(Into::into)
}

fn shared_hub_url(raw: &str) -> Result<String> {
    let url = reqwest::Url::parse(raw.trim())
        .map_err(|e| sqx_shared::Error::Message(format!("URL del Hub inválida: {e}")))?;
    let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "::1"));
    if url.scheme() != "https" && !(url.scheme() == "http" && local) {
        return Err(sqx_shared::Error::Message(
            "El Hub debe usar HTTPS; HTTP solo se permite en localhost".into(),
        ));
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err(sqx_shared::Error::Message("La URL del Hub no debe incluir query ni fragmento".into()));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(sqx_shared::Error::Message("La URL del Hub no debe contener credenciales".into()));
    }
    Ok(raw.trim().trim_end_matches('/').to_string())
}

fn shared_http_error(context: &str, error: reqwest::Error) -> sqx_shared::Error {
    sqx_shared::Error::Message(format!("{context}: {error}"))
}

struct AppState {
    store: Arc<Mutex<SqliteStore>>,
    shared_api_token: Mutex<String>,
    watcher: Mutex<Option<NotifyFolderWatcher>>,
    project_watcher: Mutex<Option<NotifyFolderWatcher>>,
}

/// Progreso de un escaneo de carpeta fuente, emitido como `scan-progress`.
#[derive(Clone, serde::Serialize)]
struct ScanProgress {
    folder_id: i64,
    folder_name: String,
    processed: usize,
    total: usize,
}

/// Fin de un escaneo, emitido como `scan-done`.
#[derive(Clone, serde::Serialize)]
struct ScanDone {
    folder_id: i64,
}

/// Lista las carpetas fuente registradas.
#[tauri::command]
fn list_source_folders(state: State<'_, AppState>) -> Result<Vec<SourceFolder>> {
    let mut store = state.store.lock().unwrap();
    let repo = SqliteSourceFolderRepository::new(store.conn());
    repo.list()
}

/// Añade una carpeta fuente (física) a la biblioteca y la escanea al instante.
///
/// Se ejecuta de forma asíncrona (en un hilo de trabajo) para no bloquear la UI;
/// emite eventos `scan-progress` y `scan-done` para que el frontend muestre
/// una barra de progreso mientras se cargan las estrategias.
#[tauri::command]
async fn add_source_folder(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    path: String,
    recursive: bool,
) -> Result<SourceFolder> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut store_guard = store.lock().unwrap();
        let folder = {
            let mut repo = SqliteSourceFolderRepository::new(store_guard.conn());
            use_cases::add_source_folder(&mut repo, &path, recursive)?
        };

        // El scan inmediato evita depender del watcher (que solo reacciona a eventos futuros).
        let fs = WindowsFileSystem;
        let hasher = Sha256Hasher;
        let parser = SqxParserImpl;
        let mut strategy_repo = SqliteStrategyRepository::new(store_guard.conn());
        let folder_id = folder.id;
        let folder_name = folder.name.clone();
        let mut on_progress = |processed: usize, total: usize| {
            let _ = app.emit(
                "scan-progress",
                ScanProgress {
                    folder_id,
                    folder_name: folder_name.clone(),
                    processed,
                    total,
                },
            );
        };
        use_cases::scan_source_folder(
            &fs,
            &hasher,
            &parser,
            &mut strategy_repo,
            &folder,
            &mut on_progress,
        )?;
        let mut source_repo = SqliteSourceFolderRepository::new(store_guard.conn());
        source_repo.update_last_scan(folder.id, use_cases::now_unix())?;
        drop(store_guard);
        let _ = app.emit("scan-done", ScanDone { folder_id });
        Ok(folder)
    })
    .await
    .map_err(|e| sqx_shared::Error::Message(format!("scan task failed: {e}")))?
}

/// Escanea una carpeta fuente: descubre estrategias y actualiza la biblioteca.
///
/// Asíncrono (hilo de trabajo) para no bloquear la UI; emite `scan-progress`
/// y `scan-done` para la barra de progreso.
#[tauri::command]
async fn scan_source_folder(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    folder_id: i64,
) -> Result<ScanSummary> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut store_guard = store.lock().unwrap();
        let folder = {
            let repo = SqliteSourceFolderRepository::new(store_guard.conn());
            repo.get(folder_id)?.ok_or_else(|| {
                sqx_shared::Error::Message(format!("source folder {folder_id} not found"))
            })?
        };

        let fs = WindowsFileSystem;
        let hasher = Sha256Hasher;
        let parser = SqxParserImpl;

        let mut repo = SqliteStrategyRepository::new(store_guard.conn());
        let folder_name = folder.name.clone();
        let mut on_progress = |processed: usize, total: usize| {
            let _ = app.emit(
                "scan-progress",
                ScanProgress {
                    folder_id,
                    folder_name: folder_name.clone(),
                    processed,
                    total,
                },
            );
        };
        let summary = use_cases::scan_source_folder(
            &fs,
            &hasher,
            &parser,
            &mut repo,
            &folder,
            &mut on_progress,
        )?;

        let mut source_repo = SqliteSourceFolderRepository::new(store_guard.conn());
        source_repo.update_last_scan(folder.id, use_cases::now_unix())?;
        let auto_tags = summary.auto_tags.clone();
        drop(store_guard);
        apply_auto_tags(&store, auto_tags);
        let _ = app.emit("scan-done", ScanDone { folder_id });
        Ok(summary)
    })
    .await
    .map_err(|e| sqx_shared::Error::Message(format!("scan task failed: {e}")))?
}

/// Aplica los tags automáticos sugeridos por un scan (broker + instrumento).
/// Se llama tras liberar el lock del store (ignora errores por estrategia).
fn apply_auto_tags(store: &Arc<Mutex<SqliteStore>>, auto_tags: Vec<AutoTag>) {
    if auto_tags.is_empty() {
        return;
    }
    let mut guard = store.lock().unwrap();
    let mut tag_repo = SqliteTagRepository::new(guard.conn());
    for auto in auto_tags {
        for name in auto.tags {
            let _ = use_cases::add_tag_to_strategy(&mut tag_repo, auto.strategy_id, &name);
        }
    }
}

/// Lista estrategias con su carpeta virtual, combinando filtros.
#[tauri::command]
fn list_strategies(
    state: State<'_, AppState>,
    folder_id: Option<i64>,
    status: Option<String>,
    search: Option<String>,
    instrument: Option<String>,
    broker: Option<String>,
) -> Result<Vec<StrategyListItem>> {
    let mut store = state.store.lock().unwrap();
    let repo = SqliteStrategyRepository::new(store.conn());
    let parsed_status = status.as_deref().and_then(parse_status_from_str);
    use_cases::list_filtered_strategy_items(
        &repo,
        folder_id,
        parsed_status,
        search.as_deref(),
        instrument.as_deref(),
        broker.as_deref(),
    )
}

/// Escanea todas las carpetas fuente habilitadas (asíncrono, con progreso).
#[tauri::command]
async fn scan_all_source_folders(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<ScanSummary> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut store_guard = store.lock().unwrap();
        let folders = {
            let repo = SqliteSourceFolderRepository::new(store_guard.conn());
            repo.list()?
        };

        let fs = WindowsFileSystem;
        let hasher = Sha256Hasher;
        let parser = SqxParserImpl;

        let mut total = ScanSummary {
            added: 0,
            updated: 0,
            scanned: 0,
            auto_tags: Vec::new(),
        };
        for folder in folders {
            if !folder.enabled {
                continue;
            }
            let mut strategy_repo = SqliteStrategyRepository::new(store_guard.conn());
            let folder_name = folder.name.clone();
            let mut on_progress = |processed: usize, total_files: usize| {
                let _ = app.emit(
                    "scan-progress",
                    ScanProgress {
                        folder_id: folder.id,
                        folder_name: folder_name.clone(),
                        processed,
                        total: total_files,
                    },
                );
            };
            let summary = use_cases::scan_source_folder(
                &fs,
                &hasher,
                &parser,
                &mut strategy_repo,
                &folder,
                &mut on_progress,
            )?;
            total.added += summary.added;
            total.updated += summary.updated;
            total.scanned += summary.scanned;
            total.auto_tags.extend(summary.auto_tags);
            let mut source_repo = SqliteSourceFolderRepository::new(store_guard.conn());
            source_repo.update_last_scan(folder.id, use_cases::now_unix())?;
        }
        let auto_tags = std::mem::take(&mut total.auto_tags);
        drop(store_guard);
        apply_auto_tags(&store, auto_tags);
        let _ = app.emit("scan-done", ScanDone { folder_id: 0 });
        Ok(total)
    })
    .await
    .map_err(|e| sqx_shared::Error::Message(format!("scan task failed: {e}")))?
}

/// Elimina el registro de una carpeta fuente y las estrategias indexadas de ella.
#[tauri::command]
fn remove_source_folder(state: State<'_, AppState>, folder_id: i64) -> Result<()> {
    let mut store = state.store.lock().unwrap();
    let prefix = {
        let repo = SqliteSourceFolderRepository::new(store.conn());
        repo.get(folder_id)?.map(|f| f.path).unwrap_or_default()
    };
    {
        let mut strategy_repo = SqliteStrategyRepository::new(store.conn());
        use_cases::remove_strategies_by_path_prefix(&mut strategy_repo, &prefix)?;
    }
    let mut source_repo = SqliteSourceFolderRepository::new(store.conn());
    source_repo.delete(folder_id)
}

/// Borra de la biblioteca todos los registros con estado UNORGANIZED.
/// Devuelve cuántas se borraron; no toca los archivos físicos.
#[tauri::command]
fn remove_unorganized_strategies(state: State<'_, AppState>) -> Result<usize> {
    let mut store = state.store.lock().unwrap();
    let mut repo = SqliteStrategyRepository::new(store.conn());
    use_cases::remove_unorganized_strategies(&mut repo)
}

/// Estadísticas de la biblioteca (totales y por estado).
#[tauri::command]
fn library_stats(state: State<'_, AppState>) -> Result<LibraryStats> {
    let mut store = state.store.lock().unwrap();
    let repo = SqliteStrategyRepository::new(store.conn());
    use_cases::library_stats(&repo)
}

/// Estrategias con el mismo hash (posibles duplicados entre carpetas).
#[tauri::command]
fn list_duplicates(state: State<'_, AppState>) -> Result<Vec<DuplicateGroup>> {
    let mut store = state.store.lock().unwrap();
    let repo = SqliteStrategyRepository::new(store.conn());
    use_cases::list_duplicates(&repo)
}

/// Exporta un backup de la base de datos al destino indicado.
#[tauri::command]
fn export_backup(dest_path: String) -> Result<()> {
    let src = sqx_infrastructure::app_data_dir()?.join("database.sqlite");
    std::fs::copy(&src, &dest_path).map_err(|e| sqx_shared::Error::Io(e.to_string()))?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Vigilancia automática de carpetas fuente
// ---------------------------------------------------------------------------

/// Escanea una carpeta fuente por id (usado desde el hilo del watcher).
fn scan_folder_internal(app: &tauri::AppHandle, store: &Arc<Mutex<SqliteStore>>, folder_id: i64) {
    let mut conn_guard = store.lock().unwrap();
    let folder = {
        let repo = SqliteSourceFolderRepository::new(conn_guard.conn());
        match repo.get(folder_id) {
            Ok(Some(f)) => f,
            _ => return,
        }
    };
    let fs = WindowsFileSystem;
    let hasher = Sha256Hasher;
    let parser = SqxParserImpl;
    let mut repo = SqliteStrategyRepository::new(conn_guard.conn());
    let folder_name = folder.name.clone();
    let mut on_progress = |processed: usize, total: usize| {
        let _ = app.emit(
            "scan-progress",
            ScanProgress {
                folder_id,
                folder_name: folder_name.clone(),
                processed,
                total,
            },
        );
    };
    let summary =
        use_cases::scan_source_folder(&fs, &hasher, &parser, &mut repo, &folder, &mut on_progress);
    let auto_tags = match &summary {
        Ok(s) => s.auto_tags.clone(),
        Err(_) => Vec::new(),
    };
    if summary.is_ok() {
        let mut source_repo = SqliteSourceFolderRepository::new(conn_guard.conn());
        let _ = source_repo.update_last_scan(folder.id, use_cases::now_unix());
    }
    drop(conn_guard);
    apply_auto_tags(store, auto_tags);
    let _ = app.emit("scan-done", ScanDone { folder_id });
}

/// Arranca (o reconstruye) la vigilancia sobre todas las carpetas fuente.
#[tauri::command]
fn start_watching(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<()> {
    let paths: Vec<PathBuf> = {
        let mut conn_guard = state.store.lock().unwrap();
        let repo = SqliteSourceFolderRepository::new(conn_guard.conn());
        repo.list()?
            .into_iter()
            .filter(|f| f.enabled)
            .map(|f| PathBuf::from(f.path))
            .collect()
    };

    let mut watcher_guard = state.watcher.lock().unwrap();
    let watcher = watcher_guard.get_or_insert_with(NotifyFolderWatcher::new);

    let store = state.store.clone();
    let handle = app.clone();
    watcher.watch(&paths, true, move |changed_path: PathBuf| {
        let folders: Vec<(i64, PathBuf)> = {
            let mut conn_guard = store.lock().unwrap();
            let repo = SqliteSourceFolderRepository::new(conn_guard.conn());
            match repo.list() {
                Ok(fs) => fs
                    .into_iter()
                    .filter(|f| f.enabled)
                    .map(|f| (f.id, PathBuf::from(f.path)))
                    .collect(),
                Err(_) => Vec::new(),
            }
        };
        if let Some(id) = containing_folder(&changed_path, &folders) {
            scan_folder_internal(&handle, &store, id);
        }
        let _ = handle.emit("library-changed", ());
    })
}

/// Detiene la vigilancia automática.
#[tauri::command]
fn stop_watching(state: State<'_, AppState>) -> Result<()> {
    if let Some(mut watcher) = state.watcher.lock().unwrap().take() {
        watcher.stop();
    }
    Ok(())
}

/// Indica si la vigilancia automática está activa.
#[tauri::command]
fn is_watching(state: State<'_, AppState>) -> Result<bool> {
    Ok(state.watcher.lock().unwrap().is_some())
}

// ---------------------------------------------------------------------------
// Proyectos personalizados (.cfx)
// ---------------------------------------------------------------------------

/// Lista las carpetas fuente de proyectos registradas.
#[tauri::command]
fn list_custom_project_folders(state: State<'_, AppState>) -> Result<Vec<CustomProjectFolder>> {
    let mut store = state.store.lock().unwrap();
    let repo = SqliteCustomProjectFolderRepository::new(store.conn());
    repo.list()
}

/// Añade una carpeta fuente de proyectos y la escanea al instante (async).
#[tauri::command]
async fn add_custom_project_folder(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    path: String,
    recursive: bool,
) -> Result<CustomProjectFolder> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let folder = {
            let mut store_guard = store.lock().unwrap();
            let mut repo = SqliteCustomProjectFolderRepository::new(store_guard.conn());
            use_cases::add_custom_project_folder(&mut repo, &path, recursive)?
        };
        scan_project_folder_internal(&app, &store, &folder)?;
        Ok(folder)
    })
    .await
    .map_err(|e| sqx_shared::Error::Message(format!("scan task failed: {e}")))?
}

/// Escanea una carpeta fuente de proyectos por id (async, con progreso).
#[tauri::command]
async fn scan_custom_project_folder(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    folder_id: i64,
) -> Result<ScanSummary> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let folder = {
            let mut store_guard = store.lock().unwrap();
            let repo = SqliteCustomProjectFolderRepository::new(store_guard.conn());
            repo.get(folder_id)?.ok_or_else(|| {
                sqx_shared::Error::Message(format!("project folder {folder_id} not found"))
            })?
        };
        let summary = scan_project_folder_internal(&app, &store, &folder)?;
        let _ = app.emit("project-scan-done", ScanDone { folder_id });
        Ok(summary)
    })
    .await
    .map_err(|e| sqx_shared::Error::Message(format!("scan task failed: {e}")))?
}

/// Escanea todas las carpetas fuente de proyectos habilitadas.
#[tauri::command]
async fn scan_all_custom_project_folders(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<ScanSummary> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let folders = {
            let mut store_guard = store.lock().unwrap();
            let repo = SqliteCustomProjectFolderRepository::new(store_guard.conn());
            repo.list()?
        };
        let mut total = ScanSummary {
            added: 0,
            updated: 0,
            scanned: 0,
            auto_tags: Vec::new(),
        };
        for folder in folders {
            if !folder.enabled {
                continue;
            }
            let summary = scan_project_folder_internal(&app, &store, &folder)?;
            total.added += summary.added;
            total.updated += summary.updated;
            total.scanned += summary.scanned;
        }
        let _ = app.emit("project-scan-done", ScanDone { folder_id: 0 });
        Ok(total)
    })
    .await
    .map_err(|e| sqx_shared::Error::Message(format!("scan task failed: {e}")))?
}

/// Elimina una carpeta fuente de proyectos y los proyectos indexados de ella.
#[tauri::command]
fn remove_custom_project_folder(state: State<'_, AppState>, folder_id: i64) -> Result<()> {
    let mut store = state.store.lock().unwrap();
    let prefix = {
        let repo = SqliteCustomProjectFolderRepository::new(store.conn());
        repo.get(folder_id)?.map(|f| f.path).unwrap_or_default()
    };
    {
        let mut repo = SqliteCustomProjectRepository::new(store.conn());
        use_cases::remove_projects_by_path_prefix(&mut repo, &prefix)?;
    }
    let mut repo = SqliteCustomProjectFolderRepository::new(store.conn());
    repo.delete(folder_id)
}

/// Lista los proyectos con el nombre de su carpeta fuente.
#[tauri::command]
fn list_custom_projects(
    state: State<'_, AppState>,
) -> Result<Vec<sqx_application::ports::ProjectListItem>> {
    let mut store = state.store.lock().unwrap();
    let folder_names: std::collections::HashMap<i64, String> = {
        let repo = SqliteCustomProjectFolderRepository::new(store.conn());
        repo.list()?.into_iter().map(|f| (f.id, f.name)).collect()
    };
    let repo = SqliteCustomProjectRepository::new(store.conn());
    use_cases::list_custom_project_items(&repo, &folder_names)
}

#[tauri::command]
fn custom_project_counts(
    state: State<'_, AppState>,
) -> Result<sqx_application::ports::CustomProjectCounts> {
    let mut store = state.store.lock().unwrap();
    let repo = SqliteCustomProjectRepository::new(store.conn());
    use_cases::custom_project_counts(&repo)
}

/// Detalle de un proyecto (tareas, databanks, versiones, config de cada tarea).
#[tauri::command]
fn get_custom_project_detail(
    state: State<'_, AppState>,
    project_id: i64,
) -> Result<Option<sqx_application::ports::CustomProjectDetail>> {
    let mut store = state.store.lock().unwrap();
    let folder_id = {
        let prepo = SqliteCustomProjectRepository::new(store.conn());
        prepo.get(project_id)?.map(|p| p.folder_id)
    };
    let folder_name = match folder_id {
        Some(fid) => {
            let frepo = SqliteCustomProjectFolderRepository::new(store.conn());
            frepo
                .get(fid)?
                .map(|f| f.name)
                .unwrap_or_else(|| fid.to_string())
        }
        None => project_id.to_string(),
    };
    let repo = SqliteCustomProjectRepository::new(store.conn());
    use_cases::get_custom_project_detail(
        &repo,
        &folder_name,
        &WindowsFileSystem,
        &CfxParserImpl,
        project_id,
    )
}

/// Guarda las notas libres del usuario sobre un proyecto.
#[tauri::command]
fn set_custom_project_notes(
    state: State<'_, AppState>,
    project_id: i64,
    notes: String,
) -> Result<()> {
    let mut store = state.store.lock().unwrap();
    {
        let mut repo = SqliteCustomProjectRepository::new(store.conn());
        repo.set_notes(project_id, &notes)?;
    }
    record_project_history(&mut store, project_id, "notes", None);
    Ok(())
}

/// Marca (o desmarca) un proyecto como favorito.
#[tauri::command]
fn set_custom_project_favorite(
    state: State<'_, AppState>,
    project_id: i64,
    favorite: bool,
) -> Result<()> {
    let mut store = state.store.lock().unwrap();
    let mut repo = SqliteCustomProjectRepository::new(store.conn());
    use_cases::set_custom_project_favorite(&mut repo, project_id, favorite)
}

/// Añade un tag a un proyecto (lo crea si no existe).
#[tauri::command]
fn add_custom_project_tag(
    state: State<'_, AppState>,
    project_id: i64,
    name: String,
) -> Result<sqx_domain::tags::Tag> {
    let mut store = state.store.lock().unwrap();
    let tag = {
        let mut tag_repo = SqliteTagRepository::new(store.conn());
        use_cases::add_custom_project_tag(&mut tag_repo, project_id, &name)?
    };
    record_project_history(&mut store, project_id, "tag_add", Some(&name));
    Ok(tag)
}

/// Quita un tag de un proyecto (no borra el tag).
#[tauri::command]
fn remove_custom_project_tag(
    state: State<'_, AppState>,
    project_id: i64,
    name: String,
) -> Result<()> {
    let mut store = state.store.lock().unwrap();
    {
        let mut tag_repo = SqliteTagRepository::new(store.conn());
        use_cases::remove_custom_project_tag(&mut tag_repo, project_id, &name)?;
    }
    record_project_history(&mut store, project_id, "tag_remove", Some(&name));
    Ok(())
}

/// Elimina el registro de un proyecto (no toca el archivo físico).
#[tauri::command]
fn remove_custom_project(state: State<'_, AppState>, project_id: i64) -> Result<()> {
    let mut store = state.store.lock().unwrap();
    let mut repo = SqliteCustomProjectRepository::new(store.conn());
    repo.remove(project_id)
}

/// Lista las versiones de un proyecto (más reciente primero).
#[tauri::command]
fn list_custom_project_versions(
    state: State<'_, AppState>,
    project_id: i64,
) -> Result<Vec<sqx_domain::custom_project::ProjectVersion>> {
    let mut store = state.store.lock().unwrap();
    let repo = SqliteCustomProjectRepository::new(store.conn());
    repo.list_versions(project_id)
}

/// Restaura una versión guardada del proyecto (con snapshot de seguridad previo).
#[tauri::command]
fn restore_custom_project_version(
    state: State<'_, AppState>,
    project_id: i64,
    version_id: i64,
) -> Result<()> {
    let mut store = state.store.lock().unwrap();
    let mut repo = SqliteCustomProjectRepository::new(store.conn());
    use_cases::restore_custom_project_version(
        &mut repo,
        &WindowsFileSystem,
        &Sha256Hasher,
        &CfxParserImpl,
        project_id,
        version_id,
    )
}

/// Duplica un proyecto (copia junto al original, renombrando el name interno).
#[tauri::command]
fn duplicate_custom_project(
    state: State<'_, AppState>,
    project_id: i64,
) -> Result<sqx_domain::custom_project::CustomProject> {
    let mut store = state.store.lock().unwrap();
    let mut repo = SqliteCustomProjectRepository::new(store.conn());
    use_cases::duplicate_custom_project(&mut repo, &WindowsFileSystem, &CfxParserImpl, project_id)
}

/// Lista el historial de eventos de un proyecto.
#[tauri::command]
fn list_custom_project_history(
    state: State<'_, AppState>,
    project_id: i64,
) -> Result<Vec<sqx_domain::custom_project::CustomProjectHistoryEntry>> {
    let mut store = state.store.lock().unwrap();
    let repo = SqliteCustomProjectRepository::new(store.conn());
    repo.list_history(project_id)
}

/// Abre un proyecto `.cfx` con su aplicación asociada (SQX).
#[tauri::command]
fn open_custom_project_file(file_path: String) -> Result<()> {
    tauri_plugin_opener::open_path(&file_path, None::<&str>)
        .map_err(|e| sqx_shared::Error::Message(format!("Failed to open file: {e}")))?;
    Ok(())
}

/// Muestra un proyecto en el Explorador de Windows (seleccionado).
#[tauri::command]
fn reveal_custom_project_file(file_path: String) -> Result<()> {
    tauri_plugin_opener::reveal_item_in_dir(&file_path)
        .map_err(|e| sqx_shared::Error::Message(format!("Failed to reveal file: {e}")))?;
    Ok(())
}

/// Registra un evento de historial para un proyecto (ignora errores).
fn record_project_history(
    store: &mut SqliteStore,
    project_id: i64,
    action: &str,
    detail: Option<&str>,
) {
    let mut repo = SqliteCustomProjectRepository::new(store.conn());
    let _ = repo.add_history(project_id, action, detail);
}

/// Escanea una carpeta fuente de proyectos (emite `project-scan-progress`).
fn scan_project_folder_internal(
    app: &tauri::AppHandle,
    store: &Arc<Mutex<SqliteStore>>,
    folder: &CustomProjectFolder,
) -> Result<ScanSummary> {
    let mut store_guard = store.lock().unwrap();
    let fs = WindowsFileSystem;
    let hasher = Sha256Hasher;
    let parser = CfxParserImpl;
    let folder_name = folder.name.clone();
    let folder_id = folder.id;
    let mut on_progress = |processed: usize, total: usize| {
        let _ = app.emit(
            "project-scan-progress",
            ScanProgress {
                folder_id,
                folder_name: folder_name.clone(),
                processed,
                total,
            },
        );
    };
    let summary = {
        let mut repo = SqliteCustomProjectRepository::new(store_guard.conn());
        use_cases::scan_custom_projects_folder(
            &fs,
            &hasher,
            &parser,
            &mut repo,
            folder,
            &mut on_progress,
        )?
    };
    let mut folder_repo = SqliteCustomProjectFolderRepository::new(store_guard.conn());
    folder_repo.update_last_scan(folder.id, use_cases::now_unix())?;
    Ok(summary)
}

/// Arranca (o reconstruye) la vigilancia sobre las carpetas de proyectos.
#[tauri::command]
fn start_watching_projects(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<()> {
    let paths: Vec<std::path::PathBuf> = {
        let mut conn_guard = state.store.lock().unwrap();
        let repo = SqliteCustomProjectFolderRepository::new(conn_guard.conn());
        repo.list()?
            .into_iter()
            .filter(|f| f.enabled)
            .map(|f| std::path::PathBuf::from(f.path))
            .collect()
    };

    let mut watcher_guard = state.project_watcher.lock().unwrap();
    let watcher = watcher_guard.get_or_insert_with(NotifyFolderWatcher::new);

    let store = state.store.clone();
    let handle = app.clone();
    watcher.watch(&paths, true, move |_changed_path: std::path::PathBuf| {
        let folders: Vec<CustomProjectFolder> = {
            let mut conn_guard = store.lock().unwrap();
            let repo = SqliteCustomProjectFolderRepository::new(conn_guard.conn());
            match repo.list() {
                Ok(fs) => fs.into_iter().filter(|f| f.enabled).collect(),
                Err(_) => Vec::new(),
            }
        };
        for folder in folders {
            let _ = scan_project_folder_internal(&handle, &store, &folder);
        }
        let _ = handle.emit("projects-changed", ());
    })
}

/// Indica si la vigilancia de proyectos está activa.
#[tauri::command]
fn is_watching_projects(state: State<'_, AppState>) -> Result<bool> {
    Ok(state.project_watcher.lock().unwrap().is_some())
}

// ---------------------------------------------------------------------------
// Backtests (reportes de MetaTrader)
// ---------------------------------------------------------------------------

/// Construye los mapas de nombres de estrategias y proyectos para resolver los
/// vínculos de los reportes de backtest.
fn backtest_name_maps(
    store: &mut SqliteStore,
) -> (std::collections::HashMap<i64, String>, std::collections::HashMap<i64, String>) {
    let strategy_names: std::collections::HashMap<i64, String> = {
        let repo = SqliteStrategyRepository::new(store.conn());
        repo.list(None, None)
            .unwrap_or_default()
            .into_iter()
            .map(|s| (s.id, s.display_name))
            .collect()
    };
    let project_names: std::collections::HashMap<i64, String> = {
        let repo = SqliteCustomProjectRepository::new(store.conn());
        repo.list()
            .unwrap_or_default()
            .into_iter()
            .map(|p| (p.id, p.display_name))
            .collect()
    };
    (strategy_names, project_names)
}

/// Construye la instantánea de cada estrategia (nombre, fitness SQX y
/// métricas del `.sqx`) para la comparativa de backtests.
fn backtest_strategy_snapshots(
    store: &mut SqliteStore,
) -> std::collections::HashMap<i64, sqx_application::ports::SqxStrategySnapshot> {
    let repo = SqliteStrategyRepository::new(store.conn());
    repo.list(None, None)
        .unwrap_or_default()
        .into_iter()
        .map(|s| {
            (
                s.id,
                sqx_application::ports::SqxStrategySnapshot {
                    name: s.display_name,
                    fitness_is: s.fitness_is,
                    fitness_fs: s.fitness_fs,
                    fitness_oos: s.fitness_oos,
                    metrics: s.sqx_metrics,
                },
            )
        })
        .collect()
}

/// Importa uno o más reportes HTML de backtest de MetaTrader.
#[tauri::command]
fn import_backtest_reports(
    state: State<'_, AppState>,
    file_paths: Vec<String>,
    strategy_id: Option<i64>,
    custom_project_id: Option<i64>,
) -> Result<BacktestImportSummary> {
    let mut store = state.store.lock().unwrap();
    let mut repo = SqliteBacktestRepository::new(store.conn());
    use_cases::import_backtest_reports(
        &WindowsFileSystem,
        &Sha256Hasher,
        &MtReportParserImpl,
        &mut repo,
        &file_paths,
        strategy_id,
        custom_project_id,
    )
}

/// Lista los reportes de backtest con sus vínculos y tags.
#[tauri::command]
fn list_backtest_results(
    state: State<'_, AppState>,
) -> Result<Vec<sqx_application::ports::BacktestListItem>> {
    let mut store = state.store.lock().unwrap();
    let (strategy_names, project_names) = backtest_name_maps(&mut store);
    let tags = {
        let repo = SqliteBacktestRepository::new(store.conn());
        repo.tag_names_for_backtests().unwrap_or_default()
    };
    let repo = SqliteBacktestRepository::new(store.conn());
    use_cases::list_backtest_items(&repo, &strategy_names, &project_names, &tags)
}

/// Criterios de aceptación de un proyecto `.cfx` (los "Criterios de
/// aceptación" extraídos de sus tareas). Vacío si el proyecto no existe o el
/// archivo ya no está en disco.
fn project_acceptance_criteria(store: &mut SqliteStore, project_id: i64) -> Vec<String> {
    let folder_id = {
        let prepo = SqliteCustomProjectRepository::new(store.conn());
        prepo.get(project_id).ok().flatten().map(|p| p.folder_id)
    };
    let folder_name = match folder_id {
        Some(fid) => {
            let frepo = SqliteCustomProjectFolderRepository::new(store.conn());
            frepo
                .get(fid)
                .ok()
                .flatten()
                .map(|f| f.name)
                .unwrap_or_else(|| fid.to_string())
        }
        None => project_id.to_string(),
    };
    let prepo = SqliteCustomProjectRepository::new(store.conn());
    use_cases::get_custom_project_detail(
        &prepo,
        &folder_name,
        &WindowsFileSystem,
        &CfxParserImpl,
        project_id,
    )
    .ok()
    .flatten()
    .map(|d| {
        d.task_details
            .iter()
            .flat_map(|t| t.key_values.iter())
            .filter(|(k, _)| k == "Criterios de aceptación")
            .map(|(_, v)| v.clone())
            .collect()
    })
    .unwrap_or_default()
}

/// Detalle de un reporte: marcas, tags y criterios del proyecto vinculado.
#[tauri::command]
fn get_backtest_detail(
    state: State<'_, AppState>,
    result_id: i64,
) -> Result<Option<sqx_application::ports::BacktestDetail>> {
    let mut store = state.store.lock().unwrap();
    let (strategy_names, project_names) = backtest_name_maps(&mut store);

    // Criterios de aceptación del proyecto `.cfx` vinculado (si hay).
    let linked_project_id = {
        let repo = SqliteBacktestRepository::new(store.conn());
        repo.get(result_id)?.and_then(|r| r.custom_project_id)
    };
    let criteria = match linked_project_id {
        Some(pid) => project_acceptance_criteria(&mut store, pid),
        None => Vec::new(),
    };

    let tags: Vec<String> = {
        let tag_repo = SqliteTagRepository::new(store.conn());
        tag_repo
            .for_backtest(result_id)
            .unwrap_or_default()
            .into_iter()
            .map(|t| t.name)
            .collect()
    };

    let repo = SqliteBacktestRepository::new(store.conn());
    use_cases::get_backtest_detail(
        &repo,
        result_id,
        &strategy_names,
        &project_names,
        tags,
        criteria,
    )
}

/// Elimina el registro de un reporte (no toca el archivo físico).
#[tauri::command]
fn remove_backtest_result(state: State<'_, AppState>, result_id: i64) -> Result<()> {
    let mut store = state.store.lock().unwrap();
    let mut repo = SqliteBacktestRepository::new(store.conn());
    use_cases::remove_backtest(&mut repo, result_id)
}

/// Cambia el veredicto de un reporte (PENDING / APPROVED / REJECTED).
#[tauri::command]
fn set_backtest_verdict(
    state: State<'_, AppState>,
    result_id: i64,
    verdict: String,
) -> Result<()> {
    let mut store = state.store.lock().unwrap();
    let mut repo = SqliteBacktestRepository::new(store.conn());
    use_cases::set_backtest_verdict(&mut repo, result_id, Verdict::from_str(&verdict))
}

/// Guarda las notas del usuario sobre un reporte.
#[tauri::command]
fn set_backtest_notes(state: State<'_, AppState>, result_id: i64, notes: String) -> Result<()> {
    let mut store = state.store.lock().unwrap();
    let mut repo = SqliteBacktestRepository::new(store.conn());
    use_cases::set_backtest_notes(&mut repo, result_id, &notes)
}

/// Vincula (o desvincula) un reporte a una estrategia.
#[tauri::command]
fn link_backtest_strategy(
    state: State<'_, AppState>,
    result_id: i64,
    strategy_id: Option<i64>,
) -> Result<()> {
    let mut store = state.store.lock().unwrap();
    let mut repo = SqliteBacktestRepository::new(store.conn());
    use_cases::link_backtest_strategy(&mut repo, result_id, strategy_id)
}

/// Vincula (o desvincula) un reporte a un proyecto `.cfx`.
#[tauri::command]
fn link_backtest_project(
    state: State<'_, AppState>,
    result_id: i64,
    custom_project_id: Option<i64>,
) -> Result<()> {
    let mut store = state.store.lock().unwrap();
    let mut repo = SqliteBacktestRepository::new(store.conn());
    use_cases::link_backtest_project(&mut repo, result_id, custom_project_id)
}

/// Marca/desmarca una métrica de un reporte como buena/mala (`is_good` None la quita).
#[tauri::command]
fn mark_backtest_metric(
    state: State<'_, AppState>,
    result_id: i64,
    metric_key: String,
    is_good: Option<bool>,
    note: Option<String>,
) -> Result<()> {
    let mut store = state.store.lock().unwrap();
    let mut repo = SqliteBacktestRepository::new(store.conn());
    use_cases::mark_backtest_metric(&mut repo, result_id, &metric_key, is_good, note.as_deref())
}

/// Añade un tag a un reporte (lo crea si no existe).
#[tauri::command]
fn add_backtest_tag(state: State<'_, AppState>, result_id: i64, name: String) -> Result<Tag> {
    let mut store = state.store.lock().unwrap();
    let mut tag_repo = SqliteTagRepository::new(store.conn());
    use_cases::add_tag_to_backtest(&mut tag_repo, result_id, &name)
}

/// Quita un tag de un reporte (no borra el tag).
#[tauri::command]
fn remove_backtest_tag(state: State<'_, AppState>, result_id: i64, name: String) -> Result<()> {
    let mut store = state.store.lock().unwrap();
    let mut tag_repo = SqliteTagRepository::new(store.conn());
    use_cases::remove_tag_from_backtest(&mut tag_repo, result_id, &name)
}

/// Tabla comparativa entre varios reportes, con el fitness SQX de las
/// estrategias vinculadas y los criterios de aceptación de los proyectos
/// `.cfx` vinculados como referencia SQX por métrica.
#[tauri::command]
fn get_backtest_comparison(
    state: State<'_, AppState>,
    result_ids: Vec<i64>,
) -> Result<sqx_application::ports::BacktestComparison> {
    let mut store = state.store.lock().unwrap();
    let (_, project_names) = backtest_name_maps(&mut store);
    let strategies = backtest_strategy_snapshots(&mut store);

    // Proyectos `.cfx` vinculados a los reportes comparados (sin duplicados).
    let linked_projects: Vec<i64> = {
        let repo = SqliteBacktestRepository::new(store.conn());
        let mut ids: Vec<i64> = result_ids
            .iter()
            .filter_map(|id| repo.get(*id).ok().flatten())
            .filter_map(|r| r.custom_project_id)
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    };
    let mut project_criteria: std::collections::HashMap<i64, Vec<String>> =
        std::collections::HashMap::new();
    for pid in linked_projects {
        let criteria = project_acceptance_criteria(&mut store, pid);
        if !criteria.is_empty() {
            project_criteria.insert(pid, criteria);
        }
    }

    let repo = SqliteBacktestRepository::new(store.conn());
    use_cases::get_backtest_comparison(
        &repo,
        &result_ids,
        &strategies,
        &project_names,
        &project_criteria,
    )
}

/// Lista los objetivos del usuario por métrica.
#[tauri::command]
fn list_backtest_targets(state: State<'_, AppState>) -> Result<Vec<BacktestTarget>> {
    let mut store = state.store.lock().unwrap();
    let repo = SqliteBacktestRepository::new(store.conn());
    use_cases::list_backtest_targets(&repo)
}

/// Establece (o actualiza) un objetivo del usuario para una métrica.
#[tauri::command]
fn set_backtest_target(
    state: State<'_, AppState>,
    metric_key: String,
    operator: String,
    value: f64,
) -> Result<()> {
    let mut store = state.store.lock().unwrap();
    let mut repo = SqliteBacktestRepository::new(store.conn());
    use_cases::set_backtest_target(&mut repo, &metric_key, &operator, value)
}

/// Elimina un objetivo del usuario.
#[tauri::command]
fn remove_backtest_target(state: State<'_, AppState>, metric_key: String) -> Result<()> {
    let mut store = state.store.lock().unwrap();
    let mut repo = SqliteBacktestRepository::new(store.conn());
    use_cases::remove_backtest_target(&mut repo, &metric_key)
}

/// Registra un evento de historial para una estrategia. Ignora errores
/// (el historial nunca debe romper la operación principal).
fn record_history(store: &mut SqliteStore, strategy_id: i64, action: &str, detail: Option<&str>) {
    let mut repo = SqliteStrategyHistoryRepository::new(store.conn());
    let _ = use_cases::add_strategy_history(&mut repo, strategy_id, action, detail);
}

/// Devuelve el nombre de una carpeta virtual (o el texto dado si no existe).
fn folder_name(store: &mut SqliteStore, folder_id: Option<i64>) -> String {
    match folder_id {
        Some(id) => {
            let repo = SqliteVirtualFolderRepository::new(store.conn());
            repo.get(id)
                .ok()
                .flatten()
                .map(|f| f.name)
                .unwrap_or_else(|| id.to_string())
        }
        None => "Unorganized".to_string(),
    }
}

/// Devuelve el nombre de una colección (o el texto dado si no existe).
fn collection_name(store: &mut SqliteStore, collection_id: i64) -> String {
    let repo = SqliteCollectionRepository::new(store.conn());
    repo.get(collection_id)
        .ok()
        .flatten()
        .map(|c| c.name)
        .unwrap_or_else(|| collection_id.to_string())
}

/// Mueve una estrategia a una carpeta virtual (o a Unorganized con `None`).
#[tauri::command]
fn move_strategy_to_folder(
    state: State<'_, AppState>,
    strategy_id: i64,
    folder_id: Option<i64>,
) -> Result<()> {
    let mut store = state.store.lock().unwrap();
    {
        let mut repo = SqliteStrategyRepository::new(store.conn());
        use_cases::move_strategy_to_folder(&mut repo, strategy_id, folder_id)?;
    }
    let name = folder_name(&mut store, folder_id);
    record_history(&mut store, strategy_id, "folder", Some(&name));
    Ok(())
}

/// Cambia el estado definido por el usuario de una estrategia.
#[tauri::command]
fn set_strategy_status(state: State<'_, AppState>, strategy_id: i64, status: String) -> Result<()> {
    let parsed = parse_status_from_str(&status)
        .ok_or_else(|| sqx_shared::Error::Message(format!("invalid status {status}")))?;
    let mut store = state.store.lock().unwrap();
    {
        let mut repo = SqliteStrategyRepository::new(store.conn());
        use_cases::set_strategy_status(&mut repo, strategy_id, parsed)?;
    }
    record_history(&mut store, strategy_id, "status", Some(&status));
    Ok(())
}

/// Guarda las notas libres del usuario sobre una estrategia.
#[tauri::command]
fn set_strategy_notes(state: State<'_, AppState>, strategy_id: i64, notes: String) -> Result<()> {
    let mut store = state.store.lock().unwrap();
    {
        let mut repo = SqliteStrategyRepository::new(store.conn());
        use_cases::set_strategy_notes(&mut repo, strategy_id, &notes)?;
    }
    record_history(&mut store, strategy_id, "notes", None);
    Ok(())
}

/// Cambia el estado de varias estrategias de una vez.
#[tauri::command]
fn set_status_batch(
    state: State<'_, AppState>,
    strategy_ids: Vec<i64>,
    status: String,
) -> Result<()> {
    let parsed = parse_status_from_str(&status)
        .ok_or_else(|| sqx_shared::Error::Message(format!("invalid status {status}")))?;
    let mut store = state.store.lock().unwrap();
    {
        let mut repo = SqliteStrategyRepository::new(store.conn());
        use_cases::set_status_batch(&mut repo, &strategy_ids, parsed)?;
    }
    for id in &strategy_ids {
        record_history(&mut store, *id, "status", Some(&status));
    }
    Ok(())
}

/// Mueve varias estrategias a una carpeta virtual (`None` = Unorganized).
#[tauri::command]
fn move_strategies_to_folder(
    state: State<'_, AppState>,
    strategy_ids: Vec<i64>,
    folder_id: Option<i64>,
) -> Result<()> {
    let mut store = state.store.lock().unwrap();
    {
        let mut repo = SqliteStrategyRepository::new(store.conn());
        use_cases::move_strategies_to_folder(&mut repo, &strategy_ids, folder_id)?;
    }
    let name = folder_name(&mut store, folder_id);
    for id in &strategy_ids {
        record_history(&mut store, *id, "folder", Some(&name));
    }
    Ok(())
}

/// Crea una carpeta virtual.
#[tauri::command]
fn create_virtual_folder(
    state: State<'_, AppState>,
    name: String,
    parent_id: Option<i64>,
) -> Result<VirtualFolder> {
    let mut store = state.store.lock().unwrap();
    let mut repo = SqliteVirtualFolderRepository::new(store.conn());
    use_cases::create_virtual_folder(&mut repo, &name, parent_id)
}

/// Renombra una carpeta virtual.
#[tauri::command]
fn rename_virtual_folder(
    state: State<'_, AppState>,
    folder_id: i64,
    new_name: String,
) -> Result<VirtualFolder> {
    let mut store = state.store.lock().unwrap();
    let mut repo = SqliteVirtualFolderRepository::new(store.conn());
    use_cases::rename_virtual_folder(&mut repo, folder_id, &new_name)
}

/// Elimina una carpeta virtual (las estrategias vuelven a Unorganized).
#[tauri::command]
fn delete_virtual_folder(state: State<'_, AppState>, folder_id: i64) -> Result<()> {
    let mut store = state.store.lock().unwrap();
    let mut repo = SqliteVirtualFolderRepository::new(store.conn());
    use_cases::delete_virtual_folder(&mut repo, folder_id)
}

/// Mueve una carpeta virtual una posición arriba (`direction = -1`) o abajo (`1`).
#[tauri::command]
fn move_virtual_folder(state: State<'_, AppState>, folder_id: i64, direction: i8) -> Result<()> {
    let mut store = state.store.lock().unwrap();
    let mut repo = SqliteVirtualFolderRepository::new(store.conn());
    use_cases::move_virtual_folder(&mut repo, folder_id, direction)
}

/// Lista todas las carpetas virtuales.
#[tauri::command]
fn list_virtual_folders(state: State<'_, AppState>) -> Result<Vec<VirtualFolder>> {
    let mut store = state.store.lock().unwrap();
    let repo = SqliteVirtualFolderRepository::new(store.conn());
    use_cases::list_virtual_folders(&repo)
}

/// Lista todas las colecciones.
#[tauri::command]
fn list_collections(state: State<'_, AppState>) -> Result<Vec<Collection>> {
    let mut store = state.store.lock().unwrap();
    let repo = SqliteCollectionRepository::new(store.conn());
    use_cases::list_collections(&repo)
}

/// Crea una colección.
#[tauri::command]
fn create_collection(
    state: State<'_, AppState>,
    name: String,
    icon: Option<String>,
) -> Result<Collection> {
    let mut store = state.store.lock().unwrap();
    let mut repo = SqliteCollectionRepository::new(store.conn());
    use_cases::create_collection(&mut repo, &name, icon.as_deref())
}

/// Renombra una colección.
#[tauri::command]
fn rename_collection(
    state: State<'_, AppState>,
    collection_id: i64,
    name: String,
) -> Result<Collection> {
    let mut store = state.store.lock().unwrap();
    let mut repo = SqliteCollectionRepository::new(store.conn());
    use_cases::rename_collection(&mut repo, collection_id, &name)
}

/// Mueve una colección una posición arriba (`direction = -1`) o abajo (`1`).
#[tauri::command]
fn move_collection(state: State<'_, AppState>, collection_id: i64, direction: i8) -> Result<()> {
    let mut store = state.store.lock().unwrap();
    let mut repo = SqliteCollectionRepository::new(store.conn());
    use_cases::move_collection(&mut repo, collection_id, direction)
}

/// Elimina una colección (no toca las estrategias).
#[tauri::command]
fn delete_collection(state: State<'_, AppState>, collection_id: i64) -> Result<()> {
    let mut store = state.store.lock().unwrap();
    let mut repo = SqliteCollectionRepository::new(store.conn());
    use_cases::delete_collection(&mut repo, collection_id)
}

/// Añade una estrategia a una colección.
#[tauri::command]
fn add_strategy_to_collection(
    state: State<'_, AppState>,
    collection_id: i64,
    strategy_id: i64,
) -> Result<()> {
    let mut store = state.store.lock().unwrap();
    {
        let mut repo = SqliteCollectionRepository::new(store.conn());
        use_cases::add_strategy_to_collection(&mut repo, collection_id, strategy_id)?;
    }
    let name = collection_name(&mut store, collection_id);
    record_history(&mut store, strategy_id, "collection_add", Some(&name));
    Ok(())
}

/// Quita una estrategia de una colección.
#[tauri::command]
fn remove_strategy_from_collection(
    state: State<'_, AppState>,
    collection_id: i64,
    strategy_id: i64,
) -> Result<()> {
    let mut store = state.store.lock().unwrap();
    {
        let mut repo = SqliteCollectionRepository::new(store.conn());
        use_cases::remove_strategy_from_collection(&mut repo, collection_id, strategy_id)?;
    }
    let name = collection_name(&mut store, collection_id);
    record_history(&mut store, strategy_id, "collection_remove", Some(&name));
    Ok(())
}

/// Lista las estrategias de una colección.
#[tauri::command]
fn list_collection_strategies(
    state: State<'_, AppState>,
    collection_id: i64,
    status: Option<String>,
    search: Option<String>,
) -> Result<Vec<StrategyListItem>> {
    let mut store = state.store.lock().unwrap();
    let repo = SqliteStrategyRepository::new(store.conn());
    let parsed_status = status.as_deref().and_then(parse_status_from_str);
    use_cases::list_collection_strategies(&repo, collection_id, parsed_status, search.as_deref())
}

/// Lista todos los tags.
#[tauri::command]
fn list_tags(state: State<'_, AppState>) -> Result<Vec<Tag>> {
    let mut store = state.store.lock().unwrap();
    let repo = SqliteTagRepository::new(store.conn());
    use_cases::list_tags(&repo)
}

/// Añade un tag a una estrategia (lo crea si no existe).
#[tauri::command]
fn add_tag_to_strategy(state: State<'_, AppState>, strategy_id: i64, name: String) -> Result<Tag> {
    let mut store = state.store.lock().unwrap();
    let tag = {
        let mut repo = SqliteTagRepository::new(store.conn());
        use_cases::add_tag_to_strategy(&mut repo, strategy_id, &name)?
    };
    record_history(&mut store, strategy_id, "tag_add", Some(&name));
    Ok(tag)
}

/// Quita un tag de una estrategia (no borra el tag).
#[tauri::command]
fn remove_tag_from_strategy(
    state: State<'_, AppState>,
    strategy_id: i64,
    name: String,
) -> Result<()> {
    let mut store = state.store.lock().unwrap();
    {
        let mut repo = SqliteTagRepository::new(store.conn());
        use_cases::remove_tag_from_strategy(&mut repo, strategy_id, &name)?;
    }
    record_history(&mut store, strategy_id, "tag_remove", Some(&name));
    Ok(())
}

/// Elimina un tag globalmente.
#[tauri::command]
fn delete_tag(state: State<'_, AppState>, tag_id: i64) -> Result<()> {
    let mut store = state.store.lock().unwrap();
    let mut repo = SqliteTagRepository::new(store.conn());
    use_cases::delete_tag(&mut repo, tag_id)
}

/// Lista las estrategias que llevan un tag.
#[tauri::command]
fn list_tag_strategies(
    state: State<'_, AppState>,
    tag_id: i64,
    status: Option<String>,
    search: Option<String>,
) -> Result<Vec<StrategyListItem>> {
    let mut store = state.store.lock().unwrap();
    let repo = SqliteStrategyRepository::new(store.conn());
    let parsed_status = status.as_deref().and_then(parse_status_from_str);
    use_cases::list_tag_strategies(&repo, tag_id, parsed_status, search.as_deref())
}

/// Abre un archivo de estrategia con su aplicación asociada (Windows).
#[tauri::command]
fn open_strategy_file(state: State<'_, AppState>, file_path: String) -> Result<()> {
    {
        let mut store = state.store.lock().unwrap();
        let id = {
            let repo = SqliteStrategyRepository::new(store.conn());
            repo.by_path(&file_path)?.map(|s| s.id)
        };
        if let Some(id) = id {
            {
                let mut repo = SqliteStrategyRepository::new(store.conn());
                use_cases::mark_strategy_seen(&mut repo, &file_path)?;
            }
            record_history(&mut store, id, "seen", None);
        }
    }
    tauri_plugin_opener::open_path(&file_path, None::<&str>)
        .map_err(|e| sqx_shared::Error::Message(format!("Failed to open file: {e}")))?;
    Ok(())
}

/// Lista el historial de una estrategia (más reciente primero).
#[tauri::command]
fn list_strategy_history(
    state: State<'_, AppState>,
    strategy_id: i64,
) -> Result<Vec<sqx_application::ports::StrategyHistoryEntry>> {
    let mut store = state.store.lock().unwrap();
    let repo = SqliteStrategyHistoryRepository::new(store.conn());
    use_cases::list_strategy_history(&repo, strategy_id)
}

/// Lista las estrategias vistas más recientemente.
#[tauri::command]
fn list_recent_strategies(state: State<'_, AppState>, limit: i64) -> Result<Vec<StrategyListItem>> {
    let mut store = state.store.lock().unwrap();
    let repo = SqliteStrategyRepository::new(store.conn());
    use_cases::list_recent_strategies(&repo, limit)
}

/// Contadores de estrategias por carpeta y por colección (para el sidebar).
#[tauri::command]
fn library_counts(
    state: State<'_, AppState>,
) -> Result<(
    Vec<sqx_application::ports::FolderCount>,
    Vec<sqx_application::ports::CollectionCount>,
)> {
    let mut store = state.store.lock().unwrap();
    let repo = SqliteStrategyRepository::new(store.conn());
    Ok((
        use_cases::list_folder_counts(&repo)?,
        use_cases::list_collection_counts(&repo)?,
    ))
}

/// Valores distintos de instrumento y broker (para los filtros).
#[tauri::command]
fn library_facets(state: State<'_, AppState>) -> Result<sqx_application::ports::LibraryFacets> {
    let mut store = state.store.lock().unwrap();
    let repo = SqliteStrategyRepository::new(store.conn());
    use_cases::library_facets(&repo)
}

/// Estrategias cuyo archivo `.sqx` ya no existe en disco.
#[tauri::command]
fn list_orphan_strategies(state: State<'_, AppState>) -> Result<Vec<StrategyListItem>> {
    let mut store = state.store.lock().unwrap();
    let items = use_cases::list_strategy_items(
        &SqliteStrategyRepository::new(store.conn()),
        None,
        None,
        None,
    )?;
    Ok(items
        .into_iter()
        .filter(|item| !std::path::Path::new(&item.strategy.file_path).exists())
        .collect())
}

/// Elimina el registro de una estrategia (no toca el archivo físico).
#[tauri::command]
fn remove_strategy(state: State<'_, AppState>, strategy_id: i64) -> Result<()> {
    let mut store = state.store.lock().unwrap();
    let mut repo = SqliteStrategyRepository::new(store.conn());
    use_cases::remove_strategy(&mut repo, strategy_id)
}

/// Muestra un archivo en el Explorador de Windows (seleccionado).
///
/// Nota: `explorer.exe` parsea su línea de comandos a mano, así que `/select,`
/// y la ruta deben ir como argumentos separados (si van juntos, rutas con
/// espacios o comas abren la ubicación equivocada).
#[tauri::command]
fn reveal_strategy_in_explorer(file_path: String) -> Result<()> {
    tauri_plugin_opener::reveal_item_in_dir(&file_path)
        .map_err(|e| sqx_shared::Error::Message(format!("Failed to reveal file: {e}")))?;
    Ok(())
}

fn parse_status_from_str(raw: &str) -> Option<StrategyStatus> {
    match raw {
        "CANDIDATE" => Some(StrategyStatus::Candidate),
        "REVIEWING" => Some(StrategyStatus::Reviewing),
        "VALIDATED" => Some(StrategyStatus::Validated),
        "REJECTED" => Some(StrategyStatus::Rejected),
        "ARCHIVED" => Some(StrategyStatus::Archived),
        "UNORGANIZED" => Some(StrategyStatus::Unorganized),
        _ => None,
    }
}

/// Ruta de datos de la aplicación, útil para diagnóstico.
#[tauri::command]
fn app_data_path() -> Result<String> {
    Ok(sqx_infrastructure::app_data_dir()?
        .to_string_lossy()
        .to_string())
}

#[tauri::command]
fn shared_repository_status(state: State<'_, AppState>) -> Result<SharedRepositoryStatus> {
    let mut store = state.store.lock().unwrap();
    let config = shared_config(&mut store)?;
    Ok(SharedRepositoryStatus {
        hub_url: config.hub_url,
        token_configured: !state.shared_api_token.lock().unwrap().is_empty(),
    })
}

#[tauri::command]
fn save_shared_repository_config(
    state: State<'_, AppState>,
    hub_url: String,
    api_token: Option<String>,
    clear_token: Option<bool>,
) -> Result<SharedRepositoryStatus> {
    let url = if hub_url.trim().is_empty() { String::new() } else { shared_hub_url(&hub_url)? };
    let mut store = state.store.lock().unwrap();
    let _ = shared_config(&mut store)?;
    store.conn().execute(
        "UPDATE shared_repository_config SET hub_url = ?1 WHERE id = 1",
        rusqlite::params![url],
    ).map_err(|e| {
        log::error!("Error al guardar la configuración: {}", e);
        sqx_shared::Error::Message("Error al guardar la configuración".to_string())
    })?;
    let mut token = state.shared_api_token.lock().unwrap();
    if clear_token.unwrap_or(false) {
        token.clear();
    } else if let Some(value) = api_token.filter(|value| !value.trim().is_empty()) {
        *token = value.trim().to_string();
    }
    Ok(SharedRepositoryStatus { hub_url: url, token_configured: !token.is_empty() })
}

#[tauri::command]
async fn list_shared_artifacts(
    state: State<'_, AppState>,
    query: Option<String>,
) -> Result<Vec<SharedArtifact>> {
    let mut config = {
        let mut store = state.store.lock().unwrap();
        shared_config(&mut store)?
    };
    config.api_token = state.shared_api_token.lock().unwrap().clone();
    if config.hub_url.is_empty() || config.api_token.is_empty() {
        return Err(sqx_shared::Error::Message("Configura la URL del SQXTools Hub y un token API".into()));
    }
    tauri::async_runtime::spawn_blocking(move || {
        let client = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .redirect(reqwest::redirect::Policy::none())
            .build().map_err(|e| shared_http_error("No se pudo iniciar el cliente HTTP", e))?;
        let mut artifacts = Vec::new();
        for category in ["cfx_project", "sqx_strategy"] {
            let mut offset = 0usize;
            loop {
                let mut request = client.get(format!("{}/api/storage/artifacts", config.hub_url))
                    .header("X-API-Token", &config.api_token)
                    .query(&[("category", category), ("limit", "500"), ("offset", &offset.to_string())]);
                if let Some(search) = query.as_deref().filter(|value| !value.trim().is_empty()) {
                    request = request.query(&[("query", search)]);
                }
                let response = request.send().map_err(|e| shared_http_error("No se pudo consultar SQXTools", e))?;
                let response = response.error_for_status().map_err(|e| shared_http_error("SQXTools rechazó la consulta del catálogo", e))?;
                let body: serde_json::Value = response.json().map_err(|e| shared_http_error("Respuesta inválida del catálogo SQXTools", e))?;
                let rows = body.get("artifacts").and_then(serde_json::Value::as_array)
                    .ok_or_else(|| sqx_shared::Error::Message("SQXTools devolvió un catálogo inválido".into()))?;
                let count = rows.len();
                for row in rows {
                    let artifact: SharedArtifact = serde_json::from_value(row.clone())
                        .map_err(|e| sqx_shared::Error::Message(format!("Registro SQXTools inválido: {e}")))?;
                    artifacts.push(artifact);
                }
                if count < 500 { break; }
                offset += count;
            }
        }
        artifacts.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(artifacts)
    }).await.map_err(|e| sqx_shared::Error::Message(format!("catalog task failed: {e}")))?
}

#[tauri::command]
async fn import_shared_artifact(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    artifact: SharedArtifact,
) -> Result<String> {
    if !artifact.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err(sqx_shared::Error::Message("Identificador de artefacto inválido".into()));
    }
    let extension = match (artifact.category.as_str(), artifact.file_type.to_ascii_lowercase().as_str()) {
        ("cfx_project", "cfx") | ("cfx_project", "") => "cfx",
        ("sqx_strategy", "sqx") | ("sqx_strategy", "") => "sqx",
        _ => return Err(sqx_shared::Error::Message("Solo se pueden importar proyectos CFX y estrategias SQX".into())),
    };
    if (!artifact.sha256.is_empty() && (artifact.sha256.len() != 64 || !artifact.sha256.chars().all(|c| c.is_ascii_hexdigit())))
        || artifact.id.len() < 16 {
        return Err(sqx_shared::Error::Message("El catálogo contiene un SHA-256 inválido".into()));
    }
    let mut config = {
        let mut store = state.store.lock().unwrap();
        shared_config(&mut store)?
    };
    config.api_token = state.shared_api_token.lock().unwrap().clone();
    if config.hub_url.is_empty() || config.api_token.is_empty() {
        return Err(sqx_shared::Error::Message("Configura la URL del SQXTools Hub y un token API".into()));
    }
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let client = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(180))
            .redirect(reqwest::redirect::Policy::none())
            .build().map_err(|e| shared_http_error("No se pudo iniciar el cliente HTTP", e))?;
        let download = client.get(format!("{}/api/storage/artifacts/{}/download", config.hub_url, artifact.id))
            .header("X-API-Token", &config.api_token)
            .send().map_err(|e| shared_http_error("No se pudo descargar el artefacto desde SQXTools", e))?
            .error_for_status().map_err(|e| shared_http_error("SQXTools no pudo servir el artefacto", e))?;
        let bytes = download.bytes().map_err(|e| shared_http_error("Descarga incompleta desde SQXTools", e))?;
        let actual_hash = Sha256Hasher.sha256_hex(&bytes);
        let matches_hash = if artifact.sha256.is_empty() {
            actual_hash.starts_with(&artifact.id)
        } else {
            actual_hash.eq_ignore_ascii_case(&artifact.sha256)
        };
        if !matches_hash {
            return Err(sqx_shared::Error::Message("El SHA-256 descargado no coincide con el catálogo; se descartó el archivo".into()));
        }

        let kind = if extension == "cfx" { "projects" } else { "strategies" };
        let cache_dir = sqx_infrastructure::app_data_dir()?.join("shared-repository").join(kind);
        std::fs::create_dir_all(&cache_dir)?;
        let target = cache_dir.join(format!("{}.{}", artifact.id, extension));
        if target.exists() {
            let cached = std::fs::read(&target)?;
            if Sha256Hasher.sha256_hex(&cached) != actual_hash {
                std::fs::remove_file(&target)?;
            }
        }
        if !target.exists() {
            let tmp = target.with_extension(format!("{}.tmp", extension));
            std::fs::write(&tmp, &bytes)?;
            std::fs::rename(&tmp, &target)?;
        }
        let folder_path = cache_dir.to_string_lossy().to_string();
        if extension == "cfx" {
            let folder = {
                let mut guard = store.lock().unwrap();
                let mut folders = SqliteCustomProjectFolderRepository::new(guard.conn());
                folders.list()?.into_iter().find(|f| f.path.eq_ignore_ascii_case(&folder_path))
                    .map(Ok).unwrap_or_else(|| use_cases::add_custom_project_folder(&mut folders, &folder_path, false))?
            };
            scan_project_folder_internal(&app, &store, &folder)?;
            let _ = app.emit("projects-changed", ());
        } else {
            let folder = {
                let mut guard = store.lock().unwrap();
                let mut folders = SqliteSourceFolderRepository::new(guard.conn());
                folders.list()?.into_iter().find(|f| f.path.eq_ignore_ascii_case(&folder_path))
                    .map(Ok).unwrap_or_else(|| use_cases::add_source_folder(&mut folders, &folder_path, false))?
            };
            let mut guard = store.lock().unwrap();
            let mut progress = |_processed: usize, _total: usize| {};
            let summary = {
                let mut repo = SqliteStrategyRepository::new(guard.conn());
                use_cases::scan_source_folder(&WindowsFileSystem, &Sha256Hasher, &SqxParserImpl, &mut repo, &folder, &mut progress)?
            };
            SqliteSourceFolderRepository::new(guard.conn()).update_last_scan(folder.id, use_cases::now_unix())?;
            let auto_tags = summary.auto_tags;
            drop(guard);
            apply_auto_tags(&store, auto_tags);
            let _ = app.emit("strategies-changed", ());
        }
        Ok(target.to_string_lossy().to_string())
    }).await.map_err(|e| sqx_shared::Error::Message(format!("import task failed: {e}")))?
}

/// Abre la carpeta de datos de la aplicación en el Explorador de Windows.
#[tauri::command]
fn open_data_dir() -> Result<()> {
    let path = sqx_infrastructure::app_data_dir()?;
    tauri_plugin_opener::open_path(path.to_string_lossy().into_owned(), None::<&str>)
        .map_err(|e| sqx_shared::Error::Message(format!("Failed to open data dir: {e}")))?;
    Ok(())
}

#[derive(serde::Serialize, serde::Deserialize)]
struct ConfigFolder {
    name: String,
    parent: Option<String>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct ConfigExport {
    folders: Vec<ConfigFolder>,
    collections: Vec<String>,
    tags: Vec<String>,
}

/// Exporta el esquema de organización (carpetas, colecciones, tags) a JSON.
#[tauri::command]
fn export_config(state: State<'_, AppState>, dest_path: String) -> Result<()> {
    let mut store = state.store.lock().unwrap();
    let folders =
        use_cases::list_virtual_folders(&SqliteVirtualFolderRepository::new(store.conn()))?;
    let collections = use_cases::list_collections(&SqliteCollectionRepository::new(store.conn()))?;
    let tags = use_cases::list_tags(&SqliteTagRepository::new(store.conn()))?;

    let by_id: std::collections::HashMap<i64, &sqx_domain::virtual_folder::VirtualFolder> =
        folders.iter().map(|f| (f.id, f)).collect();
    let config = ConfigExport {
        folders: folders
            .iter()
            .map(|f| ConfigFolder {
                name: f.name.clone(),
                parent: f
                    .parent_id
                    .and_then(|p| by_id.get(&p).map(|pf| pf.name.clone())),
            })
            .collect(),
        collections: collections.into_iter().map(|c| c.name).collect(),
        tags: tags.into_iter().map(|t| t.name).collect(),
    };
    let json = serde_json::to_string_pretty(&config)
        .map_err(|e| sqx_shared::Error::Message(e.to_string()))?;
    std::fs::write(&dest_path, json)?;
    Ok(())
}

/// Importa un esquema de organización desde JSON (idempotente por nombre).
#[tauri::command]
fn import_config(state: State<'_, AppState>, src_path: String) -> Result<()> {
    let raw = std::fs::read_to_string(&src_path)?;
    let config: ConfigExport =
        serde_json::from_str(&raw).map_err(|e| sqx_shared::Error::Message(e.to_string()))?;
    let mut store = state.store.lock().unwrap();

    let existing_folders =
        use_cases::list_virtual_folders(&SqliteVirtualFolderRepository::new(store.conn()))?;
    let mut name_to_id: std::collections::HashMap<String, i64> = existing_folders
        .iter()
        .map(|f| (f.name.clone(), f.id))
        .collect();

    for folder in &config.folders {
        let parent_id = folder
            .parent
            .as_ref()
            .and_then(|p| name_to_id.get(p))
            .copied();
        let id = if let Some(existing) = name_to_id.get(&folder.name) {
            *existing
        } else {
            let created = use_cases::create_virtual_folder(
                &mut SqliteVirtualFolderRepository::new(store.conn()),
                &folder.name,
                parent_id,
            )?;
            name_to_id.insert(folder.name.clone(), created.id);
            created.id
        };
        let _ = id;
    }

    for name in &config.collections {
        let existing = use_cases::list_collections(&SqliteCollectionRepository::new(store.conn()))?;
        if !existing.iter().any(|c| &c.name == name) {
            use_cases::create_collection(
                &mut SqliteCollectionRepository::new(store.conn()),
                name,
                None,
            )?;
        }
    }

    for name in &config.tags {
        use_cases::create_tag(&mut SqliteTagRepository::new(store.conn()), name)?;
    }

    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    logger::init().expect("failed to init logger");

    let store = SqliteStore::open().expect("failed to open database");

    tauri::Builder::default()
        .manage(AppState {
            store: Arc::new(Mutex::new(store)),
            shared_api_token: Mutex::new(std::env::var("SQXTOOLS_HUB_TOKEN").unwrap_or_default()),
            watcher: Mutex::new(None),
            project_watcher: Mutex::new(None),
        })
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let handle = app.handle().clone();
            let state = app.state::<AppState>();
            let _ = start_watching(handle, state);
            let handle2 = app.handle().clone();
            let state2 = app.state::<AppState>();
            let _ = start_watching_projects(handle2, state2);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_source_folders,
            add_source_folder,
            scan_source_folder,
            scan_all_source_folders,
            remove_source_folder,
            remove_unorganized_strategies,
            library_stats,
            list_duplicates,
            export_backup,
            start_watching,
            stop_watching,
            is_watching,
            list_strategies,
            move_strategy_to_folder,
            set_strategy_status,
            set_strategy_notes,
            set_status_batch,
            move_strategies_to_folder,
            create_virtual_folder,
            rename_virtual_folder,
            delete_virtual_folder,
            move_virtual_folder,
            list_virtual_folders,
            list_collections,
            create_collection,
            rename_collection,
            delete_collection,
            move_collection,
            add_strategy_to_collection,
            remove_strategy_from_collection,
            list_collection_strategies,
            list_tags,
            add_tag_to_strategy,
            remove_tag_from_strategy,
            delete_tag,
            list_tag_strategies,
            open_strategy_file,
            list_strategy_history,
            list_recent_strategies,
            library_counts,
            library_facets,
            list_orphan_strategies,
            remove_strategy,
            reveal_strategy_in_explorer,
            app_data_path,
            open_data_dir,
            shared_repository_status,
            save_shared_repository_config,
            list_shared_artifacts,
            import_shared_artifact,
            export_config,
            import_config,
            list_custom_project_folders,
            add_custom_project_folder,
            scan_custom_project_folder,
            scan_all_custom_project_folders,
            remove_custom_project_folder,
            list_custom_projects,
            custom_project_counts,
            get_custom_project_detail,
            set_custom_project_notes,
            set_custom_project_favorite,
            add_custom_project_tag,
            remove_custom_project_tag,
            remove_custom_project,
            list_custom_project_versions,
            restore_custom_project_version,
            duplicate_custom_project,
            list_custom_project_history,
            open_custom_project_file,
            reveal_custom_project_file,
            start_watching_projects,
            is_watching_projects,
            import_backtest_reports,
            list_backtest_results,
            get_backtest_detail,
            remove_backtest_result,
            set_backtest_verdict,
            set_backtest_notes,
            link_backtest_strategy,
            link_backtest_project,
            mark_backtest_metric,
            add_backtest_tag,
            remove_backtest_tag,
            get_backtest_comparison,
            list_backtest_targets,
            set_backtest_target,
            remove_backtest_target,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

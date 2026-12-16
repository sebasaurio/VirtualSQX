//! Casos de uso de la aplicación.
//!
//! Cada función es el *tracer bullet* de un flujo del producto:
//! añadir carpeta fuente, escanear, listar y buscar estrategias.

use std::collections::HashMap;
use std::path::Path;

use serde::Serialize;
use sqx_domain::backtest_result::{
    BacktestResult, BacktestTarget, Verdict, METRIC_KEYS, metric_is_lower_better, metric_label,
};
use sqx_domain::collections::Collection;
use sqx_domain::custom_project::{
    CustomProject, CustomProjectFolder, ProjectMetadata, VersionSource,
};
use sqx_domain::source_folder::SourceFolder;
use sqx_domain::strategy::{FileHash, Strategy, StrategyMetadata, StrategyStatus};
use sqx_domain::tags::Tag;
use sqx_domain::virtual_folder::VirtualFolder;
use sqx_shared::{Error, Result};

use crate::ports::{
    BacktestComparison, BacktestDetail, BacktestListItem,
    BacktestRepository, CfxParser, CollectionCount,
    CollectionRepository, ComparisonCell, ComparisonColumn,
    ComparisonRow, CriterionEvaluation, CustomProjectDetail,
    CustomProjectFolderRepository, CustomProjectRepository, FileSystemPort,
    FolderCount, HasherPort, LibraryFacets,
    LibraryStats, MtReportParser, ProjectListItem,
    SourceFolderRepository, SqxMetricView, SqxParser,
    SqxStrategyReference, SqxStrategySnapshot, StrategyHistoryEntry,
    StrategyHistoryRepository, StrategyListItem, StrategyRepository,
    TagRepository, VirtualFolderRepository,
};

/// Resultado de un scan de carpeta fuente.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScanSummary {
    pub added: usize,
    pub updated: usize,
    pub scanned: usize,
    /// Tags sugeridos por estrategia (broker + instrumento) para aplicar tras el scan.
    #[serde(default)]
    pub auto_tags: Vec<AutoTag>,
}

/// Tags automáticos sugeridos para una estrategia durante el scan.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AutoTag {
    pub strategy_id: i64,
    pub tags: Vec<String>,
}

/// Devuelve los tags que se deberían añadir automáticamente a una estrategia
/// a partir de sus metadatos: el broker (p.ej. `exness`) y la base del
/// instrumento sin el postfix del broker (p.ej. `XAUUSD` de `XAUUSD_exness`).
pub fn auto_tag_names(meta: &StrategyMetadata) -> Vec<String> {
    let mut tags = Vec::new();
    if let Some(broker) = &meta.broker {
        let broker = broker.trim();
        if !broker.is_empty() {
            tags.push(broker.to_lowercase());
        }
    }
    if let Some(instrument) = &meta.instrument {
        let base = instrument
            .rsplit_once('_')
            .map(|(base, _)| base)
            .unwrap_or(instrument.as_str())
            .trim();
        if !base.is_empty() {
            tags.push(base.to_string());
        }
    }
    tags
}

/// Añade una carpeta fuente a la biblioteca.
pub fn add_source_folder<R: SourceFolderRepository>(
    repo: &mut R,
    path: &str,
    recursive: bool,
) -> Result<SourceFolder> {
    let path_obj = Path::new(path);
    if !path_obj.exists() {
        return Err(Error::FolderNotFound(path.to_string()));
    }
    if !path_obj.is_dir() {
        return Err(Error::NotADirectory(path.to_string()));
    }

    let name = path_obj
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string());

    let existing = repo.list()?;
    if existing.iter().any(|f| f.path.eq_ignore_ascii_case(path)) {
        return Err(Error::Message(format!(
            "source folder already added: {path}"
        )));
    }

    let folder = SourceFolder {
        id: 0,
        path: path.to_string(),
        name,
        recursive,
        enabled: true,
        last_scan_at: None,
    };
    let id = repo.insert(&folder)?;
    Ok(SourceFolder { id, ..folder })
}

/// Escanea una carpeta fuente: descubre archivos, calcula hash y metadatos,
/// y hace upsert de las estrategias sin duplicar registros.
///
/// `on_progress(procesados, total)` se invoca por cada archivo para que la UI
/// pueda mostrar una barra de progreso sin bloquearse.
pub fn scan_source_folder<
    FS: FileSystemPort,
    H: HasherPort,
    P: SqxParser,
    R: StrategyRepository,
>(
    fs: &FS,
    hasher: &H,
    parser: &P,
    repo: &mut R,
    folder: &SourceFolder,
    on_progress: &mut dyn FnMut(usize, usize),
) -> Result<ScanSummary> {
    let files = fs.walk_strategy_files(Path::new(&folder.path), folder.recursive)?;
    let total = files.len();
    let mut summary = ScanSummary {
        added: 0,
        updated: 0,
        scanned: files.len(),
        auto_tags: Vec::new(),
    };

    for (idx, path) in files.into_iter().enumerate() {
        on_progress(idx + 1, total);
        let bytes = fs.read_bytes(&path)?;
        let hash = hasher.sha256_hex(&bytes);
        let meta = fs.meta(&path)?;
        let now = now_unix();

        let parsed = parser.parse(&bytes).ok_or_else(|| {
            Error::Message(format!("No se pudieron leer los metadatos de {}", path.display()))
        })?;

        let file_path = path.to_string_lossy().to_string();
        let file_name = path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let display_name = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| file_name.clone());

        match repo.by_path(&file_path)? {
            Some(mut existing) => {
                existing.file_hash = Some(FileHash::new(hash));
                existing.file_size = Some(meta.size);
                existing.updated_at = now;
                existing.last_seen_at = now;
                existing.instrument = parsed.instrument.clone();
                existing.broker = parsed.broker.clone();
                existing.instrument_name = parsed.instrument_name.clone();
                existing.instrument_base = parsed.instrument_base.clone();
                existing.engine = parsed.engine.clone();
                existing.entry_indicators = parsed.entry_indicators.clone();
                existing.exit_indicators = parsed.exit_indicators.clone();
                existing.money_management = parsed.money_management.clone();
                existing.lot_size = parsed.lot_size;
                existing.global_sl = parsed.global_sl;
                existing.global_pt = parsed.global_pt;
                existing.logic_blocks = parsed.logic_blocks.clone();
                existing.fitness_is = parsed.fitness_is;
                existing.fitness_fs = parsed.fitness_fs;
                existing.fitness_oos = parsed.fitness_oos;
                existing.sqx_metrics = parsed.sqx_metrics.clone();
                repo.update(&existing)?;
                summary.updated += 1;
                let tags = auto_tag_names(&parsed);
                if !tags.is_empty() {
                    summary.auto_tags.push(AutoTag {
                        strategy_id: existing.id,
                        tags,
                    });
                }
            }
            None => {
                let strategy = Strategy {
                    id: 0,
                    file_path,
                    file_name,
                    display_name,
                    symbol: parsed.symbol.clone(),
                    timeframe: parsed.timeframe.clone(),
                    direction: parsed.direction,
                    instrument: parsed.instrument.clone(),
                    broker: parsed.broker.clone(),
                    instrument_name: parsed.instrument_name.clone(),
                    instrument_base: parsed.instrument_base.clone(),
                    engine: parsed.engine.clone(),
                    entry_indicators: parsed.entry_indicators.clone(),
                    exit_indicators: parsed.exit_indicators.clone(),
                    money_management: parsed.money_management.clone(),
                    lot_size: parsed.lot_size,
                    global_sl: parsed.global_sl,
                    global_pt: parsed.global_pt,
                    logic_blocks: parsed.logic_blocks.clone(),
                    fitness_is: parsed.fitness_is,
                    fitness_fs: parsed.fitness_fs,
                    fitness_oos: parsed.fitness_oos,
                    sqx_metrics: parsed.sqx_metrics.clone(),
                    status: StrategyStatus::Unorganized,
                    file_hash: Some(FileHash::new(hash)),
                    file_size: Some(meta.size),
                    created_at: now,
                    updated_at: now,
                    last_seen_at: now,
                    notes: String::new(),
                };
                let id = repo.insert(&strategy)?;
                summary.added += 1;
                let tags = auto_tag_names(&parsed);
                if !tags.is_empty() {
                    summary.auto_tags.push(AutoTag {
                        strategy_id: id,
                        tags,
                    });
                }
            }
        }
    }

    Ok(summary)
}

/// Lista estrategias, opcionalmente filtrando por estado y término de búsqueda.
pub fn list_strategies<R: StrategyRepository>(
    repo: &R,
    status: Option<StrategyStatus>,
    search: Option<&str>,
) -> Result<Vec<Strategy>> {
    repo.list(status, search)
}

/// Lista estrategias con su carpeta virtual, opcionalmente filtrando.
pub fn list_strategy_items<R: StrategyRepository>(
    repo: &R,
    folder_id: Option<i64>,
    status: Option<StrategyStatus>,
    search: Option<&str>,
) -> Result<Vec<StrategyListItem>> {
    repo.list_with_folder(folder_id, status, search)
}

/// Lista estrategias combinando filtros de estado, búsqueda, instrumento y
/// broker (filtros de instrumento/broker aplicados en memoria sobre la vista).
pub fn list_filtered_strategy_items<R: StrategyRepository>(
    repo: &R,
    folder_id: Option<i64>,
    status: Option<StrategyStatus>,
    search: Option<&str>,
    instrument: Option<&str>,
    broker: Option<&str>,
) -> Result<Vec<StrategyListItem>> {
    repo.list_with_folder_facets(folder_id, status, search, instrument, broker)
}

// ---------------------------------------------------------------------------
// Carpetas virtuales
// ---------------------------------------------------------------------------

/// Crea una carpeta virtual (no corresponde a ninguna carpeta física).
pub fn create_virtual_folder<R: VirtualFolderRepository>(
    repo: &mut R,
    name: &str,
    parent_id: Option<i64>,
) -> Result<VirtualFolder> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::Message("folder name cannot be empty".to_string()));
    }
    let folder = VirtualFolder {
        id: 0,
        name: name.to_string(),
        parent_id,
        sort_order: 0,
        created_at: now_unix(),
    };
    let id = repo.insert(&folder)?;
    Ok(VirtualFolder { id, ..folder })
}

/// Marca la estrategia que coincide con la ruta como «vista ahora».
pub fn mark_strategy_seen<R: StrategyRepository>(repo: &mut R, file_path: &str) -> Result<()> {
    repo.mark_seen_by_path(file_path)
}

/// Devuelve las `limit` estrategias vistas más recientemente.
pub fn list_recent_strategies<R: StrategyRepository>(
    repo: &R,
    limit: i64,
) -> Result<Vec<StrategyListItem>> {
    repo.list_recent(limit)
}

/// Estrategias por carpeta virtual (`None` = Unorganized).
pub fn list_folder_counts<R: StrategyRepository>(repo: &R) -> Result<Vec<FolderCount>> {
    repo.folder_counts()
}

/// Estrategias por colección.
pub fn list_collection_counts<R: StrategyRepository>(repo: &R) -> Result<Vec<CollectionCount>> {
    repo.collection_counts()
}

/// Elimina el registro de una estrategia (no toca el archivo físico).
pub fn remove_strategy<R: StrategyRepository>(repo: &mut R, id: i64) -> Result<()> {
    repo.remove(id)
}

/// Mueve una carpeta virtual una posición arriba (`-1`) o abajo (`1`).
pub fn move_virtual_folder<R: VirtualFolderRepository>(
    repo: &mut R,
    id: i64,
    direction: i8,
) -> Result<()> {
    repo.reorder(id, direction)
}

/// Renombra una carpeta virtual.
pub fn rename_virtual_folder<R: VirtualFolderRepository>(
    repo: &mut R,
    id: i64,
    new_name: &str,
) -> Result<VirtualFolder> {
    let name = new_name.trim();
    if name.is_empty() {
        return Err(Error::Message("folder name cannot be empty".to_string()));
    }
    let mut folder = repo
        .get(id)?
        .ok_or_else(|| Error::Message(format!("virtual folder {id} not found")))?;
    folder.name = name.to_string();
    repo.update(&folder)?;
    Ok(folder)
}

/// Elimina una carpeta virtual. Las estrategias asignadas vuelven a
/// estar "Unorganized"; el archivo físico jamás se toca.
pub fn delete_virtual_folder<R: VirtualFolderRepository>(repo: &mut R, id: i64) -> Result<()> {
    repo.delete(id)?;
    Ok(())
}

/// Lista todas las carpetas virtuales (planas; la UI construye el árbol).
pub fn list_virtual_folders<R: VirtualFolderRepository>(repo: &R) -> Result<Vec<VirtualFolder>> {
    repo.list()
}

/// Mueve una estrategia a una carpeta virtual (`None` = Unorganized).
/// Solo se modifica la relación `strategy_folders`; jamás `file_path`.
pub fn move_strategy_to_folder<R: StrategyRepository>(
    repo: &mut R,
    strategy_id: i64,
    folder_id: Option<i64>,
) -> Result<()> {
    repo.set_folder(strategy_id, folder_id)
}

/// Cambia el estado definido por el usuario de una estrategia.
pub fn set_strategy_status<R: StrategyRepository>(
    repo: &mut R,
    strategy_id: i64,
    status: StrategyStatus,
) -> Result<()> {
    repo.set_status(strategy_id, status)
}

/// Guarda las notas libres del usuario sobre una estrategia.
pub fn set_strategy_notes<R: StrategyRepository>(
    repo: &mut R,
    strategy_id: i64,
    notes: &str,
) -> Result<()> {
    repo.set_notes(strategy_id, notes)
}

/// Cambia el estado de varias estrategias de una vez.
pub fn set_status_batch<R: StrategyRepository>(
    repo: &mut R,
    ids: &[i64],
    status: StrategyStatus,
) -> Result<()> {
    repo.set_status_batch(ids, status)
}

/// Mueve varias estrategias a una carpeta virtual (`None` = Unorganized).
pub fn move_strategies_to_folder<R: StrategyRepository>(
    repo: &mut R,
    ids: &[i64],
    folder_id: Option<i64>,
) -> Result<()> {
    repo.move_strategies_to_folder(ids, folder_id)
}

// ---------------------------------------------------------------------------
// Colecciones
// ---------------------------------------------------------------------------

/// Crea una colección (agrupación plana; una estrategia puede estar en varias).
pub fn create_collection<C: CollectionRepository>(
    repo: &mut C,
    name: &str,
    icon: Option<&str>,
) -> Result<Collection> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::Message(
            "collection name cannot be empty".to_string(),
        ));
    }
    let collection = Collection {
        id: 0,
        name: name.to_string(),
        icon: icon.map(|s| s.to_string()),
        sort_order: 0,
        created_at: now_unix(),
    };
    let id = repo.insert(&collection)?;
    Ok(Collection { id, ..collection })
}

/// Mueve una colección una posición arriba (`-1`) o abajo (`1`).
pub fn move_collection<C: CollectionRepository>(
    repo: &mut C,
    id: i64,
    direction: i8,
) -> Result<()> {
    repo.reorder(id, direction)
}

/// Renombra una colección.
pub fn rename_collection<C: CollectionRepository>(
    repo: &mut C,
    id: i64,
    new_name: &str,
) -> Result<Collection> {
    let name = new_name.trim();
    if name.is_empty() {
        return Err(Error::Message(
            "collection name cannot be empty".to_string(),
        ));
    }
    let mut collection = repo
        .get(id)?
        .ok_or_else(|| Error::Message(format!("collection {id} not found")))?;
    collection.name = name.to_string();
    repo.update(&collection)?;
    Ok(collection)
}

/// Elimina una colección (las relaciones `strategy_collections` cascan).
pub fn delete_collection<C: CollectionRepository>(repo: &mut C, id: i64) -> Result<()> {
    repo.delete(id)
}

/// Lista todas las colecciones.
pub fn list_collections<C: CollectionRepository>(repo: &C) -> Result<Vec<Collection>> {
    repo.list()
}

/// Añade una estrategia a una colección (operación idempotente).
pub fn add_strategy_to_collection<C: CollectionRepository>(
    repo: &mut C,
    collection_id: i64,
    strategy_id: i64,
) -> Result<()> {
    repo.add_strategy(collection_id, strategy_id)
}

/// Quita una estrategia de una colección.
pub fn remove_strategy_from_collection<C: CollectionRepository>(
    repo: &mut C,
    collection_id: i64,
    strategy_id: i64,
) -> Result<()> {
    repo.remove_strategy(collection_id, strategy_id)
}

/// Lista las estrategias de una colección, con su carpeta virtual.
pub fn list_collection_strategies<R: StrategyRepository>(
    repo: &R,
    collection_id: i64,
    status: Option<StrategyStatus>,
    search: Option<&str>,
) -> Result<Vec<StrategyListItem>> {
    repo.list_in_collection(collection_id, status, search)
}

// ---------------------------------------------------------------------------
// Tags
// ---------------------------------------------------------------------------

/// Crea un tag, o devuelve el existente si el nombre ya está en uso.
pub fn create_tag<T: TagRepository>(repo: &mut T, name: &str) -> Result<Tag> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::Message("tag name cannot be empty".to_string()));
    }
    if let Some(existing) = repo.find_by_name(name)? {
        return Ok(existing);
    }
    let tag = Tag {
        id: 0,
        name: name.to_string(),
    };
    let id = repo.insert(&tag)?;
    Ok(Tag { id, ..tag })
}

/// Lista todos los tags.
pub fn list_tags<T: TagRepository>(repo: &T) -> Result<Vec<Tag>> {
    repo.list()
}

/// Elimina un tag (las asignaciones `strategy_tags` cascan).
pub fn delete_tag<T: TagRepository>(repo: &mut T, id: i64) -> Result<()> {
    repo.delete(id)
}

/// Añade un tag a una estrategia, creándolo si no existe (idempotente).
pub fn add_tag_to_strategy<T: TagRepository>(
    repo: &mut T,
    strategy_id: i64,
    tag_name: &str,
) -> Result<Tag> {
    let tag = create_tag(repo, tag_name)?;
    repo.add_to_strategy(tag.id, strategy_id)?;
    Ok(tag)
}

/// Quita un tag de una estrategia (no borra el tag).
pub fn remove_tag_from_strategy<T: TagRepository>(
    repo: &mut T,
    strategy_id: i64,
    tag_name: &str,
) -> Result<()> {
    let name = tag_name.trim();
    if let Some(tag) = repo.find_by_name(name)? {
        repo.remove_from_strategy(tag.id, strategy_id)?;
    }
    Ok(())
}

/// Tags asignados a una estrategia.
pub fn tags_for_strategy<T: TagRepository>(repo: &T, strategy_id: i64) -> Result<Vec<Tag>> {
    repo.for_strategy(strategy_id)
}

/// Añade un tag a un reporte de backtest, creándolo si no existe (idempotente).
pub fn add_tag_to_backtest<T: TagRepository>(
    repo: &mut T,
    result_id: i64,
    tag_name: &str,
) -> Result<Tag> {
    let tag = create_tag(repo, tag_name)?;
    repo.add_to_backtest(tag.id, result_id)?;
    Ok(tag)
}

/// Quita un tag de un reporte de backtest (no borra el tag).
pub fn remove_tag_from_backtest<T: TagRepository>(
    repo: &mut T,
    result_id: i64,
    tag_name: &str,
) -> Result<()> {
    let name = tag_name.trim();
    if let Some(tag) = repo.find_by_name(name)? {
        repo.remove_from_backtest(tag.id, result_id)?;
    }
    Ok(())
}

/// Lista las estrategias (con carpeta y tags) que llevan un tag.
pub fn list_tag_strategies<R: StrategyRepository>(
    repo: &R,
    tag_id: i64,
    status: Option<StrategyStatus>,
    search: Option<&str>,
) -> Result<Vec<StrategyListItem>> {
    repo.list_by_tag(tag_id, status, search)
}

/// Borra los registros de estrategias cuyo `file_path` está dentro de `prefix`
/// (registros de la biblioteca; los archivos `.sqx` físicos jamás se tocan).
/// Devuelve cuántas se borraron.
pub fn remove_strategies_by_path_prefix<R: StrategyRepository>(
    repo: &mut R,
    prefix: &str,
) -> Result<usize> {
    let prefix = prefix
        .trim_end_matches('\\')
        .trim_end_matches('/')
        .to_lowercase();
    let strategies = repo.list(None, None)?;
    let mut removed = 0;
    for s in strategies {
        let path = s
            .file_path
            .trim_end_matches('\\')
            .trim_end_matches('/')
            .to_lowercase();
        if path == prefix
            || path.starts_with(&format!("{prefix}\\"))
            || path.starts_with(&format!("{prefix}/"))
        {
            repo.remove(s.id)?;
            removed += 1;
        }
    }
    Ok(removed)
}

/// Registra un evento en el historial de una estrategia.
pub fn add_strategy_history<H: StrategyHistoryRepository>(
    repo: &mut H,
    strategy_id: i64,
    action: &str,
    detail: Option<&str>,
) -> Result<()> {
    repo.add(strategy_id, action, detail)
}

/// Lista el historial de una estrategia (más reciente primero).
pub fn list_strategy_history<H: StrategyHistoryRepository>(
    repo: &H,
    strategy_id: i64,
) -> Result<Vec<StrategyHistoryEntry>> {
    repo.list_for_strategy(strategy_id)
}

/// Elimina todos los registros de estrategias con estado `UNORGANIZED`.
/// Devuelve cuántas se borraron. No toca los archivos físicos.
pub fn remove_unorganized_strategies<R: StrategyRepository>(repo: &mut R) -> Result<usize> {
    let items = repo.list(Some(StrategyStatus::Unorganized), None)?;
    let ids: Vec<i64> = items.iter().map(|s| s.id).collect();

    // Chunking the array to avoid exceeding the bound variable limits in SQLite (usually 999)
    for chunk in ids.chunks(400) {
        repo.remove_batch(chunk)?;
    }
    Ok(ids.len())
}

/// Estadísticas de la biblioteca (totales y por estado).
pub fn library_stats<R: StrategyRepository>(repo: &R) -> Result<LibraryStats> {
    repo.stats()
}

/// Estrategias con el mismo hash (posibles duplicados entre carpetas).
pub fn list_duplicates<R: StrategyRepository>(
    repo: &R,
) -> Result<Vec<crate::ports::DuplicateGroup>> {
    repo.list_duplicates()
}

/// Valores distintos de instrumento y broker presentes en la biblioteca.
pub fn library_facets<R: StrategyRepository>(repo: &R) -> Result<LibraryFacets> {
    repo.facets()
}

// ---------------------------------------------------------------------------
// Proyectos personalizados (.cfx)
// ---------------------------------------------------------------------------

/// Añade una carpeta fuente de proyectos (`.cfx`) a la biblioteca.
pub fn add_custom_project_folder<F: CustomProjectFolderRepository>(
    repo: &mut F,
    path: &str,
    recursive: bool,
) -> Result<CustomProjectFolder> {
    let path_obj = Path::new(path);
    if !path_obj.exists() {
        return Err(Error::FolderNotFound(path.to_string()));
    }
    if !path_obj.is_dir() {
        return Err(Error::NotADirectory(path.to_string()));
    }

    let name = path_obj
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string());

    let existing = repo.list()?;
    if existing.iter().any(|f| f.path.eq_ignore_ascii_case(path)) {
        return Err(Error::Message(format!(
            "project folder already added: {path}"
        )));
    }

    let folder = CustomProjectFolder {
        id: 0,
        path: path.to_string(),
        name,
        recursive,
        enabled: true,
        last_scan_at: None,
    };
    let id = repo.insert(&folder)?;
    Ok(CustomProjectFolder { id, ..folder })
}

/// Escanea una carpeta fuente de proyectos: descubre `.cfx`, hace upsert y
/// crea una versión en el historial cuando el hash cambia.
pub fn scan_custom_projects_folder<
    FS: FileSystemPort,
    H: HasherPort,
    P: CfxParser,
    R: CustomProjectRepository,
>(
    fs: &FS,
    hasher: &H,
    parser: &P,
    repo: &mut R,
    folder: &CustomProjectFolder,
    on_progress: &mut dyn FnMut(usize, usize),
) -> Result<ScanSummary> {
    let files = fs.walk_project_files(Path::new(&folder.path), folder.recursive)?;
    let total = files.len();
    let mut summary = ScanSummary {
        added: 0,
        updated: 0,
        scanned: files.len(),
        auto_tags: Vec::new(),
    };

    for (idx, path) in files.into_iter().enumerate() {
        on_progress(idx + 1, total);
        let bytes = fs.read_bytes(&path)?;
        let hash = hasher.sha256_hex(&bytes);
        let meta = fs.meta(&path)?;
        let now = now_unix();

        let file_path = path.to_string_lossy().to_string();
        let file_name = path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        match repo.by_path(&file_path)? {
            Some(mut existing) => {
                let changed = existing
                    .file_hash
                    .as_ref()
                    .map(|h| h.as_str() != hash)
                    .unwrap_or(true);
                existing.file_hash = Some(FileHash::new(hash.clone()));
                existing.file_size = Some(meta.size);
                existing.updated_at = now;
                existing.last_seen_at = now;

                if changed {
                    let metadata = parser.parse(&bytes).ok_or_else(|| {
                        Error::Message(format!("No se pudo leer el proyecto {}", path.display()))
                    })?;
                    apply_project_metadata(repo, &mut existing, &metadata, now)?;
                    repo.update_metadata(&existing)?;
                    repo.replace_tasks(existing.id, &metadata.tasks)?;
                    repo.replace_databanks(existing.id, &metadata.databanks)?;
                    repo.add_version(
                        existing.id,
                        &bytes,
                        &hash,
                        meta.size as i64,
                        VersionSource::Scan,
                    )?;
                    repo.add_history(existing.id, "update", None)?;
                    summary.updated += 1;
                }
            }
            None => {
                let metadata = parser.parse(&bytes).ok_or_else(|| {
                    Error::Message(format!("No se pudo leer el proyecto {}", path.display()))
                })?;
                let mut project = CustomProject {
                    id: 0,
                    folder_id: folder.id,
                    file_path,
                    file_name,
                    display_name: metadata.display_name.clone(),
                    sqx_version: metadata.sqx_version.clone(),
                    task_count: 0,
                    active_task_count: 0,
                    file_hash: Some(FileHash::new(hash.clone())),
                    file_size: Some(meta.size),
                    created_at: now,
                    updated_at: now,
                    last_seen_at: now,
                    notes: String::new(),
                    is_favorite: false,
                };
                apply_project_metadata(repo, &mut project, &metadata, now)?;
                let id = repo.insert(&project)?;
                repo.replace_tasks(id, &metadata.tasks)?;
                repo.replace_databanks(id, &metadata.databanks)?;
                repo.add_version(id, &bytes, &hash, meta.size as i64, VersionSource::Import)?;
                repo.add_history(id, "import", None)?;
                summary.added += 1;
            }
        }
    }

    Ok(summary)
}

/// Aplica los campos de metadatos (nombre, versión, conteos) a un proyecto.
fn apply_project_metadata<R: CustomProjectRepository>(
    _repo: &mut R,
    project: &mut CustomProject,
    metadata: &ProjectMetadata,
    _now: i64,
) -> Result<()> {
    if !metadata.display_name.is_empty() {
        project.display_name = metadata.display_name.clone();
    }
    project.sqx_version = metadata.sqx_version.clone();
    project.task_count = metadata.tasks.len() as i64;
    project.active_task_count = metadata.tasks.iter().filter(|t| t.active).count() as i64;
    Ok(())
}

/// Borra los registros de proyectos cuyo `file_path` está dentro de `prefix`
/// (solo la biblioteca; los `.cfx` físicos no se tocan).
pub fn remove_projects_by_path_prefix<R: CustomProjectRepository>(
    repo: &mut R,
    prefix: &str,
) -> Result<usize> {
    let prefix = prefix
        .trim_end_matches('\\')
        .trim_end_matches('/')
        .to_lowercase();
    let projects = repo.list()?;
    let mut removed = 0;
    for p in projects {
        let path = p
            .file_path
            .trim_end_matches('\\')
            .trim_end_matches('/')
            .to_lowercase();
        if path == prefix
            || path.starts_with(&format!("{prefix}\\"))
            || path.starts_with(&format!("{prefix}/"))
        {
            repo.remove(p.id)?;
            removed += 1;
        }
    }
    Ok(removed)
}

/// Lista los proyectos con el nombre de su carpeta fuente y tags (para la UI).
pub fn list_custom_project_items<R: CustomProjectRepository>(
    repo: &R,
    folder_names: &std::collections::HashMap<i64, String>,
) -> Result<Vec<ProjectListItem>> {
    let projects = repo.list()?;
    let tag_names = repo.tag_names_for_projects()?;
    let mut items = Vec::with_capacity(projects.len());
    for project in projects {
        let folder_name = folder_names
            .get(&project.folder_id)
            .cloned()
            .unwrap_or_else(|| project.folder_id.to_string());
        let tags = tag_names.get(&project.id).cloned().unwrap_or_default();
        items.push(ProjectListItem {
            project,
            folder_name,
            tags,
        });
    }
    Ok(items)
}

pub fn custom_project_counts<R: CustomProjectRepository>(
    repo: &R,
) -> Result<crate::ports::CustomProjectCounts> {
    repo.counts()
}

/// Marca (o desmarca) un proyecto como favorito.
pub fn set_custom_project_favorite<R: CustomProjectRepository>(
    repo: &mut R,
    project_id: i64,
    favorite: bool,
) -> Result<()> {
    if repo.get(project_id)?.is_none() {
        return Err(Error::Message(format!("project {project_id} not found")));
    }
    repo.set_favorite(project_id, favorite)
}

/// Añade un tag a un proyecto, creándolo si no existe (idempotente).
pub fn add_custom_project_tag<T: TagRepository>(
    repo: &mut T,
    project_id: i64,
    tag_name: &str,
) -> Result<Tag> {
    let tag = create_tag(repo, tag_name)?;
    repo.add_to_custom_project(tag.id, project_id)?;
    Ok(tag)
}

/// Quita un tag de un proyecto (no borra el tag).
pub fn remove_custom_project_tag<T: TagRepository>(
    repo: &mut T,
    project_id: i64,
    tag_name: &str,
) -> Result<()> {
    let name = tag_name.trim();
    if let Some(tag) = repo.find_by_name(name)? {
        repo.remove_from_custom_project(tag.id, project_id)?;
    }
    Ok(())
}

/// Detalle de un proyecto para la ficha de la UI. Lee el `.cfx` del disco
/// para extraer la configuración clave de cada tarea bajo demanda.
pub fn get_custom_project_detail<R: CustomProjectRepository, FS: FileSystemPort, P: CfxParser>(
    repo: &R,
    folder_name: &str,
    fs: &FS,
    parser: &P,
    project_id: i64,
) -> Result<Option<CustomProjectDetail>> {
    let project = match repo.get(project_id)? {
        Some(p) => p,
        None => return Ok(None),
    };
    let tasks = repo.list_tasks(project_id)?;
    let databanks = repo.list_databanks(project_id)?;
    let versions = repo.list_versions(project_id)?;

    let mut task_details = Vec::new();
    let task_detail_error = match fs.read_bytes(Path::new(&project.file_path)) {
        Ok(bytes) => match parser.read_task_xmls(&bytes) {
            Some(entries) => {
                for task in &tasks {
                    if let Some(xml) = entries.get(&task.task_xml_file) {
                        let mut detail = parser.parse_task_detail(xml);
                        detail.task_xml_file = task.task_xml_file.clone();
                        task_details.push(detail);
                    }
                }
                let missing = tasks
                    .iter()
                    .filter(|task| !entries.contains_key(&task.task_xml_file))
                    .count();
                (missing > 0)
                    .then(|| format!("Faltan los XML de configuración de {missing} tareas."))
            }
            None => Some(
                "No se pudieron leer los XML del proyecto. Comprueba el archivo y sus límites de tamaño."
                    .to_string(),
            ),
        },
        Err(error) => Some(format!("No se pudo leer el archivo del proyecto: {error}")),
    };

    Ok(Some(CustomProjectDetail {
        project,
        folder_name: folder_name.to_string(),
        tags: repo
            .tag_names_for_projects()?
            .get(&project_id)
            .cloned()
            .unwrap_or_default(),
        tasks,
        databanks,
        versions,
        task_details,
        task_detail_error,
    }))
}

/// Restaura una versión guardada del proyecto: hace snapshot de seguridad del
/// estado actual (si cambió) y sobrescribe el archivo con el blob de la versión.
pub fn restore_custom_project_version<
    R: CustomProjectRepository,
    FS: FileSystemPort,
    H: HasherPort,
    P: CfxParser,
>(
    repo: &mut R,
    fs: &FS,
    hasher: &H,
    parser: &P,
    project_id: i64,
    version_id: i64,
) -> Result<()> {
    let project = repo
        .get(project_id)?
        .ok_or_else(|| Error::Message(format!("project {project_id} not found")))?;
    let target = repo
        .version_data(version_id)?
        .ok_or_else(|| Error::Message(format!("version {version_id} not found")))?;
    let path = Path::new(&project.file_path);

    // Snapshot de seguridad del estado actual si difiere de lo registrado.
    let current_bytes = fs.read_bytes(path)?;
    let current_hash = hasher.sha256_hex(&current_bytes);
    let latest_hash = repo
        .latest_version(project_id)?
        .map(|v| v.file_hash.as_str().to_string());
    if latest_hash.as_deref() != Some(current_hash.as_str()) {
        repo.add_version(
            project_id,
            &current_bytes,
            &current_hash,
            current_bytes.len() as i64,
            VersionSource::Safety,
        )?;
    }

    // Sobrescribe el archivo y re-sincroniza metadatos.
    fs.write_bytes(path, &target)?;
    let target_hash = hasher.sha256_hex(&target);
    let target_meta = fs.meta(path)?;
    let now = now_unix();
    let metadata = parser.parse(&target).unwrap_or_default();

    let mut updated = CustomProject {
        file_hash: Some(FileHash::new(target_hash)),
        file_size: Some(target_meta.size),
        updated_at: now,
        last_seen_at: now,
        ..project
    };
    apply_project_metadata(repo, &mut updated, &metadata, now)?;
    repo.update_metadata(&updated)?;
    repo.replace_tasks(project_id, &metadata.tasks)?;
    repo.replace_databanks(project_id, &metadata.databanks)?;
    repo.add_history(
        project_id,
        "restore",
        Some(&format!("version {version_id}")),
    )?;
    Ok(())
}

/// Duplica un proyecto: copia el archivo junto al original (nombre `COPY`),
/// reescribe el atributo `name` interno del `<Project>` y lo registra.
pub fn duplicate_custom_project<R: CustomProjectRepository, FS: FileSystemPort, P: CfxParser>(
    repo: &mut R,
    fs: &FS,
    parser: &P,
    project_id: i64,
) -> Result<CustomProject> {
    let project = repo
        .get(project_id)?
        .ok_or_else(|| Error::Message(format!("project {project_id} not found")))?;

    let original_bytes = fs.read_bytes(Path::new(&project.file_path))?;

    let dir = Path::new(&project.file_path)
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let stem = Path::new(&project.file_path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| project.display_name.clone());
    let new_path = next_available_path(&dir, &stem, "COPY", "cfx");

    // Reescribe el atributo `name` del primer `<Project ...>`.
    let new_display = format!("{} COPY", project.display_name.trim_end());
    let new_bytes = parser
        .rewrite_project_name(&original_bytes, &new_display)
        .unwrap_or_else(|| original_bytes.clone());
    fs.write_bytes(Path::new(&new_path), &new_bytes)?;

    let now = now_unix();
    let file_name = Path::new(&new_path)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let metadata = parser.parse(&new_bytes).unwrap_or_else(|| ProjectMetadata {
        display_name: new_display,
        ..ProjectMetadata::default()
    });

    let mut dup = CustomProject {
        id: 0,
        folder_id: project.folder_id,
        file_path: new_path,
        file_name,
        display_name: metadata.display_name.clone(),
        sqx_version: metadata.sqx_version.clone(),
        task_count: 0,
        active_task_count: 0,
        file_hash: None,
        file_size: Some(new_bytes.len() as u64),
        created_at: now,
        updated_at: now,
        last_seen_at: now,
        notes: String::new(),
        is_favorite: false,
    };
    apply_project_metadata(repo, &mut dup, &metadata, now)?;
    let id = repo.insert(&dup)?;
    repo.replace_tasks(id, &metadata.tasks)?;
    repo.replace_databanks(id, &metadata.databanks)?;
    let hash = dup
        .file_hash
        .as_ref()
        .map(|h| h.as_str().to_string())
        .unwrap_or_default();
    repo.add_version(
        id,
        &new_bytes,
        &hash,
        new_bytes.len() as i64,
        VersionSource::Import,
    )?;
    repo.add_history(id, "duplicate", Some(&project.display_name))?;
    repo.add_history(project_id, "duplicated_as", Some(&dup.display_name))?;

    Ok(dup)
}

/// Devuelve una ruta libre `<dir>\<stem> COPY[ 2|3|...].cfx`.
fn next_available_path(dir: &str, stem: &str, suffix: &str, ext: &str) -> String {
    let base = if dir.is_empty() {
        format!("{stem} {suffix}.{ext}")
    } else {
        format!("{dir}\\{stem} {suffix}.{ext}")
    };
    if !Path::new(&base).exists() {
        return base;
    }
    let mut n = 2;
    loop {
        let candidate = if dir.is_empty() {
            format!("{stem} {suffix} {n}.{ext}")
        } else {
            format!("{dir}\\{stem} {suffix} {n}.{ext}")
        };
        if !Path::new(&candidate).exists() {
            return candidate;
        }
        n += 1;
    }
}

/// Tiempo Unix actual en segundos.
pub fn now_unix() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Backtests (reportes de MetaTrader)
// ---------------------------------------------------------------------------

/// Resumen de una importación de reportes de backtest.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BacktestImportSummary {
    pub added: usize,
    pub skipped: usize,
    /// Rutas que no se pudieron importar (con el motivo).
    pub failed: Vec<(String, String)>,
}

/// Importa uno o más reportes HTML de backtest de MetaTrader.
///
/// Deduplica por hash de contenido y por ruta; los archivos que no parsean o
/// no existen se registran en `failed`.
pub fn import_backtest_reports<
    FS: FileSystemPort,
    H: HasherPort,
    P: MtReportParser,
    R: BacktestRepository,
>(
    fs: &FS,
    hasher: &H,
    parser: &P,
    repo: &mut R,
    file_paths: &[String],
    strategy_id: Option<i64>,
    custom_project_id: Option<i64>,
) -> Result<BacktestImportSummary> {
    let mut summary = BacktestImportSummary {
        added: 0,
        skipped: 0,
        failed: Vec::new(),
    };

    for path in file_paths {
        let path_obj = Path::new(path);
        let bytes = match fs.read_bytes(path_obj) {
            Ok(b) => b,
            Err(e) => {
                summary.failed.push((path.clone(), format!("no se pudo leer: {e}")));
                continue;
            }
        };

        let report = match parser.parse(&bytes) {
            Some(r) => r,
            None => {
                summary
                    .failed
                    .push((path.clone(), "el archivo no parece un reporte de MetaTrader".to_string()));
                continue;
            }
        };

        if report.metrics.is_empty() {
            summary.failed.push((
                path.clone(),
                "no se encontraron métricas de backtest en el reporte".to_string(),
            ));
            continue;
        }

        let hash = hasher.sha256_hex(&bytes);
        if repo.by_hash(&hash)?.is_some() || repo.by_path(path)?.is_some() {
            summary.skipped += 1;
            continue;
        }

        let file_name = path_obj
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| path.clone());

        let result = BacktestResult {
            id: 0,
            strategy_id,
            custom_project_id,
            source: report.source,
            symbol: report.symbol,
            timeframe: report.timeframe,
            model: report.model,
            test_from: report.test_from,
            test_to: report.test_to,
            deposit: report.deposit,
            metrics: report.metrics,
            raw_labels: report.raw_labels,
            file_path: path.clone(),
            file_name,
            file_hash: Some(hash),
            verdict: Verdict::Pending,
            notes: String::new(),
            imported_at: now_unix(),
        };
        repo.insert(&result)?;
        summary.added += 1;
    }

    Ok(summary)
}

/// Lista los reportes con los nombres resueltos de su estrategia/proyecto
/// vinculados y sus tags.
pub fn list_backtest_items<R: BacktestRepository>(
    repo: &R,
    strategy_names: &HashMap<i64, String>,
    project_names: &HashMap<i64, String>,
    tags: &HashMap<i64, Vec<String>>,
) -> Result<Vec<BacktestListItem>> {
    Ok(repo
        .list()?
        .into_iter()
        .map(|result| BacktestListItem {
            strategy_name: result
                .strategy_id
                .and_then(|id| strategy_names.get(&id).cloned()),
            project_name: result
                .custom_project_id
                .and_then(|id| project_names.get(&id).cloned()),
            tags: tags.get(&result.id).cloned().unwrap_or_default(),
            result,
        })
        .collect())
}

/// Detalle de un reporte: marcas, tags y criterios evaluados.
pub fn get_backtest_detail<R: BacktestRepository>(
    repo: &R,
    result_id: i64,
    strategy_names: &HashMap<i64, String>,
    project_names: &HashMap<i64, String>,
    tags: Vec<String>,
    criteria: Vec<String>,
) -> Result<Option<BacktestDetail>> {
    let Some(result) = repo.get(result_id)? else {
        return Ok(None);
    };
    let marks = repo.list_marks(result_id)?;
    let evaluated = evaluate_criteria(&criteria, &result.metrics);
    Ok(Some(BacktestDetail {
        strategy_name: result
            .strategy_id
            .and_then(|id| strategy_names.get(&id).cloned()),
        project_name: result
            .custom_project_id
            .and_then(|id| project_names.get(&id).cloned()),
        tags,
        marks,
        criteria: evaluated,
        result,
    }))
}

/// Mapa de criterio SQX -> métrica del reporte (las que se pueden comparar).
fn criterion_metric_key(criterion: &str) -> Option<&'static str> {
    let lower = criterion.to_lowercase();
    if lower.contains("profit factor") || lower.contains("profitfactor") {
        Some("PROFIT_FACTOR")
    } else if lower.contains("net profit") || lower.contains("netprofit") {
        Some("NET_PROFIT")
    } else if lower.contains("expected payoff") || lower.contains("expectedpayoff") {
        Some("EXPECTED_PAYOFF")
    } else if lower.contains("recovery factor") || lower.contains("recoveryfactor") {
        Some("RECOVERY_FACTOR")
    } else if lower.contains("sharpe") {
        Some("SHARPE_RATIO")
    } else if lower.contains("drawdown") {
        Some("MAXIMAL_DRAWDOWN")
    } else if lower.contains("total trades") || lower.contains("tradescount") || lower.contains("trades") {
        Some("TOTAL_TRADES")
    } else if lower.contains("avg profit") || lower.contains("average profit") {
        Some("AVERAGE_PROFIT_TRADE")
    } else if lower.contains("avg loss") || lower.contains("average loss") {
        Some("AVERAGE_LOSS_TRADE")
    } else {
        None
    }
}

/// Evalúa los criterios de aceptación de SQX (p.ej. "ProfitFactor > 1.1")
/// contra las métricas de un reporte.
pub fn evaluate_criteria(
    criteria: &[String],
    metrics: &[sqx_domain::backtest_result::BacktestMetric],
) -> Vec<CriterionEvaluation> {
    criteria
        .iter()
        .map(|criterion| {
            let Some(key) = criterion_metric_key(criterion) else {
                return CriterionEvaluation {
                    criterion: criterion.clone(),
                    metric_key: None,
                    value: None,
                    passes: None,
                };
            };
            let Some(metric) = metrics.iter().find(|m| m.key == key) else {
                return CriterionEvaluation {
                    criterion: criterion.clone(),
                    metric_key: Some(key.to_string()),
                    value: None,
                    passes: None,
                };
            };
            CriterionEvaluation {
                criterion: criterion.clone(),
                metric_key: Some(key.to_string()),
                value: Some(metric.raw.clone()),
                passes: evaluate_condition(criterion, metric.value),
            }
        })
        .collect()
}

/// Evalúa un criterio tipo "ProfitFactor > 1.1" contra un valor.
fn evaluate_condition(criterion: &str, value: f64) -> Option<bool> {
    let (lhs, op, rhs) = split_condition(criterion)?;
    let target: f64 = rhs.trim().parse().ok()?;
    if lhs.is_empty() {
        return None;
    }
    Some(match op {
        ">" => value > target,
        ">=" => value >= target,
        "<" => value < target,
        "<=" => value <= target,
        "==" | "=" => (value - target).abs() < f64::EPSILON,
        _ => return None,
    })
}

fn split_condition(criterion: &str) -> Option<(String, &str, String)> {
    for op in [">=", "<=", "==", "=", ">", "<"] {
        if let Some((lhs, rhs)) = criterion.split_once(op) {
            return Some((lhs.trim().to_string(), op, rhs.to_string()));
        }
    }
    None
}

/// Evalúa si un valor cumple un objetivo del usuario.
fn meets_target(target: &BacktestTarget, value: f64) -> Option<bool> {
    Some(match target.operator.as_str() {
        ">" => value > target.value,
        ">=" => value >= target.value,
        "<" => value < target.value,
        "<=" => value <= target.value,
        "==" | "=" => (value - target.value).abs() < f64::EPSILON,
        _ => return None,
    })
}

/// Tabla comparativa entre varios reportes (columnas = reportes, filas = métricas).
///
/// `strategies` aporta, por estrategia vinculada, su nombre, su fitness SQX
/// (IS/FS/OOS) y sus métricas del `.sqx`; `project_names` los nombres de los
/// proyectos; `project_criteria` los criterios de aceptación de cada proyecto
/// `.cfx` vinculado, que aparecen como columna de referencia SQX por métrica.
///
/// Basta con vincular la estrategia: el proyecto solo añade sus criterios.
pub fn get_backtest_comparison<R: BacktestRepository>(
    repo: &R,
    result_ids: &[i64],
    strategies: &HashMap<i64, SqxStrategySnapshot>,
    project_names: &HashMap<i64, String>,
    project_criteria: &HashMap<i64, Vec<String>>,
) -> Result<BacktestComparison> {
    let targets = repo.list_targets()?;

    let mut results: Vec<BacktestResult> = Vec::new();
    for id in result_ids {
        if let Some(r) = repo.get(*id)? {
            results.push(r);
        }
    }

    let columns: Vec<ComparisonColumn> = results
        .iter()
        .map(|r| {
            let label = format!(
                "{} · {}",
                format_timestamp(r.imported_at),
                r.symbol.as_deref().unwrap_or("?")
            );
            let snapshot = r.strategy_id.and_then(|id| strategies.get(&id));
            ComparisonColumn {
                result_id: r.id,
                label,
                imported_at: r.imported_at,
                symbol: r.symbol.clone(),
                timeframe: r.timeframe.clone(),
                strategy_name: snapshot.map(|s| s.name.clone()),
                project_name: r
                    .custom_project_id
                    .and_then(|id| project_names.get(&id).cloned()),
                verdict: r.verdict,
                fitness_is: snapshot.and_then(|s| s.fitness_is),
                fitness_fs: snapshot.and_then(|s| s.fitness_fs),
                fitness_oos: snapshot.and_then(|s| s.fitness_oos),
            }
        })
        .collect();

    // Estrategias vinculadas (sin duplicados, en orden de aparición) con lo
    // que SQX reportó de cada una: la referencia SQX de la comparativa.
    let mut seen: Vec<i64> = Vec::new();
    let mut sqx_strategies: Vec<SqxStrategyReference> = Vec::new();
    for r in &results {
        if let Some(sid) = r.strategy_id {
            if !seen.contains(&sid) {
                seen.push(sid);
                if let Some(snap) = strategies.get(&sid) {
                    sqx_strategies.push(SqxStrategyReference {
                        strategy_id: sid,
                        strategy_name: snap.name.clone(),
                        fitness_is: snap.fitness_is,
                        fitness_fs: snap.fitness_fs,
                        fitness_oos: snap.fitness_oos,
                        metrics: snap
                            .metrics
                            .iter()
                            .map(|m| SqxMetricView {
                                key: m.key.clone(),
                                label: metric_label(&m.key).to_string(),
                                value: m.value,
                                raw: m.raw.clone(),
                            })
                            .collect(),
                    });
                }
            }
        }
    }

    // Orden de filas: claves canónicas primero, luego las extra.
    let mut row_keys: Vec<String> = Vec::new();
    for key in METRIC_KEYS {
        if results.iter().any(|r| r.metrics.iter().any(|m| m.key == key)) {
            row_keys.push(key.to_string());
        }
    }
    for r in &results {
        for m in &r.metrics {
            if !row_keys.contains(&m.key) {
                row_keys.push(m.key.clone());
            }
        }
    }

    // Criterio SQX por métrica resuelto desde los proyectos vinculados
    // (primera coincidencia encontrada en los reportes comparados).
    let mut criterion_by_metric: HashMap<String, String> = HashMap::new();
    for r in &results {
        if let Some(pid) = r.custom_project_id {
            if let Some(criteria) = project_criteria.get(&pid) {
                for c in criteria {
                    if let Some(key) = criterion_metric_key(c) {
                        criterion_by_metric
                            .entry(key.to_string())
                            .or_insert_with(|| c.clone());
                    }
                }
            }
        }
    }

    let marks_by_result: HashMap<i64, HashMap<String, bool>> = results
        .iter()
        .map(|r| {
            let marks: HashMap<String, bool> = repo
                .list_marks(r.id)
                .unwrap_or_default()
                .into_iter()
                .map(|m| (m.metric_key, m.is_good))
                .collect();
            (r.id, marks)
        })
        .collect();

    let rows: Vec<ComparisonRow> = row_keys
        .into_iter()
        .map(|metric_key| {
            let criterion: Option<String> = criterion_by_metric.get(&metric_key).cloned();
            let cells: Vec<ComparisonCell> = results
                .iter()
                .map(|r| {
                    let metric = r.metrics.iter().find(|m| m.key == metric_key);
                    let value = metric.map(|m| m.value);
                    let target = targets.iter().find(|t| t.metric_key == metric_key);
                    ComparisonCell {
                        value,
                        raw: metric.map(|m| m.raw.clone()),
                        is_good: marks_by_result
                            .get(&r.id)
                            .and_then(|m| m.get(&metric_key).copied()),
                        meets_target: match (target, value) {
                            (Some(t), Some(v)) => meets_target(t, v),
                            _ => None,
                        },
                        meets_criterion: match (&criterion, value) {
                            (Some(c), Some(v)) => evaluate_condition(c, v),
                            _ => None,
                        },
                    }
                })
                .collect();

            let best_index = best_cell_index(&cells, metric_is_lower_better(&metric_key));

            ComparisonRow {
                label: metric_label(&metric_key).to_string(),
                metric_key,
                cells,
                best_index,
                sqx_criterion: criterion,
            }
        })
        .collect();

    Ok(BacktestComparison {
        columns,
        rows,
        targets,
        sqx_strategies,
    })
}

fn best_cell_index(cells: &[ComparisonCell], lower_better: bool) -> Option<usize> {
    let mut best: Option<usize> = None;
    for (i, cell) in cells.iter().enumerate() {
        let Some(value) = cell.value else { continue };
        best = Some(match best {
            None => i,
            Some(b) => {
                let current = cells[b].value.unwrap_or(0.0);
                if lower_better {
                    if value < current { i } else { b }
                } else if value > current {
                    i
                } else {
                    b
                }
            }
        });
    }
    best
}

fn format_timestamp(ts: i64) -> String {
    let secs = ts.max(0) as u64;
    let days = secs / 86_400;
    let rem = secs % 86_400;
    let (h, m) = (rem / 3600, (rem % 3600) / 60);
    format!("{days:02}·{h:02}:{m:02}")
}

/// Cambia el veredicto de un reporte.
pub fn set_backtest_verdict<R: BacktestRepository>(
    repo: &mut R,
    result_id: i64,
    verdict: Verdict,
) -> Result<()> {
    repo.set_verdict(result_id, verdict)
}

/// Guarda las notas del usuario sobre un reporte.
pub fn set_backtest_notes<R: BacktestRepository>(
    repo: &mut R,
    result_id: i64,
    notes: &str,
) -> Result<()> {
    repo.set_notes(result_id, notes)
}

/// Vincula (o desvincula) un reporte a una estrategia.
pub fn link_backtest_strategy<R: BacktestRepository>(
    repo: &mut R,
    result_id: i64,
    strategy_id: Option<i64>,
) -> Result<()> {
    repo.link_strategy(result_id, strategy_id)
}

/// Vincula (o desvincula) un reporte a un proyecto `.cfx`.
pub fn link_backtest_project<R: BacktestRepository>(
    repo: &mut R,
    result_id: i64,
    project_id: Option<i64>,
) -> Result<()> {
    repo.link_project(result_id, project_id)
}

/// Marca/desmarca una métrica de un reporte como buena/mala.
/// `is_good = None` elimina la marca.
pub fn mark_backtest_metric<R: BacktestRepository>(
    repo: &mut R,
    result_id: i64,
    metric_key: &str,
    is_good: Option<bool>,
    note: Option<&str>,
) -> Result<()> {
    match is_good {
        Some(good) => repo.upsert_mark(result_id, metric_key, good, note),
        None => repo.remove_mark(result_id, metric_key),
    }
}

/// Establece (o actualiza) un objetivo del usuario para una métrica.
pub fn set_backtest_target<R: BacktestRepository>(
    repo: &mut R,
    metric_key: &str,
    operator: &str,
    value: f64,
) -> Result<()> {
    if !["<", "<=", ">", ">=", "=="].contains(&operator) {
        return Err(Error::Message(format!("operador inválido: {operator}")));
    }
    repo.set_target(metric_key, operator, value)
}

/// Elimina un objetivo del usuario.
pub fn remove_backtest_target<R: BacktestRepository>(
    repo: &mut R,
    metric_key: &str,
) -> Result<()> {
    repo.remove_target(metric_key)
}

/// Lista los objetivos del usuario.
pub fn list_backtest_targets<R: BacktestRepository>(repo: &R) -> Result<Vec<BacktestTarget>> {
    repo.list_targets()
}

/// Elimina el registro de un reporte (no toca el archivo físico).
pub fn remove_backtest<R: BacktestRepository>(repo: &mut R, result_id: i64) -> Result<()> {
    repo.remove(result_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::StatusCount;
    use std::collections::HashMap;

    #[test]
    fn auto_tag_names_uses_broker_and_instrument_base() {
        let meta = StrategyMetadata {
            symbol: None,
            timeframe: None,
            direction: None,
            instrument: Some("XAUUSD_exness".to_string()),
            broker: Some("Exness".to_string()),
            ..StrategyMetadata::default()
        };
        assert_eq!(auto_tag_names(&meta), vec!["exness", "XAUUSD"]);
    }

    #[test]
    fn auto_tag_names_empty_without_metadata() {
        assert_eq!(
            auto_tag_names(&StrategyMetadata::default()),
            Vec::<String>::new()
        );
    }
    use std::path::PathBuf;

    struct MemStrategyRepo {
        items: Vec<Strategy>,
        next_id: i64,
        folder_of: HashMap<i64, Option<i64>>,
        collections: Vec<Collection>,
        membership: HashMap<i64, Vec<i64>>,
        tags: Vec<Tag>,
        strategy_tags: HashMap<i64, Vec<i64>>,
    }

    impl MemStrategyRepo {
        fn new() -> Self {
            Self {
                items: Vec::new(),
                next_id: 1,
                folder_of: HashMap::new(),
                collections: Vec::new(),
                membership: HashMap::new(),
                tags: Vec::new(),
                strategy_tags: HashMap::new(),
            }
        }
    }

    impl StrategyRepository for MemStrategyRepo {
        fn by_path(&self, file_path: &str) -> Result<Option<Strategy>> {
            Ok(self
                .items
                .iter()
                .find(|s| s.file_path == file_path)
                .cloned())
        }
        fn insert(&mut self, strategy: &Strategy) -> Result<i64> {
            let mut s = strategy.clone();
            s.id = self.next_id;
            self.next_id += 1;
            self.items.push(s);
            Ok(self.next_id - 1)
        }
        fn update(&mut self, strategy: &Strategy) -> Result<()> {
            if let Some(slot) = self.items.iter_mut().find(|s| s.id == strategy.id) {
                *slot = strategy.clone();
            }
            Ok(())
        }
        fn list(
            &self,
            status: Option<StrategyStatus>,
            search: Option<&str>,
        ) -> Result<Vec<Strategy>> {
            Ok(self
                .items
                .clone()
                .into_iter()
                .filter(|s| {
                    let ok_status = status.is_none_or(|st| s.status == st);
                    let ok_search = search.is_none_or(|q| {
                        s.display_name.to_lowercase().contains(&q.to_lowercase())
                            || s.file_name.to_lowercase().contains(&q.to_lowercase())
                    });
                    ok_status && ok_search
                })
                .collect())
        }
        fn list_with_folder(
            &self,
            folder_id: Option<i64>,
            status: Option<StrategyStatus>,
            search: Option<&str>,
        ) -> Result<Vec<StrategyListItem>> {
            Ok(self
                .items
                .iter()
                .filter(|s| {
                    let ok_folder = folder_id.is_none_or(|fid| {
                        self.folder_of.get(&s.id).copied().flatten() == Some(fid)
                    });
                    let ok_status = status.is_none_or(|st| s.status == st);
                    let ok_search = search.is_none_or(|q| {
                        s.display_name.to_lowercase().contains(&q.to_lowercase())
                            || s.file_name.to_lowercase().contains(&q.to_lowercase())
                    });
                    ok_folder && ok_status && ok_search
                })
                .map(|s| StrategyListItem {
                    strategy: s.clone(),
                    folder_id: self.folder_of.get(&s.id).copied().flatten(),
                    tags: self.tags_of(&s.id),
                })
                .collect())
        }
        fn set_folder(&mut self, strategy_id: i64, folder_id: Option<i64>) -> Result<()> {
            self.folder_of.insert(strategy_id, folder_id);
            Ok(())
        }
        fn set_status(&mut self, strategy_id: i64, status: StrategyStatus) -> Result<()> {
            if let Some(s) = self.items.iter_mut().find(|s| s.id == strategy_id) {
                s.status = status;
            }
            Ok(())
        }
        fn set_notes(&mut self, strategy_id: i64, notes: &str) -> Result<()> {
            if let Some(s) = self.items.iter_mut().find(|s| s.id == strategy_id) {
                s.notes = notes.to_string();
            }
            Ok(())
        }
        fn set_status_batch(&mut self, ids: &[i64], status: StrategyStatus) -> Result<()> {
            for id in ids {
                self.set_status(*id, status)?;
            }
            Ok(())
        }
        fn move_strategies_to_folder(&mut self, ids: &[i64], folder_id: Option<i64>) -> Result<()> {
            for id in ids {
                self.set_folder(*id, folder_id)?;
            }
            Ok(())
        }
        fn list_in_collection(
            &self,
            collection_id: i64,
            status: Option<StrategyStatus>,
            search: Option<&str>,
        ) -> Result<Vec<StrategyListItem>> {
            let members: Vec<i64> = self
                .membership
                .get(&collection_id)
                .cloned()
                .unwrap_or_default();
            Ok(self
                .items
                .iter()
                .filter(|s| {
                    members.contains(&s.id)
                        && status.is_none_or(|st| s.status == st)
                        && search.is_none_or(|q| {
                            s.display_name.to_lowercase().contains(&q.to_lowercase())
                                || s.file_name.to_lowercase().contains(&q.to_lowercase())
                        })
                })
                .map(|s| StrategyListItem {
                    strategy: s.clone(),
                    folder_id: self.folder_of.get(&s.id).copied().flatten(),
                    tags: self.tags_of(&s.id),
                })
                .collect())
        }
        fn list_by_tag(
            &self,
            tag_id: i64,
            status: Option<StrategyStatus>,
            search: Option<&str>,
        ) -> Result<Vec<StrategyListItem>> {
            Ok(self
                .items
                .iter()
                .filter(|s| {
                    self.strategy_tags
                        .get(&s.id)
                        .map(|ids| ids.contains(&tag_id))
                        .unwrap_or(false)
                        && status.is_none_or(|st| s.status == st)
                        && search.is_none_or(|q| {
                            s.display_name.to_lowercase().contains(&q.to_lowercase())
                                || s.file_name.to_lowercase().contains(&q.to_lowercase())
                        })
                })
                .map(|s| StrategyListItem {
                    strategy: s.clone(),
                    folder_id: self.folder_of.get(&s.id).copied().flatten(),
                    tags: self.tags_of(&s.id),
                })
                .collect())
        }
        fn stats(&self) -> Result<LibraryStats> {
            let mut counts: HashMap<StrategyStatus, i64> = HashMap::new();
            for s in &self.items {
                *counts.entry(s.status).or_default() += 1;
            }
            Ok(LibraryStats {
                total: self.items.len() as i64,
                by_status: StrategyStatus::ALL
                    .iter()
                    .map(|st| StatusCount {
                        status: *st,
                        count: counts.get(st).copied().unwrap_or(0),
                    })
                    .collect(),
            })
        }
        fn remove(&mut self, id: i64) -> Result<()> {
            self.items.retain(|s| s.id != id);
            self.folder_of.remove(&id);
            for members in self.membership.values_mut() {
                members.retain(|m| *m != id);
            }
            Ok(())
        }
        fn remove_batch(&mut self, ids: &[i64]) -> Result<()> {
            for id in ids {
                self.remove(*id)?;
            }
            Ok(())
        }
        fn list_duplicates(&self) -> Result<Vec<crate::ports::DuplicateGroup>> {
            let mut by_hash: HashMap<String, Vec<StrategyListItem>> = HashMap::new();
            for s in &self.items {
                if let Some(hash) = &s.file_hash {
                    by_hash
                        .entry(hash.as_str().to_string())
                        .or_default()
                        .push(StrategyListItem {
                            strategy: s.clone(),
                            folder_id: self.folder_of.get(&s.id).copied().flatten(),
                            tags: self.tags_of(&s.id),
                        });
                }
            }
            Ok(by_hash
                .into_iter()
                .filter(|(_, items)| items.len() > 1)
                .map(|(hash, strategies)| crate::ports::DuplicateGroup {
                    hash,
                    count: strategies.len() as i64,
                    strategies,
                })
                .collect())
        }
        fn mark_seen_by_path(&mut self, file_path: &str) -> Result<()> {
            let now = now_unix();
            if let Some(s) = self.items.iter_mut().find(|s| s.file_path == file_path) {
                s.last_seen_at = now;
            }
            Ok(())
        }
        fn list_recent(&self, limit: i64) -> Result<Vec<StrategyListItem>> {
            let mut all: Vec<StrategyListItem> = self
                .items
                .iter()
                .map(|s| StrategyListItem {
                    strategy: s.clone(),
                    folder_id: self.folder_of.get(&s.id).copied().flatten(),
                    tags: self.tags_of(&s.id),
                })
                .collect();
            all.sort_by_key(|a| std::cmp::Reverse(a.strategy.last_seen_at));
            all.truncate(limit.max(0) as usize);
            Ok(all)
        }
        fn folder_counts(&self) -> Result<Vec<FolderCount>> {
            let mut map: HashMap<Option<i64>, i64> = HashMap::new();
            for s in &self.items {
                *map.entry(self.folder_of.get(&s.id).copied().flatten())
                    .or_insert(0) += 1;
            }
            Ok(map
                .into_iter()
                .map(|(folder_id, count)| FolderCount { folder_id, count })
                .collect())
        }
        fn collection_counts(&self) -> Result<Vec<CollectionCount>> {
            Ok(self
                .membership
                .iter()
                .map(|(id, members)| CollectionCount {
                    collection_id: *id,
                    count: members.len() as i64,
                })
                .collect())
        }
        fn facets(&self) -> Result<LibraryFacets> {
            let mut instruments: Vec<String> = Vec::new();
            let mut brokers: Vec<String> = Vec::new();
            for s in &self.items {
                if let Some(i) = &s.instrument {
                    if !i.is_empty() && !instruments.iter().any(|v| v == i) {
                        instruments.push(i.clone());
                    }
                }
                if let Some(b) = &s.broker {
                    if !b.is_empty() && !brokers.iter().any(|v| v == b) {
                        brokers.push(b.clone());
                    }
                }
            }
            instruments.sort();
            brokers.sort();
            Ok(LibraryFacets {
                instruments,
                brokers,
            })
        }
    }

    impl MemStrategyRepo {
        fn tags_of(&self, strategy_id: &i64) -> Vec<String> {
            self.strategy_tags
                .get(strategy_id)
                .map(|ids| {
                    self.tags
                        .iter()
                        .filter(|t| ids.contains(&t.id))
                        .map(|t| t.name.clone())
                        .collect()
                })
                .unwrap_or_default()
        }
    }

    impl CollectionRepository for MemStrategyRepo {
        fn insert(&mut self, collection: &Collection) -> Result<i64> {
            let mut c = collection.clone();
            c.id = self.next_id;
            self.next_id += 1;
            self.collections.push(c);
            Ok(self.next_id - 1)
        }
        fn update(&mut self, collection: &Collection) -> Result<()> {
            if let Some(slot) = self.collections.iter_mut().find(|c| c.id == collection.id) {
                *slot = collection.clone();
            }
            Ok(())
        }
        fn delete(&mut self, id: i64) -> Result<()> {
            self.collections.retain(|c| c.id != id);
            self.membership.remove(&id);
            Ok(())
        }
        fn list(&self) -> Result<Vec<Collection>> {
            Ok(self.collections.clone())
        }
        fn get(&self, id: i64) -> Result<Option<Collection>> {
            Ok(self.collections.iter().find(|c| c.id == id).cloned())
        }
        fn add_strategy(&mut self, collection_id: i64, strategy_id: i64) -> Result<()> {
            let members = self.membership.entry(collection_id).or_default();
            if !members.contains(&strategy_id) {
                members.push(strategy_id);
            }
            Ok(())
        }
        fn remove_strategy(&mut self, collection_id: i64, strategy_id: i64) -> Result<()> {
            if let Some(members) = self.membership.get_mut(&collection_id) {
                members.retain(|id| *id != strategy_id);
            }
            Ok(())
        }
        fn reorder(&mut self, id: i64, direction: i8) -> Result<()> {
            let idx = self
                .collections
                .iter()
                .position(|c| c.id == id)
                .ok_or_else(|| Error::Message(format!("collection {id} not found")))?;
            let other = (idx as i8 + direction) as usize;
            if other >= self.collections.len() {
                return Ok(());
            }
            self.collections.swap(idx, other);
            Ok(())
        }
    }

    impl TagRepository for MemStrategyRepo {
        fn insert(&mut self, tag: &Tag) -> Result<i64> {
            let mut t = tag.clone();
            t.id = self.next_id;
            self.next_id += 1;
            self.tags.push(t);
            Ok(self.next_id - 1)
        }
        fn find_by_name(&self, name: &str) -> Result<Option<Tag>> {
            Ok(self.tags.iter().find(|t| t.name == name).cloned())
        }
        fn list(&self) -> Result<Vec<Tag>> {
            Ok(self.tags.clone())
        }
        fn delete(&mut self, id: i64) -> Result<()> {
            self.tags.retain(|t| t.id != id);
            for ids in self.strategy_tags.values_mut() {
                ids.retain(|tid| *tid != id);
            }
            Ok(())
        }
        fn add_to_strategy(&mut self, tag_id: i64, strategy_id: i64) -> Result<()> {
            let ids = self.strategy_tags.entry(strategy_id).or_default();
            if !ids.contains(&tag_id) {
                ids.push(tag_id);
            }
            Ok(())
        }
        fn remove_from_strategy(&mut self, tag_id: i64, strategy_id: i64) -> Result<()> {
            if let Some(ids) = self.strategy_tags.get_mut(&strategy_id) {
                ids.retain(|id| *id != tag_id);
            }
            Ok(())
        }
        fn for_strategy(&self, strategy_id: i64) -> Result<Vec<Tag>> {
            Ok(self
                .strategy_tags
                .get(&strategy_id)
                .map(|ids| {
                    self.tags
                        .iter()
                        .filter(|t| ids.contains(&t.id))
                        .cloned()
                        .collect()
                })
                .unwrap_or_default())
        }
        fn add_to_custom_project(&mut self, _tag_id: i64, _project_id: i64) -> Result<()> {
            Ok(())
        }
        fn remove_from_custom_project(&mut self, _tag_id: i64, _project_id: i64) -> Result<()> {
            Ok(())
        }
        fn for_custom_project(&self, _project_id: i64) -> Result<Vec<Tag>> {
            Ok(Vec::new())
        }
        fn add_to_backtest(&mut self, _tag_id: i64, _result_id: i64) -> Result<()> {
            Ok(())
        }
        fn remove_from_backtest(&mut self, _tag_id: i64, _result_id: i64) -> Result<()> {
            Ok(())
        }
        fn for_backtest(&self, _result_id: i64) -> Result<Vec<Tag>> {
            Ok(Vec::new())
        }
    }

    struct MemSourceRepo {
        items: Vec<SourceFolder>,
        next_id: i64,
    }

    impl MemSourceRepo {
        fn new() -> Self {
            Self {
                items: Vec::new(),
                next_id: 1,
            }
        }
    }

    impl SourceFolderRepository for MemSourceRepo {
        fn insert(&mut self, folder: &SourceFolder) -> Result<i64> {
            let mut f = folder.clone();
            f.id = self.next_id;
            self.next_id += 1;
            self.items.push(f);
            Ok(self.next_id - 1)
        }
        fn list(&self) -> Result<Vec<SourceFolder>> {
            Ok(self.items.clone())
        }
        fn get(&self, id: i64) -> Result<Option<SourceFolder>> {
            Ok(self.items.iter().find(|f| f.id == id).cloned())
        }
        fn update_last_scan(&mut self, id: i64, at: i64) -> Result<()> {
            if let Some(f) = self.items.iter_mut().find(|f| f.id == id) {
                f.last_scan_at = Some(at);
            }
            Ok(())
        }
        fn delete(&mut self, id: i64) -> Result<()> {
            self.items.retain(|f| f.id != id);
            Ok(())
        }
    }

    struct MemHistoryRepo {
        entries: Vec<StrategyHistoryEntry>,
        next_id: i64,
    }

    impl MemHistoryRepo {
        fn new() -> Self {
            Self {
                entries: Vec::new(),
                next_id: 1,
            }
        }
    }

    impl StrategyHistoryRepository for MemHistoryRepo {
        fn add(&mut self, strategy_id: i64, action: &str, detail: Option<&str>) -> Result<()> {
            self.entries.push(StrategyHistoryEntry {
                id: self.next_id,
                strategy_id,
                action: action.to_string(),
                detail: detail.map(|d| d.to_string()),
                created_at: now_unix(),
            });
            self.next_id += 1;
            Ok(())
        }
        fn list_for_strategy(&self, strategy_id: i64) -> Result<Vec<StrategyHistoryEntry>> {
            let mut entries: Vec<_> = self
                .entries
                .iter()
                .filter(|e| e.strategy_id == strategy_id)
                .cloned()
                .collect();
            entries.sort_by(|a, b| b.created_at.cmp(&a.created_at).then(b.id.cmp(&a.id)));
            Ok(entries)
        }
    }

    struct StubFs {
        files: Vec<(PathBuf, Vec<u8>)>,
    }

    impl FileSystemPort for StubFs {
        fn walk_strategy_files(&self, _root: &Path, _recursive: bool) -> Result<Vec<PathBuf>> {
            Ok(self.files.iter().map(|(p, _)| p.clone()).collect())
        }
        fn walk_project_files(&self, _root: &Path, _recursive: bool) -> Result<Vec<PathBuf>> {
            Ok(self.files.iter().map(|(p, _)| p.clone()).collect())
        }
        fn read_bytes(&self, path: &Path) -> Result<Vec<u8>> {
            self.files
                .iter()
                .find(|(p, _)| p == path)
                .map(|(_, b)| b.clone())
                .ok_or_else(|| Error::Io("missing".to_string()))
        }
        fn meta(&self, path: &Path) -> Result<crate::ports::ScanFileMeta> {
            self.files
                .iter()
                .find(|(p, _)| p == path)
                .map(|(_, b)| crate::ports::ScanFileMeta {
                    size: b.len() as u64,
                    modified_at: 0,
                })
                .ok_or_else(|| Error::Io("missing".to_string()))
        }
        fn write_bytes(&self, _path: &Path, _bytes: &[u8]) -> Result<()> {
            Ok(())
        }
    }

    struct StubHasher;
    impl HasherPort for StubHasher {
        fn sha256_hex(&self, bytes: &[u8]) -> String {
            format!("hash-{}", bytes.len())
        }
    }

    struct StubParser;
    impl SqxParser for StubParser {
        fn parse(&self, _content: &[u8]) -> Option<sqx_domain::strategy::StrategyMetadata> {
            Some(sqx_domain::strategy::StrategyMetadata::default())
        }
    }

    #[test]
    fn scan_discovers_new_strategies() {
        let mut repo = MemStrategyRepo::new();
        let fs = StubFs {
            files: vec![
                (PathBuf::from("C:\\SQX\\a.xml"), b"<a/>".to_vec()),
                (PathBuf::from("C:\\SQX\\b.xml"), b"<b/>".to_vec()),
            ],
        };
        let folder = SourceFolder {
            id: 1,
            path: "C:\\SQX".to_string(),
            name: "SQX".to_string(),
            recursive: false,
            enabled: true,
            last_scan_at: None,
        };

        let mut noop = |_: usize, _: usize| {};
        let summary =
            scan_source_folder(&fs, &StubHasher, &StubParser, &mut repo, &folder, &mut noop)
                .expect("scan should succeed");

        assert_eq!(summary.added, 2);
        assert_eq!(summary.updated, 0);
        assert_eq!(repo.items.len(), 2);

        // Falta de duplicados: segundo scan no añade nada, solo actualiza.
        let second =
            scan_source_folder(&fs, &StubHasher, &StubParser, &mut repo, &folder, &mut noop)
                .expect("second scan should succeed");
        assert_eq!(second.added, 0);
        assert_eq!(second.updated, 2);
        assert_eq!(repo.items.len(), 2);
    }

    #[test]
    fn add_source_folder_rejects_invalid_paths() {
        let mut repo = MemSourceRepo::new();
        let res = add_source_folder(&mut repo, "Z:\\definitely\\missing", false);
        assert!(matches!(res, Err(Error::FolderNotFound(_))));
    }

    #[test]
    fn remove_source_folder_deletes_record_and_its_strategies() {
        let mut source_repo = MemSourceRepo::new();
        let mut strategy_repo = MemStrategyRepo::new();
        let existing = std::env::temp_dir().to_string_lossy().into_owned();
        let folder = add_source_folder(&mut source_repo, &existing, false).unwrap();
        assert_eq!(source_repo.list().unwrap().len(), 1);

        let mk = |name: &str| Strategy {
            id: 0,
            file_path: format!("{existing}\\{name}.sqx"),
            file_name: format!("{name}.sqx"),
            display_name: name.to_string(),
            symbol: None,
            timeframe: None,
            direction: None,
            instrument: None,
            broker: None,
            instrument_name: None,
            instrument_base: None,
            engine: None,
            entry_indicators: None,
            exit_indicators: None,
            money_management: None,
            lot_size: None,
            global_sl: None,
            global_pt: None,
            logic_blocks: Vec::new(),
            fitness_is: None,
            fitness_fs: None,
            fitness_oos: None,
            sqx_metrics: Vec::new(),
            status: StrategyStatus::Unorganized,
            file_hash: None,
            file_size: None,
            created_at: 1,
            updated_at: 1,
            last_seen_at: 1,
            notes: String::new(),
        };
        StrategyRepository::insert(&mut strategy_repo, &mk("inside")).unwrap();
        let mut other = mk("other");
        other.file_path = "C:\\OutsideTemp\\other.sqx".to_string();
        StrategyRepository::insert(&mut strategy_repo, &other).unwrap();

        let removed = remove_strategies_by_path_prefix(&mut strategy_repo, &existing).unwrap();
        assert_eq!(removed, 1);
        assert_eq!(strategy_repo.items.len(), 1);
        assert_eq!(strategy_repo.items[0].display_name, "other");
        // Borrar con prefijo vacío o inexistente no falla.
        assert_eq!(
            remove_strategies_by_path_prefix(&mut strategy_repo, "").unwrap(),
            0
        );

        source_repo.delete(folder.id).unwrap();
        assert!(source_repo.list().unwrap().is_empty());
        // Borrar de nuevo no falla.
        source_repo.delete(folder.id).unwrap();
    }

    #[test]
    fn remove_unorganized_strategies_deletes_only_those() {
        let mut repo = MemStrategyRepo::new();
        let mk = |name: &str, status: StrategyStatus| Strategy {
            id: 0,
            file_path: format!("C:\\SQX\\{name}"),
            file_name: name.to_string(),
            display_name: name.to_string(),
            symbol: None,
            timeframe: None,
            direction: None,
            instrument: None,
            broker: None,
            instrument_name: None,
            instrument_base: None,
            engine: None,
            entry_indicators: None,
            exit_indicators: None,
            money_management: None,
            lot_size: None,
            global_sl: None,
            global_pt: None,
            logic_blocks: Vec::new(),
            fitness_is: None,
            fitness_fs: None,
            fitness_oos: None,
            sqx_metrics: Vec::new(),
            status,
            file_hash: None,
            file_size: None,
            created_at: 1,
            updated_at: 1,
            last_seen_at: 1,
            notes: String::new(),
        };
        StrategyRepository::insert(&mut repo, &mk("a", StrategyStatus::Unorganized)).unwrap();
        StrategyRepository::insert(&mut repo, &mk("b", StrategyStatus::Unorganized)).unwrap();
        StrategyRepository::insert(&mut repo, &mk("c", StrategyStatus::Validated)).unwrap();

        let removed = remove_unorganized_strategies(&mut repo).unwrap();
        assert_eq!(removed, 2);
        assert_eq!(repo.items.len(), 1);
        assert_eq!(repo.items[0].display_name, "c");
    }

    #[test]
    fn strategy_history_roundtrip() {
        let mut repo = MemHistoryRepo::new();
        add_strategy_history(&mut repo, 7, "tag_add", Some("#premium")).unwrap();
        add_strategy_history(&mut repo, 7, "folder", Some("Ideal")).unwrap();
        add_strategy_history(&mut repo, 8, "status", Some("VALIDATED")).unwrap();

        let h7 = list_strategy_history(&repo, 7).unwrap();
        assert_eq!(h7.len(), 2);
        // Más reciente primero.
        assert_eq!(h7[0].action, "folder");
        assert_eq!(h7[0].detail.as_deref(), Some("Ideal"));
        assert_eq!(h7[1].action, "tag_add");

        let h8 = list_strategy_history(&repo, 8).unwrap();
        assert_eq!(h8.len(), 1);
        assert_eq!(h8[0].action, "status");
    }

    #[test]
    fn library_stats_returns_counts_by_status() {
        let mut repo = MemStrategyRepo::new();
        let mk = |name: &str, status: StrategyStatus| Strategy {
            id: 0,
            file_path: format!("C:\\SQX\\{name}"),
            file_name: name.to_string(),
            display_name: name.to_string(),
            symbol: None,
            timeframe: None,
            direction: None,
            instrument: None,
            broker: None,
            instrument_name: None,
            instrument_base: None,
            engine: None,
            entry_indicators: None,
            exit_indicators: None,
            money_management: None,
            lot_size: None,
            global_sl: None,
            global_pt: None,
            logic_blocks: Vec::new(),
            fitness_is: None,
            fitness_fs: None,
            fitness_oos: None,
            sqx_metrics: Vec::new(),
            status,
            file_hash: None,
            file_size: None,
            created_at: 1,
            updated_at: 1,
            last_seen_at: 1,
            notes: String::new(),
        };
        StrategyRepository::insert(&mut repo, &mk("a.sqx", StrategyStatus::Unorganized)).unwrap();
        StrategyRepository::insert(&mut repo, &mk("b.sqx", StrategyStatus::Validated)).unwrap();
        StrategyRepository::insert(&mut repo, &mk("c.sqx", StrategyStatus::Validated)).unwrap();

        let stats = library_stats(&repo).unwrap();
        assert_eq!(stats.total, 3);
        let validated = stats
            .by_status
            .iter()
            .find(|c| c.status == StrategyStatus::Validated)
            .unwrap();
        assert_eq!(validated.count, 2);
        let archived = stats
            .by_status
            .iter()
            .find(|c| c.status == StrategyStatus::Archived)
            .unwrap();
        assert_eq!(archived.count, 0);
        // Un registro por cada estado definido.
        assert_eq!(stats.by_status.len(), StrategyStatus::ALL.len());
    }

    #[test]
    fn batch_operations_apply_to_all() {
        let mut repo = MemStrategyRepo::new();
        let mk = |name: &str| Strategy {
            id: 0,
            file_path: format!("C:\\SQX\\{name}"),
            file_name: name.to_string(),
            display_name: name.to_string(),
            symbol: None,
            timeframe: None,
            direction: None,
            instrument: None,
            broker: None,
            instrument_name: None,
            instrument_base: None,
            engine: None,
            entry_indicators: None,
            exit_indicators: None,
            money_management: None,
            lot_size: None,
            global_sl: None,
            global_pt: None,
            logic_blocks: Vec::new(),
            fitness_is: None,
            fitness_fs: None,
            fitness_oos: None,
            sqx_metrics: Vec::new(),
            status: StrategyStatus::Unorganized,
            file_hash: None,
            file_size: None,
            created_at: 1,
            updated_at: 1,
            last_seen_at: 1,
            notes: String::new(),
        };
        let a = StrategyRepository::insert(&mut repo, &mk("a.sqx")).unwrap();
        let b = StrategyRepository::insert(&mut repo, &mk("b.sqx")).unwrap();

        set_status_batch(&mut repo, &[a, b], StrategyStatus::Validated).unwrap();
        assert!(repo
            .items
            .iter()
            .all(|s| s.status == StrategyStatus::Validated));

        move_strategies_to_folder(&mut repo, &[a, b], Some(42)).unwrap();
        let items = list_strategy_items(&repo, Some(42), None, None).unwrap();
        assert_eq!(items.len(), 2);

        move_strategies_to_folder(&mut repo, &[a, b], None).unwrap();
        let items = list_strategy_items(&repo, None, None, None).unwrap();
        assert_eq!(items.len(), 2);
    }

    #[test]
    fn list_duplicates_groups_by_hash() {
        let mut repo = MemStrategyRepo::new();
        let mk = |name: &str, hash: Option<sqx_domain::strategy::FileHash>| Strategy {
            id: 0,
            file_path: format!("C:\\SQX\\{name}"),
            file_name: name.to_string(),
            display_name: name.to_string(),
            symbol: None,
            timeframe: None,
            direction: None,
            instrument: None,
            broker: None,
            instrument_name: None,
            instrument_base: None,
            engine: None,
            entry_indicators: None,
            exit_indicators: None,
            money_management: None,
            lot_size: None,
            global_sl: None,
            global_pt: None,
            logic_blocks: Vec::new(),
            fitness_is: None,
            fitness_fs: None,
            fitness_oos: None,
            sqx_metrics: Vec::new(),
            status: StrategyStatus::Unorganized,
            file_hash: hash,
            file_size: None,
            created_at: 1,
            updated_at: 1,
            last_seen_at: 1,
            notes: String::new(),
        };
        let a = StrategyRepository::insert(
            &mut repo,
            &mk("a.sqx", Some(sqx_domain::strategy::FileHash::new("h1"))),
        )
        .unwrap();
        StrategyRepository::insert(
            &mut repo,
            &mk("b.sqx", Some(sqx_domain::strategy::FileHash::new("h1"))),
        )
        .unwrap();
        let c = StrategyRepository::insert(
            &mut repo,
            &mk("c.sqx", Some(sqx_domain::strategy::FileHash::new("h2"))),
        )
        .unwrap();
        StrategyRepository::insert(&mut repo, &mk("d.sqx", None)).unwrap();

        let groups = list_duplicates(&repo).unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].hash, "h1");
        assert_eq!(groups[0].count, 2);
        assert!(groups[0].strategies.iter().any(|i| i.strategy.id == a));
        assert!(groups[0].strategies.iter().all(|i| i.strategy.id != c));
    }

    #[test]
    fn collections_roundtrip() {
        let mut repo = MemStrategyRepo::new();

        // Dos estrategias.
        let mk = |id: i64, name: &str| Strategy {
            id,
            file_path: format!("C:\\SQX\\{name}"),
            file_name: name.to_string(),
            display_name: name.to_string(),
            symbol: None,
            timeframe: None,
            direction: None,
            instrument: None,
            broker: None,
            instrument_name: None,
            instrument_base: None,
            engine: None,
            entry_indicators: None,
            exit_indicators: None,
            money_management: None,
            lot_size: None,
            global_sl: None,
            global_pt: None,
            logic_blocks: Vec::new(),
            fitness_is: None,
            fitness_fs: None,
            fitness_oos: None,
            sqx_metrics: Vec::new(),
            status: StrategyStatus::Unorganized,
            file_hash: None,
            file_size: None,
            created_at: 1,
            updated_at: 1,
            last_seen_at: 1,
            notes: String::new(),
        };
        let s1 = StrategyRepository::insert(&mut repo, &mk(0, "a.sqx")).unwrap();
        let s2 = StrategyRepository::insert(&mut repo, &mk(0, "b.sqx")).unwrap();

        let fav = create_collection(&mut repo, " Favoritos ", None).unwrap();
        assert_eq!(fav.name, "Favoritos");
        assert_eq!(list_collections(&repo).unwrap().len(), 1);

        add_strategy_to_collection(&mut repo, fav.id, s1).unwrap();
        add_strategy_to_collection(&mut repo, fav.id, s2).unwrap();
        // Idempotente.
        add_strategy_to_collection(&mut repo, fav.id, s1).unwrap();

        let items = list_collection_strategies(&repo, fav.id, None, None).unwrap();
        assert_eq!(items.len(), 2);

        remove_strategy_from_collection(&mut repo, fav.id, s1).unwrap();
        let items = list_collection_strategies(&repo, fav.id, None, None).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].strategy.id, s2);

        let renamed = rename_collection(&mut repo, fav.id, "Top").unwrap();
        assert_eq!(renamed.name, "Top");

        delete_collection(&mut repo, fav.id).unwrap();
        assert!(list_collections(&repo).unwrap().is_empty());
        assert!(list_collection_strategies(&repo, fav.id, None, None)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn tags_roundtrip() {
        let mut repo = MemStrategyRepo::new();
        let sid = StrategyRepository::insert(
            &mut repo,
            &Strategy {
                id: 0,
                file_path: "C:\\SQX\\a.sqx".to_string(),
                file_name: "a.sqx".to_string(),
                display_name: "A".to_string(),
                symbol: None,
                timeframe: None,
                direction: None,
                instrument: None,
                broker: None,
                instrument_name: None,
                instrument_base: None,
                engine: None,
                entry_indicators: None,
                exit_indicators: None,
                money_management: None,
                lot_size: None,
                global_sl: None,
                global_pt: None,
                logic_blocks: Vec::new(),
                fitness_is: None,
                fitness_fs: None,
                fitness_oos: None,
                sqx_metrics: Vec::new(),
                status: StrategyStatus::Unorganized,
                file_hash: None,
                file_size: None,
                created_at: 1,
                updated_at: 1,
                last_seen_at: 1,
                notes: String::new(),
            },
        )
        .unwrap();

        let t = add_tag_to_strategy(&mut repo, sid, "  martingale ").unwrap();
        assert_eq!(t.name, "martingale");
        // Crear de nuevo con el mismo nombre devuelve el existente.
        let t2 = create_tag(&mut repo, "martingale").unwrap();
        assert_eq!(t.id, t2.id);
        // Idempotente.
        add_tag_to_strategy(&mut repo, sid, "martingale").unwrap();

        assert_eq!(tags_for_strategy(&repo, sid).unwrap().len(), 1);
        assert_eq!(list_tags(&repo).unwrap().len(), 1);

        let items = list_tag_strategies(&repo, t.id, None, None).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].tags, vec!["martingale".to_string()]);

        remove_tag_from_strategy(&mut repo, sid, "martingale").unwrap();
        assert!(tags_for_strategy(&repo, sid).unwrap().is_empty());
        assert!(list_tag_strategies(&repo, t.id, None, None)
            .unwrap()
            .is_empty());

        delete_tag(&mut repo, t.id).unwrap();
        assert!(list_tags(&repo).unwrap().is_empty());
    }

    // ---- Proyectos personalizados (.cfx) ----

    use crate::ports::{CfxParser, CustomProjectRepository, TaskDetail};
    use sqx_domain::custom_project::{
        CustomProject, CustomProjectFolder, CustomProjectHistoryEntry, ParsedDatabank, ParsedTask,
        ProjectDatabank, ProjectMetadata, ProjectTask, ProjectTaskType, ProjectVersion,
        VersionSource,
    };
    use std::cell::RefCell;

    /// Hash del contenido real (para distinguir cambios de contenido).
    struct ContentHasher;
    impl HasherPort for ContentHasher {
        fn sha256_hex(&self, bytes: &[u8]) -> String {
            bytes.iter().map(|b| format!("{b:02x}")).collect()
        }
    }

    /// Parser stub: produce metadatos a partir de un marcador en los bytes.
    #[derive(Default)]
    struct StubCfxParser;
    impl CfxParser for StubCfxParser {
        fn parse(&self, bytes: &[u8]) -> Option<ProjectMetadata> {
            let text = String::from_utf8_lossy(bytes).to_string();
            let name = text.lines().next().unwrap_or("").trim().to_string();
            let task = ParsedTask {
                position: 0,
                task_type: ProjectTaskType::Build,
                name: "Build".to_string(),
                title: None,
                active: true,
                sample_name: None,
                task_xml_file: "Build-Task3.xml".to_string(),
            };
            Some(ProjectMetadata {
                display_name: if name.is_empty() {
                    "Unnamed".to_string()
                } else {
                    name
                },
                sqx_version: Some("144.1".to_string()),
                tasks: vec![task],
                databanks: vec![ParsedDatabank {
                    position: 0,
                    name: "Results".to_string(),
                    view: None,
                    sync_type: None,
                }],
            })
        }
        fn parse_task_detail(&self, _xml: &str) -> TaskDetail {
            TaskDetail {
                task_xml_file: String::new(),
                task_type: "Build".to_string(),
                key_values: vec![("Símbolo".to_string(), "XAUUSD · H4".to_string())],
                notes_html: None,
            }
        }
        fn read_task_xmls(&self, _bytes: &[u8]) -> Option<HashMap<String, String>> {
            let mut map = HashMap::new();
            map.insert("Build-Task3.xml".to_string(), "<xml/>".to_string());
            Some(map)
        }
        fn rewrite_project_name(&self, bytes: &[u8], new_name: &str) -> Option<Vec<u8>> {
            let text = String::from_utf8_lossy(bytes).to_string();
            let first = text.lines().next().unwrap_or("").to_string();
            Some(format!("{new_name}\n{first}").into_bytes())
        }
    }

    /// Filesystem mutable para probar restore/duplicate.
    #[derive(Default)]
    struct WritableFs {
        files: RefCell<HashMap<PathBuf, Vec<u8>>>,
    }
    impl FileSystemPort for WritableFs {
        fn walk_strategy_files(&self, _r: &Path, _rec: bool) -> Result<Vec<PathBuf>> {
            Ok(self.files.borrow().keys().cloned().collect())
        }
        fn walk_project_files(&self, _r: &Path, _rec: bool) -> Result<Vec<PathBuf>> {
            Ok(self.files.borrow().keys().cloned().collect())
        }
        fn read_bytes(&self, path: &Path) -> Result<Vec<u8>> {
            self.files
                .borrow()
                .get(path)
                .cloned()
                .ok_or_else(|| Error::Io(format!("missing {}", path.display())))
        }
        fn meta(&self, path: &Path) -> Result<crate::ports::ScanFileMeta> {
            Ok(crate::ports::ScanFileMeta {
                size: self
                    .files
                    .borrow()
                    .get(path)
                    .map(|b| b.len() as u64)
                    .unwrap_or(0),
                modified_at: 0,
            })
        }
        fn write_bytes(&self, path: &Path, bytes: &[u8]) -> Result<()> {
            self.files
                .borrow_mut()
                .insert(path.to_path_buf(), bytes.to_vec());
            Ok(())
        }
    }

    /// Repositorio de proyectos en memoria.
    #[derive(Default)]
    struct MemCustomProjectRepo {
        projects: Vec<CustomProject>,
        tasks: HashMap<i64, Vec<ProjectTask>>,
        databanks: HashMap<i64, Vec<ProjectDatabank>>,
        versions: HashMap<i64, Vec<(ProjectVersion, Vec<u8>)>>,
        history: HashMap<i64, Vec<CustomProjectHistoryEntry>>,
        next_id: i64,
    }
    impl MemCustomProjectRepo {
        fn version_count(&self, project_id: i64) -> usize {
            self.versions.get(&project_id).map(|v| v.len()).unwrap_or(0)
        }
    }
    impl CustomProjectRepository for MemCustomProjectRepo {
        fn by_path(&self, file_path: &str) -> Result<Option<CustomProject>> {
            Ok(self
                .projects
                .iter()
                .find(|p| p.file_path == file_path)
                .cloned())
        }
        fn insert(&mut self, project: &CustomProject) -> Result<i64> {
            self.next_id += 1;
            let mut p = project.clone();
            p.id = self.next_id;
            self.projects.push(p);
            Ok(self.next_id)
        }
        fn get(&self, id: i64) -> Result<Option<CustomProject>> {
            Ok(self.projects.iter().find(|p| p.id == id).cloned())
        }
        fn list(&self) -> Result<Vec<CustomProject>> {
            Ok(self.projects.clone())
        }
        fn list_by_folder(&self, folder_id: i64) -> Result<Vec<CustomProject>> {
            Ok(self
                .projects
                .iter()
                .filter(|p| p.folder_id == folder_id)
                .cloned()
                .collect())
        }
        fn remove(&mut self, id: i64) -> Result<()> {
            self.projects.retain(|p| p.id != id);
            self.tasks.remove(&id);
            self.databanks.remove(&id);
            self.versions.remove(&id);
            self.history.remove(&id);
            Ok(())
        }
        fn remove_by_path_prefix(&mut self, _prefix: &str) -> Result<()> {
            Ok(())
        }
        fn set_notes(&mut self, _id: i64, _notes: &str) -> Result<()> {
            Ok(())
        }
        fn mark_seen_by_path(&mut self, _file_path: &str) -> Result<()> {
            Ok(())
        }
        fn update_metadata(&mut self, project: &CustomProject) -> Result<()> {
            if let Some(slot) = self.projects.iter_mut().find(|p| p.id == project.id) {
                *slot = project.clone();
            }
            Ok(())
        }
        fn replace_tasks(&mut self, project_id: i64, tasks: &[ParsedTask]) -> Result<()> {
            self.tasks.insert(
                project_id,
                tasks
                    .iter()
                    .map(|t| ProjectTask {
                        id: 0,
                        project_id,
                        position: t.position,
                        task_type: t.task_type,
                        name: t.name.clone(),
                        title: t.title.clone(),
                        active: t.active,
                        sample_name: t.sample_name.clone(),
                        task_xml_file: t.task_xml_file.clone(),
                    })
                    .collect(),
            );
            Ok(())
        }
        fn list_tasks(&self, project_id: i64) -> Result<Vec<ProjectTask>> {
            Ok(self.tasks.get(&project_id).cloned().unwrap_or_default())
        }
        fn replace_databanks(
            &mut self,
            project_id: i64,
            databanks: &[ParsedDatabank],
        ) -> Result<()> {
            self.databanks.insert(
                project_id,
                databanks
                    .iter()
                    .map(|d| ProjectDatabank {
                        id: 0,
                        project_id,
                        position: d.position,
                        name: d.name.clone(),
                        view: d.view.clone(),
                        sync_type: d.sync_type.clone(),
                    })
                    .collect(),
            );
            Ok(())
        }
        fn list_databanks(&self, project_id: i64) -> Result<Vec<ProjectDatabank>> {
            Ok(self.databanks.get(&project_id).cloned().unwrap_or_default())
        }
        fn latest_version(&self, project_id: i64) -> Result<Option<ProjectVersion>> {
            Ok(self
                .versions
                .get(&project_id)
                .and_then(|v| v.last())
                .map(|(ver, _)| ver.clone()))
        }
        fn add_version(
            &mut self,
            project_id: i64,
            data: &[u8],
            hash: &str,
            size_bytes: i64,
            source: VersionSource,
        ) -> Result<ProjectVersion> {
            let no = self
                .versions
                .get(&project_id)
                .and_then(|v| v.last())
                .map(|(v, _)| v.version_no + 1)
                .unwrap_or(1);
            let ver = ProjectVersion {
                id: no,
                project_id,
                version_no: no,
                file_hash: FileHash::new(hash),
                size_bytes,
                source,
                created_at: now_unix(),
            };
            self.versions
                .entry(project_id)
                .or_default()
                .push((ver.clone(), data.to_vec()));
            Ok(ver)
        }
        fn list_versions(&self, project_id: i64) -> Result<Vec<ProjectVersion>> {
            let mut versions: Vec<ProjectVersion> = self
                .versions
                .get(&project_id)
                .map(|v| v.iter().map(|(ver, _)| ver.clone()).collect())
                .unwrap_or_default();
            // Orden consistente con el repo real (más reciente primero).
            versions.reverse();
            Ok(versions)
        }
        fn version_data(&self, version_id: i64) -> Result<Option<Vec<u8>>> {
            Ok(self
                .versions
                .values()
                .flatten()
                .find(|(ver, _)| ver.id == version_id)
                .map(|(_, data)| data.clone()))
        }
        fn add_history(
            &mut self,
            project_id: i64,
            action: &str,
            detail: Option<&str>,
        ) -> Result<()> {
            self.history
                .entry(project_id)
                .or_default()
                .push(CustomProjectHistoryEntry {
                    id: 0,
                    project_id,
                    action: action.to_string(),
                    detail: detail.map(|s| s.to_string()),
                    created_at: now_unix(),
                });
            Ok(())
        }
        fn list_history(&self, project_id: i64) -> Result<Vec<CustomProjectHistoryEntry>> {
            Ok(self.history.get(&project_id).cloned().unwrap_or_default())
        }
        fn set_favorite(&mut self, id: i64, favorite: bool) -> Result<()> {
            if let Some(p) = self.projects.iter_mut().find(|p| p.id == id) {
                p.is_favorite = favorite;
            }
            Ok(())
        }
        fn tag_names_for_projects(&self) -> Result<HashMap<i64, Vec<String>>> {
            Ok(HashMap::new())
        }
    }

    #[test]
    fn scan_custom_projects_creates_version_on_change() {
        let folder = CustomProjectFolder {
            id: 1,
            path: "C:\\Projects".to_string(),
            name: "Projects".to_string(),
            recursive: true,
            enabled: true,
            last_scan_at: None,
        };
        let fs = WritableFs::default();
        let path = PathBuf::from("C:\\Projects\\Mine.cfx");
        fs.files
            .borrow_mut()
            .insert(path.clone(), b"Version A\n".to_vec());
        let hasher = ContentHasher;
        let parser = StubCfxParser;
        let mut repo = MemCustomProjectRepo::default();

        let mut progress = |_p: usize, _t: usize| {};
        let s1 =
            scan_custom_projects_folder(&fs, &hasher, &parser, &mut repo, &folder, &mut progress)
                .unwrap();
        assert_eq!(s1.added, 1);
        assert_eq!(repo.projects.len(), 1);
        assert_eq!(repo.version_count(1), 1);
        assert_eq!(repo.projects[0].display_name, "Version A");
        assert_eq!(
            repo.list_versions(1).unwrap()[0].source,
            VersionSource::Import
        );

        // Cambia el contenido -> nuevo scan crea una versión SCAN.
        fs.files
            .borrow_mut()
            .insert(path.clone(), b"Version B\n".to_vec());
        let s2 =
            scan_custom_projects_folder(&fs, &hasher, &parser, &mut repo, &folder, &mut progress)
                .unwrap();
        assert_eq!(s2.added, 0);
        assert_eq!(s2.updated, 1);
        assert_eq!(repo.version_count(1), 2);
        assert_eq!(repo.projects[0].display_name, "Version B");
        assert_eq!(
            repo.list_versions(1).unwrap()[0].source,
            VersionSource::Scan
        );

        // Sin cambios -> no se crea versión nueva.
        let s3 =
            scan_custom_projects_folder(&fs, &hasher, &parser, &mut repo, &folder, &mut progress)
                .unwrap();
        assert_eq!(s3.updated, 0);
        assert_eq!(repo.version_count(1), 2);
    }

    #[test]
    fn restore_saves_safety_snapshot_then_writes_old_version() {
        let fs = WritableFs::default();
        let path = PathBuf::from("C:\\Projects\\Mine.cfx");
        fs.files
            .borrow_mut()
            .insert(path.clone(), b"Current\n".to_vec());
        let hasher = ContentHasher;
        let parser = StubCfxParser;
        let mut repo = MemCustomProjectRepo::default();

        let folder = CustomProjectFolder {
            id: 1,
            path: "C:\\Projects".into(),
            name: "P".into(),
            recursive: true,
            enabled: true,
            last_scan_at: None,
        };
        let mut progress = |_p: usize, _t: usize| {};
        scan_custom_projects_folder(&fs, &hasher, &parser, &mut repo, &folder, &mut progress)
            .unwrap();
        assert_eq!(repo.projects.len(), 1);
        let pid = repo.projects[0].id;
        assert_eq!(repo.version_count(pid), 1);

        // Estado actual en disco difiere del último snapshot.
        fs.files
            .borrow_mut()
            .insert(path.clone(), b"NEWER\n".to_vec());
        restore_custom_project_version(&mut repo, &fs, &hasher, &parser, pid, 1).unwrap();

        // Se guardó un snapshot SAFETY y el archivo volvió al contenido v1.
        assert_eq!(repo.version_count(pid), 2);
        assert_eq!(
            repo.list_versions(pid).unwrap()[0].source,
            VersionSource::Safety
        );
        assert_eq!(fs.files.borrow()[&path], b"Current\n");
    }

    #[test]
    fn duplicate_registers_copy_with_renamed_internal_name() {
        let fs = WritableFs::default();
        let path = PathBuf::from("C:\\Projects\\Mine.cfx");
        fs.files
            .borrow_mut()
            .insert(path.clone(), b"Mine\n".to_vec());
        let hasher = ContentHasher;
        let parser = StubCfxParser;
        let mut repo = MemCustomProjectRepo::default();

        let folder = CustomProjectFolder {
            id: 1,
            path: "C:\\Projects".into(),
            name: "P".into(),
            recursive: true,
            enabled: true,
            last_scan_at: None,
        };
        let mut progress = |_p: usize, _t: usize| {};
        scan_custom_projects_folder(&fs, &hasher, &parser, &mut repo, &folder, &mut progress)
            .unwrap();
        let pid = repo.projects[0].id;
        assert_eq!(repo.projects[0].display_name, "Mine");

        let dup = duplicate_custom_project(&mut repo, &fs, &parser, pid).unwrap();
        assert_eq!(repo.projects.len(), 2);
        assert_eq!(dup.file_name, "Mine COPY.cfx");
        assert_eq!(dup.display_name, "Mine COPY");
        assert_eq!(dup.task_count, 1);
        // El archivo duplicado se escribió en disco.
        assert!(fs
            .files
            .borrow()
            .keys()
            .any(|p| p.to_string_lossy().ends_with("Mine COPY.cfx")));
        // Historial del origen y del duplicado.
        assert!(repo
            .list_history(pid)
            .unwrap()
            .iter()
            .any(|h| h.action == "duplicated_as"));
    }

    #[test]
    fn detail_includes_task_details_with_matching_file_names() {
        let fs = WritableFs::default();
        let path = PathBuf::from("C:\\Projects\\Mine.cfx");
        fs.files
            .borrow_mut()
            .insert(path.clone(), b"Mine\n".to_vec());
        let hasher = ContentHasher;
        let parser = StubCfxParser;
        let mut repo = MemCustomProjectRepo::default();

        let folder = CustomProjectFolder {
            id: 1,
            path: "C:\\Projects".into(),
            name: "P".into(),
            recursive: true,
            enabled: true,
            last_scan_at: None,
        };
        let mut progress = |_p: usize, _t: usize| {};
        scan_custom_projects_folder(&fs, &hasher, &parser, &mut repo, &folder, &mut progress)
            .unwrap();
        let pid = repo.projects[0].id;

        let detail = get_custom_project_detail(&repo, "P", &fs, &parser, pid)
            .unwrap()
            .expect("detail");
        // El detalle de la tarea debe llegar con el nombre de archivo de la tarea,
        // para que la UI pueda emparejarlo con la tarea correspondiente.
        assert_eq!(detail.task_details.len(), 1);
        assert_eq!(detail.task_details[0].task_xml_file, "Build-Task3.xml");
        assert_eq!(
            detail.task_details[0].key_values,
            vec![("Símbolo".to_string(), "XAUUSD · H4".to_string())]
        );
    }

    // -----------------------------------------------------------------------
    // Backtests
    // -----------------------------------------------------------------------

    #[derive(Default)]
    struct MemBacktestRepo {
        results: Vec<BacktestResult>,
        marks: Vec<sqx_domain::backtest_result::BacktestMark>,
        targets: Vec<BacktestTarget>,
        next_id: i64,
    }

    impl BacktestRepository for MemBacktestRepo {
        fn by_path(&self, file_path: &str) -> Result<Option<BacktestResult>> {
            Ok(self
                .results
                .iter()
                .find(|r| r.file_path == file_path)
                .cloned())
        }
        fn by_hash(&self, file_hash: &str) -> Result<Option<BacktestResult>> {
            Ok(self
                .results
                .iter()
                .find(|r| r.file_hash.as_deref() == Some(file_hash))
                .cloned())
        }
        fn insert(&mut self, result: &BacktestResult) -> Result<i64> {
            let mut r = result.clone();
            r.id = self.next_id;
            self.next_id += 1;
            self.results.push(r);
            Ok(self.next_id - 1)
        }
        fn get(&self, id: i64) -> Result<Option<BacktestResult>> {
            Ok(self.results.iter().find(|r| r.id == id).cloned())
        }
        fn list(&self) -> Result<Vec<BacktestResult>> {
            Ok(self.results.clone())
        }
        fn remove(&mut self, id: i64) -> Result<()> {
            self.results.retain(|r| r.id != id);
            self.marks.retain(|m| m.result_id != id);
            Ok(())
        }
        fn set_notes(&mut self, id: i64, notes: &str) -> Result<()> {
            if let Some(r) = self.results.iter_mut().find(|r| r.id == id) {
                r.notes = notes.to_string();
            }
            Ok(())
        }
        fn set_verdict(&mut self, id: i64, verdict: Verdict) -> Result<()> {
            if let Some(r) = self.results.iter_mut().find(|r| r.id == id) {
                r.verdict = verdict;
            }
            Ok(())
        }
        fn link_strategy(&mut self, id: i64, strategy_id: Option<i64>) -> Result<()> {
            if let Some(r) = self.results.iter_mut().find(|r| r.id == id) {
                r.strategy_id = strategy_id;
            }
            Ok(())
        }
        fn link_project(&mut self, id: i64, project_id: Option<i64>) -> Result<()> {
            if let Some(r) = self.results.iter_mut().find(|r| r.id == id) {
                r.custom_project_id = project_id;
            }
            Ok(())
        }
        fn upsert_mark(
            &mut self,
            result_id: i64,
            metric_key: &str,
            is_good: bool,
            note: Option<&str>,
        ) -> Result<()> {
            self.marks
                .retain(|m| !(m.result_id == result_id && m.metric_key == metric_key));
            self.marks.push(sqx_domain::backtest_result::BacktestMark {
                id: self.next_id,
                result_id,
                metric_key: metric_key.to_string(),
                is_good,
                note: note.map(|s| s.to_string()),
                created_at: 0,
            });
            self.next_id += 1;
            Ok(())
        }
        fn remove_mark(&mut self, result_id: i64, metric_key: &str) -> Result<()> {
            self.marks
                .retain(|m| !(m.result_id == result_id && m.metric_key == metric_key));
            Ok(())
        }
        fn list_marks(
            &self,
            result_id: i64,
        ) -> Result<Vec<sqx_domain::backtest_result::BacktestMark>> {
            Ok(self
                .marks
                .iter()
                .filter(|m| m.result_id == result_id)
                .cloned()
                .collect())
        }
        fn list_targets(&self) -> Result<Vec<BacktestTarget>> {
            Ok(self.targets.clone())
        }
        fn set_target(&mut self, metric_key: &str, operator: &str, value: f64) -> Result<()> {
            self.targets.retain(|t| t.metric_key != metric_key);
            self.targets.push(BacktestTarget {
                metric_key: metric_key.to_string(),
                operator: operator.to_string(),
                value,
            });
            Ok(())
        }
        fn remove_target(&mut self, metric_key: &str) -> Result<()> {
            self.targets.retain(|t| t.metric_key != metric_key);
            Ok(())
        }
        fn tag_names_for_backtests(
            &self,
        ) -> Result<std::collections::HashMap<i64, Vec<String>>> {
            Ok(std::collections::HashMap::new())
        }
    }

    fn sample_result(id: i64, net_profit: f64, pf: f64, dd: f64) -> BacktestResult {
        use sqx_domain::backtest_result::{BacktestMetric, BacktestSource};
        BacktestResult {
            id,
            strategy_id: None,
            custom_project_id: None,
            source: BacktestSource::Mt4,
            symbol: Some("EURUSD".to_string()),
            timeframe: Some("M15".to_string()),
            model: None,
            test_from: None,
            test_to: None,
            deposit: Some(10000.0),
            metrics: vec![
                BacktestMetric {
                    key: "NET_PROFIT".into(),
                    value: net_profit,
                    raw: net_profit.to_string(),
                },
                BacktestMetric {
                    key: "PROFIT_FACTOR".into(),
                    value: pf,
                    raw: pf.to_string(),
                },
                BacktestMetric {
                    key: "MAXIMAL_DRAWDOWN".into(),
                    value: dd,
                    raw: dd.to_string(),
                },
            ],
            raw_labels: vec![("Symbol".into(), "EURUSD".into())],
            file_path: format!("C:\\Reports\\r{id}.html"),
            file_name: format!("r{id}.html"),
            file_hash: Some(format!("hash{id}")),
            verdict: Verdict::Pending,
            notes: String::new(),
            imported_at: id,
        }
    }

    #[test]
    fn evaluate_criteria_checks_sqx_acceptance() {
        let metrics = &sample_result(1, 1500.0, 1.2, 350.0).metrics;
        let criteria: Vec<String> = vec![
            "ProfitFactor > 1.1".into(),
            "NetProfit > 1000".into(),
            "MaxDrawdown < 300".into(),
            "WFPctOfProfitableRuns > 70".into(),
        ];
        let evals = evaluate_criteria(&criteria, metrics);
        assert_eq!(evals.len(), 4);
        assert_eq!(evals[0].passes, Some(true));
        assert_eq!(evals[1].passes, Some(true));
        assert_eq!(evals[2].passes, Some(false));
        assert_eq!(evals[3].passes, None); // no hay métrica mapeada
    }

    #[test]
    fn comparison_highlights_best_and_marks() {
        let mut repo = MemBacktestRepo::default();
        repo.insert(&sample_result(0, 500.0, 1.1, 400.0)).unwrap();
        repo.insert(&sample_result(0, 1200.0, 1.8, 200.0)).unwrap();
        repo.insert(&sample_result(0, 900.0, 1.5, 300.0)).unwrap();
        repo.set_target("PROFIT_FACTOR", ">", 1.5).unwrap();
        repo.upsert_mark(1, "MAXIMAL_DRAWDOWN", false, None).unwrap();

        let comp = get_backtest_comparison(
            &repo,
            &[0, 1, 2],
            &HashMap::new(),
            &HashMap::new(),
            &HashMap::new(),
        )
        .unwrap();
        assert_eq!(comp.columns.len(), 3);
        assert_eq!(comp.rows.len(), 3);

        let net = comp.rows.iter().find(|r| r.metric_key == "NET_PROFIT").unwrap();
        assert_eq!(net.best_index, Some(1));
        let dd = comp
            .rows
            .iter()
            .find(|r| r.metric_key == "MAXIMAL_DRAWDOWN")
            .unwrap();
        assert_eq!(dd.best_index, Some(1));
        // La marca mala del reporte id=1 (índice 1) aparece en su celda.
        assert_eq!(dd.cells[1].is_good, Some(false));
        assert_eq!(dd.cells[2].is_good, None);
        // El target de ProfitFactor se evalúa en cada celda.
        let pf = comp
            .rows
            .iter()
            .find(|r| r.metric_key == "PROFIT_FACTOR")
            .unwrap();
        assert_eq!(pf.cells[0].meets_target, Some(false));
        assert_eq!(pf.cells[1].meets_target, Some(true));
    }

    #[test]
    fn comparison_evaluates_sqx_criterion_and_fitness() {
        let mut repo = MemBacktestRepo::default();
        let mut a = sample_result(0, 500.0, 1.1, 400.0);
        a.custom_project_id = Some(7);
        let mut b = sample_result(0, 900.0, 1.8, 300.0);
        b.strategy_id = Some(3);
        repo.insert(&a).unwrap();
        repo.insert(&b).unwrap();

        let empty_names = HashMap::new();
        let strategies: HashMap<i64, SqxStrategySnapshot> = [(
            3,
            SqxStrategySnapshot {
                name: "EMA XAU".to_string(),
                fitness_is: Some(0.91),
                fitness_fs: Some(0.95),
                fitness_oos: Some(0.92),
                metrics: vec![sqx_domain::backtest_result::BacktestMetric {
                    key: "RECOVERY_FACTOR".into(),
                    value: 47.87,
                    raw: "47.87".into(),
                }],
            },
        )]
        .into_iter()
        .collect();
        let criteria: HashMap<i64, Vec<String>> =
            [(7, vec!["ProfitFactor > 1.5".to_string()])]
                .into_iter()
                .collect();

        let comp =
            get_backtest_comparison(&repo, &[0, 1], &strategies, &empty_names, &criteria)
                .unwrap();

        // Fitness SQX de la estrategia vinculada viaja en la columna.
        assert_eq!(comp.columns[0].fitness_is, None);
        assert_eq!(comp.columns[1].fitness_is, Some(0.91));
        assert_eq!(comp.columns[1].fitness_oos, Some(0.92));

        // La referencia SQX incluye la estrategia con sus métricas del .sqx.
        assert_eq!(comp.sqx_strategies.len(), 1);
        assert_eq!(comp.sqx_strategies[0].strategy_id, 3);
        assert_eq!(comp.sqx_strategies[0].strategy_name, "EMA XAU");
        assert_eq!(
            comp.sqx_strategies[0]
                .metrics
                .iter()
                .find(|m| m.key == "RECOVERY_FACTOR")
                .map(|m| m.value),
            Some(47.87)
        );

        // El criterio SQX aparece en la fila y se evalúa por celda.
        let pf = comp
            .rows
            .iter()
            .find(|r| r.metric_key == "PROFIT_FACTOR")
            .unwrap();
        assert_eq!(pf.sqx_criterion.as_deref(), Some("ProfitFactor > 1.5"));
        assert_eq!(pf.cells[0].meets_criterion, Some(false));
        assert_eq!(pf.cells[1].meets_criterion, Some(true));

        // Sin criterio para Net Profit: None en fila y celdas.
        let net = comp.rows.iter().find(|r| r.metric_key == "NET_PROFIT").unwrap();
        assert_eq!(net.sqx_criterion, None);
        assert_eq!(net.cells[0].meets_criterion, None);
    }

    #[test]
    fn import_dedupes_by_hash() {
        struct MemFs;
        impl FileSystemPort for MemFs {
            fn walk_strategy_files(
                &self,
                _: &Path,
                _: bool,
            ) -> Result<Vec<std::path::PathBuf>> {
                Ok(vec![])
            }
            fn walk_project_files(&self, _: &Path, _: bool) -> Result<Vec<std::path::PathBuf>> {
                Ok(vec![])
            }
            fn read_bytes(&self, _: &Path) -> Result<Vec<u8>> {
                Ok(b"<html>report</html>".to_vec())
            }
            fn meta(&self, _: &Path) -> Result<crate::ports::ScanFileMeta> {
                Ok(crate::ports::ScanFileMeta {
                    size: 0,
                    modified_at: 0,
                })
            }
            fn write_bytes(&self, _: &Path, _: &[u8]) -> Result<()> {
                Ok(())
            }
        }
        struct HashStub;
        impl HasherPort for HashStub {
            fn sha256_hex(&self, _: &[u8]) -> String {
                "abc".into()
            }
        }
        struct ParserStub;
        impl MtReportParser for ParserStub {
            fn parse(&self, _: &[u8]) -> Option<sqx_domain::backtest_result::ParsedBacktestReport> {
                Some(sqx_domain::backtest_result::ParsedBacktestReport {
                    source: sqx_domain::backtest_result::BacktestSource::Mt4,
                    metrics: vec![sqx_domain::backtest_result::BacktestMetric {
                        key: "PROFIT_FACTOR".into(),
                        value: 1.5,
                        raw: "1.5".into(),
                    }],
                    ..Default::default()
                })
            }
        }
        let mut repo = MemBacktestRepo::default();
        let paths = vec!["C:\\r1.html".to_string(), "C:\\r2.html".to_string()];
        let s = import_backtest_reports(
            &MemFs,
            &HashStub,
            &ParserStub,
            &mut repo,
            &paths,
            None,
            None,
        )
        .unwrap();
        assert_eq!(s.added, 1); // mismo hash -> solo el primero entra
        assert_eq!(s.skipped, 1);
    }
}

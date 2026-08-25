//! Casos de uso de la aplicación.
//!
//! Cada función es el *tracer bullet* de un flujo del producto:
//! añadir carpeta fuente, escanear, listar y buscar estrategias.

use std::path::Path;

use serde::Serialize;
use sqx_domain::collections::Collection;
use sqx_domain::source_folder::SourceFolder;
use sqx_domain::strategy::{FileHash, Strategy, StrategyMetadata, StrategyStatus};
use sqx_domain::tags::Tag;
use sqx_domain::virtual_folder::VirtualFolder;
use sqx_shared::{Error, Result};

use crate::ports::{
    CollectionCount, CollectionRepository, FileSystemPort, FolderCount, HasherPort, LibraryFacets,
    LibraryStats, SourceFolderRepository, SqxParser, StrategyHistoryEntry,
    StrategyHistoryRepository, StrategyListItem, StrategyRepository, TagRepository,
    VirtualFolderRepository,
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

        let parsed = parser.parse(&bytes).unwrap_or_default();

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
    let mut items = repo.list_with_folder(folder_id, status, search)?;
    if let Some(inst) = instrument.filter(|s| !s.is_empty()) {
        items.retain(|i| {
            i.strategy
                .instrument
                .as_deref()
                .map(|v| v.eq_ignore_ascii_case(inst))
                .unwrap_or(false)
        });
    }
    if let Some(br) = broker.filter(|s| !s.is_empty()) {
        items.retain(|i| {
            i.strategy
                .broker
                .as_deref()
                .map(|v| v.eq_ignore_ascii_case(br))
                .unwrap_or(false)
        });
    }
    Ok(items)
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
    for id in &ids {
        repo.remove(*id)?;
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

/// Tiempo Unix actual en segundos.
pub fn now_unix() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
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
            all.sort_by(|a, b| b.strategy.last_seen_at.cmp(&a.strategy.last_seen_at));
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
            None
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
        let second = scan_source_folder(&fs, &StubHasher, &StubParser, &mut repo, &folder, &mut noop)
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
}

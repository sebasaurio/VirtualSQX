//! Puertos: interfaces que la capa de aplicación necesita de la infraestructura.
//! Implementadas por sqlite, filesystem y hashers reales (adaptadores).

use std::path::{Path, PathBuf};

use sqx_domain::collections::Collection;
use sqx_domain::source_folder::SourceFolder;
use sqx_domain::strategy::{Strategy, StrategyMetadata, StrategyStatus};
use sqx_domain::tags::Tag;
use sqx_domain::virtual_folder::VirtualFolder;
use sqx_shared::Result;

/// Observa cambios en carpetas físicas y notifica los archivos afectados
/// (con debounce). El callback corre en un hilo separado.
pub trait FolderWatcherPort {
    fn watch<F>(&mut self, paths: &[PathBuf], recursive: bool, on_change: F) -> Result<()>
    where
        F: FnMut(PathBuf) + Send + 'static;
    fn stop(&mut self);
}

/// Datos de metadatos de un archivo del sistema.
#[derive(Debug, Clone)]
pub struct ScanFileMeta {
    pub size: u64,
    pub modified_at: i64,
}

/// Acceso a la persistencia de estrategias.
pub trait StrategyRepository {
    fn by_path(&self, file_path: &str) -> Result<Option<Strategy>>;
    fn insert(&mut self, strategy: &Strategy) -> Result<i64>;
    fn update(&mut self, strategy: &Strategy) -> Result<()>;
    fn list(&self, status: Option<StrategyStatus>, search: Option<&str>) -> Result<Vec<Strategy>>;
    /// Lista estrategias con su carpeta virtual actual, filtrando por carpeta.
    fn list_with_folder(
        &self,
        folder_id: Option<i64>,
        status: Option<StrategyStatus>,
        search: Option<&str>,
    ) -> Result<Vec<StrategyListItem>>;
    /// Lista estrategias (con su carpeta virtual) que pertenecen a una colección.
    fn list_in_collection(
        &self,
        collection_id: i64,
        status: Option<StrategyStatus>,
        search: Option<&str>,
    ) -> Result<Vec<StrategyListItem>>;
    /// Lista estrategias (con su carpeta virtual) que llevan un tag.
    fn list_by_tag(
        &self,
        tag_id: i64,
        status: Option<StrategyStatus>,
        search: Option<&str>,
    ) -> Result<Vec<StrategyListItem>>;
    /// Asigna la estrategia a una carpeta virtual (`None` = Unorganized).
    fn set_folder(&mut self, strategy_id: i64, folder_id: Option<i64>) -> Result<()>;
    /// Actualiza el estado definido por el usuario.
    fn set_status(&mut self, strategy_id: i64, status: StrategyStatus) -> Result<()>;
    /// Cambia el estado de varias estrategias de una vez.
    fn set_status_batch(&mut self, ids: &[i64], status: StrategyStatus) -> Result<()>;
    /// Mueve varias estrategias a una carpeta virtual (`None` = Unorganized).
    fn move_strategies_to_folder(&mut self, ids: &[i64], folder_id: Option<i64>) -> Result<()>;
    /// Guarda las notas libres del usuario sobre una estrategia.
    fn set_notes(&mut self, strategy_id: i64, notes: &str) -> Result<()>;
    /// Conteos de la biblioteca por estado.
    fn stats(&self) -> Result<LibraryStats>;
    /// Elimina el registro de una estrategia (no toca el archivo físico).
    fn remove(&mut self, id: i64) -> Result<()>;
    /// Estrategias con el mismo hash (posibles duplicados entre carpetas).
    fn list_duplicates(&self) -> Result<Vec<DuplicateGroup>>;
    /// Marca la estrategia que coincide con la ruta como «vista ahora».
    fn mark_seen_by_path(&mut self, file_path: &str) -> Result<()>;
    /// Las `limit` estrategias vistas más recientemente.
    fn list_recent(&self, limit: i64) -> Result<Vec<StrategyListItem>>;
    /// Estrategias por carpeta virtual (`folder_id = None` es Unorganized).
    fn folder_counts(&self) -> Result<Vec<FolderCount>>;
    /// Estrategias por colección.
    fn collection_counts(&self) -> Result<Vec<CollectionCount>>;
    /// Valores distintos de instrumento y broker (para los filtros).
    fn facets(&self) -> Result<LibraryFacets>;
}

/// Valores distintos de instrumento y broker presentes en la biblioteca.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct LibraryFacets {
    pub instruments: Vec<String>,
    pub brokers: Vec<String>,
}

/// Grupo de estrategias con el mismo contenido (hash).
#[derive(Debug, Clone, serde::Serialize)]
pub struct DuplicateGroup {
    pub hash: String,
    pub count: i64,
    pub strategies: Vec<StrategyListItem>,
}

/// Conteos de la biblioteca (para la UI).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct LibraryStats {
    pub total: i64,
    pub by_status: Vec<StatusCount>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct StatusCount {
    pub status: StrategyStatus,
    pub count: i64,
}

/// Estrategias contenidas en una carpeta virtual (`folder_id = None` es Unorganized).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct FolderCount {
    pub folder_id: Option<i64>,
    pub count: i64,
}

/// Estrategias contenidas en una colección.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct CollectionCount {
    pub collection_id: i64,
    pub count: i64,
}

/// Estrategia con su ubicación virtual y tags (DTO para la UI).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct StrategyListItem {
    pub strategy: Strategy,
    pub folder_id: Option<i64>,
    pub tags: Vec<String>,
}

/// Acceso a la persistencia de carpetas virtuales.
pub trait VirtualFolderRepository {
    fn insert(&mut self, folder: &VirtualFolder) -> Result<i64>;
    fn update(&mut self, folder: &VirtualFolder) -> Result<()>;
    fn delete(&mut self, id: i64) -> Result<()>;
    fn list(&self) -> Result<Vec<VirtualFolder>>;
    fn get(&self, id: i64) -> Result<Option<VirtualFolder>>;
    /// Mueve la carpeta una posición arriba (`direction = -1`) o abajo (`1`) entre sus hermanas.
    fn reorder(&mut self, id: i64, direction: i8) -> Result<()>;
}

/// Acceso a la persistencia de colecciones y sus estrategias.
pub trait CollectionRepository {
    fn insert(&mut self, collection: &Collection) -> Result<i64>;
    fn update(&mut self, collection: &Collection) -> Result<()>;
    fn delete(&mut self, id: i64) -> Result<()>;
    fn list(&self) -> Result<Vec<Collection>>;
    fn get(&self, id: i64) -> Result<Option<Collection>>;
    fn add_strategy(&mut self, collection_id: i64, strategy_id: i64) -> Result<()>;
    fn remove_strategy(&mut self, collection_id: i64, strategy_id: i64) -> Result<()>;
    /// Mueve la colección una posición arriba (`direction = -1`) o abajo (`1`).
    fn reorder(&mut self, id: i64, direction: i8) -> Result<()>;
}

/// Acceso a la persistencia de tags y su asignación a estrategias.
pub trait TagRepository {
    fn insert(&mut self, tag: &Tag) -> Result<i64>;
    fn find_by_name(&self, name: &str) -> Result<Option<Tag>>;
    fn list(&self) -> Result<Vec<Tag>>;
    fn delete(&mut self, id: i64) -> Result<()>;
    fn add_to_strategy(&mut self, tag_id: i64, strategy_id: i64) -> Result<()>;
    fn remove_from_strategy(&mut self, tag_id: i64, strategy_id: i64) -> Result<()>;
    fn for_strategy(&self, strategy_id: i64) -> Result<Vec<Tag>>;
}

/// Acceso a la persistencia de carpetas fuente.
pub trait SourceFolderRepository {
    fn insert(&mut self, folder: &SourceFolder) -> Result<i64>;
    fn list(&self) -> Result<Vec<SourceFolder>>;
    fn get(&self, id: i64) -> Result<Option<SourceFolder>>;
    fn update_last_scan(&mut self, id: i64, at: i64) -> Result<()>;
    fn delete(&mut self, id: i64) -> Result<()>;
}

/// Acceso al filesystem. En la app real, Windows; en tests, un temp dir.
pub trait FileSystemPort {
    fn walk_strategy_files(&self, root: &Path, recursive: bool) -> Result<Vec<PathBuf>>;
    fn read_bytes(&self, path: &Path) -> Result<Vec<u8>>;
    fn meta(&self, path: &Path) -> Result<ScanFileMeta>;
}

/// Entrada del historial de una estrategia.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct StrategyHistoryEntry {
    pub id: i64,
    pub strategy_id: i64,
    pub action: String,
    pub detail: Option<String>,
    pub created_at: i64,
}

/// Acceso a la persistencia del historial de estrategias.
pub trait StrategyHistoryRepository {
    fn add(&mut self, strategy_id: i64, action: &str, detail: Option<&str>) -> Result<()>;
    fn list_for_strategy(&self, strategy_id: i64) -> Result<Vec<StrategyHistoryEntry>>;
}

/// Cálculo de hashes (SHA-256 en producción).
pub trait HasherPort {
    fn sha256_hex(&self, bytes: &[u8]) -> String;
}

/// Parser de metadatos de un archivo de estrategia SQX.
/// Recibe los bytes crudos del archivo (los `.sqx` son ZIP binarios).
pub trait SqxParser {
    fn parse(&self, bytes: &[u8]) -> Option<StrategyMetadata>;
}

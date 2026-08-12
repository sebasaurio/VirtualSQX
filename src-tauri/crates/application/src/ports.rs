//! Puertos: interfaces que la capa de aplicación necesita de la infraestructura.
//! Implementadas por sqlite, filesystem y hashers reales (adaptadores).

use std::path::{Path, PathBuf};

use sqx_domain::source_folder::SourceFolder;
use sqx_domain::strategy::{Strategy, StrategyMetadata, StrategyStatus};
use sqx_shared::Result;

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
}

/// Acceso a la persistencia de carpetas fuente.
pub trait SourceFolderRepository {
    fn insert(&mut self, folder: &SourceFolder) -> Result<i64>;
    fn list(&self) -> Result<Vec<SourceFolder>>;
    fn get(&self, id: i64) -> Result<Option<SourceFolder>>;
    fn update_last_scan(&mut self, id: i64, at: i64) -> Result<()>;
}

/// Acceso al filesystem. En la app real, Windows; en tests, un temp dir.
pub trait FileSystemPort {
    fn walk_strategy_files(&self, root: &Path, recursive: bool) -> Result<Vec<PathBuf>>;
    fn read_bytes(&self, path: &Path) -> Result<Vec<u8>>;
    fn meta(&self, path: &Path) -> Result<ScanFileMeta>;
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

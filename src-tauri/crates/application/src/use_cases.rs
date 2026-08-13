//! Casos de uso de la aplicación.
//!
//! Cada función es el *tracer bullet* de un flujo del producto:
//! añadir carpeta fuente, escanear, listar y buscar estrategias.

use std::path::Path;

use serde::Serialize;
use sqx_domain::source_folder::SourceFolder;
use sqx_domain::strategy::{FileHash, Strategy, StrategyStatus};
use sqx_domain::virtual_folder::VirtualFolder;
use sqx_shared::{Error, Result};

use crate::ports::{
    FileSystemPort, HasherPort, SourceFolderRepository, SqxParser, StrategyListItem,
    StrategyRepository, VirtualFolderRepository,
};

/// Resultado de un scan de carpeta fuente.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScanSummary {
    pub added: usize,
    pub updated: usize,
    pub scanned: usize,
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
) -> Result<ScanSummary> {
    let files = fs.walk_strategy_files(Path::new(&folder.path), folder.recursive)?;
    let mut summary = ScanSummary {
        added: 0,
        updated: 0,
        scanned: files.len(),
    };

    for path in files {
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
                repo.update(&existing)?;
                summary.updated += 1;
            }
            None => {
                let strategy = Strategy {
                    id: 0,
                    file_path,
                    file_name,
                    display_name,
                    symbol: parsed.symbol,
                    timeframe: parsed.timeframe,
                    direction: parsed.direction,
                    status: StrategyStatus::Unorganized,
                    file_hash: Some(FileHash::new(hash)),
                    file_size: Some(meta.size),
                    created_at: now,
                    updated_at: now,
                    last_seen_at: now,
                };
                repo.insert(&strategy)?;
                summary.added += 1;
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
    use std::collections::HashMap;
    use std::path::PathBuf;

    struct MemStrategyRepo {
        items: Vec<Strategy>,
        next_id: i64,
        folder_of: HashMap<i64, Option<i64>>,
    }

    impl MemStrategyRepo {
        fn new() -> Self {
            Self {
                items: Vec::new(),
                next_id: 1,
                folder_of: HashMap::new(),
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

        let summary = scan_source_folder(&fs, &StubHasher, &StubParser, &mut repo, &folder)
            .expect("scan should succeed");

        assert_eq!(summary.added, 2);
        assert_eq!(summary.updated, 0);
        assert_eq!(repo.items.len(), 2);

        // Falta de duplicados: segundo scan no añade nada, solo actualiza.
        let second = scan_source_folder(&fs, &StubHasher, &StubParser, &mut repo, &folder)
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
}

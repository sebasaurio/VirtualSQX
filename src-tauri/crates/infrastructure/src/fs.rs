//! Adaptador de filesystem basado en `walkdir`.

use std::path::{Path, PathBuf};

use sqx_application::ports::{FileSystemPort, ScanFileMeta};
use sqx_shared::{Error, Result};
use walkdir::WalkDir;

/// Única extensión reconocida de estrategia SQX: `.sqx`.
/// Cualquier otro archivo (XML, etc.) se ignora durante el scan.
pub const STRATEGY_EXTENSIONS: &[&str] = &["sqx"];

pub struct WindowsFileSystem;

impl FileSystemPort for WindowsFileSystem {
    fn walk_strategy_files(&self, root: &Path, recursive: bool) -> Result<Vec<PathBuf>> {
        if !root.exists() {
            return Err(Error::FolderNotFound(root.to_string_lossy().to_string()));
        }
        if !root.is_dir() {
            return Err(Error::NotADirectory(root.to_string_lossy().to_string()));
        }

        let mut walker = WalkDir::new(root).follow_links(false);
        if !recursive {
            walker = walker.max_depth(1);
        }

        let mut files = Vec::new();
        for entry in walker
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_file())
        {
            let ext = entry
                .path()
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if STRATEGY_EXTENSIONS.contains(&ext.as_str()) {
                files.push(entry.path().to_path_buf());
            }
        }
        files.sort();
        Ok(files)
    }

    fn read_bytes(&self, path: &Path) -> Result<Vec<u8>> {
        std::fs::read(path).map_err(|e| Error::Message(format!("read {}: {e}", path.display())))
    }

    fn meta(&self, path: &Path) -> Result<ScanFileMeta> {
        let md = std::fs::metadata(path)
            .map_err(|e| Error::Message(format!("stat {}: {e}", path.display())))?;
        let modified_at = md
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        Ok(ScanFileMeta {
            size: md.len(),
            modified_at,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn walks_strategy_files_recursive() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a.xml"), "x").unwrap();
        fs::create_dir_all(dir.path().join("sub")).unwrap();
        fs::write(dir.path().join("sub").join("b.sqx"), "y").unwrap();
        fs::write(dir.path().join("readme.txt"), "z").unwrap();

        let fs_port = WindowsFileSystem;
        // Solo se recogen los `.sqx` (los `.xml`/`.txt` se ignoran).
        let flat = fs_port.walk_strategy_files(dir.path(), false).unwrap();
        assert_eq!(flat.len(), 0);

        let nested = fs_port.walk_strategy_files(dir.path(), true).unwrap();
        assert_eq!(nested.len(), 1);
        assert!(nested[0].ends_with("b.sqx"));
    }
}

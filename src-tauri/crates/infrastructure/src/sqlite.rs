//! Persistencia SQLite: apertura, migraciones y repositorios.
//!
//! La base de datos vive en `%APPDATA%/SQXOrganizer/database.sqlite` (Windows).
//! Los repositorios implementan los puertos de la capa de aplicación.

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use sqx_application::ports::{SourceFolderRepository, StrategyRepository};
use sqx_domain::source_folder::SourceFolder;
use sqx_domain::strategy::{Direction, FileHash, Strategy, StrategyStatus};
use sqx_shared::{Error, Result};

const MIGRATIONS: &[(&str, &str)] = &[("001_init", include_str!("../migrations/001_init.sql"))];

/// Ruta de datos de la aplicación: `%APPDATA%/SQXOrganizer`.
pub fn app_data_dir() -> Result<PathBuf> {
    dirs::data_dir()
        .map(|d| d.join("SQXOrganizer"))
        .ok_or_else(|| Error::Message("cannot resolve app data dir".to_string()))
}

fn open(path: &Path) -> Result<Connection> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| Error::Io(e.to_string()))?;
    }
    let conn = Connection::open(path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    Ok(conn)
}

fn migrate(conn: &mut Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version    INTEGER PRIMARY KEY,
            applied_at INTEGER NOT NULL
        );",
    )?;

    let version: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |r| r.get(0),
    )?;

    for (idx, (name, sql)) in MIGRATIONS.iter().enumerate() {
        let no = (idx + 1) as i64;
        if no <= version {
            continue;
        }
        log::info!("applying migration {name}");
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
            rusqlite::params![no, sqx_application::use_cases::now_unix()],
        )?;
        tx.commit()?;
    }
    Ok(())
}

/// Almacén SQLite abierto y migrado. Se comparte entre comandos mediante
/// `Mutex<Connection>` en el estado de Tauri.
pub struct SqliteStore {
    conn: Connection,
}

impl SqliteStore {
    pub fn open() -> Result<Self> {
        let path = app_data_dir()?.join("database.sqlite");
        let mut conn = open(&path)?;
        migrate(&mut conn)?;
        Ok(Self { conn })
    }

    pub fn conn(&mut self) -> &mut Connection {
        &mut self.conn
    }

    /// Abre un almacén en memoria (tests).
    pub fn open_in_memory() -> Result<Self> {
        let mut conn = Connection::open_in_memory()?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        migrate(&mut conn)?;
        Ok(Self { conn })
    }
}

// ---------------------------------------------------------------------------
// Mapeo strategy <-> fila
// ---------------------------------------------------------------------------

fn row_to_strategy(row: &rusqlite::Row<'_>) -> rusqlite::Result<Strategy> {
    let status_raw: String = row.get(7)?;
    let direction_raw: Option<String> = row.get(6)?;
    Ok(Strategy {
        id: row.get(0)?,
        file_path: row.get(1)?,
        file_name: row.get(2)?,
        display_name: row.get(3)?,
        symbol: row.get(4)?,
        timeframe: row.get(5)?,
        direction: direction_raw.and_then(|d| parse_direction(&d)),
        status: parse_status(&status_raw),
        file_hash: row.get::<_, Option<String>>(8)?.map(FileHash::new),
        file_size: row.get(9)?,
        created_at: row.get(10)?,
        updated_at: row.get(11)?,
        last_seen_at: row.get(12)?,
    })
}

fn parse_status(raw: &str) -> StrategyStatus {
    match raw {
        "CANDIDATE" => StrategyStatus::Candidate,
        "REVIEWING" => StrategyStatus::Reviewing,
        "VALIDATED" => StrategyStatus::Validated,
        "REJECTED" => StrategyStatus::Rejected,
        "ARCHIVED" => StrategyStatus::Archived,
        _ => StrategyStatus::Unorganized,
    }
}

fn parse_direction(raw: &str) -> Option<Direction> {
    match raw {
        "LONG" => Some(Direction::Long),
        "SHORT" => Some(Direction::Short),
        "BOTH" => Some(Direction::Both),
        "UNKNOWN" => Some(Direction::Unknown),
        _ => None,
    }
}

fn direction_str(d: Direction) -> &'static str {
    match d {
        Direction::Long => "LONG",
        Direction::Short => "SHORT",
        Direction::Both => "BOTH",
        Direction::Unknown => "UNKNOWN",
    }
}

// ---------------------------------------------------------------------------
// Repositorio de estrategias
// ---------------------------------------------------------------------------

pub struct SqliteStrategyRepository<'a> {
    conn: &'a mut Connection,
}

impl<'a> SqliteStrategyRepository<'a> {
    pub fn new(conn: &'a mut Connection) -> Self {
        Self { conn }
    }
}

impl StrategyRepository for SqliteStrategyRepository<'_> {
    fn by_path(&self, file_path: &str) -> Result<Option<Strategy>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, file_path, file_name, display_name, symbol, timeframe, direction, status, file_hash, file_size, created_at, updated_at, last_seen_at FROM strategies WHERE file_path = ?1")?;
        let mut rows = stmt.query_map([file_path], row_to_strategy)?;
        Ok(rows.next().transpose()?)
    }

    fn insert(&mut self, strategy: &Strategy) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO strategies (file_path, file_name, display_name, symbol, timeframe, direction, status, file_hash, file_size, created_at, updated_at, last_seen_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
            rusqlite::params![
                strategy.file_path,
                strategy.file_name,
                strategy.display_name,
                strategy.symbol,
                strategy.timeframe,
                strategy.direction.map(direction_str),
                strategy.status.as_str(),
                strategy.file_hash.as_ref().map(|h| h.as_str()),
                strategy.file_size,
                strategy.created_at,
                strategy.updated_at,
                strategy.last_seen_at,
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    fn update(&mut self, strategy: &Strategy) -> Result<()> {
        self.conn.execute(
            "UPDATE strategies SET file_path=?1, file_name=?2, display_name=?3, symbol=?4, timeframe=?5, direction=?6, status=?7, file_hash=?8, file_size=?9, created_at=?10, updated_at=?11, last_seen_at=?12 WHERE id=?13",
            rusqlite::params![
                strategy.file_path,
                strategy.file_name,
                strategy.display_name,
                strategy.symbol,
                strategy.timeframe,
                strategy.file_hash.as_ref().map(|h| h.as_str()),
                strategy.file_size,
                strategy.created_at,
                strategy.updated_at,
                strategy.last_seen_at,
                strategy.id,
            ],
        )?;
        Ok(())
    }

    fn list(&self, status: Option<StrategyStatus>, search: Option<&str>) -> Result<Vec<Strategy>> {
        let mut sql = String::from(
            "SELECT id, file_path, file_name, display_name, symbol, timeframe, direction, status, file_hash, file_size, created_at, updated_at, last_seen_at FROM strategies WHERE 1=1",
        );
        let mut params: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

        if let Some(st) = status {
            sql.push_str(" AND status = ?");
            params.push(Box::new(st.as_str().to_string()));
        }
        if let Some(q) = search {
            if !q.trim().is_empty() {
                sql.push_str(" AND (display_name LIKE ? OR file_name LIKE ? OR symbol LIKE ? OR timeframe LIKE ?)");
                let like = format!("%{}%", q.trim());
                for _ in 0..4 {
                    params.push(Box::new(like.clone()));
                }
            }
        }
        sql.push_str(" ORDER BY last_seen_at DESC");

        let mut stmt = self.conn.prepare(&sql)?;
        let param_refs: Vec<&dyn rusqlite::ToSql> = params.iter().map(|p| p.as_ref()).collect();
        let rows = stmt.query_map(param_refs.as_slice(), row_to_strategy)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }
}

// ---------------------------------------------------------------------------
// Repositorio de carpetas fuente
// ---------------------------------------------------------------------------

pub struct SqliteSourceFolderRepository<'a> {
    conn: &'a mut Connection,
}

impl<'a> SqliteSourceFolderRepository<'a> {
    pub fn new(conn: &'a mut Connection) -> Self {
        Self { conn }
    }
}

fn row_to_source_folder(row: &rusqlite::Row<'_>) -> rusqlite::Result<SourceFolder> {
    Ok(SourceFolder {
        id: row.get(0)?,
        path: row.get(1)?,
        name: row.get(2)?,
        recursive: row.get::<_, i64>(3)? != 0,
        enabled: row.get::<_, i64>(4)? != 0,
        last_scan_at: row.get(5)?,
    })
}

impl SourceFolderRepository for SqliteSourceFolderRepository<'_> {
    fn insert(&mut self, folder: &SourceFolder) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO source_folders (path, name, recursive, enabled) VALUES (?1,?2,?3,?4)",
            rusqlite::params![
                folder.path,
                folder.name,
                folder.recursive as i64,
                folder.enabled as i64
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    fn list(&self) -> Result<Vec<SourceFolder>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, path, name, recursive, enabled, last_scan_at FROM source_folders ORDER BY id")?;
        let rows = stmt.query_map([], row_to_source_folder)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    fn get(&self, id: i64) -> Result<Option<SourceFolder>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, path, name, recursive, enabled, last_scan_at FROM source_folders WHERE id = ?1")?;
        let mut rows = stmt.query_map([id], row_to_source_folder)?;
        Ok(rows.next().transpose()?)
    }

    fn update_last_scan(&mut self, id: i64, at: i64) -> Result<()> {
        self.conn.execute(
            "UPDATE source_folders SET last_scan_at = ?1 WHERE id = ?2",
            rusqlite::params![at, id],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqx_application::use_cases::{add_source_folder, scan_source_folder};
    use sqx_domain::strategy::StrategyMetadata;

    struct NullParser;
    impl sqx_application::ports::SqxParser for NullParser {
        fn parse(&self, _bytes: &[u8]) -> Option<StrategyMetadata> {
            None
        }
    }

    #[test]
    fn repo_roundtrip_and_scan() {
        use crate::{fs::WindowsFileSystem, hasher::Sha256Hasher};

        let mut store = SqliteStore::open_in_memory().unwrap();

        {
            let mut repo = SqliteSourceFolderRepository::new(store.conn());
            let folder = add_source_folder(&mut repo, ".", false).unwrap();
            assert_eq!(folder.path, ".");
            assert!(folder.enabled);

            let list = repo.list().unwrap();
            assert_eq!(list.len(), 1);
        }

        {
            let dir = tempfile::tempdir().unwrap();
            std::fs::write(dir.path().join("w1.xml"), "<a/>").unwrap();
            std::fs::write(dir.path().join("w2.xml"), "<b/>").unwrap();

            let fs_port = WindowsFileSystem;
            let hasher = Sha256Hasher;

            let folder_id = {
                let mut repo = SqliteSourceFolderRepository::new(store.conn());
                add_source_folder(&mut repo, dir.path().to_string_lossy().as_ref(), false)
                    .unwrap()
                    .id
            };
            let folder = {
                let repo = SqliteSourceFolderRepository::new(store.conn());
                repo.get(folder_id).unwrap().unwrap()
            };
            let summary = scan_source_folder(
                &fs_port,
                &hasher,
                &NullParser,
                &mut SqliteStrategyRepository::new(store.conn()),
                &folder,
            )
            .unwrap();
            assert_eq!(summary.added, 2);

            let list = {
                let repo = SqliteStrategyRepository::new(store.conn());
                repo.list(Some(StrategyStatus::Unorganized), None).unwrap()
            };
            assert_eq!(list.len(), 2);
        }
    }
}

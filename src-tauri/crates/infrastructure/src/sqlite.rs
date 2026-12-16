//! Persistencia SQLite: apertura, migraciones y repositorios.
//!
//! La base de datos vive en `%APPDATA%/SQXOrganizer/database.sqlite` (Windows).
//! Los repositorios implementan los puertos de la capa de aplicación.

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use sqx_application::ports::{
    BacktestRepository, CollectionCount, CollectionRepository,
    CustomProjectCounts, CustomProjectFolderRepository,
    CustomProjectRepository, DuplicateGroup, FolderCount, LibraryFacets, LibraryStats,
    SourceFolderRepository, StatusCount, StrategyHistoryEntry, StrategyHistoryRepository,
    StrategyListItem, StrategyRepository, TagRepository, VirtualFolderRepository,
};
use sqx_domain::backtest_result::{
    BacktestMark, BacktestResult, BacktestTarget, BacktestSource, Verdict,
};
use sqx_domain::collections::Collection;
use sqx_domain::custom_project::{
    CustomProject, CustomProjectFolder, CustomProjectHistoryEntry, ParsedDatabank, ParsedTask,
    ProjectDatabank, ProjectTask, ProjectTaskType, ProjectVersion, VersionSource,
};
use sqx_domain::source_folder::SourceFolder;
use sqx_domain::strategy::{Direction, FileHash, Strategy, StrategyStatus};
use sqx_domain::tags::Tag;
use sqx_domain::virtual_folder::VirtualFolder;
use sqx_shared::{Error, Result};

const MIGRATIONS: &[(&str, &str)] = &[
    ("001_init", include_str!("../migrations/001_init.sql")),
    ("002_notes", include_str!("../migrations/002_notes.sql")),
    ("003_history", include_str!("../migrations/003_history.sql")),
    (
        "004_instrument_broker",
        include_str!("../migrations/004_instrument_broker.sql"),
    ),
    (
        "005_strategy_detail",
        include_str!("../migrations/005_strategy_detail.sql"),
    ),
    (
        "006_custom_projects",
        include_str!("../migrations/006_custom_projects.sql"),
    ),
    (
        "007_custom_project_tags",
        include_str!("../migrations/007_custom_project_tags.sql"),
    ),
    (
        "008_shared_repository",
        include_str!("../migrations/008_shared_repository.sql"),
    ),
    (
        "009_backtest_results",
        include_str!("../migrations/009_backtest_results.sql"),
    ),
    (
        "010_strategy_fitness",
        include_str!("../migrations/010_strategy_fitness.sql"),
    ),
    (
        "011_strategy_sqx_metrics",
        include_str!("../migrations/011_strategy_sqx_metrics.sql"),
    ),
];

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
    let blocks_raw: Option<String> = row.get(25)?;
    let logic_blocks = blocks_raw
        .map(|s| {
            s.split('|')
                .map(|b| b.to_string())
                .filter(|b| !b.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let metrics_raw: String = row.get(29)?;
    let sqx_metrics =
        serde_json::from_str::<Vec<sqx_domain::backtest_result::BacktestMetric>>(&metrics_raw)
            .unwrap_or_default();
    Ok(Strategy {
        id: row.get(0)?,
        file_path: row.get(1)?,
        file_name: row.get(2)?,
        display_name: row.get(3)?,
        symbol: row.get(4)?,
        timeframe: row.get(5)?,
        direction: direction_raw.and_then(|d| parse_direction(&d)),
        instrument: row.get(14)?,
        broker: row.get(15)?,
        instrument_name: row.get(16)?,
        instrument_base: row.get(17)?,
        engine: row.get(18)?,
        entry_indicators: row.get(19)?,
        exit_indicators: row.get(20)?,
        money_management: row.get(21)?,
        lot_size: row.get(22)?,
        global_sl: row.get(23)?,
        global_pt: row.get(24)?,
        logic_blocks,
        fitness_is: row.get(26)?,
        fitness_fs: row.get(27)?,
        fitness_oos: row.get(28)?,
        sqx_metrics,
        status: parse_status(&status_raw),
        file_hash: row.get::<_, Option<String>>(8)?.map(FileHash::new),
        file_size: row.get(9)?,
        created_at: row.get(10)?,
        updated_at: row.get(11)?,
        last_seen_at: row.get(12)?,
        notes: row.get(13)?,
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

/// Añade la cláusula de búsqueda de texto (nombre, símbolo, timeframe,
/// instrumento, broker, indicadores de entrada/salida, firma de bloques y
/// tags) a una consulta de estrategias.
fn push_search_clause(
    sql: &mut String,
    params: &mut Vec<Box<dyn rusqlite::ToSql>>,
    p: &str,
    q: &str,
) {
    sql.push_str(&format!(
        " AND ({p}display_name LIKE ? OR {p}file_name LIKE ? OR {p}symbol LIKE ? OR {p}timeframe LIKE ? OR {p}instrument LIKE ? OR {p}broker LIKE ? OR {p}instrument_name LIKE ? OR {p}instrument_base LIKE ? OR {p}engine LIKE ? OR {p}entry_indicators LIKE ? OR {p}exit_indicators LIKE ? OR {p}logic_blocks LIKE ? \
         OR EXISTS (SELECT 1 FROM strategy_tags st_s JOIN tags t_s ON t_s.id = st_s.tag_id WHERE st_s.strategy_id = {p}id AND t_s.name LIKE ?))"
    ));
    let like = format!("%{}%", q.trim());
    for _ in 0..13 {
        params.push(Box::new(like.clone()));
    }
}

pub struct SqliteStrategyRepository<'a> {
    conn: &'a mut Connection,
}

/// Columnas base de `strategies` (sin carpeta ni tags) en orden fijo.
const STRATEGY_COLS: &str = "id, file_path, file_name, display_name, symbol, timeframe, direction, \
     status, file_hash, file_size, created_at, updated_at, last_seen_at, notes, instrument, \
     broker, instrument_name, instrument_base, engine, entry_indicators, exit_indicators, \
     money_management, lot_size, global_sl, global_pt, logic_blocks, fitness_is, fitness_fs, \
     fitness_oos, sqx_metrics";

impl<'a> SqliteStrategyRepository<'a> {
    pub fn new(conn: &'a mut Connection) -> Self {
        Self { conn }
    }

    fn list_with_folder_filters(
        &self,
        folder_id: Option<i64>,
        status: Option<StrategyStatus>,
        search: Option<&str>,
        instrument: Option<&str>,
        broker: Option<&str>,
    ) -> Result<Vec<StrategyListItem>> {
        let mut sql = String::from(
            "SELECT {STRATEGY_COLS}, sf.folder_id, \
             (SELECT GROUP_CONCAT(t.name, char(1)) FROM strategy_tags st JOIN tags t ON t.id = st.tag_id WHERE st.strategy_id = s.id) AS tags \
             FROM strategies s \
             LEFT JOIN strategy_folders sf ON sf.strategy_id = s.id \
             WHERE 1=1",
        );
        sql = sql.replace("{STRATEGY_COLS}", STRATEGY_COLS);
        let mut params: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

        match folder_id {
            Some(id) => {
                sql.push_str(" AND EXISTS (SELECT 1 FROM strategy_folders sf2 WHERE sf2.strategy_id = s.id AND sf2.folder_id = ?)");
                params.push(Box::new(id));
            }
            None => sql.push_str(
                " AND NOT EXISTS (SELECT 1 FROM strategy_folders sf2 WHERE sf2.strategy_id = s.id)",
            ),
        }
        if let Some(status) = status {
            sql.push_str(" AND s.status = ?");
            params.push(Box::new(status.as_str().to_string()));
        }
        if let Some(search) = search.filter(|value| !value.trim().is_empty()) {
            push_search_clause(&mut sql, &mut params, "s.", search);
        }
        if let Some(instrument) = instrument.filter(|value| !value.is_empty()) {
            sql.push_str(" AND LOWER(s.instrument) = LOWER(?)");
            params.push(Box::new(instrument.to_string()));
        }
        if let Some(broker) = broker.filter(|value| !value.is_empty()) {
            sql.push_str(" AND LOWER(s.broker) = LOWER(?)");
            params.push(Box::new(broker.to_string()));
        }
        sql.push_str(" ORDER BY s.last_seen_at DESC, s.id DESC");

        let mut stmt = self.conn.prepare(&sql)?;
        let param_refs: Vec<&dyn rusqlite::ToSql> = params.iter().map(|p| p.as_ref()).collect();
        let rows = stmt.query_map(param_refs.as_slice(), row_to_strategy_item)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }
}

impl StrategyRepository for SqliteStrategyRepository<'_> {
    fn by_path(&self, file_path: &str) -> Result<Option<Strategy>> {
        let mut stmt = self
            .conn
            .prepare(&format!("SELECT {STRATEGY_COLS} FROM strategies WHERE file_path = ?1"))?;
        let mut rows = stmt.query_map([file_path], row_to_strategy)?;
        Ok(rows.next().transpose()?)
    }

    fn insert(&mut self, strategy: &Strategy) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO strategies (file_path, file_name, display_name, symbol, timeframe, direction, instrument, broker, instrument_name, instrument_base, engine, entry_indicators, exit_indicators, money_management, lot_size, global_sl, global_pt, logic_blocks, fitness_is, fitness_fs, fitness_oos, status, file_hash, file_size, created_at, updated_at, last_seen_at, notes, sqx_metrics)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23,?24,?25,?26,?27,?28,?29)",
            rusqlite::params![
                strategy.file_path,
                strategy.file_name,
                strategy.display_name,
                strategy.symbol,
                strategy.timeframe,
                strategy.direction.map(direction_str),
                strategy.instrument,
                strategy.broker,
                strategy.instrument_name,
                strategy.instrument_base,
                strategy.engine,
                strategy.entry_indicators,
                strategy.exit_indicators,
                strategy.money_management,
                strategy.lot_size,
                strategy.global_sl,
                strategy.global_pt,
                strategy.logic_blocks.join("|"),
                strategy.fitness_is,
                strategy.fitness_fs,
                strategy.fitness_oos,
                strategy.status.as_str(),
                strategy.file_hash.as_ref().map(|h| h.as_str()),
                strategy.file_size,
                strategy.created_at,
                strategy.updated_at,
                strategy.last_seen_at,
                strategy.notes,
                serde_json::to_string(&strategy.sqx_metrics).unwrap_or_else(|_| "[]".to_string()),
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    fn update(&mut self, strategy: &Strategy) -> Result<()> {
        self.conn.execute(
            "UPDATE strategies SET file_path=?1, file_name=?2, display_name=?3, symbol=?4, timeframe=?5, direction=?6, instrument=?7, broker=?8, instrument_name=?9, instrument_base=?10, engine=?11, entry_indicators=?12, exit_indicators=?13, money_management=?14, lot_size=?15, global_sl=?16, global_pt=?17, logic_blocks=?18, fitness_is=?19, fitness_fs=?20, fitness_oos=?21, status=?22, file_hash=?23, file_size=?24, created_at=?25, updated_at=?26, last_seen_at=?27, notes=?29, sqx_metrics=?30 WHERE id=?28",
            rusqlite::params![
                strategy.file_path,
                strategy.file_name,
                strategy.display_name,
                strategy.symbol,
                strategy.timeframe,
                strategy.direction.map(direction_str),
                strategy.instrument,
                strategy.broker,
                strategy.instrument_name,
                strategy.instrument_base,
                strategy.engine,
                strategy.entry_indicators,
                strategy.exit_indicators,
                strategy.money_management,
                strategy.lot_size,
                strategy.global_sl,
                strategy.global_pt,
                strategy.logic_blocks.join("|"),
                strategy.fitness_is,
                strategy.fitness_fs,
                strategy.fitness_oos,
                strategy.status.as_str(),
                strategy.file_hash.as_ref().map(|h| h.as_str()),
                strategy.file_size,
                strategy.created_at,
                strategy.updated_at,
                strategy.last_seen_at,
                strategy.id,
                strategy.notes,
                serde_json::to_string(&strategy.sqx_metrics).unwrap_or_else(|_| "[]".to_string()),
            ],
        )?;
        Ok(())
    }

    fn list(&self, status: Option<StrategyStatus>, search: Option<&str>) -> Result<Vec<Strategy>> {
        let mut sql = String::from(
            "SELECT {STRATEGY_COLS} FROM strategies WHERE 1=1",
        );
        sql = sql.replace("{STRATEGY_COLS}", STRATEGY_COLS);
        let mut params: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();

        if let Some(st) = status {
            sql.push_str(" AND status = ?");
            params.push(Box::new(st.as_str().to_string()));
        }
        if let Some(q) = search {
            if !q.trim().is_empty() {
                push_search_clause(&mut sql, &mut params, "", q);
            }
        }
        sql.push_str(" ORDER BY last_seen_at DESC");

        let mut stmt = self.conn.prepare(&sql)?;
        let param_refs: Vec<&dyn rusqlite::ToSql> = params.iter().map(|p| p.as_ref()).collect();
        let rows = stmt.query_map(param_refs.as_slice(), row_to_strategy)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    fn list_with_folder(
        &self,
        folder_id: Option<i64>,
        status: Option<StrategyStatus>,
        search: Option<&str>,
    ) -> Result<Vec<StrategyListItem>> {
        self.list_with_folder_filters(folder_id, status, search, None, None)
    }

    fn list_with_folder_facets(
        &self,
        folder_id: Option<i64>,
        status: Option<StrategyStatus>,
        search: Option<&str>,
        instrument: Option<&str>,
        broker: Option<&str>,
    ) -> Result<Vec<StrategyListItem>> {
        self.list_with_folder_filters(folder_id, status, search, instrument, broker)
    }

    fn set_folder(&mut self, strategy_id: i64, folder_id: Option<i64>) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM strategy_folders WHERE strategy_id = ?1",
            rusqlite::params![strategy_id],
        )?;
        if let Some(fid) = folder_id {
            tx.execute(
                "INSERT INTO strategy_folders (strategy_id, folder_id) VALUES (?1, ?2)",
                rusqlite::params![strategy_id, fid],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    fn set_status(&mut self, strategy_id: i64, status: StrategyStatus) -> Result<()> {
        self.conn.execute(
            "UPDATE strategies SET status = ?1, updated_at = ?2 WHERE id = ?3",
            rusqlite::params![
                status.as_str(),
                sqx_application::use_cases::now_unix(),
                strategy_id
            ],
        )?;
        Ok(())
    }

    fn set_notes(&mut self, strategy_id: i64, notes: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE strategies SET notes = ?1, updated_at = ?2 WHERE id = ?3",
            rusqlite::params![notes, sqx_application::use_cases::now_unix(), strategy_id],
        )?;
        Ok(())
    }

    fn set_status_batch(&mut self, ids: &[i64], status: StrategyStatus) -> Result<()> {
        let tx = self.conn.transaction()?;
        {
            let chunks = ids.chunks(400);
            let status_str = status.as_str();
            let now = sqx_application::use_cases::now_unix();

            for chunk in chunks {
                let params_len = chunk.len();
                let mut sql = String::with_capacity(75 + params_len * 2);
                sql.push_str("UPDATE strategies SET status = ?1, updated_at = ?2 WHERE id IN (");
                let mut params: Vec<&dyn rusqlite::ToSql> = Vec::with_capacity(params_len + 2);
                params.push(&status_str);
                params.push(&now);
                for (i, id) in chunk.iter().enumerate() {
                    if i > 0 {
                        sql.push(',');
                    }
                    sql.push('?');
                    params.push(id);
                }
                sql.push(')');
                let mut stmt = tx.prepare_cached(&sql)?;
                stmt.execute(rusqlite::params_from_iter(params))?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    fn move_strategies_to_folder(&mut self, ids: &[i64], folder_id: Option<i64>) -> Result<()> {
        let tx = self.conn.transaction()?;

        // Use chunking to avoid exceeding SQLite parameter limits (default 999)
        for chunk in ids.chunks(400) {
            let placeholders = chunk.iter().map(|_| "?").collect::<Vec<_>>().join(",");
            let sql = format!("DELETE FROM strategy_folders WHERE strategy_id IN ({})", placeholders);
            let params = rusqlite::params_from_iter(chunk);
            tx.execute(&sql, params)?;
        }

        if let Some(fid) = folder_id {
            for chunk in ids.chunks(400) {
                let placeholders = chunk.iter().map(|_| "(?, ?)").collect::<Vec<_>>().join(",");
                let sql = format!("INSERT INTO strategy_folders (strategy_id, folder_id) VALUES {}", placeholders);

                let mut params = Vec::with_capacity(chunk.len() * 2);
                for &id in chunk {
                    params.push(rusqlite::types::Value::Integer(id));
                    params.push(rusqlite::types::Value::Integer(fid));
                }
                tx.execute(&sql, rusqlite::params_from_iter(params))?;
            }
        }

        tx.commit()?;
        Ok(())
    }

    fn list_in_collection(
        &self,
        collection_id: i64,
        status: Option<StrategyStatus>,
        search: Option<&str>,
    ) -> Result<Vec<StrategyListItem>> {
        let mut sql = String::from(
            "SELECT {STRATEGY_COLS}, sf.folder_id, \
             (SELECT GROUP_CONCAT(t.name, char(1)) FROM strategy_tags st JOIN tags t ON t.id = st.tag_id WHERE st.strategy_id = s.id) AS tags \
             FROM strategies s \
             LEFT JOIN strategy_folders sf ON sf.strategy_id = s.id \
             WHERE EXISTS (SELECT 1 FROM strategy_collections sc WHERE sc.strategy_id = s.id AND sc.collection_id = ?1)",
        );
        sql = sql.replace("{STRATEGY_COLS}", STRATEGY_COLS);
        let mut params: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
        params.push(Box::new(collection_id));

        if let Some(st) = status {
            sql.push_str(" AND s.status = ?");
            params.push(Box::new(st.as_str().to_string()));
        }
        if let Some(q) = search {
            if !q.trim().is_empty() {
                push_search_clause(&mut sql, &mut params, "s.", q);
            }
        }
        sql.push_str(" ORDER BY s.last_seen_at DESC");

        let mut stmt = self.conn.prepare(&sql)?;
        let param_refs: Vec<&dyn rusqlite::ToSql> = params.iter().map(|p| p.as_ref()).collect();
        let rows = stmt.query_map(param_refs.as_slice(), row_to_strategy_item)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    fn list_by_tag(
        &self,
        tag_id: i64,
        status: Option<StrategyStatus>,
        search: Option<&str>,
    ) -> Result<Vec<StrategyListItem>> {
        let mut sql = String::from(
            "SELECT {STRATEGY_COLS}, sf.folder_id, \
             (SELECT GROUP_CONCAT(t.name, char(1)) FROM strategy_tags st2 JOIN tags t ON t.id = st2.tag_id WHERE st2.strategy_id = s.id) AS tags \
             FROM strategies s \
             LEFT JOIN strategy_folders sf ON sf.strategy_id = s.id \
             WHERE EXISTS (SELECT 1 FROM strategy_tags st WHERE st.strategy_id = s.id AND st.tag_id = ?1)",
        );
        sql = sql.replace("{STRATEGY_COLS}", STRATEGY_COLS);
        let mut params: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
        params.push(Box::new(tag_id));

        if let Some(st) = status {
            sql.push_str(" AND s.status = ?");
            params.push(Box::new(st.as_str().to_string()));
        }
        if let Some(q) = search {
            if !q.trim().is_empty() {
                push_search_clause(&mut sql, &mut params, "s.", q);
            }
        }
        sql.push_str(" ORDER BY s.last_seen_at DESC");

        let mut stmt = self.conn.prepare(&sql)?;
        let param_refs: Vec<&dyn rusqlite::ToSql> = params.iter().map(|p| p.as_ref()).collect();
        let rows = stmt.query_map(param_refs.as_slice(), row_to_strategy_item)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    fn stats(&self) -> Result<LibraryStats> {
        let total: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM strategies", [], |r| r.get(0))?;
        let mut by_status = Vec::new();
        for status in StrategyStatus::ALL {
            let count: i64 = self.conn.query_row(
                "SELECT COUNT(*) FROM strategies WHERE status = ?1",
                rusqlite::params![status.as_str()],
                |r| r.get(0),
            )?;
            by_status.push(StatusCount { status, count });
        }
        Ok(LibraryStats { total, by_status })
    }

    fn remove(&mut self, id: i64) -> Result<()> {
        self.conn.execute(
            "DELETE FROM strategies WHERE id = ?1",
            rusqlite::params![id],
        )?;
        Ok(())
    }

    fn remove_batch(&mut self, ids: &[i64]) -> Result<()> {
        if ids.is_empty() {
            return Ok(());
        }

        let tx = self.conn.transaction()?;
        let placeholders = ids.iter().map(|_| "?").collect::<Vec<_>>().join(", ");
        let sql = format!("DELETE FROM strategies WHERE id IN ({})", placeholders);
        let params: Vec<&dyn rusqlite::ToSql> = ids.iter().map(|id| id as &dyn rusqlite::ToSql).collect();
        tx.execute(&sql, params.as_slice())?;
        tx.commit()?;
        Ok(())
    }

    fn facets(&self) -> Result<LibraryFacets> {
        let mut stmt = self.conn.prepare(
            "SELECT DISTINCT instrument FROM strategies \
             WHERE instrument IS NOT NULL AND instrument <> '' ORDER BY instrument",
        )?;
        let instruments: Vec<String> = stmt
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut stmt = self.conn.prepare(
            "SELECT DISTINCT broker FROM strategies \
             WHERE broker IS NOT NULL AND broker <> '' ORDER BY broker",
        )?;
        let brokers: Vec<String> = stmt
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(LibraryFacets {
            instruments,
            brokers,
        })
    }

    fn list_duplicates(&self) -> Result<Vec<DuplicateGroup>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {STRATEGY_COLS}, sf.folder_id, \
             (SELECT GROUP_CONCAT(t.name, char(1)) FROM strategy_tags st JOIN tags t ON t.id = st.tag_id WHERE st.strategy_id = s.id) AS tags \
             FROM strategies s \
             LEFT JOIN strategy_folders sf ON sf.strategy_id = s.id \
             WHERE s.file_hash IS NOT NULL \
               AND s.file_hash IN (SELECT file_hash FROM strategies WHERE file_hash IS NOT NULL GROUP BY file_hash HAVING COUNT(*) > 1) \
             ORDER BY s.file_hash, s.last_seen_at DESC",
        ))?;
        let rows = stmt.query_map([], row_to_strategy_item)?;
        let items: Vec<StrategyListItem> = rows.collect::<rusqlite::Result<_>>()?;

        let mut groups: Vec<DuplicateGroup> = Vec::new();
        for item in items {
            let hash = item
                .strategy
                .file_hash
                .as_ref()
                .map(|h| h.as_str().to_string())
                .unwrap_or_default();
            match groups.last_mut() {
                Some(g) if g.hash == hash => {
                    g.count += 1;
                    g.strategies.push(item);
                }
                _ => {
                    groups.push(DuplicateGroup {
                        hash,
                        count: 1,
                        strategies: vec![item],
                    });
                }
            }
        }
        Ok(groups)
    }

    fn mark_seen_by_path(&mut self, file_path: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE strategies SET last_seen_at = ?1, updated_at = ?1 WHERE file_path = ?2",
            rusqlite::params![sqx_application::use_cases::now_unix(), file_path],
        )?;
        Ok(())
    }

    fn list_recent(&self, limit: i64) -> Result<Vec<StrategyListItem>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {STRATEGY_COLS}, sf.folder_id, \
             (SELECT GROUP_CONCAT(t.name, char(1)) FROM strategy_tags st JOIN tags t ON t.id = st.tag_id WHERE st.strategy_id = s.id) AS tags \
             FROM strategies s \
             LEFT JOIN strategy_folders sf ON sf.strategy_id = s.id \
             ORDER BY s.last_seen_at DESC, s.id DESC LIMIT ?1",
        ))?;
        let rows = stmt.query_map(rusqlite::params![limit], row_to_strategy_item)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn folder_counts(&self) -> Result<Vec<FolderCount>> {
        let mut stmt = self.conn.prepare(
            "SELECT sf.folder_id, COUNT(*) FROM strategies s \
             LEFT JOIN strategy_folders sf ON sf.strategy_id = s.id \
             GROUP BY sf.folder_id",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(FolderCount {
                folder_id: r.get(0)?,
                count: r.get(1)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn collection_counts(&self) -> Result<Vec<CollectionCount>> {
        let mut stmt = self.conn.prepare(
            "SELECT collection_id, COUNT(*) FROM strategy_collections GROUP BY collection_id",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(CollectionCount {
                collection_id: r.get(0)?,
                count: r.get(1)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

fn row_to_strategy_item(row: &rusqlite::Row<'_>) -> rusqlite::Result<StrategyListItem> {
    let tags_raw: Option<String> = row.get(31)?;
    let tags = tags_raw
        .map(|s| s.split('\u{1}').map(|t| t.to_string()).collect())
        .unwrap_or_default();
    Ok(StrategyListItem {
        strategy: row_to_strategy(row)?,
        folder_id: row.get(30)?,
        tags,
    })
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

    fn delete(&mut self, id: i64) -> Result<()> {
        self.conn.execute(
            "DELETE FROM source_folders WHERE id = ?1",
            rusqlite::params![id],
        )?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Repositorio de carpetas virtuales
// ---------------------------------------------------------------------------

pub struct SqliteVirtualFolderRepository<'a> {
    conn: &'a mut Connection,
}

impl<'a> SqliteVirtualFolderRepository<'a> {
    pub fn new(conn: &'a mut Connection) -> Self {
        Self { conn }
    }
}

fn row_to_virtual_folder(row: &rusqlite::Row<'_>) -> rusqlite::Result<VirtualFolder> {
    Ok(VirtualFolder {
        id: row.get(0)?,
        name: row.get(1)?,
        parent_id: row.get(2)?,
        sort_order: row.get(3)?,
        created_at: row.get(4)?,
    })
}

fn select_folder_siblings(conn: &Connection, parent_id: Option<i64>) -> Result<Vec<VirtualFolder>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, parent_id, sort_order, created_at FROM virtual_folders
         WHERE parent_id IS ?1 ORDER BY sort_order, id",
    )?;
    let rows = stmt.query_map([parent_id], row_to_virtual_folder)?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| sqx_shared::Error::Message(e.to_string()))
}

impl VirtualFolderRepository for SqliteVirtualFolderRepository<'_> {
    fn insert(&mut self, folder: &VirtualFolder) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO virtual_folders (name, parent_id, sort_order, created_at) VALUES (?1,?2,COALESCE((SELECT MAX(sort_order)+1 FROM virtual_folders WHERE parent_id IS ?2),0),?3)",
            rusqlite::params![
                folder.name,
                folder.parent_id,
                folder.created_at,
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    fn update(&mut self, folder: &VirtualFolder) -> Result<()> {
        self.conn.execute(
            "UPDATE virtual_folders SET name=?1, parent_id=?2, sort_order=?3 WHERE id=?4",
            rusqlite::params![folder.name, folder.parent_id, folder.sort_order, folder.id],
        )?;
        Ok(())
    }

    fn delete(&mut self, id: i64) -> Result<()> {
        self.conn.execute(
            "DELETE FROM virtual_folders WHERE id = ?1",
            rusqlite::params![id],
        )?;
        Ok(())
    }

    fn list(&self) -> Result<Vec<VirtualFolder>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, parent_id, sort_order, created_at FROM virtual_folders ORDER BY sort_order, id",
        )?;
        let rows = stmt.query_map([], row_to_virtual_folder)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    fn get(&self, id: i64) -> Result<Option<VirtualFolder>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, parent_id, sort_order, created_at FROM virtual_folders WHERE id = ?1",
        )?;
        let mut rows = stmt.query_map([id], row_to_virtual_folder)?;
        Ok(rows.next().transpose()?)
    }

    fn reorder(&mut self, id: i64, direction: i8) -> Result<()> {
        let target = self
            .get(id)?
            .ok_or_else(|| sqx_shared::Error::Message(format!("folder {id} not found")))?;
        let siblings = select_folder_siblings(self.conn, target.parent_id)?;
        let idx = siblings
            .iter()
            .position(|f| f.id == id)
            .ok_or_else(|| sqx_shared::Error::Message(format!("folder {id} not found")))?;
        let other = (idx as i8 + direction) as usize;
        if other >= siblings.len() {
            return Ok(());
        }
        let (a, a_order) = (siblings[idx].id, siblings[idx].sort_order);
        let (b, b_order) = (siblings[other].id, siblings[other].sort_order);
        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE virtual_folders SET sort_order = ?1 WHERE id = ?2",
            rusqlite::params![b_order, a],
        )?;
        tx.execute(
            "UPDATE virtual_folders SET sort_order = ?1 WHERE id = ?2",
            rusqlite::params![a_order, b],
        )?;
        tx.commit()?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Repositorio de colecciones
// ---------------------------------------------------------------------------

pub struct SqliteCollectionRepository<'a> {
    conn: &'a mut Connection,
}

impl<'a> SqliteCollectionRepository<'a> {
    pub fn new(conn: &'a mut Connection) -> Self {
        Self { conn }
    }
}

fn row_to_collection(row: &rusqlite::Row<'_>) -> rusqlite::Result<Collection> {
    Ok(Collection {
        id: row.get(0)?,
        name: row.get(1)?,
        icon: row.get(2)?,
        sort_order: row.get(3)?,
        created_at: row.get(4)?,
    })
}

fn select_all_collections(conn: &Connection) -> Result<Vec<Collection>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, icon, sort_order, created_at FROM collections ORDER BY sort_order, id",
    )?;
    let rows = stmt.query_map([], row_to_collection)?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| sqx_shared::Error::Message(e.to_string()))
}

impl CollectionRepository for SqliteCollectionRepository<'_> {
    fn insert(&mut self, collection: &Collection) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO collections (name, icon, sort_order, created_at) VALUES (?1,?2,COALESCE((SELECT MAX(sort_order)+1 FROM collections),0),?3)",
            rusqlite::params![
                collection.name,
                collection.icon,
                collection.created_at,
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    fn update(&mut self, collection: &Collection) -> Result<()> {
        self.conn.execute(
            "UPDATE collections SET name=?1, icon=?2, sort_order=?3 WHERE id=?4",
            rusqlite::params![
                collection.name,
                collection.icon,
                collection.sort_order,
                collection.id
            ],
        )?;
        Ok(())
    }

    fn delete(&mut self, id: i64) -> Result<()> {
        self.conn.execute(
            "DELETE FROM collections WHERE id = ?1",
            rusqlite::params![id],
        )?;
        Ok(())
    }

    fn list(&self) -> Result<Vec<Collection>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, icon, sort_order, created_at FROM collections ORDER BY sort_order, id",
        )?;
        let rows = stmt.query_map([], row_to_collection)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    fn get(&self, id: i64) -> Result<Option<Collection>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, icon, sort_order, created_at FROM collections WHERE id = ?1",
        )?;
        let mut rows = stmt.query_map([id], row_to_collection)?;
        Ok(rows.next().transpose()?)
    }

    fn reorder(&mut self, id: i64, direction: i8) -> Result<()> {
        self.get(id)?
            .ok_or_else(|| sqx_shared::Error::Message(format!("collection {id} not found")))?;
        let all = select_all_collections(self.conn)?;
        let idx = all
            .iter()
            .position(|c| c.id == id)
            .ok_or_else(|| sqx_shared::Error::Message(format!("collection {id} not found")))?;
        let other = (idx as i8 + direction) as usize;
        if other >= all.len() {
            return Ok(());
        }
        let (a, a_order) = (all[idx].id, all[idx].sort_order);
        let (b, b_order) = (all[other].id, all[other].sort_order);
        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE collections SET sort_order = ?1 WHERE id = ?2",
            rusqlite::params![b_order, a],
        )?;
        tx.execute(
            "UPDATE collections SET sort_order = ?1 WHERE id = ?2",
            rusqlite::params![a_order, b],
        )?;
        tx.commit()?;
        Ok(())
    }

    fn add_strategy(&mut self, collection_id: i64, strategy_id: i64) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO strategy_collections (collection_id, strategy_id) VALUES (?1, ?2)",
            rusqlite::params![collection_id, strategy_id],
        )?;
        Ok(())
    }

    fn remove_strategy(&mut self, collection_id: i64, strategy_id: i64) -> Result<()> {
        self.conn.execute(
            "DELETE FROM strategy_collections WHERE collection_id = ?1 AND strategy_id = ?2",
            rusqlite::params![collection_id, strategy_id],
        )?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Repositorio de tags
// ---------------------------------------------------------------------------

pub struct SqliteTagRepository<'a> {
    conn: &'a mut Connection,
}

impl<'a> SqliteTagRepository<'a> {
    pub fn new(conn: &'a mut Connection) -> Self {
        Self { conn }
    }
}

fn row_to_tag(row: &rusqlite::Row<'_>) -> rusqlite::Result<Tag> {
    Ok(Tag {
        id: row.get(0)?,
        name: row.get(1)?,
    })
}

impl TagRepository for SqliteTagRepository<'_> {
    fn insert(&mut self, tag: &Tag) -> Result<i64> {
        self.conn.execute(
            "INSERT OR IGNORE INTO tags (name) VALUES (?1)",
            rusqlite::params![tag.name],
        )?;
        let id = self.conn.query_row(
            "SELECT id FROM tags WHERE name = ?1",
            rusqlite::params![tag.name],
            |r| r.get(0),
        )?;
        Ok(id)
    }

    fn find_by_name(&self, name: &str) -> Result<Option<Tag>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name FROM tags WHERE name = ?1")?;
        let mut rows = stmt.query_map([name], row_to_tag)?;
        Ok(rows.next().transpose()?)
    }

    fn list(&self) -> Result<Vec<Tag>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name FROM tags ORDER BY name")?;
        let rows = stmt.query_map([], row_to_tag)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    fn delete(&mut self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM tags WHERE id = ?1", rusqlite::params![id])?;
        Ok(())
    }

    fn add_to_strategy(&mut self, tag_id: i64, strategy_id: i64) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO strategy_tags (tag_id, strategy_id) VALUES (?1, ?2)",
            rusqlite::params![tag_id, strategy_id],
        )?;
        Ok(())
    }

    fn remove_from_strategy(&mut self, tag_id: i64, strategy_id: i64) -> Result<()> {
        self.conn.execute(
            "DELETE FROM strategy_tags WHERE tag_id = ?1 AND strategy_id = ?2",
            rusqlite::params![tag_id, strategy_id],
        )?;
        Ok(())
    }

    fn for_strategy(&self, strategy_id: i64) -> Result<Vec<Tag>> {
        let mut stmt = self.conn.prepare(
            "SELECT t.id, t.name FROM tags t \
             JOIN strategy_tags st ON st.tag_id = t.id \
             WHERE st.strategy_id = ?1 ORDER BY t.name",
        )?;
        let rows = stmt.query_map([strategy_id], row_to_tag)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    fn add_to_custom_project(&mut self, tag_id: i64, project_id: i64) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO custom_project_tags (custom_project_id, tag_id) \
             VALUES (?1, ?2)",
            rusqlite::params![project_id, tag_id],
        )?;
        Ok(())
    }

    fn remove_from_custom_project(&mut self, tag_id: i64, project_id: i64) -> Result<()> {
        self.conn.execute(
            "DELETE FROM custom_project_tags WHERE custom_project_id = ?1 AND tag_id = ?2",
            rusqlite::params![project_id, tag_id],
        )?;
        Ok(())
    }

    fn for_custom_project(&self, project_id: i64) -> Result<Vec<Tag>> {
        let mut stmt = self.conn.prepare(
            "SELECT t.id, t.name FROM tags t \
             JOIN custom_project_tags cpt ON cpt.tag_id = t.id \
             WHERE cpt.custom_project_id = ?1 ORDER BY t.name COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([project_id], row_to_tag)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    fn add_to_backtest(&mut self, tag_id: i64, result_id: i64) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO backtest_result_tags (backtest_result_id, tag_id) \
             VALUES (?1, ?2)",
            rusqlite::params![result_id, tag_id],
        )?;
        Ok(())
    }

    fn remove_from_backtest(&mut self, tag_id: i64, result_id: i64) -> Result<()> {
        self.conn.execute(
            "DELETE FROM backtest_result_tags WHERE backtest_result_id = ?1 AND tag_id = ?2",
            rusqlite::params![result_id, tag_id],
        )?;
        Ok(())
    }

    fn for_backtest(&self, result_id: i64) -> Result<Vec<Tag>> {
        let mut stmt = self.conn.prepare(
            "SELECT t.id, t.name FROM tags t \
             JOIN backtest_result_tags brt ON brt.tag_id = t.id \
             WHERE brt.backtest_result_id = ?1 ORDER BY t.name COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([result_id], row_to_tag)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }
}

// ---------------------------------------------------------------------------
// Historial de estrategias
// ---------------------------------------------------------------------------

pub struct SqliteStrategyHistoryRepository<'a> {
    conn: &'a mut Connection,
}

impl<'a> SqliteStrategyHistoryRepository<'a> {
    pub fn new(conn: &'a mut Connection) -> Self {
        Self { conn }
    }
}

fn row_to_history(row: &rusqlite::Row<'_>) -> rusqlite::Result<StrategyHistoryEntry> {
    Ok(StrategyHistoryEntry {
        id: row.get(0)?,
        strategy_id: row.get(1)?,
        action: row.get(2)?,
        detail: row.get(3)?,
        created_at: row.get(4)?,
    })
}

impl StrategyHistoryRepository for SqliteStrategyHistoryRepository<'_> {
    fn add(&mut self, strategy_id: i64, action: &str, detail: Option<&str>) -> Result<()> {
        self.conn.execute(
            "INSERT INTO strategy_history (strategy_id, action, detail, created_at) \
             VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![
                strategy_id,
                action,
                detail,
                sqx_application::use_cases::now_unix()
            ],
        )?;
        Ok(())
    }

    fn list_for_strategy(&self, strategy_id: i64) -> Result<Vec<StrategyHistoryEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, strategy_id, action, detail, created_at FROM strategy_history \
             WHERE strategy_id = ?1 ORDER BY created_at DESC, id DESC",
        )?;
        let rows = stmt.query_map([strategy_id], row_to_history)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }
}

// ---------------------------------------------------------------------------
// Proyectos personalizados (.cfx)
// ---------------------------------------------------------------------------

pub struct SqliteCustomProjectFolderRepository<'a> {
    conn: &'a mut Connection,
}

impl<'a> SqliteCustomProjectFolderRepository<'a> {
    pub fn new(conn: &'a mut Connection) -> Self {
        Self { conn }
    }
}

fn row_to_custom_project_folder(row: &rusqlite::Row<'_>) -> rusqlite::Result<CustomProjectFolder> {
    Ok(CustomProjectFolder {
        id: row.get(0)?,
        path: row.get(1)?,
        name: row.get(2)?,
        recursive: row.get::<_, i64>(3)? != 0,
        enabled: row.get::<_, i64>(4)? != 0,
        last_scan_at: row.get(5)?,
    })
}

impl CustomProjectFolderRepository for SqliteCustomProjectFolderRepository<'_> {
    fn insert(&mut self, folder: &CustomProjectFolder) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO custom_project_folders (path, name, recursive, enabled, last_scan_at) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![
                folder.path,
                folder.name,
                folder.recursive as i64,
                folder.enabled as i64,
                folder.last_scan_at
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    fn list(&self) -> Result<Vec<CustomProjectFolder>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, path, name, recursive, enabled, last_scan_at \
                          FROM custom_project_folders ORDER BY id",
        )?;
        let rows = stmt.query_map([], row_to_custom_project_folder)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    fn get(&self, id: i64) -> Result<Option<CustomProjectFolder>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, path, name, recursive, enabled, last_scan_at \
             FROM custom_project_folders WHERE id = ?1",
        )?;
        let mut rows = stmt.query_map([id], row_to_custom_project_folder)?;
        Ok(rows.next().transpose()?)
    }

    fn update_last_scan(&mut self, id: i64, at: i64) -> Result<()> {
        self.conn.execute(
            "UPDATE custom_project_folders SET last_scan_at = ?1 WHERE id = ?2",
            rusqlite::params![at, id],
        )?;
        Ok(())
    }

    fn delete(&mut self, id: i64) -> Result<()> {
        self.conn.execute(
            "DELETE FROM custom_project_folders WHERE id = ?1",
            rusqlite::params![id],
        )?;
        Ok(())
    }
}

pub struct SqliteCustomProjectRepository<'a> {
    conn: &'a mut Connection,
}

impl<'a> SqliteCustomProjectRepository<'a> {
    pub fn new(conn: &'a mut Connection) -> Self {
        Self { conn }
    }
}

fn row_to_custom_project(row: &rusqlite::Row<'_>) -> rusqlite::Result<CustomProject> {
    Ok(CustomProject {
        id: row.get(0)?,
        folder_id: row.get(1)?,
        file_path: row.get(2)?,
        file_name: row.get(3)?,
        display_name: row.get(4)?,
        sqx_version: row.get(5)?,
        task_count: row.get(6)?,
        active_task_count: row.get(7)?,
        file_hash: row.get::<_, Option<String>>(8)?.map(FileHash::new),
        file_size: row.get(9)?,
        created_at: row.get(10)?,
        updated_at: row.get(11)?,
        last_seen_at: row.get(12)?,
        notes: row.get(13)?,
        is_favorite: row.get::<_, i64>(14)? != 0,
    })
}

fn row_to_project_task(row: &rusqlite::Row<'_>) -> rusqlite::Result<ProjectTask> {
    Ok(ProjectTask {
        id: row.get(0)?,
        project_id: row.get(1)?,
        position: row.get(2)?,
        task_type: ProjectTaskType::from_raw_str(&row.get::<_, String>(3)?),
        name: row.get(4)?,
        title: row.get(5)?,
        active: row.get::<_, i64>(6)? != 0,
        sample_name: row.get(7)?,
        task_xml_file: row.get(8)?,
    })
}

fn row_to_project_databank(row: &rusqlite::Row<'_>) -> rusqlite::Result<ProjectDatabank> {
    Ok(ProjectDatabank {
        id: row.get(0)?,
        project_id: row.get(1)?,
        position: row.get(2)?,
        name: row.get(3)?,
        view: row.get(4)?,
        sync_type: row.get(5)?,
    })
}

fn row_to_project_version(row: &rusqlite::Row<'_>) -> rusqlite::Result<ProjectVersion> {
    Ok(ProjectVersion {
        id: row.get(0)?,
        project_id: row.get(1)?,
        version_no: row.get(2)?,
        file_hash: FileHash::new(row.get::<_, String>(3)?),
        size_bytes: row.get(4)?,
        source: VersionSource::from_raw_str(&row.get::<_, String>(5)?),
        created_at: row.get(6)?,
    })
}

fn row_to_project_history(row: &rusqlite::Row<'_>) -> rusqlite::Result<CustomProjectHistoryEntry> {
    Ok(CustomProjectHistoryEntry {
        id: row.get(0)?,
        project_id: row.get(1)?,
        action: row.get(2)?,
        detail: row.get(3)?,
        created_at: row.get(4)?,
    })
}

impl CustomProjectRepository for SqliteCustomProjectRepository<'_> {
    fn by_path(&self, file_path: &str) -> Result<Option<CustomProject>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, folder_id, file_path, file_name, display_name, sqx_version, \
             task_count, active_task_count, file_hash, file_size, created_at, updated_at, \
             last_seen_at, notes, is_favorite FROM custom_projects WHERE file_path = ?1",
        )?;
        let mut rows = stmt.query_map([file_path], row_to_custom_project)?;
        Ok(rows.next().transpose()?)
    }

    fn insert(&mut self, project: &CustomProject) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO custom_projects (folder_id, file_path, file_name, display_name, \
             sqx_version, task_count, active_task_count, file_hash, file_size, created_at, \
             updated_at, last_seen_at, notes, is_favorite) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            rusqlite::params![
                project.folder_id,
                project.file_path,
                project.file_name,
                project.display_name,
                project.sqx_version,
                project.task_count,
                project.active_task_count,
                project.file_hash.as_ref().map(|h| h.as_str()),
                project.file_size,
                project.created_at,
                project.updated_at,
                project.last_seen_at,
                project.notes,
                project.is_favorite as i64
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    fn get(&self, id: i64) -> Result<Option<CustomProject>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, folder_id, file_path, file_name, display_name, sqx_version, \
             task_count, active_task_count, file_hash, file_size, created_at, updated_at, \
             last_seen_at, notes, is_favorite FROM custom_projects WHERE id = ?1",
        )?;
        let mut rows = stmt.query_map([id], row_to_custom_project)?;
        Ok(rows.next().transpose()?)
    }

    fn list(&self) -> Result<Vec<CustomProject>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, folder_id, file_path, file_name, display_name, sqx_version, \
             task_count, active_task_count, file_hash, file_size, created_at, updated_at, \
             last_seen_at, notes, is_favorite FROM custom_projects ORDER BY display_name COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([], row_to_custom_project)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    fn counts(&self) -> Result<CustomProjectCounts> {
        self.conn
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(is_favorite), 0) FROM custom_projects",
                [],
                |row| {
                    Ok(CustomProjectCounts {
                        total: row.get(0)?,
                        favorites: row.get(1)?,
                    })
                },
            )
            .map_err(Into::into)
    }

    fn list_by_folder(&self, folder_id: i64) -> Result<Vec<CustomProject>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, folder_id, file_path, file_name, display_name, sqx_version, \
             task_count, active_task_count, file_hash, file_size, created_at, updated_at, \
             last_seen_at, notes, is_favorite FROM custom_projects WHERE folder_id = ?1 \
             ORDER BY display_name COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([folder_id], row_to_custom_project)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    fn remove(&mut self, id: i64) -> Result<()> {
        self.conn.execute(
            "DELETE FROM custom_projects WHERE id = ?1",
            rusqlite::params![id],
        )?;
        Ok(())
    }

    fn remove_by_path_prefix(&mut self, prefix: &str) -> Result<()> {
        let pattern = format!("{}%", prefix);
        self.conn.execute(
            "DELETE FROM custom_projects WHERE file_path LIKE ?1",
            rusqlite::params![pattern],
        )?;
        Ok(())
    }

    fn set_notes(&mut self, id: i64, notes: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE custom_projects SET notes = ?1 WHERE id = ?2",
            rusqlite::params![notes, id],
        )?;
        Ok(())
    }

    fn mark_seen_by_path(&mut self, file_path: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE custom_projects SET last_seen_at = ?1 WHERE file_path = ?2",
            rusqlite::params![sqx_application::use_cases::now_unix(), file_path],
        )?;
        Ok(())
    }

    fn update_metadata(&mut self, project: &CustomProject) -> Result<()> {
        self.conn.execute(
            "UPDATE custom_projects SET display_name = ?1, sqx_version = ?2, \
             task_count = ?3, active_task_count = ?4, file_hash = ?5, file_size = ?6, \
             updated_at = ?7, last_seen_at = ?8 WHERE id = ?9",
            rusqlite::params![
                project.display_name,
                project.sqx_version,
                project.task_count,
                project.active_task_count,
                project.file_hash.as_ref().map(|h| h.as_str()),
                project.file_size,
                project.updated_at,
                project.last_seen_at,
                project.id
            ],
        )?;
        Ok(())
    }

    fn replace_tasks(&mut self, project_id: i64, tasks: &[ParsedTask]) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM custom_project_tasks WHERE project_id = ?1",
            rusqlite::params![project_id],
        )?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO custom_project_tasks (project_id, position, task_type, name, title, \
                 active, sample_name, task_xml_file) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;
            for t in tasks {
                stmt.execute(rusqlite::params![
                    project_id,
                    t.position,
                    t.task_type.as_str(),
                    t.name,
                    t.title,
                    t.active as i64,
                    t.sample_name,
                    t.task_xml_file
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    fn list_tasks(&self, project_id: i64) -> Result<Vec<ProjectTask>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, project_id, position, task_type, name, title, active, sample_name, \
             task_xml_file FROM custom_project_tasks WHERE project_id = ?1 ORDER BY position",
        )?;
        let rows = stmt.query_map([project_id], row_to_project_task)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    fn replace_databanks(&mut self, project_id: i64, databanks: &[ParsedDatabank]) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM custom_project_databanks WHERE project_id = ?1",
            rusqlite::params![project_id],
        )?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO custom_project_databanks (project_id, position, name, view, sync_type) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for d in databanks {
                stmt.execute(rusqlite::params![
                    project_id,
                    d.position,
                    d.name,
                    d.view,
                    d.sync_type
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    fn list_databanks(&self, project_id: i64) -> Result<Vec<ProjectDatabank>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, project_id, position, name, view, sync_type FROM custom_project_databanks \
             WHERE project_id = ?1 ORDER BY position",
        )?;
        let rows = stmt.query_map([project_id], row_to_project_databank)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    fn latest_version(&self, project_id: i64) -> Result<Option<ProjectVersion>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, project_id, version_no, file_hash, size_bytes, source, created_at \
             FROM custom_project_versions WHERE project_id = ?1 \
             ORDER BY version_no DESC, id DESC LIMIT 1",
        )?;
        let mut rows = stmt.query_map([project_id], row_to_project_version)?;
        Ok(rows.next().transpose()?)
    }

    fn add_version(
        &mut self,
        project_id: i64,
        data: &[u8],
        hash: &str,
        size_bytes: i64,
        source: VersionSource,
    ) -> Result<ProjectVersion> {
        let now = sqx_application::use_cases::now_unix();
        let next_no = match self.latest_version(project_id)? {
            Some(v) => v.version_no + 1,
            None => 1,
        };
        self.conn.execute(
            "INSERT INTO custom_project_versions (project_id, version_no, file_hash, size_bytes, \
             source, created_at, data) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            rusqlite::params![
                project_id,
                next_no,
                hash,
                size_bytes,
                source.as_str(),
                now,
                data
            ],
        )?;
        let id = self.conn.last_insert_rowid();
        Ok(ProjectVersion {
            id,
            project_id,
            version_no: next_no,
            file_hash: FileHash::new(hash),
            size_bytes,
            source,
            created_at: now,
        })
    }

    fn list_versions(&self, project_id: i64) -> Result<Vec<ProjectVersion>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, project_id, version_no, file_hash, size_bytes, source, created_at \
             FROM custom_project_versions WHERE project_id = ?1 \
             ORDER BY version_no DESC, id DESC",
        )?;
        let rows = stmt.query_map([project_id], row_to_project_version)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    fn version_data(&self, version_id: i64) -> Result<Option<Vec<u8>>> {
        let mut stmt = self
            .conn
            .prepare("SELECT data FROM custom_project_versions WHERE id = ?1")?;
        let mut rows = stmt.query_map([version_id], |row| row.get::<_, Vec<u8>>(0))?;
        Ok(rows.next().transpose()?)
    }

    fn add_history(&mut self, project_id: i64, action: &str, detail: Option<&str>) -> Result<()> {
        self.conn.execute(
            "INSERT INTO custom_project_history (project_id, action, detail, created_at) \
             VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![
                project_id,
                action,
                detail,
                sqx_application::use_cases::now_unix()
            ],
        )?;
        Ok(())
    }

    fn list_history(&self, project_id: i64) -> Result<Vec<CustomProjectHistoryEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, project_id, action, detail, created_at FROM custom_project_history \
             WHERE project_id = ?1 ORDER BY created_at DESC, id DESC",
        )?;
        let rows = stmt.query_map([project_id], row_to_project_history)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    fn set_favorite(&mut self, id: i64, favorite: bool) -> Result<()> {
        self.conn.execute(
            "UPDATE custom_projects SET is_favorite = ?1 WHERE id = ?2",
            rusqlite::params![favorite as i64, id],
        )?;
        Ok(())
    }

    fn tag_names_for_projects(&self) -> Result<std::collections::HashMap<i64, Vec<String>>> {
        let mut stmt = self.conn.prepare(
            "SELECT cpt.custom_project_id, t.name FROM tags t \
             JOIN custom_project_tags cpt ON cpt.tag_id = t.id \
             ORDER BY t.name COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut map: std::collections::HashMap<i64, Vec<String>> = std::collections::HashMap::new();
        for row in rows {
            let (project_id, name) = row?;
            map.entry(project_id).or_default().push(name);
        }
        Ok(map)
    }
}

// ---------------------------------------------------------------------------
// Repositorio de backtests
// ---------------------------------------------------------------------------

fn row_to_backtest_result(row: &rusqlite::Row<'_>) -> rusqlite::Result<BacktestResult> {
    let metrics_raw: String = row.get(10)?;
    let labels_raw: String = row.get(11)?;
    let metrics = serde_json::from_str::<Vec<sqx_domain::backtest_result::BacktestMetric>>(
        &metrics_raw,
    )
    .unwrap_or_default();
    let raw_labels = serde_json::from_str::<Vec<(String, String)>>(&labels_raw).unwrap_or_default();
    let source_raw: String = row.get(3)?;
    let verdict_raw: String = row.get(15)?;
    Ok(BacktestResult {
        id: row.get(0)?,
        strategy_id: row.get(1)?,
        custom_project_id: row.get(2)?,
        source: BacktestSource::from_str(&source_raw),
        symbol: row.get(4)?,
        timeframe: row.get(5)?,
        model: row.get(6)?,
        test_from: row.get(7)?,
        test_to: row.get(8)?,
        deposit: row.get(9)?,
        metrics,
        raw_labels,
        file_path: row.get(12)?,
        file_name: row.get(13)?,
        file_hash: row.get(14)?,
        verdict: Verdict::from_str(&verdict_raw),
        notes: row.get(16)?,
        imported_at: row.get(17)?,
    })
}

fn row_to_backtest_mark(row: &rusqlite::Row<'_>) -> rusqlite::Result<BacktestMark> {
    let is_good: i64 = row.get(3)?;
    Ok(BacktestMark {
        id: row.get(0)?,
        result_id: row.get(1)?,
        metric_key: row.get(2)?,
        is_good: is_good != 0,
        note: row.get(4)?,
        created_at: row.get(5)?,
    })
}

fn row_to_backtest_target(row: &rusqlite::Row<'_>) -> rusqlite::Result<BacktestTarget> {
    Ok(BacktestTarget {
        metric_key: row.get(0)?,
        operator: row.get(1)?,
        value: row.get(2)?,
    })
}

const BACKTEST_COLS: &str = "id, strategy_id, custom_project_id, source, symbol, timeframe, \
     model, test_from, test_to, deposit, metrics, raw_labels, file_path, file_name, file_hash, \
     verdict, notes, imported_at";

pub struct SqliteBacktestRepository<'a> {
    conn: &'a mut Connection,
}

impl<'a> SqliteBacktestRepository<'a> {
    pub fn new(conn: &'a mut Connection) -> Self {
        Self { conn }
    }
}

impl BacktestRepository for SqliteBacktestRepository<'_> {
    fn by_path(&self, file_path: &str) -> Result<Option<BacktestResult>> {
        let mut stmt = self
            .conn
            .prepare(&format!("SELECT {BACKTEST_COLS} FROM backtest_results WHERE file_path = ?1"))?;
        let mut rows = stmt.query_map([file_path], row_to_backtest_result)?;
        Ok(rows.next().transpose()?)
    }

    fn by_hash(&self, file_hash: &str) -> Result<Option<BacktestResult>> {
        let mut stmt = self
            .conn
            .prepare(&format!("SELECT {BACKTEST_COLS} FROM backtest_results WHERE file_hash = ?1"))?;
        let mut rows = stmt.query_map([file_hash], row_to_backtest_result)?;
        Ok(rows.next().transpose()?)
    }

    fn insert(&mut self, result: &BacktestResult) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO backtest_results (strategy_id, custom_project_id, source, symbol, \
             timeframe, model, test_from, test_to, deposit, metrics, raw_labels, file_path, \
             file_name, file_hash, verdict, notes, imported_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
            rusqlite::params![
                result.strategy_id,
                result.custom_project_id,
                result.source.as_str(),
                result.symbol,
                result.timeframe,
                result.model,
                result.test_from,
                result.test_to,
                result.deposit,
                serde_json::to_string(&result.metrics).unwrap_or_else(|_| "[]".to_string()),
                serde_json::to_string(&result.raw_labels).unwrap_or_else(|_| "[]".to_string()),
                result.file_path,
                result.file_name,
                result.file_hash,
                result.verdict.as_str(),
                result.notes,
                result.imported_at
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    fn get(&self, id: i64) -> Result<Option<BacktestResult>> {
        let mut stmt = self
            .conn
            .prepare(&format!("SELECT {BACKTEST_COLS} FROM backtest_results WHERE id = ?1"))?;
        let mut rows = stmt.query_map([id], row_to_backtest_result)?;
        Ok(rows.next().transpose()?)
    }

    fn list(&self) -> Result<Vec<BacktestResult>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {BACKTEST_COLS} FROM backtest_results ORDER BY imported_at DESC, id DESC"
        ))?;
        let rows = stmt.query_map([], row_to_backtest_result)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    fn remove(&mut self, id: i64) -> Result<()> {
        self.conn.execute(
            "DELETE FROM backtest_results WHERE id = ?1",
            rusqlite::params![id],
        )?;
        Ok(())
    }

    fn set_notes(&mut self, id: i64, notes: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE backtest_results SET notes = ?1 WHERE id = ?2",
            rusqlite::params![notes, id],
        )?;
        Ok(())
    }

    fn set_verdict(&mut self, id: i64, verdict: Verdict) -> Result<()> {
        self.conn.execute(
            "UPDATE backtest_results SET verdict = ?1 WHERE id = ?2",
            rusqlite::params![verdict.as_str(), id],
        )?;
        Ok(())
    }

    fn link_strategy(&mut self, id: i64, strategy_id: Option<i64>) -> Result<()> {
        self.conn.execute(
            "UPDATE backtest_results SET strategy_id = ?1 WHERE id = ?2",
            rusqlite::params![strategy_id, id],
        )?;
        Ok(())
    }

    fn link_project(&mut self, id: i64, project_id: Option<i64>) -> Result<()> {
        self.conn.execute(
            "UPDATE backtest_results SET custom_project_id = ?1 WHERE id = ?2",
            rusqlite::params![project_id, id],
        )?;
        Ok(())
    }

    fn upsert_mark(
        &mut self,
        result_id: i64,
        metric_key: &str,
        is_good: bool,
        note: Option<&str>,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO backtest_result_marks (result_id, metric_key, is_good, note, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5) \
             ON CONFLICT (result_id, metric_key) DO UPDATE SET is_good = excluded.is_good, \
             note = excluded.note",
            rusqlite::params![
                result_id,
                metric_key,
                is_good as i64,
                note,
                sqx_application::use_cases::now_unix()
            ],
        )?;
        Ok(())
    }

    fn remove_mark(&mut self, result_id: i64, metric_key: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM backtest_result_marks WHERE result_id = ?1 AND metric_key = ?2",
            rusqlite::params![result_id, metric_key],
        )?;
        Ok(())
    }

    fn list_marks(&self, result_id: i64) -> Result<Vec<BacktestMark>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, result_id, metric_key, is_good, note, created_at \
             FROM backtest_result_marks WHERE result_id = ?1",
        )?;
        let rows = stmt.query_map([result_id], row_to_backtest_mark)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    fn list_targets(&self) -> Result<Vec<BacktestTarget>> {
        let mut stmt = self.conn.prepare(
            "SELECT metric_key, operator, value FROM backtest_targets",
        )?;
        let rows = stmt.query_map([], row_to_backtest_target)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    fn set_target(&mut self, metric_key: &str, operator: &str, value: f64) -> Result<()> {
        self.conn.execute(
            "INSERT INTO backtest_targets (metric_key, operator, value) VALUES (?1, ?2, ?3) \
             ON CONFLICT (metric_key) DO UPDATE SET operator = excluded.operator, \
             value = excluded.value",
            rusqlite::params![metric_key, operator, value],
        )?;
        Ok(())
    }

    fn remove_target(&mut self, metric_key: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM backtest_targets WHERE metric_key = ?1",
            rusqlite::params![metric_key],
        )?;
        Ok(())
    }

    fn tag_names_for_backtests(&self) -> Result<std::collections::HashMap<i64, Vec<String>>> {
        let mut stmt = self.conn.prepare(
            "SELECT brt.backtest_result_id, t.name FROM tags t \
             JOIN backtest_result_tags brt ON brt.tag_id = t.id \
             ORDER BY t.name COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })?;
        let mut map: std::collections::HashMap<i64, Vec<String>> =
            std::collections::HashMap::new();
        for row in rows {
            let (result_id, name) = row?;
            map.entry(result_id).or_default().push(name);
        }
        Ok(map)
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
            Some(StrategyMetadata::default())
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
            std::fs::write(dir.path().join("w1.sqx"), "<a/>").unwrap();
            std::fs::write(dir.path().join("w2.sqx"), "<b/>").unwrap();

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
                &mut |_, _| {},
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

    #[test]
    fn search_filters_by_text() {
        use crate::{fs::WindowsFileSystem, hasher::Sha256Hasher};

        let mut store = SqliteStore::open_in_memory().unwrap();
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("alpha.sqx"), "<a/>").unwrap();
        std::fs::write(dir.path().join("beta.sqx"), "<b/>").unwrap();
        std::fs::write(dir.path().join("gamma.sqx"), "<c/>").unwrap();

        let folder = {
            let mut repo = SqliteSourceFolderRepository::new(store.conn());
            add_source_folder(&mut repo, dir.path().to_string_lossy().as_ref(), false).unwrap()
        };
        let _ = scan_source_folder(
            &WindowsFileSystem,
            &Sha256Hasher,
            &NullParser,
            &mut SqliteStrategyRepository::new(store.conn()),
            &folder,
            &mut |_, _| {},
        )
        .unwrap();

        let list = {
            let repo = SqliteStrategyRepository::new(store.conn());
            repo.list_with_folder(None, None, Some("alp")).unwrap()
        };
        assert_eq!(list.len(), 1, "la búsqueda por texto debe filtrar");
        assert_eq!(list[0].strategy.file_name, "alpha.sqx");
    }

    #[test]
    fn virtual_folder_roundtrip_and_move() {
        use sqx_application::use_cases::{
            create_virtual_folder, list_strategy_items, list_virtual_folders,
            move_strategy_to_folder, rename_virtual_folder,
        };

        let mut store = SqliteStore::open_in_memory().unwrap();

        // Crea dos carpetas: "Favoritas" y un hijo "Sub".
        let fav = {
            let mut repo = SqliteVirtualFolderRepository::new(store.conn());
            create_virtual_folder(&mut repo, "  Favoritas  ", None).unwrap()
        };
        let sub = {
            let mut repo = SqliteVirtualFolderRepository::new(store.conn());
            create_virtual_folder(&mut repo, "Sub", Some(fav.id)).unwrap()
        };
        assert!(sub.id > 0);
        assert_eq!(fav.name, "Favoritas");

        // Insertar una estrategia directamente (sin scan).
        let strategy = Strategy {
            id: 0,
            file_path: "C:\\SQX\\s.sqx".to_string(),
            file_name: "s.sqx".to_string(),
            display_name: "S1".to_string(),
            symbol: Some("X".to_string()),
            timeframe: Some("H1".to_string()),
            direction: Some(Direction::Long),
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
        let sid = {
            let mut repo = SqliteStrategyRepository::new(store.conn());
            repo.insert(&strategy).unwrap()
        };

        // Inicialmente Unorganized.
        {
            let repo = SqliteStrategyRepository::new(store.conn());
            let items = list_strategy_items(&repo, None, None, None).unwrap();
            assert_eq!(items.len(), 1);
            assert_eq!(items[0].folder_id, None);
            assert!(list_strategy_items(&repo, Some(fav.id), None, None)
                .unwrap()
                .is_empty());
        }

        // Mover a "Favoritas" y re-renombrar.
        {
            let mut repo = SqliteStrategyRepository::new(store.conn());
            move_strategy_to_folder(&mut repo, sid, Some(fav.id)).unwrap();
        }
        {
            let repo = SqliteStrategyRepository::new(store.conn());
            let items = list_strategy_items(&repo, Some(fav.id), None, None).unwrap();
            assert_eq!(items.len(), 1);
            assert_eq!(items[0].folder_id, Some(fav.id));
            assert!(list_strategy_items(&repo, None, None, None)
                .unwrap()
                .is_empty());
        }
        {
            let mut repo = SqliteVirtualFolderRepository::new(store.conn());
            let renamed = rename_virtual_folder(&mut repo, fav.id, "Top").unwrap();
            assert_eq!(renamed.name, "Top");
        }
        assert_eq!(
            list_virtual_folders(&SqliteVirtualFolderRepository::new(store.conn()))
                .unwrap()
                .len(),
            2
        );

        // Borrar carpeta padre: hijo cascade + estrategia vuelve a Unorganized
        // (el move se deshace solo al eliminar la relación strategy_folders).
        {
            let mut repo = SqliteVirtualFolderRepository::new(store.conn());
            repo.delete(fav.id).unwrap();
        }
        {
            let repo = SqliteVirtualFolderRepository::new(store.conn());
            assert!(list_virtual_folders(&repo).unwrap().is_empty());
        }
        {
            let repo = SqliteStrategyRepository::new(store.conn());
            let items = list_strategy_items(&repo, None, None, None).unwrap();
            assert_eq!(items.len(), 1);
        }
    }

    #[test]
    fn collection_roundtrip() {
        use sqx_application::use_cases::{
            add_strategy_to_collection, create_collection, list_collection_strategies,
            list_collections, remove_strategy_from_collection,
        };

        let mut store = SqliteStore::open_in_memory().unwrap();

        let strategy = Strategy {
            id: 0,
            file_path: "C:\\SQX\\s.sqx".to_string(),
            file_name: "s.sqx".to_string(),
            display_name: "S1".to_string(),
            symbol: Some("X".to_string()),
            timeframe: Some("H1".to_string()),
            direction: Some(Direction::Long),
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
        let sid = {
            let mut repo = SqliteStrategyRepository::new(store.conn());
            repo.insert(&strategy).unwrap()
        };

        let col = {
            let mut repo = SqliteCollectionRepository::new(store.conn());
            create_collection(&mut repo, "Favoritos", None).unwrap()
        };

        {
            let mut repo = SqliteCollectionRepository::new(store.conn());
            add_strategy_to_collection(&mut repo, col.id, sid).unwrap();
            add_strategy_to_collection(&mut repo, col.id, sid).unwrap(); // idempotente
        }
        {
            let repo = SqliteStrategyRepository::new(store.conn());
            let items = list_collection_strategies(&repo, col.id, None, None).unwrap();
            assert_eq!(items.len(), 1);
        }
        {
            let mut repo = SqliteCollectionRepository::new(store.conn());
            remove_strategy_from_collection(&mut repo, col.id, sid).unwrap();
        }
        {
            let repo = SqliteStrategyRepository::new(store.conn());
            assert!(list_collection_strategies(&repo, col.id, None, None)
                .unwrap()
                .is_empty());
            assert_eq!(
                list_collections(&SqliteCollectionRepository::new(store.conn()))
                    .unwrap()
                    .len(),
                1
            );
        }
    }

    #[test]
    fn notes_roundtrip() {
        use sqx_application::use_cases::{list_strategy_items, set_strategy_notes};

        let mut store = SqliteStore::open_in_memory().unwrap();

        let strategy = Strategy {
            id: 0,
            file_path: "C:\\SQX\\s.sqx".to_string(),
            file_name: "s.sqx".to_string(),
            display_name: "S1".to_string(),
            symbol: Some("X".to_string()),
            timeframe: Some("H1".to_string()),
            direction: Some(Direction::Long),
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
        let sid = {
            let mut repo = SqliteStrategyRepository::new(store.conn());
            repo.insert(&strategy).unwrap()
        };

        set_strategy_notes(
            &mut SqliteStrategyRepository::new(store.conn()),
            sid,
            "  probar en EURUSD  ",
        )
        .unwrap();

        let items = list_strategy_items(
            &SqliteStrategyRepository::new(store.conn()),
            None,
            None,
            None,
        )
        .unwrap();
        assert_eq!(items[0].strategy.notes, "  probar en EURUSD  ");
    }

    #[test]
    fn recent_and_mark_seen() {
        use sqx_application::use_cases::{list_recent_strategies, mark_strategy_seen};

        let mut store = SqliteStore::open_in_memory().unwrap();

        let mut ids = Vec::new();
        for n in 0..3 {
            let strategy = Strategy {
                id: 0,
                file_path: format!("C:\\SQX\\s{n}.sqx"),
                file_name: format!("s{n}.sqx"),
                display_name: format!("S{n}"),
                symbol: Some("X".to_string()),
                timeframe: Some("H1".to_string()),
                direction: Some(Direction::Long),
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
                created_at: n,
                updated_at: n,
                last_seen_at: n,
                notes: String::new(),
            };
            let id = {
                let mut repo = SqliteStrategyRepository::new(store.conn());
                repo.insert(&strategy).unwrap()
            };
            ids.push(id);
        }

        let recent =
            list_recent_strategies(&SqliteStrategyRepository::new(store.conn()), 2).unwrap();
        assert_eq!(recent.len(), 2);
        assert_eq!(recent[0].strategy.id, ids[2]);

        mark_strategy_seen(
            &mut SqliteStrategyRepository::new(store.conn()),
            "C:\\SQX\\s0.sqx",
        )
        .unwrap();
        let recent =
            list_recent_strategies(&SqliteStrategyRepository::new(store.conn()), 3).unwrap();
        assert_eq!(recent[0].strategy.id, ids[0]);
    }

    #[test]
    fn reorder_folders_and_collections() {
        use sqx_application::use_cases::{
            create_collection, create_virtual_folder, list_collections, list_virtual_folders,
            move_collection, move_virtual_folder,
        };

        let mut store = SqliteStore::open_in_memory().unwrap();

        let f1 = {
            let mut repo = SqliteVirtualFolderRepository::new(store.conn());
            create_virtual_folder(&mut repo, "B", None).unwrap()
        };
        {
            let mut repo = SqliteVirtualFolderRepository::new(store.conn());
            create_virtual_folder(&mut repo, "C", None).unwrap();
        }
        let f3 = {
            let mut repo = SqliteVirtualFolderRepository::new(store.conn());
            create_virtual_folder(&mut repo, "A", None).unwrap()
        };
        assert_eq!(
            list_virtual_folders(&SqliteVirtualFolderRepository::new(store.conn()))
                .unwrap()
                .iter()
                .map(|f| f.name.as_str())
                .collect::<Vec<_>>(),
            vec!["B", "C", "A"]
        );
        {
            let mut repo = SqliteVirtualFolderRepository::new(store.conn());
            move_virtual_folder(&mut repo, f1.id, 1).unwrap();
        }
        assert_eq!(
            list_virtual_folders(&SqliteVirtualFolderRepository::new(store.conn()))
                .unwrap()
                .iter()
                .map(|f| f.name.as_str())
                .collect::<Vec<_>>(),
            vec!["C", "B", "A"]
        );
        {
            let mut repo = SqliteVirtualFolderRepository::new(store.conn());
            move_virtual_folder(&mut repo, f3.id, -1).unwrap();
        }
        assert_eq!(
            list_virtual_folders(&SqliteVirtualFolderRepository::new(store.conn()))
                .unwrap()
                .iter()
                .map(|f| f.name.as_str())
                .collect::<Vec<_>>(),
            vec!["C", "A", "B"]
        );

        let c1 = {
            let mut repo = SqliteCollectionRepository::new(store.conn());
            create_collection(&mut repo, "Col A", None).unwrap()
        };
        let c2 = {
            let mut repo = SqliteCollectionRepository::new(store.conn());
            create_collection(&mut repo, "Col B", None).unwrap()
        };
        {
            let mut repo = SqliteCollectionRepository::new(store.conn());
            move_collection(&mut repo, c2.id, -1).unwrap();
        }
        assert_eq!(
            list_collections(&SqliteCollectionRepository::new(store.conn()))
                .unwrap()
                .iter()
                .map(|c| c.name.as_str())
                .collect::<Vec<_>>(),
            vec!["Col B", "Col A"]
        );
        // Fuera de rango no falla.
        {
            let mut repo = SqliteCollectionRepository::new(store.conn());
            move_collection(&mut repo, c1.id, 1).unwrap();
        }
        assert_eq!(
            list_collections(&SqliteCollectionRepository::new(store.conn()))
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    fn tag_roundtrip_and_filter() {
        use sqx_application::use_cases::{
            add_tag_to_strategy, create_tag, list_tag_strategies, list_tags,
            remove_tag_from_strategy,
        };

        let mut store = SqliteStore::open_in_memory().unwrap();

        let strategy = Strategy {
            id: 0,
            file_path: "C:\\SQX\\s.sqx".to_string(),
            file_name: "s.sqx".to_string(),
            display_name: "S1".to_string(),
            symbol: Some("X".to_string()),
            timeframe: Some("H1".to_string()),
            direction: Some(Direction::Long),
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
        let sid = {
            let mut repo = SqliteStrategyRepository::new(store.conn());
            repo.insert(&strategy).unwrap()
        };

        let tag = {
            let mut repo = SqliteTagRepository::new(store.conn());
            add_tag_to_strategy(&mut repo, sid, "martingale").unwrap()
        };
        assert_eq!(
            list_tags(&SqliteTagRepository::new(store.conn()))
                .unwrap()
                .len(),
            1
        );

        {
            let repo = SqliteStrategyRepository::new(store.conn());
            let items = list_tag_strategies(&repo, tag.id, None, None).unwrap();
            assert_eq!(items.len(), 1);
            assert_eq!(items[0].tags, vec!["martingale".to_string()]);
        }
        {
            let mut repo = SqliteTagRepository::new(store.conn());
            remove_tag_from_strategy(&mut repo, sid, "martingale").unwrap();
        }
        {
            let repo = SqliteStrategyRepository::new(store.conn());
            assert!(list_tag_strategies(&repo, tag.id, None, None)
                .unwrap()
                .is_empty());
        }
        // El mismo nombre no duplica (name UNIQUE vía create_tag).
        {
            let mut repo = SqliteTagRepository::new(store.conn());
            let again = create_tag(&mut repo, "martingale").unwrap();
            assert_eq!(again.id, tag.id);
        }
    }

    #[test]
    fn custom_project_repo_roundtrip() {
        use sqx_application::ports::{CustomProjectFolderRepository, CustomProjectRepository};
        use sqx_domain::custom_project::{
            CustomProject, CustomProjectFolder, ParsedDatabank, ParsedTask, ProjectTaskType,
            VersionSource,
        };

        let mut store = SqliteStore::open_in_memory().unwrap();

        let folder = {
            let mut repo = SqliteCustomProjectFolderRepository::new(store.conn());
            repo.insert(&CustomProjectFolder {
                id: 0,
                path: "C:\\Projects".to_string(),
                name: "Projects".to_string(),
                recursive: true,
                enabled: true,
                last_scan_at: None,
            })
            .unwrap()
        };

        let project = {
            let mut repo = SqliteCustomProjectRepository::new(store.conn());
            repo.insert(&CustomProject {
                id: 0,
                folder_id: folder,
                file_path: "C:\\Projects\\Mine.cfx".to_string(),
                file_name: "Mine.cfx".to_string(),
                display_name: "Mine".to_string(),
                sqx_version: Some("144.1".to_string()),
                task_count: 1,
                active_task_count: 1,
                file_hash: None,
                file_size: Some(100),
                created_at: 1,
                updated_at: 1,
                last_seen_at: 1,
                notes: String::new(),
                is_favorite: true,
            })
            .unwrap()
        };

        {
            let mut repo = SqliteCustomProjectRepository::new(store.conn());
            repo.replace_tasks(
                project,
                &[ParsedTask {
                    position: 0,
                    task_type: ProjectTaskType::Build,
                    name: "Build".to_string(),
                    title: Some("All".to_string()),
                    active: true,
                    sample_name: None,
                    task_xml_file: "Build-Task3.xml".to_string(),
                }],
            )
            .unwrap();
            repo.replace_databanks(
                project,
                &[ParsedDatabank {
                    position: 0,
                    name: "Results".to_string(),
                    view: Some("Default".to_string()),
                    sync_type: None,
                }],
            )
            .unwrap();
        }

        // Versiones con blob.
        {
            let mut repo = SqliteCustomProjectRepository::new(store.conn());
            let v1 = repo
                .add_version(project, b"AAAA", "hash-a", 4, VersionSource::Import)
                .unwrap();
            let v2 = repo
                .add_version(project, b"BBBBBB", "hash-b", 6, VersionSource::Scan)
                .unwrap();
            assert_eq!(v1.version_no, 1);
            assert_eq!(v2.version_no, 2);
            assert_eq!(repo.latest_version(project).unwrap().unwrap().version_no, 2);
            let data = repo.version_data(v2.id).unwrap().unwrap();
            assert_eq!(data, b"BBBBBB");
        }

        {
            let repo = SqliteCustomProjectRepository::new(store.conn());
            assert_eq!(repo.list_tasks(project).unwrap().len(), 1);
            assert_eq!(
                repo.list_tasks(project).unwrap()[0].task_type,
                ProjectTaskType::Build
            );
            assert_eq!(repo.list_databanks(project).unwrap().len(), 1);
            assert_eq!(repo.list_versions(project).unwrap().len(), 2);
        }
        {
            let mut repo = SqliteCustomProjectRepository::new(store.conn());
            repo.add_history(project, "import", None).unwrap();
            assert_eq!(repo.list_history(project).unwrap().len(), 1);
        }

        // Favorito + tags.
        {
            use sqx_application::ports::TagRepository;
            use sqx_application::use_cases::add_custom_project_tag;

            let p = SqliteCustomProjectRepository::new(store.conn());
            assert!(p.get(project).unwrap().unwrap().is_favorite);

            let mut tag_repo = SqliteTagRepository::new(store.conn());
            add_custom_project_tag(&mut tag_repo, project, "grid").unwrap();
            add_custom_project_tag(&mut tag_repo, project, "grid").unwrap(); // idempotente
            add_custom_project_tag(&mut tag_repo, project, "scalping").unwrap();
            let tags = tag_repo.for_custom_project(project).unwrap();
            assert_eq!(tags.len(), 2);
            assert_eq!(
                tags.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
                vec!["grid", "scalping"]
            );

            let names = SqliteCustomProjectRepository::new(store.conn())
                .tag_names_for_projects()
                .unwrap();
            assert_eq!(names.get(&project).unwrap().len(), 2);

            let mut repo = SqliteCustomProjectRepository::new(store.conn());
            repo.set_favorite(project, false).unwrap();
            assert!(!repo.get(project).unwrap().unwrap().is_favorite);

            let mut tag_repo = SqliteTagRepository::new(store.conn());
            tag_repo
                .remove_from_custom_project(tags[0].id, project)
                .unwrap();
            assert_eq!(tag_repo.for_custom_project(project).unwrap().len(), 1);
        }

        // Borrado en cascada: al quitar la carpeta se borran los proyectos.
        {
            let mut folder_repo = SqliteCustomProjectFolderRepository::new(store.conn());
            folder_repo.delete(folder).unwrap();
            let repo = SqliteCustomProjectRepository::new(store.conn());
            assert!(repo.get(project).unwrap().is_none());
        }
    }

    #[test]
    fn strategy_fitness_and_sqx_metrics_roundtrip() {
        let mut store = SqliteStore::open_in_memory().unwrap();

        let strategy = Strategy {
            id: 0,
            file_path: "C:\\SQX\\fit.sqx".to_string(),
            file_name: "fit.sqx".to_string(),
            display_name: "Fit".to_string(),
            symbol: Some("XAUUSD".to_string()),
            timeframe: Some("H4".to_string()),
            direction: Some(Direction::Long),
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
            fitness_is: Some(0.91453),
            fitness_fs: Some(0.954218),
            fitness_oos: Some(0.920228),
            sqx_metrics: vec![sqx_domain::backtest_result::BacktestMetric {
                key: "RECOVERY_FACTOR".to_string(),
                value: 47.87,
                raw: "47.87".to_string(),
            }],
            status: StrategyStatus::Unorganized,
            file_hash: None,
            file_size: None,
            created_at: 1,
            updated_at: 1,
            last_seen_at: 1,
            notes: String::new(),
        };
        let id = {
            let mut repo = SqliteStrategyRepository::new(store.conn());
            repo.insert(&strategy).unwrap()
        };
        {
            let repo = SqliteStrategyRepository::new(store.conn());
            let back = repo.by_path("C:\\SQX\\fit.sqx").unwrap().unwrap();
            assert_eq!(back.id, id);
            assert_eq!(back.fitness_is, Some(0.91453));
            assert_eq!(back.fitness_oos, Some(0.920228));
            assert_eq!(back.sqx_metrics.len(), 1);
            assert_eq!(back.sqx_metrics[0].key, "RECOVERY_FACTOR");
            assert!((back.sqx_metrics[0].value - 47.87).abs() < 0.001);
        }
    }
}

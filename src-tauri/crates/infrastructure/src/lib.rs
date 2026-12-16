//! Adaptadores de infraestructura: SQLite, filesystem Windows, hashing,
//! parser de metadatos SQX y arranque de la persistencia.

pub mod cfx_parser;
pub mod fs;
pub mod hasher;
pub mod mt_report_parser;
pub mod sqlite;
pub mod sqx_parser;
pub mod watcher;

pub use cfx_parser::CfxParserImpl;
pub use fs::WindowsFileSystem;
pub use hasher::Sha256Hasher;
pub use mt_report_parser::MtReportParserImpl;
pub use sqlite::{
    app_data_dir, SqliteBacktestRepository, SqliteCollectionRepository,
    SqliteCustomProjectFolderRepository, SqliteCustomProjectRepository, SqliteSourceFolderRepository,
    SqliteStore, SqliteStrategyHistoryRepository, SqliteStrategyRepository, SqliteTagRepository,
    SqliteVirtualFolderRepository,
};
pub use sqx_parser::SqxParserImpl;
pub use watcher::{containing_folder, NotifyFolderWatcher};

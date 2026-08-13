//! Adaptadores de infraestructura: SQLite, filesystem Windows, hashing,
//! parser de metadatos SQX y arranque de la persistencia.

pub mod fs;
pub mod hasher;
pub mod sqlite;
pub mod sqx_parser;
pub mod watcher;

pub use fs::WindowsFileSystem;
pub use hasher::Sha256Hasher;
pub use sqlite::{
    app_data_dir, SqliteCollectionRepository, SqliteSourceFolderRepository, SqliteStore,
    SqliteStrategyHistoryRepository, SqliteStrategyRepository, SqliteTagRepository,
    SqliteVirtualFolderRepository,
};
pub use sqx_parser::SqxParserImpl;
pub use watcher::{containing_folder, NotifyFolderWatcher};

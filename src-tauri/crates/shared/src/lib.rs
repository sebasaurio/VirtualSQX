use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Error compartido de toda la aplicación. El dominio y la capa de
/// aplicación solo dependen de este tipo; la infraestructura lo construye.
#[derive(Debug, Error, Serialize, Deserialize)]
pub enum Error {
    #[error("{0}")]
    Message(String),
    #[error("io error: {0}")]
    Io(String),
    #[error("database error: {0}")]
    Database(String),
    #[error("folder does not exist: {0}")]
    FolderNotFound(String),
    #[error("not a directory: {0}")]
    NotADirectory(String),
    #[error("invalid path: {0}")]
    InvalidPath(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl From<std::io::Error> for Error {
    fn from(value: std::io::Error) -> Self {
        Error::Io(value.to_string())
    }
}

impl From<rusqlite::Error> for Error {
    fn from(value: rusqlite::Error) -> Self {
        Error::Database(value.to_string())
    }
}

//! Representa una estrategia física registrada en la biblioteca virtual.

use serde::{Deserialize, Serialize};

use crate::tags::Tag;
use crate::virtual_folder::VirtualFolder;

/// Estado definido por el usuario. Es independiente de la ubicación virtual.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum StrategyStatus {
    Unorganized,
    Candidate,
    Reviewing,
    Validated,
    Rejected,
    Archived,
}

impl StrategyStatus {
    pub const ALL: [StrategyStatus; 6] = [
        StrategyStatus::Unorganized,
        StrategyStatus::Candidate,
        StrategyStatus::Reviewing,
        StrategyStatus::Validated,
        StrategyStatus::Rejected,
        StrategyStatus::Archived,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            StrategyStatus::Unorganized => "UNORGANIZED",
            StrategyStatus::Candidate => "CANDIDATE",
            StrategyStatus::Reviewing => "REVIEWING",
            StrategyStatus::Validated => "VALIDATED",
            StrategyStatus::Rejected => "REJECTED",
            StrategyStatus::Archived => "ARCHIVED",
        }
    }
}

/// Dirección comercial de la estrategia.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Direction {
    Long,
    Short,
    Both,
    Unknown,
}

/// Valor de objecto: hash SHA-256 (hex) del contenido del archivo.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct FileHash(String);

impl FileHash {
    pub fn new(hex: impl Into<String>) -> Self {
        Self(hex.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Estrategia registrada. `file_path` es siempre la ruta física real.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Strategy {
    pub id: i64,
    pub file_path: String,
    pub file_name: String,
    pub display_name: String,
    pub symbol: Option<String>,
    pub timeframe: Option<String>,
    pub direction: Option<Direction>,
    /// Instrumento subyacente (p.ej. "US100_NASDAQ_exness").
    pub instrument: Option<String>,
    /// Broker/data feed (resuelto desde `<Brokers>` del `.sqx`).
    pub broker: Option<String>,
    pub status: StrategyStatus,
    pub file_hash: Option<FileHash>,
    pub file_size: Option<u64>,
    /// Timestamps en segundos Unix.
    pub created_at: i64,
    pub updated_at: i64,
    pub last_seen_at: i64,
    /// Notas libres del usuario sobre la estrategia.
    pub notes: String,
}

/// Metadatos extraídos de un archivo de estrategia durante el scan.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StrategyMetadata {
    pub symbol: Option<String>,
    pub timeframe: Option<String>,
    pub direction: Option<Direction>,
    pub instrument: Option<String>,
    pub broker: Option<String>,
}

/// Estrategia enriquecida con sus relaciones para la UI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StrategyDetail {
    #[serde(flatten)]
    pub strategy: Strategy,
    pub folder: Option<VirtualFolder>,
    pub collections: Vec<String>,
    pub tags: Vec<Tag>,
    #[serde(default)]
    pub is_favorite: bool,
}

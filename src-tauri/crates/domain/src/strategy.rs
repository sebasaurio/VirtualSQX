//! Representa una estrategia física registrada en la biblioteca virtual.

use serde::{Deserialize, Serialize};

use crate::backtest_result::BacktestMetric;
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
    /// Nombre legible del instrumento (p.ej. "USA 100 Technical Index").
    pub instrument_name: Option<String>,
    /// Símbolo base sin el postfix del broker (p.ej. "USATECHIDXUSD").
    pub instrument_base: Option<String>,
    /// Plataforma para la que se generó la estrategia (p.ej. "MetaTrader5 (hedged)").
    pub engine: Option<String>,
    /// Indicadores que generan las entradas (p.ej. "TrueRange").
    pub entry_indicators: Option<String>,
    /// Indicadores que generan las salidas (p.ej. "BollingerBands").
    pub exit_indicators: Option<String>,
    /// Método de gestión de dinero (p.ej. "FixedSize").
    pub money_management: Option<String>,
    /// Tamaño de lote configurado en la gestión de dinero.
    pub lot_size: Option<f64>,
    /// Stop loss global en puntos (0 = sin SL global).
    pub global_sl: Option<f64>,
    /// Take profit global en puntos (0 = sin PT global).
    pub global_pt: Option<f64>,
    /// Bloques de lógica usados por la estrategia (firma de bloques).
    pub logic_blocks: Vec<String>,
    /// Fitness que SQX reportó al generar la estrategia (0..1, del `settings.xml`).
    pub fitness_is: Option<f64>,
    pub fitness_fs: Option<f64>,
    pub fitness_oos: Option<f64>,
    /// Métricas que SQX guardó en el `.sqx` (blob `SQStats` del `settings.xml`).
    /// `RecoveryFactor` usa la clave canónica; el resto lleva prefijo `SQX_`.
    pub sqx_metrics: Vec<BacktestMetric>,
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
    pub instrument_name: Option<String>,
    pub instrument_base: Option<String>,
    pub engine: Option<String>,
    pub entry_indicators: Option<String>,
    pub exit_indicators: Option<String>,
    pub money_management: Option<String>,
    pub lot_size: Option<f64>,
    pub global_sl: Option<f64>,
    pub global_pt: Option<f64>,
    pub logic_blocks: Vec<String>,
    pub fitness_is: Option<f64>,
    pub fitness_fs: Option<f64>,
    pub fitness_oos: Option<f64>,
    pub sqx_metrics: Vec<BacktestMetric>,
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

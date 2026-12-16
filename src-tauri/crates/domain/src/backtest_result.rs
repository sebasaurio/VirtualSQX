//! Resultados de backtest importados desde reportes de MetaTrader (MT4/MT5).
//!
//! Un reporte de backtest es un HTML que genera el Strategy Tester de MT4/MT5
//! («Save as Report»). La aplicación lo importa, lo guarda en el historial y lo
//! compara contra otros reportes y contra los objetivos/criterios de SQX.

use serde::{Deserialize, Serialize};

/// Plataforma que generó el reporte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BacktestSource {
    Mt4,
    Mt5,
    #[default]
    Unknown,
}

impl BacktestSource {
    pub const ALL: [BacktestSource; 3] = [
        BacktestSource::Mt4,
        BacktestSource::Mt5,
        BacktestSource::Unknown,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            BacktestSource::Mt4 => "MT4",
            BacktestSource::Mt5 => "MT5",
            BacktestSource::Unknown => "UNKNOWN",
        }
    }

    pub fn from_str(raw: &str) -> BacktestSource {
        match raw {
            "MT4" => BacktestSource::Mt4,
            "MT5" => BacktestSource::Mt5,
            _ => BacktestSource::Unknown,
        }
    }
}

/// Veredicto del usuario sobre un reporte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Verdict {
    Pending,
    Approved,
    Rejected,
}

impl Verdict {
    pub const ALL: [Verdict; 3] = [
        Verdict::Pending,
        Verdict::Approved,
        Verdict::Rejected,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            Verdict::Pending => "PENDING",
            Verdict::Approved => "APPROVED",
            Verdict::Rejected => "REJECTED",
        }
    }

    pub fn from_str(raw: &str) -> Verdict {
        match raw {
            "APPROVED" => Verdict::Approved,
            "REJECTED" => Verdict::Rejected,
            _ => Verdict::Pending,
        }
    }
}

// ---------------------------------------------------------------------------
// Claves canónicas de métricas
// ---------------------------------------------------------------------------

pub const METRIC_NET_PROFIT: &str = "NET_PROFIT";
pub const METRIC_GROSS_PROFIT: &str = "GROSS_PROFIT";
pub const METRIC_GROSS_LOSS: &str = "GROSS_LOSS";
pub const METRIC_PROFIT_FACTOR: &str = "PROFIT_FACTOR";
pub const METRIC_EXPECTED_PAYOFF: &str = "EXPECTED_PAYOFF";
pub const METRIC_ABSOLUTE_DRAWDOWN: &str = "ABSOLUTE_DRAWDOWN";
pub const METRIC_MAXIMAL_DRAWDOWN: &str = "MAXIMAL_DRAWDOWN";
pub const METRIC_RELATIVE_DRAWDOWN: &str = "RELATIVE_DRAWDOWN";
pub const METRIC_TOTAL_TRADES: &str = "TOTAL_TRADES";
pub const METRIC_SHORT_TRADES: &str = "SHORT_TRADES";
pub const METRIC_LONG_TRADES: &str = "LONG_TRADES";
pub const METRIC_PROFIT_TRADES: &str = "PROFIT_TRADES";
pub const METRIC_LOSS_TRADES: &str = "LOSS_TRADES";
pub const METRIC_LARGEST_PROFIT_TRADE: &str = "LARGEST_PROFIT_TRADE";
pub const METRIC_LARGEST_LOSS_TRADE: &str = "LARGEST_LOSS_TRADE";
pub const METRIC_AVERAGE_PROFIT_TRADE: &str = "AVERAGE_PROFIT_TRADE";
pub const METRIC_AVERAGE_LOSS_TRADE: &str = "AVERAGE_LOSS_TRADE";
pub const METRIC_MAX_CONSECUTIVE_WINS: &str = "MAX_CONSECUTIVE_WINS";
pub const METRIC_MAX_CONSECUTIVE_LOSSES: &str = "MAX_CONSECUTIVE_LOSSES";
pub const METRIC_RECOVERY_FACTOR: &str = "RECOVERY_FACTOR";
pub const METRIC_SHARPE_RATIO: &str = "SHARPE_RATIO";

/// Todas las claves canónicas en orden de visualización de la comparativa.
pub const METRIC_KEYS: [&str; 21] = [
    METRIC_NET_PROFIT,
    METRIC_GROSS_PROFIT,
    METRIC_GROSS_LOSS,
    METRIC_PROFIT_FACTOR,
    METRIC_EXPECTED_PAYOFF,
    METRIC_RECOVERY_FACTOR,
    METRIC_SHARPE_RATIO,
    METRIC_ABSOLUTE_DRAWDOWN,
    METRIC_MAXIMAL_DRAWDOWN,
    METRIC_RELATIVE_DRAWDOWN,
    METRIC_TOTAL_TRADES,
    METRIC_PROFIT_TRADES,
    METRIC_LOSS_TRADES,
    METRIC_SHORT_TRADES,
    METRIC_LONG_TRADES,
    METRIC_LARGEST_PROFIT_TRADE,
    METRIC_LARGEST_LOSS_TRADE,
    METRIC_AVERAGE_PROFIT_TRADE,
    METRIC_AVERAGE_LOSS_TRADE,
    METRIC_MAX_CONSECUTIVE_WINS,
    METRIC_MAX_CONSECUTIVE_LOSSES,
];

/// Etiqueta legible (español) de una métrica canónica.
pub fn metric_label(key: &str) -> &str {
    match key {
        METRIC_NET_PROFIT => "Beneficio neto total",
        METRIC_GROSS_PROFIT => "Beneficio bruto",
        METRIC_GROSS_LOSS => "Pérdida bruta",
        METRIC_PROFIT_FACTOR => "Factor de beneficio",
        METRIC_EXPECTED_PAYOFF => "Recompensa esperada",
        METRIC_RECOVERY_FACTOR => "Factor de recuperación",
        METRIC_SHARPE_RATIO => "Ratio de Sharpe",
        METRIC_ABSOLUTE_DRAWDOWN => "Drawdown absoluto",
        METRIC_MAXIMAL_DRAWDOWN => "Drawdown máximo",
        METRIC_RELATIVE_DRAWDOWN => "Drawdown relativo",
        METRIC_TOTAL_TRADES => "Total de operaciones",
        METRIC_PROFIT_TRADES => "Operaciones ganadoras",
        METRIC_LOSS_TRADES => "Operaciones perdedoras",
        METRIC_SHORT_TRADES => "Operaciones cortas",
        METRIC_LONG_TRADES => "Operaciones largas",
        METRIC_LARGEST_PROFIT_TRADE => "Mayor operación ganadora",
        METRIC_LARGEST_LOSS_TRADE => "Mayor operación perdedora",
        METRIC_AVERAGE_PROFIT_TRADE => "Ganancia media por operación",
        METRIC_AVERAGE_LOSS_TRADE => "Pérdida media por operación",
        METRIC_MAX_CONSECUTIVE_WINS => "Racha máxima de ganancias",
        METRIC_MAX_CONSECUTIVE_LOSSES => "Racha máxima de pérdidas",
        _ => key,
    }
}

/// Métricas cuyo valor «mejor» es el menor (drawdowns, pérdidas, rachas malas).
pub fn metric_is_lower_better(key: &str) -> bool {
    matches!(
        key,
        METRIC_GROSS_LOSS
            | METRIC_ABSOLUTE_DRAWDOWN
            | METRIC_MAXIMAL_DRAWDOWN
            | METRIC_RELATIVE_DRAWDOWN
            | METRIC_LARGEST_LOSS_TRADE
            | METRIC_AVERAGE_LOSS_TRADE
            | METRIC_MAX_CONSECUTIVE_LOSSES
    )
}

/// Métrica canónica con su valor tipado.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BacktestMetric {
    pub key: String,
    /// Valor numérico (interpretación liberal del texto del reporte).
    pub value: f64,
    /// Texto original del reporte (p.ej. "1 234.56 (7.77%)").
    pub raw: String,
}

/// Resultado de backtest importado.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BacktestResult {
    pub id: i64,
    /// Estrategia `.sqx` a la que se vincula manualmente (opcional).
    pub strategy_id: Option<i64>,
    /// Proyecto `.cfx` al que se vincula manualmente (opcional).
    pub custom_project_id: Option<i64>,
    pub source: BacktestSource,
    pub symbol: Option<String>,
    pub timeframe: Option<String>,
    pub model: Option<String>,
    /// Rango de fechas del test (texto original del reporte).
    pub test_from: Option<String>,
    pub test_to: Option<String>,
    pub deposit: Option<f64>,
    /// Métricas canónicas extraídas del reporte.
    pub metrics: Vec<BacktestMetric>,
    /// Pares etiqueta->valor crudos del HTML (todo lo extraído, para el detalle).
    pub raw_labels: Vec<(String, String)>,
    pub file_path: String,
    pub file_name: String,
    pub file_hash: Option<String>,
    pub verdict: Verdict,
    pub notes: String,
    /// Timestamp (segundos Unix) de la importación.
    pub imported_at: i64,
}

/// Reporte parseado (sin id ni datos de archivo) que devuelve el parser.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ParsedBacktestReport {
    pub source: BacktestSource,
    pub symbol: Option<String>,
    pub timeframe: Option<String>,
    pub model: Option<String>,
    pub test_from: Option<String>,
    pub test_to: Option<String>,
    pub deposit: Option<f64>,
    pub metrics: Vec<BacktestMetric>,
    pub raw_labels: Vec<(String, String)>,
}

/// Marca bueno/malo que el usuario pone sobre una métrica de un reporte.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BacktestMark {
    pub id: i64,
    pub result_id: i64,
    pub metric_key: String,
    pub is_good: bool,
    pub note: Option<String>,
    pub created_at: i64,
}

/// Objetivo (meta) del usuario sobre una métrica, usado para evaluar reportes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BacktestTarget {
    pub metric_key: String,
    /// Operador de comparación: `>`/`>=`/`<`/`<=`/`==`.
    pub operator: String,
    pub value: f64,
}
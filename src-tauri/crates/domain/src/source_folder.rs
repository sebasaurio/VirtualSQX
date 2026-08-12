//! Carpetas físicas que la aplicación monitorea como fuente de datos.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceFolder {
    pub id: i64,
    pub path: String,
    pub name: String,
    pub recursive: bool,
    pub enabled: bool,
    pub last_scan_at: Option<i64>,
}

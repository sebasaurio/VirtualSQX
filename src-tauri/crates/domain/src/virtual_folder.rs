//! Carpetas virtuales: la organización interna de la aplicación.
//! No corresponden a carpetas físicas; nunca se mueven archivos.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VirtualFolder {
    pub id: i64,
    pub name: String,
    pub parent_id: Option<i64>,
    pub sort_order: i64,
    pub created_at: i64,
}

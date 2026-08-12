//! Colecciones: agrupaciones planas sin jerarquía (Favorites, Candidates...).
//! Una estrategia puede pertenecer a varias colecciones.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Collection {
    pub id: i64,
    pub name: String,
    pub icon: Option<String>,
    pub sort_order: i64,
    pub created_at: i64,
}

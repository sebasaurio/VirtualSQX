//! Tags: clasificación flexible, creados por el usuario.
//! No están codificados en el dominio.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tag {
    pub id: i64,
    pub name: String,
}

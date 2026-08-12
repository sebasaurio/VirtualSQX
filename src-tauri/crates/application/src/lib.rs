//! Capa de aplicación: casos de uso y puertos (interfaces).
//!
//! El dominio no conoce infraestructura; esta capa define los contratos
//! que los adaptadores de infraestructura deben cumplir.

pub mod ports;
pub mod use_cases;

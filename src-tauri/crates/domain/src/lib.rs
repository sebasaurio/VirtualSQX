//! Núcleo de dominio de SQX Strategy Organizer.
//!
//! Regla hexagonal: nada de esto depende de Tauri, SQLite, React ni del
//! filesystem de Windows.

pub mod backtest_result;
pub mod collections;
pub mod custom_project;
pub mod source_folder;
pub mod strategy;
pub mod tags;
pub mod virtual_folder;

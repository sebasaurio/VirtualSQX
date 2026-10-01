//! Proyectos personalizados de StrategyQuant X (archivos `.cfx`).
//!
//! Un `.cfx` es un ZIP con un `config.xml` (lista de tareas y databanks) y un
//! XML por cada tarea (`Build-Task3.xml`, `Retest-Task1.xml`, ...).

use serde::{Deserialize, Serialize};

use crate::strategy::FileHash;

/// Carpetas físicas que se monitorean como fuente de proyectos `.cfx`.
/// Espejo de `SourceFolder` (estrategias).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomProjectFolder {
    pub id: i64,
    pub path: String,
    pub name: String,
    pub recursive: bool,
    pub enabled: bool,
    pub last_scan_at: Option<i64>,
}

/// Tipo de tarea de un proyecto del Builder de SQX.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProjectTaskType {
    Build,
    Retest,
    Optimize,
    ClearDatabanks,
    SaveToFiles,
    GoToTask,
    Other,
}

impl ProjectTaskType {
    pub const ALL: [ProjectTaskType; 7] = [
        ProjectTaskType::Build,
        ProjectTaskType::Retest,
        ProjectTaskType::Optimize,
        ProjectTaskType::ClearDatabanks,
        ProjectTaskType::SaveToFiles,
        ProjectTaskType::GoToTask,
        ProjectTaskType::Other,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            ProjectTaskType::Build => "Build",
            ProjectTaskType::Retest => "Retest",
            ProjectTaskType::Optimize => "Optimize",
            ProjectTaskType::ClearDatabanks => "ClearDatabanks",
            ProjectTaskType::SaveToFiles => "SaveToFiles",
            ProjectTaskType::GoToTask => "GoToTask",
            ProjectTaskType::Other => "Other",
        }
    }
}

impl ProjectTaskType {
    /// Interpreta el valor de `type` del XML de config (desconocido -> `Other`).
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(raw: &str) -> ProjectTaskType {
        match raw {
            "Build" => ProjectTaskType::Build,
            "Retest" => ProjectTaskType::Retest,
            "Optimize" => ProjectTaskType::Optimize,
            "ClearDatabanks" => ProjectTaskType::ClearDatabanks,
            "SaveToFiles" => ProjectTaskType::SaveToFiles,
            "GoToTask" => ProjectTaskType::GoToTask,
            _ => ProjectTaskType::Other,
        }
    }
}

/// Una tarea declarada en `config.xml` del proyecto, en orden de documento.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectTask {
    pub id: i64,
    pub project_id: i64,
    /// Posición (orden de documento en config.xml).
    pub position: i64,
    pub task_type: ProjectTaskType,
    pub name: String,
    pub title: Option<String>,
    pub active: bool,
    pub sample_name: Option<String>,
    /// Nombre del archivo XML de la tarea dentro del ZIP (p.ej. `Build-Task3.xml`).
    pub task_xml_file: String,
}

/// Un databank declarado en `config.xml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectDatabank {
    pub id: i64,
    pub project_id: i64,
    pub position: i64,
    pub name: String,
    pub view: Option<String>,
    pub sync_type: Option<String>,
}

/// Proyecto personalizado registrado en la biblioteca.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomProject {
    pub id: i64,
    pub folder_id: i64,
    pub file_path: String,
    pub file_name: String,
    /// Nombre legible, extraído del atributo `name` de `<Project>`.
    pub display_name: String,
    /// Versión de SQX con la que se guardó el proyecto (attr `version`).
    pub sqx_version: Option<String>,
    pub task_count: i64,
    pub active_task_count: i64,
    pub file_hash: Option<FileHash>,
    pub file_size: Option<u64>,
    pub created_at: i64,
    pub updated_at: i64,
    pub last_seen_at: i64,
    pub notes: String,
    /// Marcado como favorito por el usuario.
    pub is_favorite: bool,
}

/// Origen de una versión del historial.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum VersionSource {
    /// Primera vez que se importa el archivo.
    Import,
    /// Captura automática al detectar un cambio en disco (scan/watcher).
    Scan,
    /// Snapshot de seguridad antes de sobrescribir en un restore.
    Safety,
}

impl VersionSource {
    pub const ALL: [VersionSource; 3] = [
        VersionSource::Import,
        VersionSource::Scan,
        VersionSource::Safety,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            VersionSource::Import => "IMPORT",
            VersionSource::Scan => "SCAN",
            VersionSource::Safety => "SAFETY",
        }
    }
}

impl VersionSource {
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(raw: &str) -> VersionSource {
        match raw {
            "IMPORT" => VersionSource::Import,
            "SCAN" => VersionSource::Scan,
            "SAFETY" => VersionSource::Safety,
            _ => VersionSource::Import,
        }
    }
}

/// Una versión guardada del archivo `.cfx` (los bytes crudos viven en un blob).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectVersion {
    pub id: i64,
    pub project_id: i64,
    pub version_no: i64,
    pub file_hash: FileHash,
    pub size_bytes: i64,
    pub source: VersionSource,
    pub created_at: i64,
}

/// Entrada de historial de eventos de un proyecto.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomProjectHistoryEntry {
    pub id: i64,
    pub project_id: i64,
    pub action: String,
    pub detail: Option<String>,
    pub created_at: i64,
}

/// Tarea parseada (sin id) que devuelve el parser para persistir.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParsedTask {
    pub position: i64,
    pub task_type: ProjectTaskType,
    pub name: String,
    pub title: Option<String>,
    pub active: bool,
    pub sample_name: Option<String>,
    pub task_xml_file: String,
}

/// Databank parseado (sin id) que devuelve el parser para persistir.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParsedDatabank {
    pub position: i64,
    pub name: String,
    pub view: Option<String>,
    pub sync_type: Option<String>,
}

/// Metadatos extraídos de un `.cfx` durante el scan.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProjectMetadata {
    pub display_name: String,
    pub sqx_version: Option<String>,
    pub tasks: Vec<ParsedTask>,
    pub databanks: Vec<ParsedDatabank>,
}

//! Puertos: interfaces que la capa de aplicación necesita de la infraestructura.
//! Implementadas por sqlite, filesystem y hashers reales (adaptadores).

use std::path::{Path, PathBuf};

use sqx_domain::backtest_result::{
    BacktestMark, BacktestMetric, BacktestResult, BacktestTarget, ParsedBacktestReport, Verdict,
};
use sqx_domain::collections::Collection;
use sqx_domain::custom_project::{
    CustomProject, CustomProjectFolder, CustomProjectHistoryEntry, ParsedDatabank, ParsedTask,
    ProjectDatabank, ProjectMetadata, ProjectTask, ProjectVersion, VersionSource,
};
use sqx_domain::source_folder::SourceFolder;
use sqx_domain::strategy::{Strategy, StrategyMetadata, StrategyStatus};
use sqx_domain::tags::Tag;
use sqx_domain::virtual_folder::VirtualFolder;
use sqx_shared::Result;

/// Observa cambios en carpetas físicas y notifica los archivos afectados
/// (con debounce). El callback corre en un hilo separado.
pub trait FolderWatcherPort {
    fn watch<F>(&mut self, paths: &[PathBuf], recursive: bool, on_change: F) -> Result<()>
    where
        F: FnMut(PathBuf) + Send + 'static;
    fn stop(&mut self);
}

/// Datos de metadatos de un archivo del sistema.
#[derive(Debug, Clone)]
pub struct ScanFileMeta {
    pub size: u64,
    pub modified_at: i64,
}

/// Acceso a la persistencia de estrategias.
pub trait StrategyRepository {
    fn by_path(&self, file_path: &str) -> Result<Option<Strategy>>;
    fn insert(&mut self, strategy: &Strategy) -> Result<i64>;
    fn update(&mut self, strategy: &Strategy) -> Result<()>;
    fn list(&self, status: Option<StrategyStatus>, search: Option<&str>) -> Result<Vec<Strategy>>;
    /// Lista estrategias con su carpeta virtual actual, filtrando por carpeta.
    fn list_with_folder(
        &self,
        folder_id: Option<i64>,
        status: Option<StrategyStatus>,
        search: Option<&str>,
    ) -> Result<Vec<StrategyListItem>>;
    /// Lista estrategias con filtros de faceta. Los adaptadores pueden aplicar
    /// estos filtros en la consulta para evitar cargar filas que se descartarán.
    fn list_with_folder_facets(
        &self,
        folder_id: Option<i64>,
        status: Option<StrategyStatus>,
        search: Option<&str>,
        instrument: Option<&str>,
        broker: Option<&str>,
    ) -> Result<Vec<StrategyListItem>> {
        let mut items = self.list_with_folder(folder_id, status, search)?;
        if let Some(instrument) = instrument.filter(|value| !value.is_empty()) {
            items.retain(|item| item.strategy.instrument.as_deref()
                .is_some_and(|value| value.eq_ignore_ascii_case(instrument)));
        }
        if let Some(broker) = broker.filter(|value| !value.is_empty()) {
            items.retain(|item| item.strategy.broker.as_deref()
                .is_some_and(|value| value.eq_ignore_ascii_case(broker)));
        }
        Ok(items)
    }
    /// Lista estrategias (con su carpeta virtual) que pertenecen a una colección.
    fn list_in_collection(
        &self,
        collection_id: i64,
        status: Option<StrategyStatus>,
        search: Option<&str>,
    ) -> Result<Vec<StrategyListItem>>;
    /// Lista estrategias (con su carpeta virtual) que llevan un tag.
    fn list_by_tag(
        &self,
        tag_id: i64,
        status: Option<StrategyStatus>,
        search: Option<&str>,
    ) -> Result<Vec<StrategyListItem>>;
    /// Asigna la estrategia a una carpeta virtual (`None` = Unorganized).
    fn set_folder(&mut self, strategy_id: i64, folder_id: Option<i64>) -> Result<()>;
    /// Actualiza el estado definido por el usuario.
    fn set_status(&mut self, strategy_id: i64, status: StrategyStatus) -> Result<()>;
    /// Cambia el estado de varias estrategias de una vez.
    fn set_status_batch(&mut self, ids: &[i64], status: StrategyStatus) -> Result<()>;
    /// Mueve varias estrategias a una carpeta virtual (`None` = Unorganized).
    fn move_strategies_to_folder(&mut self, ids: &[i64], folder_id: Option<i64>) -> Result<()>;
    /// Guarda las notas libres del usuario sobre una estrategia.
    fn set_notes(&mut self, strategy_id: i64, notes: &str) -> Result<()>;
    /// Conteos de la biblioteca por estado.
    fn stats(&self) -> Result<LibraryStats>;
    /// Elimina el registro de una estrategia (no toca el archivo físico).
    fn remove(&mut self, id: i64) -> Result<()>;
    /// Elimina múltiples registros de estrategias a la vez (no toca archivos físicos).
    fn remove_batch(&mut self, ids: &[i64]) -> Result<()>;
    /// Estrategias con el mismo hash (posibles duplicados entre carpetas).
    fn list_duplicates(&self) -> Result<Vec<DuplicateGroup>>;
    /// Marca la estrategia que coincide con la ruta como «vista ahora».
    fn mark_seen_by_path(&mut self, file_path: &str) -> Result<()>;
    /// Las `limit` estrategias vistas más recientemente.
    fn list_recent(&self, limit: i64) -> Result<Vec<StrategyListItem>>;
    /// Estrategias por carpeta virtual (`folder_id = None` es Unorganized).
    fn folder_counts(&self) -> Result<Vec<FolderCount>>;
    /// Estrategias por colección.
    fn collection_counts(&self) -> Result<Vec<CollectionCount>>;
    /// Valores distintos de instrumento y broker (para los filtros).
    fn facets(&self) -> Result<LibraryFacets>;
}

/// Valores distintos de instrumento y broker presentes en la biblioteca.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct LibraryFacets {
    pub instruments: Vec<String>,
    pub brokers: Vec<String>,
}

/// Grupo de estrategias con el mismo contenido (hash).
#[derive(Debug, Clone, serde::Serialize)]
pub struct DuplicateGroup {
    pub hash: String,
    pub count: i64,
    pub strategies: Vec<StrategyListItem>,
}

/// Conteos de la biblioteca (para la UI).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct LibraryStats {
    pub total: i64,
    pub by_status: Vec<StatusCount>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct StatusCount {
    pub status: StrategyStatus,
    pub count: i64,
}

/// Estrategias contenidas en una carpeta virtual (`folder_id = None` es Unorganized).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct FolderCount {
    pub folder_id: Option<i64>,
    pub count: i64,
}

/// Estrategias contenidas en una colección.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct CollectionCount {
    pub collection_id: i64,
    pub count: i64,
}

/// Estrategia con su ubicación virtual y tags (DTO para la UI).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct StrategyListItem {
    pub strategy: Strategy,
    pub folder_id: Option<i64>,
    pub tags: Vec<String>,
}

/// Acceso a la persistencia de carpetas virtuales.
pub trait VirtualFolderRepository {
    fn insert(&mut self, folder: &VirtualFolder) -> Result<i64>;
    fn update(&mut self, folder: &VirtualFolder) -> Result<()>;
    fn delete(&mut self, id: i64) -> Result<()>;
    fn list(&self) -> Result<Vec<VirtualFolder>>;
    fn get(&self, id: i64) -> Result<Option<VirtualFolder>>;
    /// Mueve la carpeta una posición arriba (`direction = -1`) o abajo (`1`) entre sus hermanas.
    fn reorder(&mut self, id: i64, direction: i8) -> Result<()>;
}

/// Acceso a la persistencia de colecciones y sus estrategias.
pub trait CollectionRepository {
    fn insert(&mut self, collection: &Collection) -> Result<i64>;
    fn update(&mut self, collection: &Collection) -> Result<()>;
    fn delete(&mut self, id: i64) -> Result<()>;
    fn list(&self) -> Result<Vec<Collection>>;
    fn get(&self, id: i64) -> Result<Option<Collection>>;
    fn add_strategy(&mut self, collection_id: i64, strategy_id: i64) -> Result<()>;
    fn remove_strategy(&mut self, collection_id: i64, strategy_id: i64) -> Result<()>;
    /// Mueve la colección una posición arriba (`direction = -1`) o abajo (`1`).
    fn reorder(&mut self, id: i64, direction: i8) -> Result<()>;
}

/// Acceso a la persistencia de tags y su asignación a estrategias.
pub trait TagRepository {
    fn insert(&mut self, tag: &Tag) -> Result<i64>;
    fn find_by_name(&self, name: &str) -> Result<Option<Tag>>;
    fn list(&self) -> Result<Vec<Tag>>;
    fn delete(&mut self, id: i64) -> Result<()>;
    fn add_to_strategy(&mut self, tag_id: i64, strategy_id: i64) -> Result<()>;
    fn remove_from_strategy(&mut self, tag_id: i64, strategy_id: i64) -> Result<()>;
    fn for_strategy(&self, strategy_id: i64) -> Result<Vec<Tag>>;
    fn add_to_custom_project(&mut self, tag_id: i64, project_id: i64) -> Result<()>;
    fn remove_from_custom_project(&mut self, tag_id: i64, project_id: i64) -> Result<()>;
    fn for_custom_project(&self, project_id: i64) -> Result<Vec<Tag>>;
    fn add_to_backtest(&mut self, tag_id: i64, result_id: i64) -> Result<()>;
    fn remove_from_backtest(&mut self, tag_id: i64, result_id: i64) -> Result<()>;
    fn for_backtest(&self, result_id: i64) -> Result<Vec<Tag>>;
}

/// Acceso a la persistencia de carpetas fuente.
pub trait SourceFolderRepository {
    fn insert(&mut self, folder: &SourceFolder) -> Result<i64>;
    fn list(&self) -> Result<Vec<SourceFolder>>;
    fn get(&self, id: i64) -> Result<Option<SourceFolder>>;
    fn update_last_scan(&mut self, id: i64, at: i64) -> Result<()>;
    fn delete(&mut self, id: i64) -> Result<()>;
}

/// Acceso al filesystem. En la app real, Windows; en tests, un temp dir.
pub trait FileSystemPort {
    fn walk_strategy_files(&self, root: &Path, recursive: bool) -> Result<Vec<PathBuf>>;
    /// Descubre archivos de proyectos `.cfx` bajo una carpeta raíz.
    fn walk_project_files(&self, root: &Path, recursive: bool) -> Result<Vec<PathBuf>>;
    fn read_bytes(&self, path: &Path) -> Result<Vec<u8>>;
    fn meta(&self, path: &Path) -> Result<ScanFileMeta>;
    /// Escribe los bytes dados a la ruta (creando directorios padre).
    fn write_bytes(&self, path: &Path, bytes: &[u8]) -> Result<()>;
}

/// Entrada del historial de una estrategia.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct StrategyHistoryEntry {
    pub id: i64,
    pub strategy_id: i64,
    pub action: String,
    pub detail: Option<String>,
    pub created_at: i64,
}

/// Acceso a la persistencia del historial de estrategias.
pub trait StrategyHistoryRepository {
    fn add(&mut self, strategy_id: i64, action: &str, detail: Option<&str>) -> Result<()>;
    fn list_for_strategy(&self, strategy_id: i64) -> Result<Vec<StrategyHistoryEntry>>;
}

/// Cálculo de hashes (SHA-256 en producción).
pub trait HasherPort {
    fn sha256_hex(&self, bytes: &[u8]) -> String;
}

/// Parser de metadatos de un archivo de estrategia SQX.
/// Recibe los bytes crudos del archivo (los `.sqx` son ZIP binarios).
pub trait SqxParser {
    fn parse(&self, bytes: &[u8]) -> Option<StrategyMetadata>;
}

// ---------------------------------------------------------------------------
// Proyectos personalizados (.cfx)
// ---------------------------------------------------------------------------

/// Acceso a la persistencia de carpetas fuente de proyectos.
pub trait CustomProjectFolderRepository {
    fn insert(&mut self, folder: &CustomProjectFolder) -> Result<i64>;
    fn list(&self) -> Result<Vec<CustomProjectFolder>>;
    fn get(&self, id: i64) -> Result<Option<CustomProjectFolder>>;
    fn update_last_scan(&mut self, id: i64, at: i64) -> Result<()>;
    fn delete(&mut self, id: i64) -> Result<()>;
}

/// Acceso a la persistencia de proyectos personalizados, sus tareas/databanks,
/// versiones e historial.
pub trait CustomProjectRepository {
    fn by_path(&self, file_path: &str) -> Result<Option<CustomProject>>;
    fn insert(&mut self, project: &CustomProject) -> Result<i64>;
    fn get(&self, id: i64) -> Result<Option<CustomProject>>;
    fn list(&self) -> Result<Vec<CustomProject>>;
    fn counts(&self) -> Result<CustomProjectCounts> {
        let projects = self.list()?;
        Ok(CustomProjectCounts {
            total: projects.len() as i64,
            favorites: projects.iter().filter(|project| project.is_favorite).count() as i64,
        })
    }
    fn list_by_folder(&self, folder_id: i64) -> Result<Vec<CustomProject>>;
    fn remove(&mut self, id: i64) -> Result<()>;
    fn remove_by_path_prefix(&mut self, prefix: &str) -> Result<()>;
    fn set_notes(&mut self, id: i64, notes: &str) -> Result<()>;
    fn mark_seen_by_path(&mut self, file_path: &str) -> Result<()>;
    fn update_metadata(&mut self, project: &CustomProject) -> Result<()>;

    fn replace_tasks(&mut self, project_id: i64, tasks: &[ParsedTask]) -> Result<()>;
    fn list_tasks(&self, project_id: i64) -> Result<Vec<ProjectTask>>;
    fn replace_databanks(&mut self, project_id: i64, databanks: &[ParsedDatabank]) -> Result<()>;
    fn list_databanks(&self, project_id: i64) -> Result<Vec<ProjectDatabank>>;

    fn latest_version(&self, project_id: i64) -> Result<Option<ProjectVersion>>;
    fn add_version(
        &mut self,
        project_id: i64,
        data: &[u8],
        hash: &str,
        size_bytes: i64,
        source: VersionSource,
    ) -> Result<ProjectVersion>;
    fn list_versions(&self, project_id: i64) -> Result<Vec<ProjectVersion>>;
    fn version_data(&self, version_id: i64) -> Result<Option<Vec<u8>>>;

    fn add_history(&mut self, project_id: i64, action: &str, detail: Option<&str>) -> Result<()>;
    fn list_history(&self, project_id: i64) -> Result<Vec<CustomProjectHistoryEntry>>;

    fn set_favorite(&mut self, id: i64, favorite: bool) -> Result<()>;
    /// Nombres de tags por proyecto (para el listado, vía JOIN).
    fn tag_names_for_projects(&self) -> Result<std::collections::HashMap<i64, Vec<String>>>;
}

#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize)]
pub struct CustomProjectCounts {
    pub total: i64,
    pub favorites: i64,
}

/// Proyecto con el nombre de su carpeta fuente y tags (DTO para la UI).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ProjectListItem {
    pub project: CustomProject,
    pub folder_name: String,
    pub tags: Vec<String>,
}

/// Detalle de una tarea: configuración clave extraída de su XML, bajo demanda.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct TaskDetail {
    /// Nombre del archivo XML de la tarea dentro del ZIP.
    pub task_xml_file: String,
    pub task_type: String,
    /// Pares etiqueta -> valor con la configuración relevante de la tarea.
    pub key_values: Vec<(String, String)>,
    /// Notas del Builder (HTML) si la tarea las lleva.
    pub notes_html: Option<String>,
}

/// Detalle de un proyecto para la ficha de la UI.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct CustomProjectDetail {
    pub project: CustomProject,
    pub folder_name: String,
    pub tags: Vec<String>,
    pub tasks: Vec<ProjectTask>,
    pub databanks: Vec<ProjectDatabank>,
    pub versions: Vec<ProjectVersion>,
    /// Configuración clave de cada tarea (cargada desde el `.cfx` en disco).
    pub task_details: Vec<TaskDetail>,
    /// Motivo por el que no se pudieron extraer detalles del archivo actual.
    pub task_detail_error: Option<String>,
}

/// Parser de metadatos de un proyecto `.cfx` (ZIP binario).
pub trait CfxParser {
    fn parse(&self, bytes: &[u8]) -> Option<ProjectMetadata>;
    /// Extrae la configuración clave del XML de una tarea individual.
    fn parse_task_detail(&self, xml_text: &str) -> TaskDetail;
    /// Lee el contenido de los XML del ZIP (config.xml + tareas) por nombre.
    fn read_task_xmls(&self, bytes: &[u8]) -> Option<std::collections::HashMap<String, String>>;
    /// Reescribe el atributo `name` del primer `<Project ...>` del ZIP.
    fn rewrite_project_name(&self, bytes: &[u8], new_name: &str) -> Option<Vec<u8>>;
}

// ---------------------------------------------------------------------------
// Backtests (reportes de MetaTrader)
// ---------------------------------------------------------------------------

/// Parser de un reporte HTML de backtest de MetaTrader.
pub trait MtReportParser {
    fn parse(&self, bytes: &[u8]) -> Option<ParsedBacktestReport>;
}

/// Acceso a la persistencia de resultados de backtest, marcas, objetivos y tags.
pub trait BacktestRepository {
    fn by_path(&self, file_path: &str) -> Result<Option<BacktestResult>>;
    fn by_hash(&self, file_hash: &str) -> Result<Option<BacktestResult>>;
    fn insert(&mut self, result: &BacktestResult) -> Result<i64>;
    fn get(&self, id: i64) -> Result<Option<BacktestResult>>;
    fn list(&self) -> Result<Vec<BacktestResult>>;
    fn remove(&mut self, id: i64) -> Result<()>;
    fn set_notes(&mut self, id: i64, notes: &str) -> Result<()>;
    fn set_verdict(&mut self, id: i64, verdict: Verdict) -> Result<()>;
    fn link_strategy(&mut self, id: i64, strategy_id: Option<i64>) -> Result<()>;
    fn link_project(&mut self, id: i64, project_id: Option<i64>) -> Result<()>;
    fn upsert_mark(
        &mut self,
        result_id: i64,
        metric_key: &str,
        is_good: bool,
        note: Option<&str>,
    ) -> Result<()>;
    fn remove_mark(&mut self, result_id: i64, metric_key: &str) -> Result<()>;
    fn list_marks(&self, result_id: i64) -> Result<Vec<BacktestMark>>;
    fn list_targets(&self) -> Result<Vec<BacktestTarget>>;
    fn set_target(&mut self, metric_key: &str, operator: &str, value: f64) -> Result<()>;
    fn remove_target(&mut self, metric_key: &str) -> Result<()>;
    /// Nombres de tags por reporte (para el listado, vía JOIN).
    fn tag_names_for_backtests(&self) -> Result<std::collections::HashMap<i64, Vec<String>>>;
}

/// Resultado de backtest con los nombres resueltos de su estrategia/proyecto
/// vinculados y sus tags (DTO para la UI).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct BacktestListItem {
    pub result: BacktestResult,
    pub strategy_name: Option<String>,
    pub project_name: Option<String>,
    pub tags: Vec<String>,
}

/// Evaluación de un criterio de aceptación de SQX contra un reporte.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct CriterionEvaluation {
    /// Texto original del criterio (p.ej. "ProfitFactor > 1.1").
    pub criterion: String,
    /// Métrica del reporte usada para evaluarlo, si se pudo resolver.
    pub metric_key: Option<String>,
    /// Valor del reporte usado (texto original).
    pub value: Option<String>,
    /// `Some(true/false)` si se pudo evaluar; `None` si no hay métrica mapeada.
    pub passes: Option<bool>,
}

/// Detalle de un reporte para la ficha de la UI.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct BacktestDetail {
    pub result: BacktestResult,
    pub strategy_name: Option<String>,
    pub project_name: Option<String>,
    pub tags: Vec<String>,
    pub marks: Vec<BacktestMark>,
    /// Criterios de aceptación del proyecto `.cfx` vinculado, evaluados.
    pub criteria: Vec<CriterionEvaluation>,
}

/// Columna de la comparativa: un reporte.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ComparisonColumn {
    pub result_id: i64,
    pub label: String,
    pub imported_at: i64,
    pub symbol: Option<String>,
    pub timeframe: Option<String>,
    pub strategy_name: Option<String>,
    pub project_name: Option<String>,
    pub verdict: Verdict,
    /// Fitness que SQX reportó para la estrategia vinculada (IS/FS/OOS).
    pub fitness_is: Option<f64>,
    pub fitness_fs: Option<f64>,
    pub fitness_oos: Option<f64>,
}

/// Celda de la comparativa para una métrica y un reporte.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ComparisonCell {
    pub value: Option<f64>,
    pub raw: Option<String>,
    /// Marca manual bueno/malo del usuario, si existe.
    pub is_good: Option<bool>,
    /// Cumple el objetivo (si existe un target para la métrica).
    pub meets_target: Option<bool>,
    /// Cumple el criterio de aceptación del `.cfx` vinculado (si hay).
    pub meets_criterion: Option<bool>,
}

/// Fila de la comparativa: una métrica con sus valores por reporte.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ComparisonRow {
    pub metric_key: String,
    pub label: String,
    pub cells: Vec<ComparisonCell>,
    /// Índice de la columna con el mejor valor (None si ningún valor).
    pub best_index: Option<usize>,
    /// Criterio de aceptación SQX (del `.cfx` vinculado) para esta métrica.
    pub sqx_criterion: Option<String>,
}

/// Tabla comparativa entre varios reportes.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct BacktestComparison {
    pub columns: Vec<ComparisonColumn>,
    pub rows: Vec<ComparisonRow>,
    /// Objetivos globales definidos por el usuario (para la columna «Meta»).
    pub targets: Vec<BacktestTarget>,
    /// Estrategias vinculadas a los reportes comparados, con lo que SQX
    /// reportó de cada una (fitness + métricas del `.sqx`). No requiere
    /// vincular ningún proyecto: basta con la estrategia.
    pub sqx_strategies: Vec<SqxStrategyReference>,
}

/// Métrica individual de la referencia SQX de una estrategia.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct SqxMetricView {
    pub key: String,
    pub label: String,
    pub value: f64,
    pub raw: String,
}

/// Lo que SQX dice de una estrategia vinculada (para comparar contra MT).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct SqxStrategyReference {
    pub strategy_id: i64,
    pub strategy_name: String,
    pub fitness_is: Option<f64>,
    pub fitness_fs: Option<f64>,
    pub fitness_oos: Option<f64>,
    pub metrics: Vec<SqxMetricView>,
}

/// Instantánea de una estrategia para la comparativa: nombre, fitness y
/// métricas SQX del `.sqx`.
#[derive(Debug, Clone, Default)]
pub struct SqxStrategySnapshot {
    pub name: String,
    pub fitness_is: Option<f64>,
    pub fitness_fs: Option<f64>,
    pub fitness_oos: Option<f64>,
    pub metrics: Vec<BacktestMetric>,
}


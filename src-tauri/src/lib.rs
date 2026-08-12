// Tauri commands para SQX Strategy Organizer.
// La UI solo habla con estos comandos; el filesystem vive en Rust.

mod logger;

use std::sync::Mutex;

use sqx_application::ports::SourceFolderRepository;
use sqx_application::use_cases::{self, ScanSummary};
use sqx_domain::source_folder::SourceFolder;
use sqx_domain::strategy::{Strategy, StrategyStatus};
use sqx_infrastructure::{
    Sha256Hasher, SqliteSourceFolderRepository, SqliteStore, SqliteStrategyRepository,
    SqxParserStub, WindowsFileSystem,
};
use sqx_shared::Result;
use tauri::State;

struct AppState {
    store: Mutex<SqliteStore>,
}

/// Lista las carpetas fuente registradas.
#[tauri::command]
fn list_source_folders(state: State<'_, AppState>) -> Result<Vec<SourceFolder>> {
    let mut store = state.store.lock().unwrap();
    let repo = SqliteSourceFolderRepository::new(store.conn());
    repo.list()
}

/// Añade una carpeta fuente (física) a la biblioteca.
#[tauri::command]
fn add_source_folder(
    state: State<'_, AppState>,
    path: String,
    recursive: bool,
) -> Result<SourceFolder> {
    let mut store = state.store.lock().unwrap();
    let mut repo = SqliteSourceFolderRepository::new(store.conn());
    use_cases::add_source_folder(&mut repo, &path, recursive)
}

/// Escanea una carpeta fuente: descubre estrategias y actualiza la biblioteca.
#[tauri::command]
fn scan_source_folder(state: State<'_, AppState>, folder_id: i64) -> Result<ScanSummary> {
    let mut store = state.store.lock().unwrap();
    let folder = {
        let repo = SqliteSourceFolderRepository::new(store.conn());
        repo.get(folder_id)?.ok_or_else(|| {
            sqx_shared::Error::Message(format!("source folder {folder_id} not found"))
        })?
    };

    let fs = WindowsFileSystem;
    let hasher = Sha256Hasher;
    let parser = SqxParserStub;

    let mut repo = SqliteStrategyRepository::new(store.conn());
    let summary = use_cases::scan_source_folder(&fs, &hasher, &parser, &mut repo, &folder)?;

    let mut source_repo = SqliteSourceFolderRepository::new(store.conn());
    source_repo.update_last_scan(folder.id, use_cases::now_unix())?;
    Ok(summary)
}

/// Lista estrategias, opcionalmente filtradas por estado y búsqueda.
#[tauri::command]
fn list_strategies(
    state: State<'_, AppState>,
    status: Option<String>,
    search: Option<String>,
) -> Result<Vec<Strategy>> {
    let mut store = state.store.lock().unwrap();
    let repo = SqliteStrategyRepository::new(store.conn());
    let parsed_status = status.as_deref().and_then(parse_status_from_str);
    use_cases::list_strategies(&repo, parsed_status, search.as_deref())
}

fn parse_status_from_str(raw: &str) -> Option<StrategyStatus> {
    match raw {
        "CANDIDATE" => Some(StrategyStatus::Candidate),
        "REVIEWING" => Some(StrategyStatus::Reviewing),
        "VALIDATED" => Some(StrategyStatus::Validated),
        "REJECTED" => Some(StrategyStatus::Rejected),
        "ARCHIVED" => Some(StrategyStatus::Archived),
        _ => Some(StrategyStatus::Unorganized),
    }
}

/// Ruta de datos de la aplicación, útil para diagnóstico.
#[tauri::command]
fn app_data_path() -> Result<String> {
    Ok(sqx_infrastructure::app_data_dir()?
        .to_string_lossy()
        .to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    logger::init().expect("failed to init logger");

    let store = SqliteStore::open().expect("failed to open database");

    tauri::Builder::default()
        .manage(AppState {
            store: Mutex::new(store),
        })
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            list_source_folders,
            add_source_folder,
            scan_source_folder,
            list_strategies,
            app_data_path
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

//! Adaptador del puerto `FolderWatcherPort` usando la crate `notify`.
//! Observa carpetas físicas y, con debounce, notifica los archivos afectados.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use sqx_application::ports::FolderWatcherPort;
use sqx_shared::{Error, Result};

const DEBOUNCE_MS: u64 = 1500;
const POLL_MS: u64 = 100;

/// Ventana de tiempo entre cambios que se considera una sola ráfaga.
pub struct NotifyFolderWatcher {
    watcher: Option<RecommendedWatcher>,
    handle: Option<thread::JoinHandle<()>>,
}

impl NotifyFolderWatcher {
    pub fn new() -> Self {
        Self {
            watcher: None,
            handle: None,
        }
    }
}

impl Default for NotifyFolderWatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl FolderWatcherPort for NotifyFolderWatcher {
    fn watch<F>(&mut self, paths: &[PathBuf], recursive: bool, mut on_change: F) -> Result<()>
    where
        F: FnMut(PathBuf) + Send + 'static,
    {
        self.stop();

        let (event_tx, event_rx) = mpsc::channel::<notify::Event>();
        let mut watcher = RecommendedWatcher::new(
            move |res: notify::Result<notify::Event>| {
                if let Ok(event) = res {
                    let _ = event_tx.send(event);
                }
            },
            notify::Config::default(),
        )
        .map_err(|e| Error::Io(e.to_string()))?;

        let mode = if recursive {
            RecursiveMode::Recursive
        } else {
            RecursiveMode::NonRecursive
        };
        for path in paths {
            if !path.exists() {
                continue;
            }
            watcher
                .watch(path, mode)
                .map_err(|e| Error::Io(e.to_string()))?;
        }

        let handle = thread::spawn(move || {
            let mut pending: HashSet<PathBuf> = HashSet::new();
            let mut last_activity = Instant::now();
            loop {
                match event_rx.recv_timeout(Duration::from_millis(POLL_MS)) {
                    Ok(event) => {
                        if let Some(path) = relevant_path(&event) {
                            pending.insert(path);
                            last_activity = Instant::now();
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }

                if !pending.is_empty()
                    && last_activity.elapsed() >= Duration::from_millis(DEBOUNCE_MS)
                {
                    for path in pending.drain() {
                        on_change(path);
                    }
                }
            }
        });

        self.watcher = Some(watcher);
        self.handle = Some(handle);
        Ok(())
    }

    fn stop(&mut self) {
        self.watcher = None;
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for NotifyFolderWatcher {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Se queda con la ruta de acceso de un evento relevante (modificaciones de
/// archivos o carpetas, no errores de acceso).
fn relevant_path(event: &notify::Event) -> Option<PathBuf> {
    use notify::event::EventKind::*;
    match event.kind {
        Create(_) | Modify(_) | Remove(_) | Any => event.paths.first().cloned(),
        Access(_) | Other => None,
    }
}

/// Devuelve la carpeta fuente (por prefijo de ruta) que contiene `path`.
/// `None` si el archivo no pertenece a ninguna carpeta observada.
pub fn containing_folder(path: &Path, folders: &[(i64, PathBuf)]) -> Option<i64> {
    folders
        .iter()
        .find(|(_, root)| path.starts_with(root))
        .map(|(id, _)| *id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn containing_folder_matches_by_prefix() {
        let folders = vec![
            (1, PathBuf::from("C:\\SQX")),
            (2, PathBuf::from("C:\\Other")),
        ];
        assert_eq!(
            containing_folder(PathBuf::from("C:\\SQX").join("sub").join("a.sqx").as_path(), &folders),
            Some(1)
        );
        assert_eq!(
            containing_folder(PathBuf::from("C:\\Other").join("b.sqx").as_path(), &folders),
            Some(2)
        );
        assert_eq!(
            containing_folder(Path::new("C:\\Elsewhere\\c.sqx"), &folders),
            None
        );
    }
}

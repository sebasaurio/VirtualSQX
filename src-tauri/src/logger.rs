//! Logger mínimo: escribe a stderr y a `%APPDATA%/SQXOrganizer/logs/app.log`.
//! Sin dependencias extra; implementa el trait `log::Log`.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::sync::Mutex;
use std::time::SystemTime;

use log::{Level, LevelFilter, Log, Metadata, Record};

struct SimpleLogger {
    file: Mutex<Option<File>>,
}

impl Log for SimpleLogger {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.level() <= Level::Info
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let ts = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let line = format!(
            "[{ts}] {} {}: {}\n",
            record.level(),
            record.target(),
            record.args()
        );
        let mut f = self.file.lock().unwrap();
        if let Some(f) = f.as_mut() {
            let _ = f.write_all(line.as_bytes());
        }
        let _ = std::io::stderr().write_all(line.as_bytes());
    }

    fn flush(&self) {
        if let Some(f) = self.file.lock().unwrap().as_mut() {
            let _ = f.flush();
        }
    }
}

pub fn init() -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = sqx_infrastructure::app_data_dir()?;
    let logs_dir = data_dir.join("logs");
    std::fs::create_dir_all(&logs_dir)?;
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(logs_dir.join("app.log"))?;

    let logger = SimpleLogger {
        file: Mutex::new(Some(file)),
    };
    log::set_boxed_logger(Box::new(logger))?;
    log::set_max_level(LevelFilter::Info);
    Ok(())
}

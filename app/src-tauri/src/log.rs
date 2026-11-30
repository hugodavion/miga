//! Local error log (`miga.log` in the app data folder), to diagnose a gcsim or import
//! failure without a screenshot. Errors only: gcsim's own messages may quote a line of
//! the simulated configuration (builds), never a personal identifier. The file is
//! started again past 1 MB.

use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;

static PATH: OnceLock<PathBuf> = OnceLock::new();

/// Largest size before the log starts over.
const MAX_BYTES: u64 = 1024 * 1024;

/// Sets where the log goes (called once at start-up).
pub fn init(dir: PathBuf) {
    let _ = std::fs::create_dir_all(&dir);
    let _ = PATH.set(dir.join("miga.log"));
}

/// The log file, once known.
pub fn path() -> Option<&'static PathBuf> {
    PATH.get()
}

/// Appends one line: Unix time, what failed, and the error.
pub fn error(what: &str, detail: &str) {
    let Some(p) = PATH.get() else { return };
    if std::fs::metadata(p).is_ok_and(|m| m.len() > MAX_BYTES) {
        // Start over: an empty file replaces the full one.
        let _ = std::fs::File::create(p);
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let detail = detail.replace('\n', " | ");
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(p)
    {
        let _ = writeln!(f, "{now} {what}: {detail}");
    }
}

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

/// The last `n` lines of the log, for the diagnostics the player copies to a bug
/// report: the user's folder is shortened to `~` so the report does not carry the
/// Windows account name.
pub fn tail(n: usize) -> Vec<String> {
    let text = path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default();
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .ok();
    tail_of(&text, n, home.as_deref())
}

/// Same, from the log's text and the user's folder.
fn tail_of(text: &str, n: usize, home: Option<&str>) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(n)..]
        .iter()
        .map(|l| {
            // A bounded line: a gcsim message can be long.
            let l: String = l.chars().take(400).collect();
            match home.filter(|h| !h.is_empty()) {
                Some(h) => l
                    .replace(h, "~")
                    .replace(&h.replace('\\', "/"), "~"),
                None => l,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::tail_of;

    #[test]
    fn the_tail_keeps_the_last_lines_and_hides_the_user_folder() {
        let text = "1 a: old\n2 gcsim: C:\\Users\\jane\\AppData\\gcsim.exe failed\n3 b: C:/Users/jane/x\n";
        let out = tail_of(text, 2, Some("C:\\Users\\jane"));
        assert_eq!(out, vec!["2 gcsim: ~\\AppData\\gcsim.exe failed", "3 b: ~/x"]);
    }

    #[test]
    fn a_short_or_empty_log_gives_what_there_is() {
        assert!(tail_of("", 5, None).is_empty());
        assert_eq!(tail_of("1 a: x\n", 5, None), vec!["1 a: x"]);
    }
}

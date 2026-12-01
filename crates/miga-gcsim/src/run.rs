//! Running the official gcsim program as a separate process.
//!
//! Version, download address, size and SHA-256 of a release are checked before
//! the program is ever run (docs/PLAN.md, phase 1).

use crate::{SimResult, read_result};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A gcsim release for Windows x64: where it comes from and the size and SHA-256
/// it must have before it is ever run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Release {
    pub tag: Cow<'static, str>,
    pub url: Cow<'static, str>,
    pub size: u64,
    pub sha256: Cow<'static, str>,
}

/// The release M.I.G.A. ships with: every table that reads gcsim's result was
/// checked against it.
pub const PINNED: Release = Release {
    tag: Cow::Borrowed(PINNED_TAG),
    url: Cow::Borrowed(
        "https://github.com/genshinsim/gcsim/releases/download/v2.50.0/gcsim_windows_amd64.exe",
    ),
    size: 37_637_120,
    sha256: Cow::Borrowed("7e56578ab46799107563399f919dd9758f25f7fbb31b3de7fed758b5a81c203a"),
};

/// Tag of [`PINNED`].
pub const PINNED_TAG: &str = "v2.50.0";

/// Commit of [`PINNED`] in gcsim's repository.
pub const PINNED_COMMIT: &str = "b107b5dc5cb88977bed5270e5d83e64934730d4d";

#[derive(Debug)]
pub enum RunError {
    Io(String),
    /// gcsim refused the configuration or failed; its own message.
    Gcsim(String),
    Result(String),
    /// Stopped after this many seconds.
    Timeout(u64),
    /// Stopped on request.
    Cancelled,
}

/// Longest a single gcsim run may take before it is stopped.
pub const DEFAULT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);

/// Runs gcsim on `config` in `workdir` and reads its result.
pub fn run(gcsim: &Path, config: &str, workdir: &Path) -> Result<SimResult, RunError> {
    run_with_timeout(gcsim, config, workdir, DEFAULT_TIMEOUT)
}

/// Same as [`run`], stopping gcsim after `limit`.
pub fn run_with_timeout(
    gcsim: &Path,
    config: &str,
    workdir: &Path,
    limit: std::time::Duration,
) -> Result<SimResult, RunError> {
    run_cancellable(gcsim, config, workdir, limit, None)
}

/// Same as [`run_with_timeout`], also stopping gcsim as soon as `cancel` is set.
pub fn run_cancellable(
    gcsim: &Path,
    config: &str,
    workdir: &Path,
    limit: std::time::Duration,
    cancel: Option<&std::sync::atomic::AtomicBool>,
) -> Result<SimResult, RunError> {
    std::fs::create_dir_all(workdir).map_err(|e| RunError::Io(e.to_string()))?;
    let cfg: PathBuf = workdir.join("config.txt");
    let out: PathBuf = workdir.join("result.json");
    let _ = std::fs::remove_file(&out);
    std::fs::write(&cfg, config).map_err(|e| RunError::Io(e.to_string()))?;
    let mut cmd = Command::new(gcsim);
    #[cfg(windows)]
    {
        // No console window flashing when the desktop app runs gcsim.
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let log = workdir.join("gcsim.log");
    let log_file = std::fs::File::create(&log).map_err(|e| RunError::Io(e.to_string()))?;
    let mut child = cmd
        .arg("-c")
        .arg(&cfg)
        .arg("-out")
        .arg(&out)
        .arg("-nb")
        .current_dir(workdir)
        .stdout(
            log_file
                .try_clone()
                .map_err(|e| RunError::Io(e.to_string()))?,
        )
        .stderr(log_file)
        .spawn()
        .map_err(|e| RunError::Io(e.to_string()))?;
    let start = std::time::Instant::now();
    let status = loop {
        match child.try_wait().map_err(|e| RunError::Io(e.to_string()))? {
            Some(s) => break s,
            None if start.elapsed() > limit => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(RunError::Timeout(limit.as_secs()));
            }
            None if cancel.is_some_and(|c| c.load(std::sync::atomic::Ordering::SeqCst)) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(RunError::Cancelled);
            }
            None => std::thread::sleep(std::time::Duration::from_millis(20)),
        }
    };
    if !status.success() || !out.exists() {
        let msg = std::fs::read_to_string(&log).unwrap_or_default();
        return Err(RunError::Gcsim(msg.trim().to_string()));
    }
    let json = std::fs::read_to_string(&out).map_err(|e| RunError::Io(e.to_string()))?;
    read_result(&json).map_err(RunError::Result)
}

/// Port on which gcsim serves a result to its viewer (`-s`).
pub const VIEWER_PORT: u16 = 8381;

/// Runs gcsim on `config` in `workdir` with `-s`, gcsim's own way of showing a
/// result in its viewer: once the fights are done, gcsim opens
/// <https://gcsim.app/local> in the default browser and serves the result and one
/// sample fight from this PC on [`VIEWER_PORT`], then exits once they have been read.
/// Returns the running process (the caller stops it if it is never read).
pub fn serve(gcsim: &Path, config: &str, workdir: &Path) -> Result<std::process::Child, RunError> {
    std::fs::create_dir_all(workdir).map_err(|e| RunError::Io(e.to_string()))?;
    let cfg: PathBuf = workdir.join("config.txt");
    std::fs::write(&cfg, config).map_err(|e| RunError::Io(e.to_string()))?;
    let log = std::fs::File::create(workdir.join("gcsim.log"))
        .map_err(|e| RunError::Io(e.to_string()))?;
    let mut cmd = Command::new(gcsim);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.arg("-c")
        .arg(&cfg)
        .arg("-s")
        .current_dir(workdir)
        .stdout(log.try_clone().map_err(|e| RunError::Io(e.to_string()))?)
        .stderr(log)
        .spawn()
        .map_err(|e| RunError::Io(e.to_string()))
}

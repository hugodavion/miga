//! Running the official gcsim program as a separate process.
//!
//! Version, download address, size and SHA-256 of a release are checked before
//! the program is ever run (docs/PLAN.md, phase 1).

use crate::{SimResult, read_result};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A gcsim release for the current platform: where it comes from and the size
/// and SHA-256 it must have before it is ever run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Release {
    pub tag: Cow<'static, str>,
    pub url: Cow<'static, str>,
    pub size: u64,
    pub sha256: Cow<'static, str>,
}

/// Local filename for a downloaded gcsim binary of `tag` (adds `.exe` on Windows).
pub fn binary_filename(tag: &str) -> String {
    #[cfg(windows)]
    {
        format!("gcsim_{tag}.exe")
    }
    #[cfg(not(windows))]
    {
        format!("gcsim_{tag}")
    }
}

/// The release M.I.G.A. ships with: every table that reads gcsim's result was
/// checked against it. Digests come directly from GitHub's v2.50.0 release API.
#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
pub const PINNED: Release = Release {
    tag: Cow::Borrowed(PINNED_TAG),
    url: Cow::Borrowed(
        "https://github.com/genshinsim/gcsim/releases/download/v2.50.0/gcsim_windows_amd64.exe",
    ),
    size: 37_637_120,
    sha256: Cow::Borrowed("7e56578ab46799107563399f919dd9758f25f7fbb31b3de7fed758b5a81c203a"),
};

#[cfg(all(target_os = "windows", target_arch = "aarch64"))]
pub const PINNED: Release = Release {
    tag: Cow::Borrowed(PINNED_TAG),
    url: Cow::Borrowed(
        "https://github.com/genshinsim/gcsim/releases/download/v2.50.0/gcsim_windows_arm64.exe",
    ),
    size: 34_810_880,
    sha256: Cow::Borrowed("916282d43f8284bae6805b48725338575c5368130528858e6cd2d4fd3e6eaa97"),
};

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub const PINNED: Release = Release {
    tag: Cow::Borrowed(PINNED_TAG),
    url: Cow::Borrowed(
        "https://github.com/genshinsim/gcsim/releases/download/v2.50.0/gcsim_darwin_arm64",
    ),
    size: 35_978_578,
    sha256: Cow::Borrowed("48c1aad28ac56667bbba31176e16dc4eab8fccac22826fa7c12d94649df94840"),
};

#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
pub const PINNED: Release = Release {
    tag: Cow::Borrowed(PINNED_TAG),
    url: Cow::Borrowed(
        "https://github.com/genshinsim/gcsim/releases/download/v2.50.0/gcsim_darwin_amd64",
    ),
    size: 38_172_672,
    sha256: Cow::Borrowed("2dbf2e1f268995e3a19a611e3992074e7637cc56dbc5e23ddf7765f9e33c49fd"),
};

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub const PINNED: Release = Release {
    tag: Cow::Borrowed(PINNED_TAG),
    url: Cow::Borrowed(
        "https://github.com/genshinsim/gcsim/releases/download/v2.50.0/gcsim_linux_amd64",
    ),
    size: 37_375_784,
    sha256: Cow::Borrowed("81ca5405aa88f861474c9e124aed5f416d5e2394f2c1ee3364e4b4a06a0d6214"),
};

#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
pub const PINNED: Release = Release {
    tag: Cow::Borrowed(PINNED_TAG),
    url: Cow::Borrowed(
        "https://github.com/genshinsim/gcsim/releases/download/v2.50.0/gcsim_linux_arm64",
    ),
    size: 34_953_065,
    sha256: Cow::Borrowed("6e160d088836b414b232187dde4fdd06f3615593a8bfdb8d433729547895c445"),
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
    let json = run_to_file(gcsim, config, workdir, "-out", "result.json", limit, cancel)?;
    read_result(&json).map_err(RunError::Result)
}

/// Runs gcsim with `-sample`: the log of one fight, as gcsim's own text. The caller
/// asks for a single fight (`with_iterations(config, 1)`); the file is removed once read.
pub fn run_sample(
    gcsim: &Path,
    config: &str,
    workdir: &Path,
    limit: std::time::Duration,
    cancel: Option<&std::sync::atomic::AtomicBool>,
) -> Result<String, RunError> {
    run_to_file(gcsim, config, workdir, "-sample", "sample.json", limit, cancel)
}

/// Runs gcsim on `config` in `workdir` with `flag out_name` (`-out` or `-sample`),
/// stopping it after `limit` or when `cancel` is set, and returns the file it wrote.
fn run_to_file(
    gcsim: &Path,
    config: &str,
    workdir: &Path,
    flag: &str,
    out_name: &str,
    limit: std::time::Duration,
    cancel: Option<&std::sync::atomic::AtomicBool>,
) -> Result<String, RunError> {
    std::fs::create_dir_all(workdir).map_err(|e| RunError::Io(e.to_string()))?;
    let cfg: PathBuf = workdir.join("config.txt");
    let out: PathBuf = workdir.join(out_name);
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
        .arg(flag)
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
    let text = std::fs::read_to_string(&out).map_err(|e| RunError::Io(e.to_string()))?;
    // The raw sample is several MB of log: only the extract is kept by the caller.
    let _ = std::fs::remove_file(&out);
    Ok(text)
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

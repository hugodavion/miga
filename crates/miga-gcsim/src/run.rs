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

/// `v2.52.1` → `(2, 52, 1)`; `None` for any other shape.
fn version(tag: &str) -> Option<(u32, u32, u32)> {
    let mut parts = tag.strip_prefix('v')?.split('.').map(|p| p.parse().ok());
    let v = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(v)
}

/// The release to use: the one the player adopted, unless M.I.G.A. has since shipped a
/// newer one (they would otherwise stay on an older gcsim than a new player). A tag
/// that cannot be compared is kept: the player chose it.
pub fn release_in_use(adopted: Option<Release>) -> Release {
    adopted
        .filter(|r| match (version(&r.tag), version(PINNED_TAG)) {
            (Some(theirs), Some(ours)) => theirs > ours,
            _ => true,
        })
        .unwrap_or(PINNED)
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

/// Files of `names` that are gcsim programs M.I.G.A. no longer runs: older than the
/// release in use, and not the shipped one (it stays, the player can go back to it).
/// A newer program is left alone: it may be the one an update is checking right now.
pub fn obsolete_programs<'a>(names: &'a [String], in_use: &str) -> Vec<&'a str> {
    let Some(current) = version(in_use) else {
        return Vec::new();
    };
    names
        .iter()
        .filter(|name| {
            name.strip_prefix("gcsim_")
                .map(|n| n.strip_suffix(".exe").unwrap_or(n))
                .is_some_and(|tag| {
                    version(tag).is_some_and(|v| v < current)
                        && tag != PINNED_TAG
                        && **name == binary_filename(tag)
                })
        })
        .map(String::as_str)
        .collect()
}

/// The release M.I.G.A. ships with: every table that reads gcsim's result was
/// checked against it. Digests come directly from GitHub's v2.52.1 release API.
#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
pub const PINNED: Release = Release {
    tag: Cow::Borrowed(PINNED_TAG),
    url: Cow::Borrowed(
        "https://github.com/genshinsim/gcsim/releases/download/v2.52.1/gcsim_windows_amd64.exe",
    ),
    size: 37_919_744,
    sha256: Cow::Borrowed("527c42d45b77d367e90916748138a5f742a96b3261296fd796833b6e55a4c44d"),
};

#[cfg(all(target_os = "windows", target_arch = "aarch64"))]
pub const PINNED: Release = Release {
    tag: Cow::Borrowed(PINNED_TAG),
    url: Cow::Borrowed(
        "https://github.com/genshinsim/gcsim/releases/download/v2.52.1/gcsim_windows_arm64.exe",
    ),
    size: 35_079_680,
    sha256: Cow::Borrowed("f21b4130a33809037e0e6406391e23721c77ad6f4b8b1238f04a8e4d44970d5d"),
};

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub const PINNED: Release = Release {
    tag: Cow::Borrowed(PINNED_TAG),
    url: Cow::Borrowed(
        "https://github.com/genshinsim/gcsim/releases/download/v2.52.1/gcsim_darwin_arm64",
    ),
    size: 36_261_218,
    sha256: Cow::Borrowed("87c71a668385045bbc82018226a1cd2e41793341c9add2bbf1cbef88f8607b47"),
};

#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
pub const PINNED: Release = Release {
    tag: Cow::Borrowed(PINNED_TAG),
    url: Cow::Borrowed(
        "https://github.com/genshinsim/gcsim/releases/download/v2.52.1/gcsim_darwin_amd64",
    ),
    size: 38_447_440,
    sha256: Cow::Borrowed("a0cf2ae74cc80f6ef8027fe38c90ffb7699ea582096786de109fdddb5bccec0b"),
};

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub const PINNED: Release = Release {
    tag: Cow::Borrowed(PINNED_TAG),
    url: Cow::Borrowed(
        "https://github.com/genshinsim/gcsim/releases/download/v2.52.1/gcsim_linux_amd64",
    ),
    size: 37_656_636,
    sha256: Cow::Borrowed("4791935c078e2db61735dac835305438af15258a82465a23b115faa073cd6025"),
};

#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
pub const PINNED: Release = Release {
    tag: Cow::Borrowed(PINNED_TAG),
    url: Cow::Borrowed(
        "https://github.com/genshinsim/gcsim/releases/download/v2.52.1/gcsim_linux_arm64",
    ),
    size: 35_233_973,
    sha256: Cow::Borrowed("227e3442c798b3141ca8dccf6c35a229fb24922a14a842e326b098279d7c0fb3"),
};

/// Tag of [`PINNED`].
pub const PINNED_TAG: &str = "v2.52.1";

/// Commit of [`PINNED`] in gcsim's repository.
pub const PINNED_COMMIT: &str = "f562f01bdb2e4caadcf0ce70faf0a0a03aa79a3b";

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

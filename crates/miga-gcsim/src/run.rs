//! Running the official gcsim program as a separate process.
//!
//! The release is pinned: version, download address, size and SHA-256 are checked
//! before the program is ever run (docs/PLAN.md, phase 1).

use crate::{SimResult, read_result};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The gcsim release M.I.G.A. uses (Windows x64).
pub struct Release {
    pub tag: &'static str,
    pub commit: &'static str,
    pub url: &'static str,
    pub size: u64,
    pub sha256: &'static str,
}

pub const PINNED: Release = Release {
    tag: "v2.50.0",
    commit: "b107b5dc5cb88977bed5270e5d83e64934730d4d",
    url: "https://github.com/genshinsim/gcsim/releases/download/v2.50.0/gcsim_windows_amd64.exe",
    size: 37_637_120,
    sha256: "7e56578ab46799107563399f919dd9758f25f7fbb31b3de7fed758b5a81c203a",
};

#[derive(Debug)]
pub enum RunError {
    Io(String),
    /// gcsim refused the configuration or failed; its own message.
    Gcsim(String),
    Result(String),
}

/// Runs gcsim on `config` in `workdir` and reads its result.
pub fn run(gcsim: &Path, config: &str, workdir: &Path) -> Result<SimResult, RunError> {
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
    let o = cmd
        .arg("-c")
        .arg(&cfg)
        .arg("-out")
        .arg(&out)
        .arg("-nb")
        .current_dir(workdir)
        .output()
        .map_err(|e| RunError::Io(e.to_string()))?;
    if !o.status.success() || !out.exists() {
        let msg = format!(
            "{}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        );
        return Err(RunError::Gcsim(msg.trim().to_string()));
    }
    let json = std::fs::read_to_string(&out).map_err(|e| RunError::Io(e.to_string()))?;
    read_result(&json).map_err(RunError::Result)
}

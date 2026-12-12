//! Locates ffmpeg/ffprobe. Uses system binaries found by an explicit settings
//! path, PATH, or well-known install locations (Homebrew on macOS; winget,
//! Chocolatey, Scoop and C:\ffmpeg on Windows), and verifies them by running
//! `-version`. Arguments are always passed as arrays, never via a shell.

use crate::error::{AppError, AppResult};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tools {
    pub ffmpeg: PathBuf,
    pub ffprobe: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolStatus {
    pub ffmpeg_path: Option<String>,
    pub ffprobe_path: Option<String>,
    pub ffmpeg_version: Option<String>,
    pub ffprobe_version: Option<String>,
    pub has_libx264: bool,
    pub has_videotoolbox: bool,
    pub has_hevc_videotoolbox: bool,
    pub ok: bool,
    pub message: String,
}

#[cfg(not(windows))]
const CANDIDATE_DIRS: &[&str] = &["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"];
#[cfg(windows)]
const CANDIDATE_DIRS: &[&str] = &[r"C:\ffmpeg\bin", r"C:\Program Files\ffmpeg\bin", r"C:\ProgramData\chocolatey\bin"];

/// How to install FFmpeg on this platform (shown in errors and Settings).
#[cfg(not(windows))]
pub const INSTALL_HINT: &str = "brew install ffmpeg";
#[cfg(windows)]
pub const INSTALL_HINT: &str = "winget install Gyan.FFmpeg";

/// A subprocess for a resolved tool. On Windows it never opens a console window.
pub fn cmd(bin: &Path) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(bin);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

/// Async (tokio) subprocess for a resolved tool; no console window on Windows.
pub fn cmd_async(bin: &Path) -> tokio::process::Command {
    #[allow(unused_mut)]
    let mut c = tokio::process::Command::new(bin);
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

/// Extra per-user install folders on Windows (winget links, Scoop shims).
#[cfg(windows)]
fn user_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        v.push(PathBuf::from(&local).join(r"Microsoft\WinGet\Links"));
    }
    if let Some(home) = std::env::var_os("USERPROFILE") {
        v.push(PathBuf::from(home).join(r"scoop\shims"));
    }
    v
}
#[cfg(not(windows))]
fn user_dirs() -> Vec<PathBuf> {
    Vec::new()
}

fn find_binary(name: &str, explicit: Option<&str>) -> Option<PathBuf> {
    let name = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
    let name = name.as_str();
    if let Some(p) = explicit.filter(|p| !p.trim().is_empty()) {
        let pb = PathBuf::from(p);
        return pb.is_file().then_some(pb);
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let c = dir.join(name);
            if c.is_file() {
                return Some(c);
            }
        }
    }
    CANDIDATE_DIRS
        .iter()
        .map(PathBuf::from)
        .chain(user_dirs())
        .map(|d| d.join(name))
        .find(|c| c.is_file())
}

fn version_line(bin: &Path) -> Option<String> {
    let out = cmd(bin).arg("-version").output().ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout).lines().next().map(|s| s.to_string())
}

pub fn resolve(ffmpeg_override: Option<&str>, ffprobe_override: Option<&str>) -> AppResult<Tools> {
    let ffmpeg = find_binary("ffmpeg", ffmpeg_override).ok_or_else(|| {
        AppError::ToolMissing(format!(
            "ffmpeg not found. Install it ({INSTALL_HINT}) or set its path in Settings › Tools."
        ))
    })?;
    let ffprobe = find_binary("ffprobe", ffprobe_override).ok_or_else(|| {
        AppError::ToolMissing(format!(
            "ffprobe not found. Install it ({INSTALL_HINT}) or set its path in Settings › Tools."
        ))
    })?;
    Ok(Tools { ffmpeg, ffprobe })
}

pub fn status(ffmpeg_override: Option<&str>, ffprobe_override: Option<&str>) -> ToolStatus {
    let ffmpeg = find_binary("ffmpeg", ffmpeg_override);
    let ffprobe = find_binary("ffprobe", ffprobe_override);
    let ffmpeg_version = ffmpeg.as_deref().and_then(version_line);
    let ffprobe_version = ffprobe.as_deref().and_then(version_line);
    let encoders = ffmpeg
        .as_deref()
        .and_then(|b| cmd(b).args(["-hide_banner", "-encoders"]).output().ok())
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();
    let ok = ffmpeg_version.is_some() && ffprobe_version.is_some();
    ToolStatus {
        ffmpeg_path: ffmpeg.map(|p| p.display().to_string()),
        ffprobe_path: ffprobe.map(|p| p.display().to_string()),
        ffmpeg_version,
        ffprobe_version,
        has_libx264: encoders.contains(" libx264 "),
        has_videotoolbox: encoders.contains(" h264_videotoolbox "),
        has_hevc_videotoolbox: encoders.contains(" hevc_videotoolbox "),
        ok,
        message: if ok {
            "FFmpeg and FFprobe are available.".into()
        } else {
            format!("FFmpeg/FFprobe missing or not runnable. Install with `{INSTALL_HINT}` or set paths.")
        },
    }
}

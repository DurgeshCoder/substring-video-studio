//! Locates ffmpeg/ffprobe. Build 1 uses system binaries (Homebrew) found by an
//! explicit settings path, PATH, or well-known macOS locations, and verifies them
//! by running `-version`. Arguments are always passed as arrays, never via a shell.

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

const CANDIDATE_DIRS: &[&str] = &["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"];

fn find_binary(name: &str, explicit: Option<&str>) -> Option<PathBuf> {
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
    CANDIDATE_DIRS.iter().map(|d| Path::new(d).join(name)).find(|c| c.is_file())
}

fn version_line(bin: &Path) -> Option<String> {
    let out = Command::new(bin).arg("-version").output().ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout).lines().next().map(|s| s.to_string())
}

pub fn resolve(ffmpeg_override: Option<&str>, ffprobe_override: Option<&str>) -> AppResult<Tools> {
    let ffmpeg = find_binary("ffmpeg", ffmpeg_override).ok_or_else(|| {
        AppError::ToolMissing("ffmpeg not found. Install it (brew install ffmpeg) or set its path in Settings › Tools.".into())
    })?;
    let ffprobe = find_binary("ffprobe", ffprobe_override).ok_or_else(|| {
        AppError::ToolMissing("ffprobe not found. Install it (brew install ffmpeg) or set its path in Settings › Tools.".into())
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
        .and_then(|b| Command::new(b).args(["-hide_banner", "-encoders"]).output().ok())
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
            "FFmpeg/FFprobe missing or not runnable. Install with `brew install ffmpeg` or set paths.".into()
        },
    }
}

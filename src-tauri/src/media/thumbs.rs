//! Filmstrip sprite (one JPEG per asset) for the timeline and media bin, and a
//! stream-copy MP4 preview proxy for containers the WebView cannot play (MKV).

use crate::error::{AppError, AppResult};
use crate::media::probe::MediaInfo;
use crate::tools::Tools;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::Command;

pub const THUMB_H: i64 = 72;
pub const COLS: i64 = 10;
pub const MAX_THUMBS: i64 = 120;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Filmstrip {
    pub path: String,
    pub interval_us: i64,
    pub count: i64,
    pub cols: i64,
    pub tile_w: i64,
    pub tile_h: i64,
}

pub fn plan(info: &MediaInfo) -> (i64, i64, i64) {
    let dur_s = info.duration_us as f64 / 1e6;
    let interval = (dur_s / MAX_THUMBS as f64).max(2.0).ceil();
    let count = ((dur_s / interval).ceil() as i64).clamp(1, MAX_THUMBS);
    let aspect = if info.height > 0 {
        info.width as f64 / info.height as f64
    } else {
        16.0 / 9.0
    };
    let tile_w = ((THUMB_H as f64 * aspect / 2.0).round() as i64) * 2;
    ((interval * 1e6) as i64, count, tile_w)
}

pub fn make_filmstrip(tools: &Tools, src: &Path, info: &MediaInfo, out: &Path) -> AppResult<Filmstrip> {
    let (interval_us, count, tile_w) = plan(info);
    let rows = (count + COLS - 1) / COLS;
    let vf = format!(
        "fps=1/{},scale={}:{}:force_original_aspect_ratio=decrease,pad={}:{}:(ow-iw)/2:(oh-ih)/2,tile={}x{}",
        interval_us as f64 / 1e6,
        tile_w,
        THUMB_H,
        tile_w,
        THUMB_H,
        COLS,
        rows
    );
    let status = Command::new(&tools.ffmpeg)
        .args(["-v", "error", "-y", "-skip_frame", "nokey", "-i"])
        .arg(src)
        .args(["-vf", &vf, "-frames:v", "1", "-q:v", "5"])
        .arg(out)
        .output()
        .map_err(|e| AppError::ToolFailed(format!("ffmpeg filmstrip: {e}")))?;
    if !status.status.success() {
        return Err(AppError::ToolFailed(format!(
            "Filmstrip failed: {}",
            String::from_utf8_lossy(&status.stderr).trim()
        )));
    }
    Ok(Filmstrip {
        path: out.display().to_string(),
        interval_us,
        count,
        cols: COLS,
        tile_w,
        tile_h: THUMB_H,
    })
}

/// Lossless remux to MP4 for preview only; export always reads the original.
pub fn make_preview_proxy(tools: &Tools, src: &Path, out: &Path) -> AppResult<()> {
    let o = Command::new(&tools.ffmpeg)
        .args(["-v", "error", "-y", "-i"])
        .arg(src)
        .args(["-map", "0:v:0", "-map", "0:a?", "-c", "copy", "-movflags", "+faststart"])
        .arg(out)
        .output()
        .map_err(|e| AppError::ToolFailed(format!("ffmpeg remux: {e}")))?;
    if !o.status.success() {
        return Err(AppError::ToolFailed(format!(
            "Preview proxy failed: {}",
            String::from_utf8_lossy(&o.stderr).trim()
        )));
    }
    Ok(())
}

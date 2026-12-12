//! Tile-based screen change detection. Whole-frame averages missed silent typing
//! in part 12.3 (PRD §16.1), so change is measured per tile with the webcam masked.

use crate::error::{AppError, AppResult};
use crate::tools::Tools;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};

pub const FW: usize = 480;
pub const FH: usize = 270;
pub const TILE: usize = 30;
pub const PIXEL_DIFF: u8 = 25;
pub const MIN_CHANGED_PIXELS: usize = 6;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NormRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

fn masked(tx: usize, ty: usize, masks: &[NormRect]) -> bool {
    let cx = (tx * TILE + TILE / 2) as f64 / FW as f64;
    let cy = (ty * TILE + TILE / 2) as f64 / FH as f64;
    masks.iter().any(|m| cx >= m.x && cx < m.x + m.w && cy >= m.y && cy < m.y + m.h)
}

/// Number of changed (unmasked) tiles between two gray frames of FW×FH.
pub fn changed_tiles(prev: &[u8], cur: &[u8], masks: &[NormRect]) -> usize {
    let (cols, rows) = (FW / TILE, FH / TILE);
    let mut changed = 0;
    for ty in 0..rows {
        for tx in 0..cols {
            if masked(tx, ty, masks) {
                continue;
            }
            let mut n = 0;
            'tile: for y in ty * TILE..(ty + 1) * TILE {
                let row = y * FW;
                for x in tx * TILE..(tx + 1) * TILE {
                    if prev[row + x].abs_diff(cur[row + x]) > PIXEL_DIFF {
                        n += 1;
                        if n >= MIN_CHANGED_PIXELS {
                            break 'tile;
                        }
                    }
                }
            }
            if n >= MIN_CHANGED_PIXELS {
                changed += 1;
            }
        }
    }
    changed
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ScreenActivity {
    pub frames: usize,
    pub max_changed_tiles: usize,
    pub active_pairs: usize,
    pub active: bool,
}

/// Samples [start, start+dur) at 2 fps and reports tile changes.
pub fn scan_region(tools: &Tools, path: &Path, start_us: i64, dur_us: i64, masks: &[NormRect]) -> AppResult<ScreenActivity> {
    let mut child = Command::new(&tools.ffmpeg)
        .args([
            "-v",
            "error",
            "-nostdin",
            "-ss",
            &format!("{:.3}", start_us as f64 / 1e6),
            "-t",
            &format!("{:.3}", dur_us as f64 / 1e6),
            "-i",
        ])
        .arg(path)
        .args(["-an", "-vf", &format!("fps=2,scale={FW}:{FH},format=gray"), "-f", "rawvideo", "-"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| AppError::ToolFailed(format!("ffmpeg screen scan: {e}")))?;
    let mut out = child.stdout.take().ok_or_else(|| AppError::ToolFailed("no stdout".into()))?;
    let frame_len = FW * FH;
    let mut prev: Option<Vec<u8>> = None;
    let mut cur = vec![0u8; frame_len];
    let mut act = ScreenActivity {
        frames: 0,
        max_changed_tiles: 0,
        active_pairs: 0,
        active: false,
    };
    while out.read_exact(&mut cur).is_ok() {
        act.frames += 1;
        if let Some(p) = &prev {
            let c = changed_tiles(p, &cur, masks);
            act.max_changed_tiles = act.max_changed_tiles.max(c);
            if c > 0 {
                act.active_pairs += 1;
            }
        }
        prev = Some(cur.clone());
    }
    let _ = child.wait();
    act.active = act.active_pairs > 0;
    Ok(act)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_single_small_change_in_one_tile() {
        let a = vec![20u8; FW * FH];
        let mut b = a.clone();
        // A "character" of 3x4 bright pixels near the top-left area (code region).
        for y in 50..54 {
            for x in 100..103 {
                b[y * FW + x] = 200;
            }
        }
        assert_eq!(changed_tiles(&a, &b, &[]), 1);
    }

    #[test]
    fn ignores_tiny_cursor_blink() {
        let a = vec![20u8; FW * FH];
        let mut b = a.clone();
        for y in 50..54 {
            b[y * FW + 100] = 200; // 1x4 px caret
        }
        assert_eq!(changed_tiles(&a, &b, &[]), 0);
    }

    #[test]
    fn masks_webcam_region() {
        let a = vec![20u8; FW * FH];
        let mut b = a.clone();
        for y in 200..260 {
            for x in 400..470 {
                b[y * FW + x] = 200;
            }
        }
        let cam = NormRect {
            x: 0.78,
            y: 0.68,
            w: 0.22,
            h: 0.32,
        };
        assert!(changed_tiles(&a, &b, &[]) > 0);
        assert_eq!(changed_tiles(&a, &b, &[cam]), 0);
    }
}

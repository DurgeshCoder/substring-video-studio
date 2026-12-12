//! Streaming loudness analysis of the teaching audio track. Thresholds are
//! derived from each file's measured noise floor, never a fixed dBFS value.

use crate::error::{AppError, AppResult};
use crate::tools::Tools;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};

pub const SAMPLE_RATE: usize = 16_000;
pub const WINDOW_US: i64 = 50_000;
pub const WINDOW_SAMPLES: usize = SAMPLE_RATE / 20; // 50 ms
pub const PEAK_SAMPLES: usize = SAMPLE_RATE / 50; // 20 ms waveform bins
pub const SILENT_DB: f32 = -120.0;

pub struct AudioScan {
    /// RMS level per 50 ms window, dBFS.
    pub window_db: Vec<f32>,
    /// Peak level per 20 ms bin, 0–255 (waveform).
    pub peaks: Vec<u8>,
}

/// Accumulates RMS windows and waveform peaks from mono s16 samples.
#[derive(Default)]
pub struct Accumulator {
    sum_sq: f64,
    n: usize,
    peak: i32,
    pn: usize,
    pub window_db: Vec<f32>,
    pub peaks: Vec<u8>,
}

impl Accumulator {
    pub fn push(&mut self, s: i16) {
        let v = s as f64 / 32768.0;
        self.sum_sq += v * v;
        self.n += 1;
        if self.n == WINDOW_SAMPLES {
            self.flush_window();
        }
        self.peak = self.peak.max((s as i32).abs());
        self.pn += 1;
        if self.pn == PEAK_SAMPLES {
            self.flush_peak();
        }
    }
    fn flush_window(&mut self) {
        let rms = (self.sum_sq / self.n.max(1) as f64).sqrt();
        self.window_db
            .push(if rms > 0.0 { (20.0 * rms.log10()) as f32 } else { SILENT_DB }.max(SILENT_DB));
        self.sum_sq = 0.0;
        self.n = 0;
    }
    fn flush_peak(&mut self) {
        // Perceptual-ish scaling: sqrt of linear peak.
        let lin = self.peak as f64 / 32768.0;
        self.peaks.push((lin.sqrt() * 255.0).round().clamp(0.0, 255.0) as u8);
        self.peak = 0;
        self.pn = 0;
    }
    pub fn finish(mut self) -> AudioScan {
        if self.n > WINDOW_SAMPLES / 2 {
            self.flush_window();
        }
        if self.pn > 0 {
            self.flush_peak();
        }
        AudioScan {
            window_db: self.window_db,
            peaks: self.peaks,
        }
    }
}

pub fn scan(tools: &Tools, path: &Path, audio_index: usize, cancel: &dyn Fn() -> bool) -> AppResult<AudioScan> {
    let mut child = Command::new(&tools.ffmpeg)
        .args(["-v", "error", "-nostdin", "-i"])
        .arg(path)
        .args([
            "-map",
            &format!("0:a:{audio_index}"),
            "-ac",
            "1",
            "-ar",
            &SAMPLE_RATE.to_string(),
            "-f",
            "s16le",
            "-",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| AppError::ToolFailed(format!("ffmpeg audio scan: {e}")))?;
    let mut out = child.stdout.take().ok_or_else(|| AppError::ToolFailed("no stdout".into()))?;
    let mut acc = Accumulator::default();
    let mut buf = vec![0u8; 64 * 1024];
    let mut carry: Option<u8> = None;
    loop {
        if cancel() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(AppError::Cancelled);
        }
        let n = out.read(&mut buf)?;
        if n == 0 {
            break;
        }
        let mut i = 0;
        if let Some(lo) = carry.take() {
            acc.push(i16::from_le_bytes([lo, buf[0]]));
            i = 1;
        }
        while i + 1 < n {
            acc.push(i16::from_le_bytes([buf[i], buf[i + 1]]));
            i += 2;
        }
        if i < n {
            carry = Some(buf[i]);
        }
    }
    let status = child.wait()?;
    if !status.success() {
        return Err(AppError::ToolFailed("Audio decode failed".into()));
    }
    Ok(acc.finish())
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LevelStats {
    pub noise_floor_db: f32,
    pub speech_db: f32,
    pub threshold_db: f32,
    /// False when speech and floor are too close to separate reliably.
    pub reliable: bool,
}

fn percentile(sorted: &[f32], p: f64) -> f32 {
    if sorted.is_empty() {
        return SILENT_DB;
    }
    let i = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[i]
}

/// Floor = 10th percentile, speech = 90th percentile, threshold = floor + offset
/// clamped at least 6 dB below the speech level.
/// Speech is expected within this range of the 90th-percentile level.
pub const SPEECH_RANGE_DB: f32 = 26.0;

pub fn level_stats(window_db: &[f32], offset_db: f32) -> LevelStats {
    let mut s: Vec<f32> = window_db.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let floor = percentile(&s, 0.10);
    let speech = percentile(&s, 0.90);
    // Above the measured floor, but also no more than SPEECH_RANGE_DB below the
    // speaker's own level: breaths, chair and mic handling between "record" and
    // the first word are not speech. Never closer than 6 dB to the speech level.
    let threshold = (floor + offset_db).max(speech - SPEECH_RANGE_DB).min(speech - 6.0);
    LevelStats {
        noise_floor_db: floor,
        speech_db: speech,
        threshold_db: threshold,
        reliable: speech - floor >= 10.0,
    }
}

/// Per-window "sustained speech" mask: a window counts only if it is above
/// threshold inside a run of `min_windows` windows of which at least `frac`
/// are active. Short transients (key clicks, mouse, desk taps) do not count.
pub fn speech_mask(window_db: &[f32], threshold_db: f32, min_windows: usize, frac: f64) -> Vec<bool> {
    let n = window_db.len();
    let m = min_windows.max(1);
    let active: Vec<bool> = window_db.iter().map(|&d| d > threshold_db).collect();
    let mut mask = vec![false; n];
    if n < m {
        return mask;
    }
    let need = ((m as f64) * frac).ceil() as usize;
    let mut count = active[..m].iter().filter(|&&x| x).count();
    for i in 0..=n - m {
        if i > 0 {
            count = count + active[i + m - 1] as usize - active[i - 1] as usize;
        }
        if count >= need {
            for k in i..i + m {
                mask[k] |= active[k];
            }
        }
    }
    mask
}

/// First/last index of sustained activity: a run of `min_windows` windows in
/// which at least `frac` are above threshold, starting/ending on an active window.
/// Returns half-open window range [first, last_end).
pub fn speech_window_bounds(window_db: &[f32], threshold_db: f32, min_windows: usize, frac: f64) -> Option<(usize, usize)> {
    let n = window_db.len();
    let min_windows = min_windows.max(1);
    if n < min_windows {
        return None;
    }
    let active: Vec<bool> = window_db.iter().map(|&d| d > threshold_db).collect();
    let need = ((min_windows as f64) * frac).ceil() as usize;
    let count = |a: usize, b: usize| active[a..b].iter().filter(|&&x| x).count();
    let first = (0..=n - min_windows).find(|&i| active[i] && count(i, i + min_windows) >= need)?;
    let last = (min_windows..=n)
        .rev()
        .find(|&e| active[e - 1] && count(e - min_windows, e) >= need)?;
    (last > first).then_some((first, last))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn windows(spec: &[(usize, f32)]) -> Vec<f32> {
        spec.iter().flat_map(|&(n, db)| std::iter::repeat_n(db, n)).collect()
    }

    #[test]
    fn floor_relative_threshold_handles_high_noise_floor() {
        // Floor near -35 dBFS like sample 12.1; speech around -25.
        let w = windows(&[(60, -36.0), (400, -25.0)]);
        let st = level_stats(&w, 8.0);
        assert!((st.noise_floor_db - -36.0).abs() < 0.01);
        assert!(st.threshold_db <= st.speech_db - 6.0);
        assert!(st.reliable, "11 dB gap is enough");
        let close = level_stats(&windows(&[(60, -36.0), (400, -28.0)]), 8.0);
        assert!(!close.reliable, "10 dB gap required for reliable detection");
    }

    #[test]
    fn finds_sustained_speech_and_ignores_short_blip() {
        // 0-0.7 s silence, 0.1 s blip, 0.4 s silence, then speech; trailing silence.
        let w = windows(&[(14, -70.0), (2, -28.0), (8, -60.0), (200, -25.0), (60, -80.0)]);
        let (a, b) = speech_window_bounds(&w, -45.0, 6, 0.8).unwrap();
        assert_eq!(a, 24, "blip of 2 windows must not count as onset");
        assert_eq!(b, 224);
    }

    #[test]
    fn tolerates_dips_inside_speech() {
        let mut w = windows(&[(10, -70.0)]);
        for i in 0..100 {
            w.push(if i % 7 == 3 { -50.0 } else { -25.0 });
        }
        w.extend(windows(&[(10, -70.0)]));
        let (a, b) = speech_window_bounds(&w, -45.0, 6, 0.8).unwrap();
        assert_eq!(a, 10);
        assert_eq!(b, 110);
    }

    #[test]
    fn no_speech_returns_none() {
        let w = windows(&[(100, -70.0)]);
        assert!(speech_window_bounds(&w, -45.0, 6, 0.8).is_none());
    }

    #[test]
    fn accumulator_windows_and_peaks() {
        let mut acc = Accumulator::default();
        for _ in 0..WINDOW_SAMPLES * 2 {
            acc.push(16384);
        }
        let s = acc.finish();
        assert_eq!(s.window_db.len(), 2);
        assert!((s.window_db[0] - -6.02).abs() < 0.1);
        assert_eq!(s.peaks.len(), WINDOW_SAMPLES * 2 / PEAK_SAMPLES);
    }

    #[test]
    fn breath_before_speech_is_below_threshold() {
        // Digital silence, then breath/hum at -55 dB, then speech around -25 dB.
        let mut w = vec![-85.0f32; 40];
        w.extend(vec![-55.0; 12]);
        w.extend(vec![-25.0; 300]);
        let lv = level_stats(&w, 8.0);
        assert!(lv.threshold_db > -55.0, "{lv:?}");
        assert!(lv.threshold_db < -30.0, "{lv:?}");
        let (a, _) = speech_window_bounds(&w, lv.threshold_db, 6, 0.8).unwrap();
        assert_eq!(a, 52);
    }
}

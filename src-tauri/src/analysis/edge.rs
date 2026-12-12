//! Start/end silence trim analysis for one part (PRD §6.1, ARCHITECTURE §12.4).
//! Produces evidence and trim proposals; nothing is applied here.

use super::audio::{self, LevelStats, WINDOW_US};
use super::screen::{self, NormRect, ScreenActivity};
use crate::error::AppResult;
use crate::media::probe::MediaInfo;
use crate::settings::{GapSettings, TrimSettings};
use crate::tools::Tools;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const MIN_TRIM_US: i64 = 100_000;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TrimProposal {
    pub kind: String, // "trim_start" | "trim_end"
    pub start_us: i64,
    pub end_us: i64,
    pub needs_review: bool,
    pub reason: String,
    pub screen: Option<ScreenActivity>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EdgeAnalysis {
    pub analysis_version: String,
    pub levels: Option<LevelStats>,
    pub speech_start_us: Option<i64>,
    pub speech_end_us: Option<i64>,
    pub proposals: Vec<TrimProposal>,
    pub notes: Vec<String>,
}

/// Bump when detection changes; projects analyzed with an older version are re-analyzed on open.
/// 1.1: speech threshold also bounded relative to the speech level (breath/hum not speech).
/// 1.2: mid-part silent gap suggestions.
pub const ANALYSIS_VERSION: &str = "edge-1.2";

/// Pure decision step from measured windows (unit-testable without ffmpeg).
pub type Proposal = (Option<LevelStats>, Option<(i64, i64)>, Vec<TrimProposal>, Vec<String>);

pub fn propose(window_db: &[f32], duration_us: i64, s: &TrimSettings) -> Proposal {
    let mut notes = Vec::new();
    if window_db.is_empty() {
        notes.push("No audio samples: part kept whole.".into());
        return (None, None, vec![], notes);
    }
    let lv = audio::level_stats(window_db, s.threshold_offset_db);
    // No level contrast (or near-digital silence everywhere): cannot locate speech.
    if lv.speech_db - lv.noise_floor_db < 3.0 || lv.speech_db < -60.0 {
        notes.push("No audible speech contrast detected: part kept whole for review.".into());
        return (Some(lv), None, vec![], notes);
    }
    let min_windows = ((s.min_speech_ms as i64 * 1000) / WINDOW_US).max(1) as usize;
    let Some((a, b)) = audio::speech_window_bounds(window_db, lv.threshold_db, min_windows, 0.8) else {
        notes.push("No sustained speech detected: part kept whole for review.".into());
        return (Some(lv), None, vec![], notes);
    };
    let speech_start = a as i64 * WINDOW_US;
    let speech_end = (b as i64 * WINDOW_US).min(duration_us);
    let mut out = Vec::new();
    let unreliable = !lv.reliable;
    if unreliable {
        notes.push(format!(
            "Speech ({:.1} dB) is close to the noise floor ({:.1} dB): trims need review.",
            lv.speech_db, lv.noise_floor_db
        ));
    }
    let keep_from = (speech_start - s.lead_in_ms as i64 * 1000).max(0);
    if keep_from >= MIN_TRIM_US {
        out.push(TrimProposal {
            kind: "trim_start".into(),
            start_us: 0,
            end_us: keep_from,
            needs_review: unreliable,
            reason: format!(
                "Silence before first speech at {:.2} s (threshold {:.1} dB, floor {:.1} dB); keeps {:.2} s lead-in",
                speech_start as f64 / 1e6,
                lv.threshold_db,
                lv.noise_floor_db,
                s.lead_in_ms as f64 / 1000.0
            ),
            screen: None,
        });
    }
    let keep_to = (speech_end + s.tail_ms as i64 * 1000).min(duration_us);
    if duration_us - keep_to >= MIN_TRIM_US {
        out.push(TrimProposal {
            kind: "trim_end".into(),
            start_us: keep_to,
            end_us: duration_us,
            needs_review: unreliable,
            reason: format!(
                "Silence after last speech at {:.2} s; keeps {:.2} s tail",
                speech_end as f64 / 1e6,
                s.tail_ms as f64 / 1000.0
            ),
            screen: None,
        });
    }
    (Some(lv), Some((speech_start, speech_end)), out, notes)
}

/// Most gap suggestions produced per part (each needs a screen scan).
pub const MAX_GAPS_PER_PART: usize = 400;

/// Mid-part gaps with no sustained speech for at least `min_ms` (+ padding on
/// both sides), between the first and last speech. Key clicks and other short
/// transients do not break a gap; any sustained voice does. Always review-only.
pub fn propose_gaps(window_db: &[f32], threshold_db: f32, min_windows: usize, bounds: (i64, i64), g: &GapSettings) -> Vec<TrimProposal> {
    if !g.detect || window_db.is_empty() {
        return vec![];
    }
    let mask = audio::speech_mask(window_db, threshold_db, min_windows, 0.8);
    let pad = g.pad_ms as i64 * 1000;
    let min_len = g.min_ms as i64 * 1000 + 2 * pad;
    let first = (bounds.0 / WINDOW_US) as usize;
    let last = ((bounds.1 / WINDOW_US) as usize).min(mask.len());
    let mut out = Vec::new();
    let mut i = first;
    while i < last && out.len() < MAX_GAPS_PER_PART {
        if mask[i] {
            i += 1;
            continue;
        }
        let start = i;
        while i < last && !mask[i] {
            i += 1;
        }
        if i >= last {
            break; // trailing silence belongs to the end trim
        }
        let (a, b) = (start as i64 * WINDOW_US, i as i64 * WINDOW_US);
        if b - a >= min_len {
            out.push(TrimProposal {
                kind: "silent_gap".into(),
                start_us: a + pad,
                end_us: b - pad,
                needs_review: true,
                reason: format!(
                    "No speech for {:.1} s (keeps {:.2} s around the words)",
                    (b - a) as f64 / 1e6,
                    pad as f64 / 1e6
                ),
                screen: None,
            });
        }
    }
    out
}

pub fn analyze(
    tools: &Tools,
    path: &Path,
    info: &MediaInfo,
    s: &TrimSettings,
    gaps: &GapSettings,
    masks: &[NormRect],
    cancel: &dyn Fn() -> bool,
) -> AppResult<(EdgeAnalysis, Vec<u8>)> {
    let Some(track) = info.audio.get(s.teaching_audio_index.min(info.audio.len().saturating_sub(1))) else {
        return Ok((
            EdgeAnalysis {
                analysis_version: ANALYSIS_VERSION.into(),
                levels: None,
                speech_start_us: None,
                speech_end_us: None,
                proposals: vec![],
                notes: vec!["This file has no audio track — trims cannot be detected; the part is kept whole.".into()],
            },
            vec![],
        ));
    };
    let scan = audio::scan(tools, path, track.audio_index, cancel)?;
    let (levels, bounds, mut proposals, notes) = propose(&scan.window_db, info.duration_us, s);
    if let (Some(lv), Some(b)) = (&levels, bounds) {
        let min_windows = ((s.min_speech_ms as i64 * 1000) / WINDOW_US).max(1) as usize;
        proposals.extend(propose_gaps(&scan.window_db, lv.threshold_db, min_windows, b, gaps));
    }
    for p in proposals.iter_mut() {
        if cancel() {
            return Err(crate::error::AppError::Cancelled);
        }
        let act = screen::scan_region(tools, path, p.start_us, p.end_us - p.start_us, masks)?;
        if p.kind == "silent_gap" {
            p.reason = if act.active {
                format!("{} — screen is changing (likely silent typing or screen work)", p.reason)
            } else {
                format!("{} — screen static (pause)", p.reason)
            };
        } else if act.active {
            p.needs_review = true;
            p.reason.push_str(&format!(
                ". Review: screen activity in trimmed region ({} changed tiles max)",
                act.max_changed_tiles
            ));
        }
        p.screen = Some(act);
    }
    Ok((
        EdgeAnalysis {
            analysis_version: ANALYSIS_VERSION.into(),
            levels,
            speech_start_us: bounds.map(|b| b.0),
            speech_end_us: bounds.map(|b| b.1),
            proposals,
            notes,
        },
        scan.peaks,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(spec: &[(usize, f32)]) -> Vec<f32> {
        spec.iter().flat_map(|&(n, db)| std::iter::repeat_n(db, n)).collect()
    }

    #[test]
    fn proposes_start_and_end_trims_with_padding() {
        // 5 s silence, 20 s speech, 4 s silence (acceptance fixture shape).
        let win = w(&[(100, -75.0), (400, -24.0), (80, -75.0)]);
        let dur = 580 * WINDOW_US;
        let (lv, b, p, _) = propose(&win, dur, &TrimSettings::default());
        assert!(lv.unwrap().reliable);
        assert_eq!(b, Some((5_000_000, 25_000_000)));
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].kind, "trim_start");
        assert_eq!(p[0].end_us, 5_000_000 - 400_000);
        assert_eq!(p[1].start_us, 25_000_000 + 800_000);
        assert!(!p[0].needs_review);
    }

    #[test]
    fn never_trims_into_speech() {
        // Too little silence to measure a floor: the part must be kept whole.
        let win = w(&[(4, -75.0), (300, -24.0)]);
        let (_, b, p, _) = propose(&win, 304 * WINDOW_US, &TrimSettings::default());
        assert!(b.is_none() && p.is_empty());
        // Enough silence to measure: 0.2 s lead silence minus 0.4 s lead-in -> no start trim.
        let win = w(&[(4, -75.0), (300, -24.0), (60, -75.0)]);
        let (_, b, p, _) = propose(&win, 364 * WINDOW_US, &TrimSettings::default());
        let (start, end) = b.unwrap();
        for t in &p {
            assert!(t.end_us <= start || t.start_us >= end);
        }
        assert!(p.iter().all(|t| t.kind != "trim_start"));
    }

    #[test]
    fn silent_part_is_kept_whole() {
        let win = w(&[(200, -80.0)]);
        let (_, b, p, notes) = propose(&win, 200 * WINDOW_US, &TrimSettings::default());
        assert!(b.is_none() && p.is_empty());
        assert!(!notes.is_empty());
    }

    #[test]
    fn noisy_recording_requires_review() {
        let win = w(&[(60, -36.0), (300, -30.0), (60, -36.0)]);
        let (_, _, p, _) = propose(&win, 420 * WINDOW_US, &TrimSettings::default());
        assert!(p.iter().all(|t| t.needs_review));
    }

    #[test]
    fn silent_gaps_ignore_key_clicks_and_keep_padding() {
        // 2 s speech, 5 s silence with single-window key clicks, 2 s speech, 1.5 s silence, 2 s speech.
        let mut db = vec![-25.0f32; 40];
        for k in 0..100 {
            db.push(if k % 7 == 3 { -30.0 } else { -70.0 });
        }
        db.extend(vec![-25.0; 40]);
        db.extend(vec![-70.0; 30]);
        db.extend(vec![-25.0; 40]);
        let g = GapSettings::default();
        let gaps = propose_gaps(&db, -47.0, 6, (0, db.len() as i64 * WINDOW_US), &g);
        assert_eq!(gaps.len(), 1, "{gaps:?}");
        let p = &gaps[0];
        assert_eq!(p.kind, "silent_gap");
        assert!(p.needs_review);
        assert_eq!(p.start_us, 2_000_000 + 300_000);
        assert_eq!(p.end_us, 7_000_000 - 300_000);
        // Detection off → nothing.
        let off = GapSettings { detect: false, ..g };
        assert!(propose_gaps(&db, -47.0, 6, (0, db.len() as i64 * WINDOW_US), &off).is_empty());
    }
}

//! Application settings (FR-27), stored as one validated JSON document.

use crate::analysis::screen::NormRect;
use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct GeneralSettings {
    pub theme: String,
    pub ui_scale: f64,
    pub autosave_secs: u32,
}
impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            ui_scale: 1.0,
            autosave_secs: 5,
        }
    }
}

/// Mid-part silent gaps (no speech for a while, e.g. silent typing). Always
/// suggestions in Safe Review; the creator approves each one (PRD FR-29).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct GapSettings {
    pub detect: bool,
    /// Minimum silence (between sustained speech) to suggest, ms.
    pub min_ms: u32,
    /// Kept after the last word and before the next word, ms.
    pub pad_ms: u32,
    /// What approving does: "cut" (remove) or "speed" (play faster). "auto" is
    /// reserved for Qualified Auto and refused until qualification exists.
    pub action: String,
    pub speed: f64,
}
impl Default for GapSettings {
    fn default() -> Self {
        Self {
            detect: true,
            min_ms: 3000,
            pad_ms: 300,
            action: "cut".into(),
            speed: 4.0,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct EditingSettings {
    pub fade_in_ms: u32,
    pub fade_out_ms: u32,
    pub join_kind: String,
    pub join_ms: u32,
    /// Target last-word → first-word pause at joins (0 = off).
    pub join_pause_ms: u32,
    pub snapping: bool,
    pub default_font: String,
}
impl Default for EditingSettings {
    fn default() -> Self {
        Self {
            fade_in_ms: 1000,
            fade_out_ms: 1000,
            join_kind: "crossfade".into(),
            join_ms: 400,
            join_pause_ms: 700,
            snapping: true,
            default_font: "Inter".into(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct TrimSettings {
    pub lead_in_ms: u32,
    pub tail_ms: u32,
    pub min_speech_ms: u32,
    pub threshold_offset_db: f32,
    pub teaching_audio_index: usize,
    /// Regions ignored by screen-activity checks (webcam overlays).
    pub webcam_masks: Vec<NormRect>,
}
impl Default for TrimSettings {
    fn default() -> Self {
        Self {
            lead_in_ms: 400,
            tail_ms: 800,
            min_speech_ms: 300,
            threshold_offset_db: 8.0,
            teaching_audio_index: 0,
            // Observed webcam positions: bottom-left and bottom-right corners.
            webcam_masks: vec![
                NormRect {
                    x: 0.0,
                    y: 0.6,
                    w: 0.24,
                    h: 0.4,
                },
                NormRect {
                    x: 0.76,
                    y: 0.6,
                    w: 0.24,
                    h: 0.4,
                },
            ],
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ExportDefaults {
    pub default_dir: Option<String>,
    pub default_preset_id: Option<String>,
    pub validate_full_decode: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ToolSettings {
    pub ffmpeg_path: Option<String>,
    pub ffprobe_path: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    #[serde(default)]
    pub gaps: GapSettings,
    pub general: GeneralSettings,
    pub editing: EditingSettings,
    pub trim: TrimSettings,
    pub export: ExportDefaults,
    pub tools: ToolSettings,
}

impl Settings {
    pub fn validate(&self) -> AppResult<()> {
        let e = |m: &str| Err(AppError::Invalid(m.into()));
        if !(0.8..=1.4).contains(&self.general.ui_scale) {
            return e("UI scale must be 80–140%");
        }
        if self.editing.fade_in_ms > 5000 || self.editing.fade_out_ms > 5000 {
            return e("Fades must be 0–5 s");
        }
        if self.editing.join_ms > 2000 || !["crossfade", "dip", "zoom", "blur", "cut"].contains(&self.editing.join_kind.as_str()) {
            return e("Join transition must be crossfade/dip/zoom/blur/cut, 0–2 s");
        }
        if self.trim.lead_in_ms > 3000 || self.trim.tail_ms > 5000 || !(50..=2000).contains(&self.trim.min_speech_ms) {
            return e("Trim padding out of range");
        }
        if !(2.0..=20.0).contains(&self.trim.threshold_offset_db) {
            return e("Threshold offset must be 2–20 dB");
        }
        let g = &self.gaps;
        if g.action == "auto" {
            return e("Auto cut needs measured qualification (Qualified Auto, later build); use cut or speed-up via Review");
        }
        if !["cut", "speed"].contains(&g.action.as_str()) {
            return e("Gap action must be cut or speed");
        }
        if !(1000..=30000).contains(&g.min_ms) || !(100..=1000).contains(&g.pad_ms) || !(1.5..=8.0).contains(&g.speed) {
            return e("Gap settings out of range (min 1–30 s, padding 0.1–1 s, speed 1.5–8×)");
        }
        for m in &self.trim.webcam_masks {
            if m.w <= 0.0 || m.h <= 0.0 || m.x < 0.0 || m.y < 0.0 || m.x + m.w > 1.0001 || m.y + m.h > 1.0001 {
                return e("Webcam mask must lie inside the frame");
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid_and_partial_json_fills_defaults() {
        Settings::default().validate().unwrap();
        let s: Settings = serde_json::from_str(r#"{"editing":{"joinMs":300}}"#).unwrap();
        assert_eq!(s.editing.join_ms, 300);
        assert_eq!(s.editing.fade_in_ms, 1000);
        assert_eq!(s.trim.lead_in_ms, 400);
    }

    #[test]
    fn rejects_bad_values() {
        let mut s = Settings::default();
        s.editing.join_kind = "spin".into();
        assert!(s.validate().is_err());
    }
}

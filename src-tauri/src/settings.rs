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

/// Local speech-to-text (whisper.cpp CLI). Nothing leaves the machine.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct TranscriptionSettings {
    /// auto | en | hi
    pub language: String,
    /// Explicit whisper-cli path; None = PATH / Homebrew.
    pub whisper_path: Option<String>,
    /// Explicit ggml model file; None = newest multilingual model in the app's models folder.
    pub model_path: Option<String>,
    /// Technical terms passed as the initial prompt so they are spelled correctly.
    pub vocabulary: String,
    pub threads: u32,
    /// Words treated as filler sounds (review-only suggestions). Not "aa": in Hindi it means "come".
    pub filler_words: Vec<String>,
}

impl Default for TranscriptionSettings {
    fn default() -> Self {
        Self {
            language: "auto".into(),
            whisper_path: None,
            model_path: None,
            vocabulary: "Java, Spring Boot, BeanFactory, ApplicationContext, Kubernetes, PostgreSQL, JavaScript, TypeScript, React, Node.js, API, JSON, SQL, Docker, Git, IntelliJ, VS Code".into(),
            threads: 6,
            filler_words: ["um", "umm", "uh", "uhh", "hmm", "erm", "aaa", "ah"].map(String::from).to_vec(),
        }
    }
}

/// Optional cloud/local LLM provider. Keys live in the OS keychain, never here.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct AiSettings {
    /// none | anthropic | openai | gemini | ollama
    pub provider: String,
    pub model: String,
    /// Ollama (or OpenAI-compatible) base URL.
    pub base_url: String,
    /// Explicit consent to send transcript text (never audio/video) to a cloud provider.
    pub allow_cloud: bool,
    /// Hard cap on the estimated cost of one AI run, USD.
    pub max_cost_usd: f64,
    pub timeout_secs: u32,
}

impl Default for AiSettings {
    fn default() -> Self {
        Self {
            provider: "none".into(),
            model: String::new(),
            base_url: "http://localhost:11434".into(),
            allow_cloud: false,
            max_cost_usd: 1.0,
            timeout_secs: 120,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    #[serde(default)]
    pub gaps: GapSettings,
    pub transcription: TranscriptionSettings,
    pub ai: AiSettings,
    pub general: GeneralSettings,
    pub editing: EditingSettings,
    pub trim: TrimSettings,
    pub export: ExportDefaults,
    pub tools: ToolSettings,
}

impl Settings {
    pub fn validate(&self) -> AppResult<()> {
        let e = |m: &str| Err(AppError::Invalid(m.into()));
        if !(0.7..=1.5).contains(&self.general.ui_scale) {
            return e("Interface zoom must be 70–150%");
        }
        if !["dark", "light", "system"].contains(&self.general.theme.as_str()) {
            return e("Theme must be dark, light or system");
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
        let t = &self.transcription;
        if !["auto", "en", "hi"].contains(&t.language.as_str()) {
            return e("Transcription language must be auto, en or hi");
        }
        if !(1..=32).contains(&t.threads) || t.vocabulary.chars().count() > 1000 || t.filler_words.len() > 100 {
            return e("Transcription settings out of range (threads 1–32, vocabulary ≤ 1000 characters)");
        }
        let a = &self.ai;
        if !["none", "anthropic", "openai", "gemini", "ollama"].contains(&a.provider.as_str()) {
            return e("Unknown AI provider");
        }
        if !(0.0..=100.0).contains(&a.max_cost_usd) || !(10..=600).contains(&a.timeout_secs) || a.model.len() > 100 {
            return e("AI settings out of range (cost cap 0–100 USD, timeout 10–600 s)");
        }
        if a.provider == "ollama" && !(a.base_url.starts_with("http://localhost") || a.base_url.starts_with("http://127.0.0.1")) {
            return e("Ollama must run on this computer (http://localhost…)");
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

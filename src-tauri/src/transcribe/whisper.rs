//! whisper.cpp CLI adapter. Arguments are arrays (no shell); the prompt is user
//! vocabulary passed as one argument. Runs fully offline.

use super::{Transcript, assemble, words_from_whisper};
use crate::analysis::audio;
use crate::error::{AppError, AppResult};
use crate::settings::TranscriptionSettings;
use crate::tools::Tools;
use serde::Serialize;
use sha2::Digest;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Stdio;

#[cfg(not(windows))]
const CANDIDATES: &[&str] = &["/opt/homebrew/bin/whisper-cli", "/usr/local/bin/whisper-cli"];
#[cfg(windows)]
const CANDIDATES: &[&str] = &[r"C:\whisper\whisper-cli.exe"];

#[cfg(not(windows))]
pub const INSTALL_HINT: &str = "brew install whisper-cpp";
#[cfg(windows)]
pub const INSTALL_HINT: &str = "download whisper.cpp (whisper-cli.exe) and set its path in Settings";

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatus {
    pub ok: bool,
    pub whisper_path: Option<String>,
    pub model_path: Option<String>,
    pub model_name: Option<String>,
    pub models: Vec<String>,
    pub models_dir: String,
    pub word_timing: String,
    pub message: String,
}

pub fn resolve_engine(explicit: Option<&str>) -> Option<PathBuf> {
    if let Some(p) = explicit.filter(|p| !p.is_empty()) {
        return Path::new(p).is_file().then(|| PathBuf::from(p));
    }
    let name = if cfg!(windows) { "whisper-cli.exe" } else { "whisper-cli" };
    if let Some(paths) = std::env::var_os("PATH") {
        for d in std::env::split_paths(&paths) {
            let c = d.join(name);
            if c.is_file() {
                return Some(c);
            }
        }
    }
    CANDIDATES.iter().map(PathBuf::from).find(|p| p.is_file())
}

/// Preference order for automatically chosen multilingual models (best first).
const RANK: &[&str] = &["large-v3-turbo", "large-v3", "large-v2", "medium", "small", "base", "tiny"];

pub fn list_models(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| {
                    let n = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    n.starts_with("ggml-") && n.ends_with(".bin") && !n.contains("silero") && !n.contains("vad")
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// "ggml-large-v3-turbo-q5_0.bin" → "large-v3-turbo".
pub fn model_family(file: &Path) -> String {
    let n = file.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let n = n.strip_prefix("ggml-").unwrap_or(&n);
    let base = n.split("-q").next().unwrap_or(n);
    base.to_string()
}

/// whisper.cpp `-dtw` alignment-head preset for a model family, if it has one.
pub fn dtw_preset(family: &str) -> Option<&'static str> {
    Some(match family {
        "tiny" => "tiny",
        "tiny.en" => "tiny.en",
        "base" => "base",
        "base.en" => "base.en",
        "small" => "small",
        "small.en" => "small.en",
        "medium" => "medium",
        "medium.en" => "medium.en",
        "large-v1" => "large.v1",
        "large-v2" => "large.v2",
        "large-v3" => "large.v3",
        "large-v3-turbo" => "large.v3.turbo",
        _ => return None,
    })
}

pub fn choose_model(s: &TranscriptionSettings, models_dir: &Path) -> Option<PathBuf> {
    if let Some(p) = s.model_path.as_deref().filter(|p| !p.is_empty()) {
        return Path::new(p).is_file().then(|| PathBuf::from(p));
    }
    let models = list_models(models_dir);
    RANK.iter()
        .find_map(|r| models.iter().find(|m| model_family(m) == *r).cloned())
        .or_else(|| models.into_iter().next())
}

pub fn status(s: &TranscriptionSettings, models_dir: &Path) -> EngineStatus {
    let engine = resolve_engine(s.whisper_path.as_deref());
    let model = choose_model(s, models_dir);
    let fam = model.as_deref().map(model_family);
    let timing = if fam.as_deref().and_then(dtw_preset).is_some() {
        "dtw"
    } else {
        "approximate"
    };
    let message = match (&engine, &model) {
        (None, _) => format!("whisper-cli not found. Install it with: {INSTALL_HINT}"),
        (_, None) => format!(
            "No speech model found. Put a ggml model (e.g. ggml-large-v3-turbo-q5_0.bin) in {}",
            models_dir.display()
        ),
        _ => "Ready (runs on this computer)".into(),
    };
    EngineStatus {
        ok: engine.is_some() && model.is_some(),
        whisper_path: engine.map(|p| p.display().to_string()),
        model_name: model
            .as_deref()
            .and_then(|m| m.file_name())
            .map(|n| n.to_string_lossy().to_string()),
        model_path: model.map(|p| p.display().to_string()),
        models: list_models(models_dir)
            .iter()
            .filter_map(|m| m.file_name().map(|n| n.to_string_lossy().to_string()))
            .collect(),
        models_dir: models_dir.display().to_string(),
        word_timing: timing.into(),
        message,
    }
}

/// Cache key: transcripts are reused while the media, model, language and vocabulary are unchanged.
pub fn config_key(asset_id: &str, size_bytes: i64, audio_index: usize, model: &Path, s: &TranscriptionSettings) -> String {
    let mut h = sha2::Sha256::new();
    for part in [
        asset_id,
        &size_bytes.to_string(),
        &audio_index.to_string(),
        &model.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
        &s.language,
        &s.vocabulary,
        "stt-1",
    ] {
        h.update(part.as_bytes());
        h.update([0]);
    }
    format!("{:x}", h.finalize())[..16].to_string()
}

pub struct Job<'a> {
    pub tools: &'a Tools,
    pub engine: &'a Path,
    pub model: &'a Path,
    pub settings: &'a TranscriptionSettings,
    pub source: &'a Path,
    pub audio_index: usize,
    pub asset_id: &'a str,
    pub size_bytes: i64,
    pub work_dir: &'a Path,
    /// Speech threshold for the hallucination guard (from edge analysis), if known.
    pub threshold_db: Option<f32>,
}

/// Extract → measure → recognize → assemble. `progress(stage, fraction)`.
pub fn run(j: &Job, progress: &dyn Fn(&str, f64), cancel: &dyn Fn() -> bool) -> AppResult<Transcript> {
    std::fs::create_dir_all(j.work_dir)?;
    let wav = j.work_dir.join(format!("{}.wav", j.asset_id));
    let base = j.work_dir.join(j.asset_id);
    let json_path = base.with_extension("json");
    let cleanup = || {
        let _ = std::fs::remove_file(&wav);
        let _ = std::fs::remove_file(&json_path);
    };
    let r = (|| {
        progress("Extracting audio", 0.0);
        let st = crate::tools::cmd(&j.tools.ffmpeg)
            .args(["-v", "error", "-nostdin", "-y", "-i"])
            .arg(j.source)
            .args([
                "-map",
                &format!("0:a:{}", j.audio_index),
                "-ac",
                "1",
                "-ar",
                "16000",
                "-c:a",
                "pcm_s16le",
            ])
            .arg(&wav)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|e| AppError::ToolFailed(format!("ffmpeg: {e}")))?;
        if !st.success() {
            return Err(AppError::ToolFailed("Could not extract the audio track".into()));
        }
        if cancel() {
            return Err(AppError::Cancelled);
        }
        progress("Measuring audio", 0.03);
        let scan = audio::scan(j.tools, j.source, j.audio_index, cancel)?;
        let threshold = j.threshold_db.or_else(|| {
            Some(audio::level_stats(&scan.window_db, 8.0))
                .filter(|l| l.reliable)
                .map(|l| l.threshold_db)
        });

        let fam = model_family(j.model);
        let dtw = dtw_preset(&fam);
        let mut cmd = crate::tools::cmd(j.engine);
        cmd.arg("-m").arg(j.model).arg("-f").arg(&wav);
        cmd.args([
            "-l",
            &j.settings.language,
            "-t",
            &j.settings.threads.to_string(),
            "-ojf",
            "-pp",
            "-np",
        ]);
        cmd.arg("-of").arg(&base);
        if let Some(d) = dtw {
            // DTW needs flash attention off (whisper.cpp 1.9.6).
            cmd.args(["-nfa", "-dtw", d]);
        }
        let vocab = j.settings.vocabulary.trim();
        if !vocab.is_empty() {
            cmd.args(["--prompt", vocab]);
        }
        cmd.stdout(Stdio::null()).stderr(Stdio::piped());
        let mut child = cmd.spawn().map_err(|e| AppError::ToolFailed(format!("whisper-cli: {e}")))?;
        let stderr = child.stderr.take().ok_or_else(|| AppError::ToolFailed("no stderr".into()))?;
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let mut tail: Vec<String> = Vec::new();
        loop {
            if cancel() {
                let _ = child.kill();
                let _ = child.wait();
                return Err(AppError::Cancelled);
            }
            let line = match rx.recv_timeout(std::time::Duration::from_millis(200)) {
                Ok(l) => l,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            };
            if let Some(p) = line
                .split("progress =")
                .nth(1)
                .and_then(|v| v.trim().trim_end_matches('%').trim().parse::<f64>().ok())
            {
                progress("Transcribing", 0.05 + 0.9 * (p / 100.0).clamp(0.0, 1.0));
            } else if !line.trim().is_empty() {
                tail.push(line);
                if tail.len() > 6 {
                    tail.remove(0);
                }
            }
        }
        let status = child.wait()?;
        if cancel() {
            return Err(AppError::Cancelled);
        }
        if !status.success() {
            return Err(AppError::ToolFailed(format!("whisper-cli failed: {}", tail.join(" | "))));
        }
        progress("Building transcript", 0.97);
        let raw: serde_json::Value = serde_json::from_slice(&std::fs::read(&json_path)?)
            .map_err(|e| AppError::ToolFailed(format!("Unreadable whisper output: {e}")))?;
        let (words, used_dtw) = words_from_whisper(&raw);
        let language = raw["result"]["language"].as_str().unwrap_or(&j.settings.language).to_string();
        let (words, segments, flagged) = assemble(words, &scan.window_db, threshold);
        let mut notes = Vec::new();
        if !used_dtw {
            notes.push("Word times are approximate (this model has no DTW alignment); check cut boundaries.".into());
        }
        if flagged > 0 {
            notes.push(format!("{flagged} word(s) had no audible sound under them (likely recognizer errors over silence); they are hidden from captions and suggestions."));
        }
        Ok(Transcript {
            asset_id: j.asset_id.into(),
            engine: "whisper.cpp".into(),
            model: j.model.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
            language,
            config_key: config_key(j.asset_id, j.size_bytes, j.audio_index, j.model, j.settings),
            word_timing: if used_dtw { "dtw" } else { "approximate" }.into(),
            words,
            segments,
            notes,
            created_at: crate::db::now(),
        })
    })();
    cleanup();
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_family_and_dtw_mapping() {
        assert_eq!(model_family(Path::new("/m/ggml-large-v3-turbo-q5_0.bin")), "large-v3-turbo");
        assert_eq!(model_family(Path::new("ggml-base.en.bin")), "base.en");
        assert_eq!(model_family(Path::new("ggml-medium-q8_0.bin")), "medium");
        assert_eq!(dtw_preset("large-v3-turbo"), Some("large.v3.turbo"));
        assert_eq!(dtw_preset("distil-large"), None);
    }

    #[test]
    fn chooses_best_multilingual_model_and_ignores_vad() {
        let d = tempfile::tempdir().unwrap();
        for n in [
            "ggml-small.bin",
            "ggml-silero-v5.1.2.bin",
            "ggml-large-v3-turbo-q5_0.bin",
            "notes.txt",
        ] {
            std::fs::write(d.path().join(n), b"x").unwrap();
        }
        let s = TranscriptionSettings::default();
        let m = choose_model(&s, d.path()).unwrap();
        assert!(m.ends_with("ggml-large-v3-turbo-q5_0.bin"));
        assert_eq!(list_models(d.path()).len(), 2);
        let k1 = config_key("a", 1, 0, &m, &s);
        let k2 = config_key(
            "a",
            1,
            0,
            &m,
            &TranscriptionSettings {
                language: "hi".into(),
                ..s.clone()
            },
        );
        assert_ne!(k1, k2, "language change invalidates the cache");
    }
}

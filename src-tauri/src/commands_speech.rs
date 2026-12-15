//! Typed IPC for transcription, speech edits and captions (no shell, no free-form paths
//! except user-chosen caption destinations, which are validated).

use crate::commands::ReviewResult;
use crate::db;
use crate::error::AppResult;
use crate::service::{self, Snapshot};
use crate::speech;
use crate::state::AppState;
use crate::transcribe::Transcript;
use crate::transcribe::captions::{Cue, CueStyle};
use crate::transcribe::whisper::EngineStatus;
use tauri::{AppHandle, State};

#[tauri::command]
pub fn transcription_status(state: State<AppState>) -> AppResult<EngineStatus> {
    speech::engine_status(&state)
}

#[tauri::command]
pub fn start_transcription(
    app: AppHandle,
    state: State<AppState>,
    project_id: String,
    asset_ids: Vec<String>,
    force: bool,
) -> AppResult<String> {
    speech::start_transcription(&app, &state, &project_id, asset_ids, force)
}

#[tauri::command]
pub fn get_transcripts(state: State<AppState>, project_id: String) -> AppResult<Vec<Transcript>> {
    speech::transcripts(&state, &project_id)
}

#[tauri::command]
pub fn correct_word(state: State<AppState>, project_id: String, asset_id: String, word_id: String, text: String) -> AppResult<Transcript> {
    speech::correct_word(&state, &project_id, &asset_id, &word_id, &text)
}

#[tauri::command]
pub fn cut_words(
    state: State<AppState>,
    project_id: String,
    asset_id: String,
    word_ids: Vec<String>,
    expected_seq: i64,
) -> AppResult<Snapshot> {
    speech::cut_words(&state, &project_id, &asset_id, &word_ids, expected_seq)
}

/// Re-runs the filler/repeat/retake detectors on every transcript (e.g. after changing the filler list).
#[tauri::command]
pub fn detect_speech_edits(state: State<AppState>, project_id: String) -> AppResult<ReviewResult> {
    {
        let c = state.conn()?;
        let fillers = db::get_settings(&c)?.transcription.filler_words;
        for t in db::list_transcripts(&c, &project_id)? {
            speech::detect_and_store(&c, &project_id, &t, &fillers)?;
        }
    }
    Ok(ReviewResult {
        snapshot: service::snapshot(&state, &project_id)?,
        suggestions: db::list_suggestions(&*state.conn()?, &project_id)?,
    })
}

#[tauri::command]
pub fn get_caption_cues(state: State<AppState>, project_id: String, style: CueStyle) -> AppResult<Vec<Cue>> {
    speech::cues(&state, &project_id, &style)
}

#[tauri::command]
pub fn export_captions(
    state: State<AppState>,
    project_id: String,
    dest_path: String,
    format: String,
    style: CueStyle,
    overwrite: bool,
) -> AppResult<String> {
    speech::export_captions(&state, &project_id, &dest_path, &format, &style, overwrite)
}

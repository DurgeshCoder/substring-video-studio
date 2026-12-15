//! Narrow, typed IPC surface. No command executes arbitrary shell or ffmpeg text.

use crate::db::{self, ExportPreset, JobRow, ProjectSummary, Suggestion};
use crate::error::AppResult;
use crate::render::compile::ExportSettings;
use crate::service::{self, ExportEstimate, ProjectBundle, Snapshot};
use crate::settings::Settings;
use crate::state::{self, AppState};
use crate::timeline::Op;
use crate::tools::{self, ToolStatus};
use serde::Serialize;
use tauri::{AppHandle, State};

#[tauri::command]
pub fn check_tools(state: State<AppState>) -> AppResult<ToolStatus> {
    let s = db::get_settings(&*state.conn()?)?;
    Ok(tools::status(s.tools.ffmpeg_path.as_deref(), s.tools.ffprobe_path.as_deref()))
}

#[tauri::command]
pub fn get_settings(state: State<AppState>) -> AppResult<Settings> {
    db::get_settings(&*state.conn()?)
}

#[tauri::command]
pub fn update_settings(state: State<AppState>, settings: Settings) -> AppResult<Settings> {
    let c = state.conn()?;
    db::put_settings(&c, &settings)?;
    db::get_settings(&c)
}

#[tauri::command]
pub fn app_paths(state: State<AppState>) -> AppResult<serde_json::Value> {
    Ok(serde_json::json!({ "dataDir": state.data_dir, "cacheDir": state.cache_dir }))
}

#[tauri::command]
pub fn clear_cache(state: State<AppState>) -> AppResult<u64> {
    // Only managed render temp files and proxies; never sources or project data.
    let mut freed = 0u64;
    for sub in ["renders", "proxies"] {
        let dir = state.cache_dir.join(sub);
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                if let Ok(m) = e.metadata()
                    && m.is_file()
                    && std::fs::remove_file(e.path()).is_ok()
                {
                    freed += m.len();
                }
            }
        }
    }
    let c = state.conn()?;
    c.execute(
        "UPDATE media_assets SET preview_path=NULL, analysis_status='pending' WHERE preview_path LIKE ?1",
        [format!("{}%", state.cache_dir.join("proxies").display())],
    )?;
    Ok(freed)
}

#[tauri::command]
pub fn list_projects(state: State<AppState>) -> AppResult<Vec<ProjectSummary>> {
    db::list_projects(&*state.conn()?)
}

#[tauri::command]
pub fn create_project(state: State<AppState>, name: String) -> AppResult<ProjectSummary> {
    service::create_project(&state, &name)
}

#[tauri::command]
pub fn rename_project(state: State<AppState>, project_id: String, name: String) -> AppResult<()> {
    let n = name.trim();
    if n.is_empty() {
        return Err(crate::error::AppError::Invalid("Name cannot be empty".into()));
    }
    db::rename_project(&*state.conn()?, &project_id, n)
}

#[tauri::command]
pub fn delete_project(state: State<AppState>, project_id: String) -> AppResult<()> {
    db::delete_project(&*state.conn()?, &project_id)
}

#[tauri::command]
pub fn open_project(app: AppHandle, state: State<AppState>, project_id: String) -> AppResult<ProjectBundle> {
    let b = service::bundle(&app, &state, &project_id)?;
    // Resume analysis that never finished (e.g. app closed mid-way), and refresh
    // analysis made by an older detector version. Approved trims are kept; new
    // edges arrive as pending suggestions.
    let outdated = |a: &&crate::db::AssetRow| {
        a.analysis_status == "done"
            && a.analysis
                .as_ref()
                .is_some_and(|x| x.analysis_version != crate::analysis::edge::ANALYSIS_VERSION)
    };
    let pending: Vec<String> = b
        .assets
        .iter()
        .filter(|a| (a.analysis_status == "pending" || outdated(a)) && !a.missing)
        .map(|a| a.id.clone())
        .collect();
    if !pending.is_empty() {
        service::start_analysis(&app, &state, &project_id, pending)?;
    }
    Ok(b)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub bundle: ProjectBundle,
    pub errors: Vec<String>,
}

#[tauri::command]
pub async fn import_media(app: AppHandle, project_id: String, paths: Vec<String>) -> AppResult<ImportResult> {
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Manager;
        let state = app2.state::<AppState>();
        service::import_media(&app2, &state, &project_id, paths).map(|(bundle, errors)| ImportResult { bundle, errors })
    })
    .await
    .map_err(|e| crate::error::AppError::ToolFailed(e.to_string()))?
}

#[tauri::command]
pub fn get_bundle(app: AppHandle, state: State<AppState>, project_id: String) -> AppResult<ProjectBundle> {
    service::bundle(&app, &state, &project_id)
}

#[tauri::command]
pub fn confirm_part_order(app: AppHandle, state: State<AppState>, project_id: String, asset_ids: Vec<String>) -> AppResult<ProjectBundle> {
    service::confirm_order(&app, &state, &project_id, asset_ids)
}

#[tauri::command]
pub fn apply_edit(state: State<AppState>, project_id: String, expected_seq: i64, op: Op) -> AppResult<Snapshot> {
    service::apply_edit(&state, &project_id, expected_seq, op)
}

#[tauri::command]
pub fn undo_edit(state: State<AppState>, project_id: String) -> AppResult<Snapshot> {
    service::undo(&state, &project_id)
}

#[tauri::command]
pub fn redo_edit(state: State<AppState>, project_id: String) -> AppResult<Snapshot> {
    service::redo(&state, &project_id)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewResult {
    pub snapshot: Snapshot,
    pub suggestions: Vec<Suggestion>,
}

#[tauri::command]
pub fn resolve_suggestion(
    state: State<AppState>,
    project_id: String,
    suggestion_id: String,
    approve: bool,
    expected_seq: i64,
) -> AppResult<ReviewResult> {
    let (snapshot, suggestions) = service::resolve_suggestion(&state, &project_id, &suggestion_id, approve, expected_seq)?;
    Ok(ReviewResult { snapshot, suggestions })
}

/// The creator approves a listed set of suggestions as one undoable revision.
#[tauri::command]
pub fn approve_suggestions(
    state: State<AppState>,
    project_id: String,
    suggestion_ids: Vec<String>,
    expected_seq: i64,
) -> AppResult<service::BulkApproval> {
    service::approve_many(&state, &project_id, &suggestion_ids, expected_seq)
}

/// One-click Auto Edit: analysis, transcription, AI pack; results go to Review.
#[tauri::command]
pub fn start_auto_edit(
    app: AppHandle,
    state: State<AppState>,
    project_id: String,
    options: crate::auto_edit::AutoOptions,
) -> AppResult<String> {
    crate::auto_edit::start(&app, &state, &project_id, options)
}

#[tauri::command]
pub fn approve_all_safe(state: State<AppState>, project_id: String, expected_seq: i64) -> AppResult<ReviewResult> {
    let (snapshot, suggestions) = service::approve_all_safe(&state, &project_id, expected_seq)?;
    Ok(ReviewResult { snapshot, suggestions })
}

#[tauri::command]
pub fn start_analysis(app: AppHandle, state: State<AppState>, project_id: String, asset_ids: Vec<String>) -> AppResult<String> {
    service::start_analysis(&app, &state, &project_id, asset_ids)
}

#[tauri::command]
pub fn get_waveform(state: State<AppState>, asset_id: String) -> AppResult<String> {
    service::waveform(&state, &asset_id)
}

#[tauri::command]
pub fn save_overlay_raster(
    app: AppHandle,
    state: State<AppState>,
    project_id: String,
    overlay_id: String,
    png_base64: String,
) -> AppResult<String> {
    service::save_overlay_raster(&app, &state, &project_id, &overlay_id, &png_base64)
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicInfo {
    pub path: String,
    pub name: String,
    pub duration_us: i64,
}

fn music_file(path: &str) -> AppResult<std::path::PathBuf> {
    let p = std::path::PathBuf::from(path);
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if !p.is_file() || !crate::timeline::MUSIC_EXTS.contains(&ext.as_str()) {
        return Err(crate::error::AppError::Invalid(
            "Choose an audio file (MP3, M4A, WAV, FLAC, OGG, AIFF)".into(),
        ));
    }
    Ok(p)
}

/// Reads a music file's length and lets the preview play it (read-only).
#[tauri::command]
pub fn probe_music(app: AppHandle, state: State<AppState>, path: String) -> AppResult<MusicInfo> {
    use tauri::Manager;
    let p = music_file(&path)?;
    let tools = service::tools_for(&state)?;
    let duration_us = crate::media::probe::probe_audio(&tools, &p)?;
    let _ = app.asset_protocol_scope().allow_file(&p);
    let name = p
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "Music".into());
    Ok(MusicInfo { path, name, duration_us })
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipInfo {
    pub path: String,
    pub name: String,
    pub duration_us: i64,
    pub width: i64,
    pub height: i64,
    pub has_audio: bool,
}

fn clip_file(path: &str) -> AppResult<std::path::PathBuf> {
    let p = std::path::PathBuf::from(path);
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if !p.is_file() || !crate::timeline::CLIP_VIDEO_EXTS.contains(&ext.as_str()) {
        return Err(crate::error::AppError::Invalid(
            "Choose an MP4, MOV, M4V or WebM video (MKV recordings go on the lecture track)".into(),
        ));
    }
    Ok(p)
}

/// Reads a video clip's length, size and audio, and lets the preview play it (read-only).
#[tauri::command]
pub fn probe_clip(app: AppHandle, state: State<AppState>, path: String) -> AppResult<ClipInfo> {
    use tauri::Manager;
    let p = clip_file(&path)?;
    let tools = service::tools_for(&state)?;
    let info = crate::media::probe::probe(&tools, &p)?;
    if info.width <= 0 || info.height <= 0 || info.duration_us <= 0 {
        return Err(crate::error::AppError::Invalid("This file has no playable video".into()));
    }
    let _ = app.asset_protocol_scope().allow_file(&p);
    let name = p
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "Clip".into());
    Ok(ClipInfo {
        path,
        name,
        duration_us: info.duration_us,
        width: info.width,
        height: info.height,
        has_audio: !info.audio.is_empty(),
    })
}

/// Lets the preview play a video clip already on the timeline.
#[tauri::command]
pub fn allow_clip(app: AppHandle, path: String) -> AppResult<()> {
    use tauri::Manager;
    let p = clip_file(&path)?;
    let _ = app.asset_protocol_scope().allow_file(&p);
    Ok(())
}

/// Lets the preview play a music file already on the timeline.
#[tauri::command]
pub fn allow_music(app: AppHandle, path: String) -> AppResult<()> {
    use tauri::Manager;
    let p = music_file(&path)?;
    let _ = app.asset_protocol_scope().allow_file(&p);
    Ok(())
}

#[tauri::command]
pub fn allow_image(app: AppHandle, path: String) -> AppResult<()> {
    use tauri::Manager;
    let p = std::path::Path::new(&path);
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if !p.is_file() || !["png", "jpg", "jpeg", "svg", "webp"].contains(&ext.as_str()) {
        return Err(crate::error::AppError::Invalid("Choose a PNG, JPEG, WebP or SVG image".into()));
    }
    let _ = app.asset_protocol_scope().allow_file(p);
    Ok(())
}

#[tauri::command]
pub fn protect_range(
    state: State<AppState>,
    project_id: String,
    start_us: i64,
    end_us: i64,
    reason: String,
) -> AppResult<Vec<crate::policy::Protection>> {
    service::protect_output_range(&state, &project_id, start_us, end_us, &reason)
}

#[tauri::command]
pub fn remove_protection(state: State<AppState>, project_id: String, id: String) -> AppResult<Vec<crate::policy::Protection>> {
    service::remove_protection(&state, &project_id, &id)
}

#[tauri::command]
pub fn get_chapters(state: State<AppState>, project_id: String) -> AppResult<service::ChapterView> {
    service::chapters(&state, &project_id)
}

#[tauri::command]
pub fn list_export_presets(state: State<AppState>) -> AppResult<Vec<ExportPreset>> {
    db::list_presets(&*state.conn()?)
}

#[tauri::command]
pub fn save_export_preset(state: State<AppState>, name: String, config: serde_json::Value) -> AppResult<Vec<ExportPreset>> {
    let c = state.conn()?;
    let n = name.trim();
    if n.is_empty() {
        return Err(crate::error::AppError::Invalid("Preset name required".into()));
    }
    let _: ExportSettings = serde_json::from_value(config.clone())?;
    db::save_preset(&c, &uuid::Uuid::new_v4().to_string(), n, &config)?;
    db::list_presets(&c)
}

#[tauri::command]
pub fn delete_export_preset(state: State<AppState>, id: String) -> AppResult<Vec<ExportPreset>> {
    let c = state.conn()?;
    db::delete_preset(&c, &id)?;
    db::list_presets(&c)
}

#[tauri::command]
pub fn estimate_export(state: State<AppState>, project_id: String, settings: ExportSettings) -> AppResult<ExportEstimate> {
    service::estimate(&state, &project_id, &settings)
}

#[tauri::command]
pub fn start_export(app: AppHandle, state: State<AppState>, project_id: String, settings: ExportSettings) -> AppResult<String> {
    service::start_export(&app, &state, &project_id, settings)
}

#[tauri::command]
pub fn cancel_job(state: State<AppState>, job_id: String) -> AppResult<bool> {
    state::cancel_job(&state, &job_id)
}

#[tauri::command]
pub fn list_jobs(state: State<AppState>) -> AppResult<Vec<JobRow>> {
    db::list_jobs(&*state.conn()?, 50)
}

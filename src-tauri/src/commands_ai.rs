//! Typed IPC for optional AI features. Keys go straight to the OS credential
//! store; no command ever returns a key.

use crate::ai::keys;
use crate::ai::tasks::ContentPack;
use crate::ai_service::{self, AiStatus};
use crate::error::AppResult;
use crate::service::Snapshot;
use crate::state::AppState;
use tauri::{AppHandle, State};

#[tauri::command]
pub fn ai_status(state: State<AppState>) -> AppResult<AiStatus> {
    ai_service::status(&state)
}

#[tauri::command]
pub fn set_ai_key(state: State<AppState>, provider: String, key: String) -> AppResult<AiStatus> {
    keys::set(&provider, &key)?;
    ai_service::status(&state)
}

#[tauri::command]
pub fn delete_ai_key(state: State<AppState>, provider: String) -> AppResult<AiStatus> {
    keys::delete(&provider)?;
    ai_service::status(&state)
}

#[tauri::command]
pub async fn test_ai(app: AppHandle) -> AppResult<String> {
    ai_service::test_connection(&app).await
}

#[tauri::command]
pub async fn list_ollama_models(app: AppHandle) -> AppResult<Vec<String>> {
    use tauri::Manager;
    ai_service::ollama_models(&app.state::<AppState>()).await
}

#[tauri::command]
pub fn start_ai_task(app: AppHandle, state: State<AppState>, project_id: String, task: String) -> AppResult<String> {
    ai_service::start(&app, &state, &project_id, &task)
}

#[tauri::command]
pub fn get_ai_content(state: State<AppState>, project_id: String) -> AppResult<Option<ContentPack>> {
    ai_service::content(&state, &project_id)
}

#[tauri::command]
pub fn save_ai_content(state: State<AppState>, project_id: String, content: ContentPack) -> AppResult<ContentPack> {
    ai_service::save_content(&state, &project_id, &content)
}

#[tauri::command]
pub fn apply_ai_chapter_titles(state: State<AppState>, project_id: String, expected_seq: i64) -> AppResult<Snapshot> {
    ai_service::apply_chapter_titles(&state, &project_id, expected_seq)
}

pub mod ai;
pub mod ai_service;
pub mod analysis;
pub mod auto_edit;
pub mod commands;
pub mod commands_ai;
pub mod commands_speech;
pub mod db;
pub mod error;
pub mod media;
pub mod ordering;
pub mod policy;
pub mod render;
pub mod service;
pub mod settings;
pub mod speech;
pub mod state;
pub mod timeline;
pub mod tools;
pub mod transcribe;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            // Debug builds only: a separate data folder for UI checks, so the
            // creator's real projects are never touched.
            #[cfg(debug_assertions)]
            let data_dir = std::env::var_os("LCWD_DATA_DIR").map(std::path::PathBuf::from).unwrap_or(data_dir);
            std::fs::create_dir_all(&data_dir)?;
            let st = state::AppState::new(data_dir).map_err(|e| Box::<dyn std::error::Error>::from(e.to_string()))?;
            let _ = app.asset_protocol_scope().allow_directory(st.cache_dir.join("thumbs"), true);
            let _ = app.asset_protocol_scope().allow_directory(st.cache_dir.join("overlays"), true);
            let _ = app.asset_protocol_scope().allow_directory(st.cache_dir.join("proxies"), true);
            app.manage(st);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::check_tools,
            commands::get_settings,
            commands::update_settings,
            commands::app_paths,
            commands::clear_cache,
            commands::list_projects,
            commands::create_project,
            commands::rename_project,
            commands::delete_project,
            commands::open_project,
            commands::import_media,
            commands::get_bundle,
            commands::confirm_part_order,
            commands::apply_edit,
            commands::undo_edit,
            commands::redo_edit,
            commands::resolve_suggestion,
            commands::approve_all_safe,
            commands::approve_suggestions,
            commands::start_auto_edit,
            commands::start_analysis,
            commands::get_waveform,
            commands::save_overlay_raster,
            commands::allow_image,
            commands::probe_music,
            commands::allow_music,
            commands::probe_clip,
            commands::allow_clip,
            commands::get_chapters,
            commands::protect_range,
            commands::remove_protection,
            commands::list_export_presets,
            commands::save_export_preset,
            commands::delete_export_preset,
            commands::estimate_export,
            commands::start_export,
            commands::cancel_job,
            commands::list_jobs,
            commands_speech::transcription_status,
            commands_speech::start_transcription,
            commands_speech::get_transcripts,
            commands_speech::correct_word,
            commands_speech::cut_words,
            commands_speech::detect_speech_edits,
            commands_speech::get_caption_cues,
            commands_speech::export_captions,
            commands_ai::ai_status,
            commands_ai::set_ai_key,
            commands_ai::delete_ai_key,
            commands_ai::test_ai,
            commands_ai::list_ollama_models,
            commands_ai::start_ai_task,
            commands_ai::get_ai_content,
            commands_ai::save_ai_content,
            commands_ai::apply_ai_chapter_titles,
        ])
        .run(tauri::generate_context!())
        .expect("error while running AI Video Studio");
}

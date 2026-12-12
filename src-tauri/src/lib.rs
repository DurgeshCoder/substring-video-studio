pub mod analysis;
pub mod commands;
pub mod db;
pub mod error;
pub mod media;
pub mod ordering;
pub mod render;
pub mod service;
pub mod settings;
pub mod state;
pub mod timeline;
pub mod tools;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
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
            commands::start_analysis,
            commands::get_waveform,
            commands::save_overlay_raster,
            commands::allow_image,
            commands::list_export_presets,
            commands::save_export_preset,
            commands::delete_export_preset,
            commands::estimate_export,
            commands::start_export,
            commands::cancel_job,
            commands::list_jobs,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Substring Video Studio");
}

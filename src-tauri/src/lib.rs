pub mod audio;
pub mod commands;
pub mod db;
pub mod metadata;
pub mod models;
pub mod scanner;

#[cfg(test)]
mod tests;

use std::sync::Arc;
use tauri::Manager;
use commands::*;
use db::Database;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::env::current_dir().unwrap().join(".data"));

            std::fs::create_dir_all(&app_data_dir).ok();

            let db = Database::new(&app_data_dir).expect("Failed to initialize SQLite database");

            app.manage(AppState {
                db: Arc::new(db),
                app_data_dir,
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_tracks,
            update_track_metadata,
            delete_track,
            set_favorite,
            record_playback,
            preview_write_back,
            execute_write_back,
            scan_folder_cmd,
            get_scan_folders,
            delete_scan_folder,
            verify_integrity_cmd,
            get_library_stats,
            get_tags_cmd,
            create_tag_cmd,
            update_tag_cmd,
            delete_tag_cmd,
            assign_tag_cmd,
            remove_tag_cmd,
            get_playlists_cmd,
            create_playlist_cmd,
            delete_playlist_cmd,
            add_track_to_playlist_cmd,
            add_tracks_to_playlist_cmd,
            remove_track_from_playlist_cmd,
            get_track_versions_cmd,
            add_track_version_cmd,
            get_project_usages_cmd,
            add_project_usage_cmd,
            get_workspaces_cmd,
            get_format_capabilities_cmd,
            get_audio_devices_cmd,
            read_audio_file_base64,
            get_backup_records_cmd,
            create_backup_cmd,
            restore_backup_cmd,
            get_flac_waveform_cmd,
            reanalyze_flac_waveform_cmd,
            get_artists_paged_cmd,
            get_artist_detail_cmd,
            get_artist_tracks_paged_cmd,
            get_artist_albums_paged_cmd,
            get_albums_paged_cmd,
            get_album_detail_cmd,
            get_track_cover_cmd,
            get_track_covers_batch_cmd,
            get_tracks_by_ids_cmd
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

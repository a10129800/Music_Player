use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::State;

use crate::audio::{get_audio_devices, get_format_capabilities};
use crate::audio::waveform::{
    analyze_flac_waveform, WaveformCacheManager, WaveformMultiRes,
};
use crate::db::Database;
use crate::metadata::{safe_write_back, calculate_sha256};
use crate::models::*;
use crate::scanner::{scan_directory, verify_library_integrity};

pub struct AppState {
    pub db: Arc<Database>,
    pub app_data_dir: PathBuf,
}

// Tracks
#[tauri::command]
pub fn get_tracks(
    state: State<AppState>,
    keyword: Option<String>,
    material_type: Option<String>,
    source: Option<String>,
    format: Option<String>,
    status: Option<String>,
    tag_id: Option<String>,
    favorite_only: Option<bool>,
    playlist_id: Option<String>,
    sort_by: Option<String>,
    sort_asc: Option<bool>,
) -> Result<Vec<Track>, String> {
    state.db
        .get_tracks(
            keyword,
            material_type,
            source,
            format,
            status,
            tag_id,
            favorite_only,
            playlist_id,
            sort_by,
            sort_asc,
        )
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_track_metadata(
    state: State<AppState>,
    id: String,
    title: String,
    artist: Option<String>,
    album: MetadataFieldPatch<String>,
    album_artist: MetadataFieldPatch<String>,
    track_number: MetadataFieldPatch<u32>,
    disc_number: MetadataFieldPatch<u32>,
    release_year: MetadataFieldPatch<u32>,
    material_type: String,
    source: String,
    license_type: String,
    license_url: Option<String>,
    license_proof: Option<String>,
    ai_tool: Option<String>,
    ai_prompt: Option<String>,
    ai_date: Option<String>,
    rating: i32,
    notes: Option<String>,
) -> Result<Track, String> {
    let patch = TrackMetadataPatch {
        album,
        album_artist,
        track_number,
        disc_number,
        release_year,
    };
    state.db.update_track_metadata_with_patch(
        &id,
        &title,
        artist.as_deref(),
        &patch,
        &material_type,
        &source,
        &license_type,
        license_url.as_deref(),
        license_proof.as_deref(),
        ai_tool.as_deref(),
        ai_prompt.as_deref(),
        ai_date.as_deref(),
        rating,
        notes.as_deref(),
    )
}

#[tauri::command]
pub fn delete_track(state: State<AppState>, id: String) -> Result<(), String> {
    state.db.delete_track(&id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_favorite(state: State<AppState>, track_id: String, is_favorite: bool) -> Result<(), String> {
    state.db.set_favorite(&track_id, is_favorite).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn record_playback(
    state: State<AppState>,
    track_id: String,
    duration_played_ms: i64,
    completed: bool,
) -> Result<(), String> {
    state.db
        .record_playback(&track_id, duration_played_ms, completed)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn preview_write_back(state: State<AppState>, track_id: String) -> Result<WriteBackPreview, String> {
    let tracks = state.db.get_tracks(None, None, None, None, None, None, None, None, None, None)
        .map_err(|e| e.to_string())?;
    let track = tracks.into_iter().find(|t| t.id == track_id)
        .ok_or_else(|| "Track not found".to_string())?;

    Ok(WriteBackPreview {
        track_id: track.id,
        file_path: track.file_path,
        title: track.title,
        artist: track.artist,
        album: track.album,
        current_sha256: track.sha256,
        will_backup: true,
    })
}

#[tauri::command]
pub fn execute_write_back(
    state: State<AppState>,
    track_id: String,
    title: String,
    artist: Option<String>,
    album: Option<String>,
) -> Result<String, String> {
    let tracks = state.db.get_tracks(None, None, None, None, None, None, None, None, None, None)
        .map_err(|e| e.to_string())?;
    let track = tracks.into_iter().find(|t| t.id == track_id)
        .ok_or_else(|| "Track not found".to_string())?;

    let path = Path::new(&track.file_path);
    let new_sha = safe_write_back(path, &title, artist.as_deref(), album.as_deref())?;

    // Update SQLite SHA-256 and metadata
    {
        let conn = state.db.lock_conn().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE tracks SET sha256 = ?1, title = ?2, artist = ?3, album = ?4, updated_at = ?5 WHERE id = ?6",
            rusqlite::params![new_sha, title, artist, album, chrono::Local::now().to_rfc3339(), track_id],
        ).map_err(|e| e.to_string())?;
    }
    state.db.invalidate_library_cache();

    Ok(new_sha)
}

#[tauri::command]
pub fn scan_folder_cmd(
    state: State<AppState>,
    folder_path: String,
    is_recursive: bool,
    copy_import: bool,
) -> Result<ScanProgress, String> {
    let path = Path::new(&folder_path);
    let lib_dir = state.app_data_dir.join("Library");
    let progress = scan_directory(
        &state.db,
        path,
        is_recursive,
        copy_import,
        Some(&lib_dir),
    )?;

    // Record scan folder
    state.db.add_scan_folder(&folder_path, is_recursive).ok();

    Ok(progress)
}

#[tauri::command]
pub fn get_scan_folders(state: State<AppState>) -> Result<Vec<ScanFolder>, String> {
    state.db.get_scan_folders().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_scan_folder(state: State<AppState>, id: String) -> Result<(), String> {
    state.db.delete_scan_folder(&id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn verify_integrity_cmd(state: State<AppState>) -> Result<serde_json::Value, String> {
    let (intact, missing, modified) = verify_library_integrity(&state.db)?;
    Ok(serde_json::json!({
        "intact": intact,
        "missing": missing,
        "modified": modified,
    }))
}

#[tauri::command]
pub fn get_library_stats(state: State<AppState>) -> Result<LibraryStats, String> {
    state.db.get_stats().map_err(|e| e.to_string())
}

// Tags
#[tauri::command]
pub fn get_tags_cmd(state: State<AppState>) -> Result<Vec<Tag>, String> {
    state.db.get_tags().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_tag_cmd(
    state: State<AppState>,
    name: String,
    category: String,
    color: String,
) -> Result<Tag, String> {
    state.db.create_tag(&name, &category, &color).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_tag_cmd(
    state: State<AppState>,
    id: String,
    name: String,
    category: String,
    color: String,
) -> Result<(), String> {
    state.db.update_tag(&id, &name, &category, &color).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_tag_cmd(state: State<AppState>, id: String) -> Result<(), String> {
    state.db.delete_tag(&id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn assign_tag_cmd(state: State<AppState>, track_id: String, tag_id: String) -> Result<(), String> {
    state.db.assign_tag(&track_id, &tag_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn remove_tag_cmd(state: State<AppState>, track_id: String, tag_id: String) -> Result<(), String> {
    state.db.remove_tag(&track_id, &tag_id).map_err(|e| e.to_string())
}

// Playlists
#[tauri::command]
pub fn get_playlists_cmd(state: State<AppState>) -> Result<Vec<Playlist>, String> {
    state.db.get_playlists().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_playlist_cmd(
    state: State<AppState>,
    name: String,
    description: Option<String>,
) -> Result<Playlist, String> {
    state.db.create_playlist(&name, description.as_deref()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_playlist_cmd(state: State<AppState>, id: String) -> Result<(), String> {
    state.db.delete_playlist(&id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn add_track_to_playlist_cmd(
    state: State<AppState>,
    playlist_id: String,
    track_id: String,
) -> Result<(), String> {
    state.db.add_track_to_playlist(&playlist_id, &track_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn add_tracks_to_playlist_cmd(
    state: State<AppState>,
    playlist_id: String,
    track_ids: Vec<String>,
) -> Result<usize, String> {
    state.db.add_tracks_to_playlist(&playlist_id, &track_ids).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn remove_track_from_playlist_cmd(
    state: State<AppState>,
    playlist_id: String,
    track_id: String,
) -> Result<(), String> {
    state.db.remove_track_from_playlist(&playlist_id, &track_id).map_err(|e| e.to_string())
}

// Versions
#[tauri::command]
pub fn get_track_versions_cmd(state: State<AppState>, track_id: String) -> Result<Vec<TrackVersion>, String> {
    state.db.get_track_versions(&track_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn add_track_version_cmd(
    state: State<AppState>,
    track_id: String,
    version_type: String,
    version_name: String,
    file_path: String,
    notes: Option<String>,
    is_primary: bool,
) -> Result<TrackVersion, String> {
    let sha256 = calculate_sha256(Path::new(&file_path)).unwrap_or_default();
    state.db
        .add_track_version(
            &track_id,
            &version_type,
            &version_name,
            &file_path,
            &sha256,
            notes.as_deref(),
            is_primary,
        )
        .map_err(|e| e.to_string())
}

// Project usages
#[tauri::command]
pub fn get_project_usages_cmd(state: State<AppState>, track_id: String) -> Result<Vec<ProjectUsage>, String> {
    state.db.get_project_usages(&track_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn add_project_usage_cmd(
    state: State<AppState>,
    track_id: String,
    project_name: String,
    project_role: Option<String>,
    notes: Option<String>,
) -> Result<ProjectUsage, String> {
    state.db
        .add_project_usage(&track_id, &project_name, project_role.as_deref(), notes.as_deref())
        .map_err(|e| e.to_string())
}

// Workspaces
#[tauri::command]
pub fn get_workspaces_cmd(state: State<AppState>) -> Result<Vec<WorkspaceConfig>, String> {
    state.db.get_workspaces().map_err(|e| e.to_string())
}

// Audio & System
#[tauri::command]
pub fn get_format_capabilities_cmd() -> Vec<FormatCapability> {
    get_format_capabilities()
}

#[tauri::command]
pub fn get_audio_devices_cmd() -> Vec<AudioDeviceInfo> {
    get_audio_devices()
}

#[tauri::command]
pub fn read_audio_file_base64(file_path: String) -> Result<String, String> {
    let path = Path::new(&file_path);
    if !path.exists() {
        return Err(format!("File does not exist: {}", file_path));
    }
    let data = fs::read(path).map_err(|e| format!("Cannot read file: {}", e))?;
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let mime = match ext.as_str() {
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "flac" => "audio/flac",
        "ogg" | "opus" => "audio/ogg",
        "aac" => "audio/aac",
        "m4a" => "audio/mp4",
        "aiff" => "audio/aiff",
        _ => "application/octet-stream",
    };

    let b64 = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &data);
    Ok(format!("data:{};base64,{}", mime, b64))
}

// Backups
#[tauri::command]
pub fn get_backup_records_cmd(state: State<AppState>) -> Result<Vec<BackupRecord>, String> {
    state.db.get_backup_records().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_backup_cmd(
    state: State<AppState>,
    destination_folder: String,
    backup_type: String,
) -> Result<BackupRecord, String> {
    let dest_dir = Path::new(&destination_folder);
    if !dest_dir.exists() {
        fs::create_dir_all(dest_dir).map_err(|e| format!("Cannot create backup dir: {}", e))?;
    }

    let timestamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let backup_filename = format!("music_studio_backup_{}.db", timestamp);
    let target_backup_path = dest_dir.join(&backup_filename);

    // SQLite backup: copy DB file safely
    fs::copy(&state.db.db_path, &target_backup_path)
        .map_err(|e| format!("DB file copy error: {}", e))?;

    let file_meta = fs::metadata(&target_backup_path)
        .map_err(|e| format!("Cannot read backup metadata: {}", e))?;
    let size_bytes = file_meta.len() as i64;
    let sha256 = calculate_sha256(&target_backup_path).ok();

    let stats = state.db.get_stats().map_err(|e| e.to_string())?;

    let record = state.db.add_backup_record(
        &target_backup_path.to_string_lossy(),
        &backup_type,
        stats.total_tracks,
        size_bytes,
        sha256.as_deref(),
    ).map_err(|e| e.to_string())?;

    Ok(record)
}

#[tauri::command]
pub fn restore_backup_cmd(
    state: State<AppState>,
    backup_file_path: String,
) -> Result<String, String> {
    state
        .db
        .restore_from_backup(Path::new(&backup_file_path), &state.app_data_dir)
}

#[tauri::command]
pub fn get_flac_waveform_cmd(
    state: State<AppState>,
    track_id: String,
    resolution: Option<String>,
) -> Result<WaveformMultiRes, String> {
    let _ = resolution;
    let track = state.db
        .get_track_by_id(&track_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("Track not found: {}", track_id))?;

    if track.format.to_uppercase() != "FLAC" && !track.file_path.to_lowercase().ends_with(".flac") {
        return Err(format!(
            "Unsupported format '{}'. Real waveform analysis currently only supports FLAC format.",
            track.format
        ));
    }

    let audio_path = Path::new(&track.file_path);
    if !audio_path.exists() {
        // Missing audio file: clear SQLite mirror immediately
        let _ = state.db.update_track_waveform(&track.id, None);
        return Err(format!("Audio file not found at: {}", track.file_path));
    }

    let cache_mgr = WaveformCacheManager::new(&state.app_data_dir);
    if let Some(cached) = cache_mgr.load_cached(&track.id, audio_path, &track.sha256) {
        return Ok(cached);
    }

    // Cache miss or invalidated: clear SQLite mirror so MiniPlayer does not show stale data
    let _ = state.db.update_track_waveform(&track.id, None);

    // Decode and analyze streaming
    let waveform_res = match analyze_flac_waveform(audio_path, &track.sha256) {
        Ok(res) => res,
        Err(e) => {
            let _ = state.db.update_track_waveform(&track.id, None);
            return Err(format!("FLAC waveform analysis failed: {}", e));
        }
    };

    // Atomic cache write
    if let Err(e) = cache_mgr.save_cached(&track.id, &waveform_res) {
        eprintln!("Warning: Failed to save waveform cache: {}", e);
    }

    // Sync overview to SQLite waveform_data column ONLY upon successful analysis
    if let Ok(overview_json) = serde_json::to_string(&waveform_res.overview) {
        let _ = state.db.update_track_waveform(&track.id, Some(&overview_json));
    }

    Ok(waveform_res)
}

#[tauri::command]
pub fn reanalyze_flac_waveform_cmd(
    state: State<AppState>,
    track_id: String,
) -> Result<WaveformMultiRes, String> {
    let track = state.db
        .get_track_by_id(&track_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("Track not found: {}", track_id))?;

    if track.format.to_uppercase() != "FLAC" && !track.file_path.to_lowercase().ends_with(".flac") {
        return Err(format!(
            "Unsupported format '{}'. Real waveform analysis currently only supports FLAC format.",
            track.format
        ));
    }

    let audio_path = Path::new(&track.file_path);
    if !audio_path.exists() {
        let _ = state.db.update_track_waveform(&track.id, None);
        return Err(format!("Audio file not found at: {}", track.file_path));
    }

    let cache_mgr = WaveformCacheManager::new(&state.app_data_dir);
    // Explicitly invalidate existing JSON cache
    cache_mgr.remove_cache(&track.id);
    // Explicitly clear SQLite mirror
    let _ = state.db.update_track_waveform(&track.id, None);

    let waveform_res = match analyze_flac_waveform(audio_path, &track.sha256) {
        Ok(res) => res,
        Err(e) => {
            return Err(format!("FLAC waveform re-analysis failed: {}", e));
        }
    };

    if let Err(e) = cache_mgr.save_cached(&track.id, &waveform_res) {
        eprintln!("Warning: Failed to save waveform cache: {}", e);
    }

    if let Ok(overview_json) = serde_json::to_string(&waveform_res.overview) {
        let _ = state.db.update_track_waveform(&track.id, Some(&overview_json));
    }

    Ok(waveform_res)
}

// Phase 2.3.2-B: Artist Browsing & Query Commands
#[tauri::command]
pub fn get_artists_paged_cmd(
    state: State<AppState>,
    keyword: Option<String>,
    sort_by: Option<String>,
    sort_asc: Option<bool>,
    offset: Option<usize>,
    limit: Option<usize>,
) -> Result<PagedResult<ArtistSummary>, String> {
    state
        .db
        .get_artists_paged(
            keyword,
            sort_by,
            sort_asc,
            offset.unwrap_or(0),
            limit.unwrap_or(crate::db::artist_queries::DEFAULT_ARTIST_PAGE_LIMIT),
        )
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_artist_detail_cmd(
    state: State<AppState>,
    artist_id: String,
) -> Result<Option<ArtistDetail>, String> {
    state
        .db
        .get_artist_detail(&artist_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_artist_tracks_paged_cmd(
    state: State<AppState>,
    artist_id: String,
    sort_by: Option<String>,
    sort_asc: Option<bool>,
    offset: Option<usize>,
    limit: Option<usize>,
) -> Result<Option<PagedResult<ArtistTrackItem>>, String> {
    state
        .db
        .get_artist_tracks_paged(
            &artist_id,
            sort_by,
            sort_asc,
            offset.unwrap_or(0),
            limit.unwrap_or(crate::db::artist_queries::DEFAULT_ARTIST_TRACK_PAGE_LIMIT),
        )
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_artist_albums_paged_cmd(
    state: State<AppState>,
    artist_id: String,
    sort_by: Option<String>,
    sort_asc: Option<bool>,
    offset: Option<usize>,
    limit: Option<usize>,
) -> Result<Option<PagedResult<ArtistAlbumParticipation>>, String> {
    state
        .db
        .get_artist_albums_paged(
            &artist_id,
            sort_by,
            sort_asc,
            offset.unwrap_or(0),
            limit.unwrap_or(crate::db::artist_queries::DEFAULT_ARTIST_ALBUM_PAGE_LIMIT),
        )
        .map_err(|e| e.to_string())
}

// Phase 2.3.2-A / C1: Album Browsing, Detail & Lazy Cover Commands
#[tauri::command]
pub fn get_albums_paged_cmd(
    state: State<AppState>,
    keyword: Option<String>,
    sort_by: Option<String>,
    sort_asc: Option<bool>,
    offset: Option<usize>,
    limit: Option<usize>,
) -> Result<PagedResult<AlbumSummary>, String> {
    let clamped_limit = limit
        .unwrap_or(crate::db::library_queries::DEFAULT_ALBUM_PAGE_LIMIT)
        .clamp(1, crate::db::library_queries::MAX_ALBUM_PAGE_LIMIT);
    state
        .db
        .get_albums_paged(
            keyword,
            sort_by,
            sort_asc,
            offset.unwrap_or(0),
            clamped_limit,
        )
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_album_detail_cmd(
    state: State<AppState>,
    album_id: String,
) -> Result<Option<AlbumDetail>, String> {
    state
        .db
        .get_album_detail(&album_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_track_cover_cmd(
    state: State<AppState>,
    track_id: String,
) -> Result<Option<String>, String> {
    state
        .db
        .get_track_cover(&track_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_track_covers_batch_cmd(
    state: State<AppState>,
    track_ids: Vec<String>,
) -> Result<std::collections::HashMap<String, Option<String>>, String> {
    state
        .db
        .get_track_covers_batch(&track_ids)
        .map_err(|e| e.to_string())
}

// Phase 2.3.2-C2-1: Batch Full Track Lookup by IDs
#[tauri::command]
pub fn get_tracks_by_ids_cmd(
    state: State<AppState>,
    track_ids: Vec<String>,
    include_covers: Option<bool>,
) -> Result<Vec<Track>, String> {
    state
        .db
        .get_tracks_by_ids(&track_ids, include_covers.unwrap_or(false))
        .map_err(|e| e.to_string())
}

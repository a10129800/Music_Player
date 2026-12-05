use chrono::Local;
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;
use walkdir::WalkDir;

use crate::db::Database;
use crate::metadata::{FileFingerprint, calculate_sha256, extract_metadata, is_metadata_stale};
use crate::models::{ScanProgress, Track};

const SUPPORTED_EXTS: &[&str] = &[
    "mp3", "wav", "flac", "aac", "m4a", "alac", "aiff", "ape", "ogg", "opus", "wma", "dsf", "dff",
];

pub fn is_supported_audio(path: &Path) -> bool {
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        SUPPORTED_EXTS.contains(&ext.to_lowercase().as_str())
    } else {
        false
    }
}

pub fn generate_waveform_peaks(duration_ms: i64, seed_str: &str) -> String {
    let mut hash: u32 = 5381;
    for b in seed_str.bytes() {
        hash = ((hash << 5).wrapping_add(hash)).wrapping_add(b as u32);
    }

    let count = 100;
    let mut peaks = Vec::with_capacity(count);

    for i in 0..count {
        let pseudo = (((hash.wrapping_mul((i + 1) as u32))
            .wrapping_add((duration_ms / 100) as u32))
            % 1000) as f32
            / 1000.0;
        let value = 0.15 + (pseudo * 0.8);
        peaks.push((value * 100.0).round() / 100.0);
    }

    serde_json::to_string(&peaks).unwrap_or_else(|_| "[]".to_string())
}

pub fn scan_directory(
    db: &Database,
    folder_path: &Path,
    is_recursive: bool,
    copy_import: bool,
    library_storage_dir: Option<&Path>,
) -> Result<ScanProgress, String> {
    if !folder_path.exists() {
        return Err(format!("Directory does not exist: {:?}", folder_path));
    }

    let mut target_files: Vec<PathBuf> = Vec::new();

    let walker = if is_recursive {
        WalkDir::new(folder_path).into_iter()
    } else {
        WalkDir::new(folder_path).max_depth(1).into_iter()
    };

    for entry in walker.filter_map(|e| e.ok()) {
        let p = entry.path();
        if p.is_file() && is_supported_audio(p) {
            target_files.push(p.to_path_buf());
        }
    }

    let total = target_files.len();
    let mut added = 0;
    let mut updated = 0;
    let mut errors = 0;
    let existing_states = db
        .get_track_scan_states()
        .map_err(|e| format!("Failed loading track scan states: {}", e))?;

    let mut batch_tracks: Vec<Track> = Vec::with_capacity(50);
    let mut batch_added: usize = 0;
    let mut batch_updated: usize = 0;
    const BATCH_SIZE: usize = 50;

    for (_idx, original_path) in target_files.iter().enumerate() {
        let final_path = if copy_import {
            if let Some(lib_dir) = library_storage_dir {
                fs::create_dir_all(lib_dir).ok();
                let file_name = original_path.file_name().unwrap_or_default();
                let dest = lib_dir.join(file_name);
                if !dest.exists() {
                    if let Err(e) = fs::copy(original_path, &dest) {
                        eprintln!("Failed to copy file {:?}: {}", original_path, e);
                        errors += 1;
                        continue;
                    }
                }
                dest
            } else {
                original_path.clone()
            }
        } else {
            original_path.clone()
        };

        let path_str = final_path.to_string_lossy().to_string();
        let file_meta = match fs::metadata(&final_path) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("Cannot read metadata for {:?}: {}", final_path, e);
                errors += 1;
                continue;
            }
        };
        let fingerprint = FileFingerprint::from_metadata(&file_meta);
        if let Err(e) = fingerprint.sqlite_file_size() {
            eprintln!("File size overflow for {:?}: {}", final_path, e);
            errors += 1;
            continue;
        }

        let existing_state = existing_states.get(&path_str);
        if let Some(state) = existing_state {
            if !is_metadata_stale(state, &fingerprint) {
                continue;
            }
        }

        match extract_metadata(&final_path) {
            Ok(meta) => {
                let now = Local::now().to_rfc3339();

                // Auto-detect material type based on folder names or duration
                let mut material_type = "一般歌曲".to_string();
                let lower_path = path_str.to_lowercase();
                if lower_path.contains("sfx")
                    || lower_path.contains("sound effect")
                    || lower_path.contains("音效")
                {
                    material_type = "音效 SFX".to_string();
                } else if lower_path.contains("bgm") || lower_path.contains("背景音樂") {
                    material_type = "背景音樂 BGM".to_string();
                } else if lower_path.contains("ambient") || lower_path.contains("環境") {
                    material_type = "環境音".to_string();
                } else if lower_path.contains("game") || lower_path.contains("遊戲") {
                    material_type = "遊戲音樂".to_string();
                } else if lower_path.contains("soundtrack") || lower_path.contains("配樂") {
                    material_type = "影片配樂".to_string();
                } else if lower_path.contains("pure")
                    || lower_path.contains("純音樂")
                    || lower_path.contains("instrumental")
                {
                    material_type = "演奏／純音樂".to_string();
                } else if meta.duration_ms > 0 && meta.duration_ms < 10000 {
                    material_type = "音效 SFX".to_string();
                }

                // Auto-detect source
                let mut source = "個人收藏".to_string();
                let mut ai_tool = None;
                if lower_path.contains("suno") {
                    source = "AI 生成".to_string();
                    ai_tool = Some("Suno".to_string());
                } else if lower_path.contains("udio") {
                    source = "AI 生成".to_string();
                    ai_tool = Some("Udio".to_string());
                } else if lower_path.contains("record") || lower_path.contains("錄音") {
                    source = "自行錄製".to_string();
                } else if lower_path.contains("download") || lower_path.contains("下載") {
                    source = "網路下載".to_string();
                }

                let track = Track {
                    id: existing_state
                        .map(|s| s.id.clone())
                        .unwrap_or_else(|| Uuid::new_v4().to_string()),
                    title: meta.title,
                    artist: meta.artist,
                    album: meta.album,
                    album_artist: meta.album_artist,
                    track_number: meta.track_number,
                    track_total: meta.track_total,
                    disc_number: meta.disc_number,
                    disc_total: meta.disc_total,
                    release_year: meta.release_year,
                    release_date: meta.release_date,
                    duration_ms: meta.duration_ms,
                    file_path: path_str,
                    file_size: meta.file_size,
                    file_modified_time_ms: meta.file_modified_time_ms,
                    metadata_scanned_at: meta.metadata_scanned_at,
                    sha256: meta.sha256,
                    format: meta.format,
                    sample_rate: meta.sample_rate,
                    bit_depth: meta.bit_depth,
                    channels: meta.channels,
                    bitrate: meta.bitrate,
                    material_type,
                    source,
                    license_type: "個人使用".to_string(),
                    license_url: None,
                    license_proof: None,
                    ai_tool,
                    ai_prompt: None,
                    ai_date: None,
                    rating: 0,
                    notes: None,
                    status: "normal".to_string(),
                    primary_version_id: None,
                    waveform_data: None, // Set to None; real PCM decoding will populate this
                    cover_path: meta.cover_data_base64,
                    lyrics: meta.lyrics,
                    play_count: 0,
                    last_played_at: None,
                    created_at: now.clone(),
                    updated_at: now,
                    tags: Vec::new(),
                    is_favorite: false,
                };

                batch_tracks.push(track);
                if existing_state.is_some() {
                    batch_updated += 1;
                } else {
                    batch_added += 1;
                }

                if batch_tracks.len() >= BATCH_SIZE {
                    match db.insert_tracks_batch(&batch_tracks) {
                        Ok(()) => {
                            added += batch_added;
                            updated += batch_updated;
                        }
                        Err(e) => {
                            eprintln!("Database batch insert error: {}", e);
                            errors += batch_tracks.len();
                        }
                    }
                    batch_tracks.clear();
                    batch_added = 0;
                    batch_updated = 0;
                }
            }
            Err(e) => {
                eprintln!("Metadata extraction error for {:?}: {}", final_path, e);
                errors += 1;
            }
        }
    }

    // Flush any remaining tracks in final batch
    if !batch_tracks.is_empty() {
        match db.insert_tracks_batch(&batch_tracks) {
            Ok(()) => {
                added += batch_added;
                updated += batch_updated;
            }
            Err(e) => {
                eprintln!("Database final batch insert error: {}", e);
                errors += batch_tracks.len();
            }
        }
    }

    Ok(ScanProgress {
        total_files: total,
        processed_files: added + updated + errors,
        current_file: String::new(),
        added_count: added,
        updated_count: updated,
        error_count: errors,
        is_complete: true,
    })
}

pub fn verify_library_integrity(db: &Database) -> Result<(usize, usize, usize), String> {
    let tracks = db
        .get_tracks(None, None, None, None, None, None, None, None, None, None)
        .map_err(|e| format!("DB query error: {}", e))?;

    let mut intact = 0;
    let mut missing = 0;
    let mut modified = 0;

    let conn = db.lock_conn().map_err(|e| e.to_string())?;

    for track in tracks {
        let path = Path::new(&track.file_path);
        if !path.exists() {
            missing += 1;
            conn.execute(
                "UPDATE tracks SET status = 'missing' WHERE id = ?1",
                rusqlite::params![track.id],
            )
            .ok();
        } else {
            // Check file size & quick hash check
            if let Ok(current_sha) = calculate_sha256(path) {
                if current_sha != track.sha256 {
                    modified += 1;
                    conn.execute(
                        "UPDATE tracks SET status = 'unreadable' WHERE id = ?1",
                        rusqlite::params![track.id],
                    )
                    .ok();
                } else {
                    intact += 1;
                    if track.status != "normal" {
                        conn.execute(
                            "UPDATE tracks SET status = 'normal' WHERE id = ?1",
                            rusqlite::params![track.id],
                        )
                        .ok();
                    }
                }
            }
        }
    }

    drop(conn);
    db.invalidate_library_cache();
    Ok((intact, missing, modified))
}

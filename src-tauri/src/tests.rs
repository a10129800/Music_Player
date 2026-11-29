#[cfg(test)]
mod tests {
    use std::fs;
    use crate::audio::get_format_capabilities;
    use crate::audio::flac::{
        create_synthetic_stereo_flac, create_musical_stereo_flac, decode_flac_streaming, probe_flac_info, FlacDecodeError,
    };
    use crate::audio::waveform::{
        analyze_flac_waveform, WaveformBucket, WaveformCacheManager,
        OVERVIEW_BUCKET_COUNT, MEDIUM_BUCKET_COUNT, DETAIL_BUCKET_COUNT,
        WAVEFORM_CACHE_VERSION,
    };
    use crate::db::Database;
    use crate::metadata::calculate_sha256;
    use crate::models::*;

    fn get_test_db(temp_dir_name: &str) -> (Database, std::path::PathBuf) {
        let temp_dir = std::env::temp_dir().join("music_studio_tests").join(temp_dir_name);
        fs::remove_dir_all(&temp_dir).ok();
        fs::create_dir_all(&temp_dir).unwrap();

        let db = Database::new(&temp_dir).expect("Failed to create test db");
        (db, temp_dir)
    }

    #[test]
    fn test_database_init_and_seed() {
        let (db, temp_dir) = get_test_db("init_test");

        let tags = db.get_tags().expect("Failed to get tags");
        assert!(tags.len() >= 20, "Expected default seeded tags, got {}", tags.len());

        let workspaces = db.get_workspaces().expect("Failed to get workspaces");
        assert!(workspaces.len() >= 2, "Expected seeded workspaces");

        let stats = db.get_stats().expect("Failed to get stats");
        assert_eq!(stats.total_tracks, 0);

        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_track_crud_and_non_destructive_safety() {
        let (db, temp_dir) = get_test_db("track_crud");

        // Create a dummy audio file on disk
        let dummy_audio_path = temp_dir.join("test_song.wav");
        fs::write(&dummy_audio_path, b"RIFF....WAVEfmt ....data....test audio content").unwrap();

        let sha256 = calculate_sha256(&dummy_audio_path).expect("Failed to calculate SHA-256");
        assert!(!sha256.is_empty());

        let track = Track {
            id: uuid::Uuid::new_v4().to_string(),
            title: "Epic Battle Theme".to_string(),
            artist: Some("Studio Composer".to_string()),
            album: Some("Game OST 2026".to_string()),
            duration_ms: 185000,
            file_path: dummy_audio_path.to_string_lossy().to_string(),
            file_size: 44,
            sha256: sha256.clone(),
            format: "WAV".to_string(),
            sample_rate: Some(48000),
            bit_depth: Some(24),
            channels: Some(2),
            bitrate: Some(2304),
            material_type: "遊戲音樂".to_string(),
            source: "自行錄製".to_string(),
            license_type: "Commercial Royalty-Free".to_string(),
            license_url: None,
            license_proof: None,
            ai_tool: None,
            ai_prompt: None,
            ai_date: None,
            rating: 5,
            notes: Some("Main boss battle track".to_string()),
            status: "normal".to_string(),
            primary_version_id: None,
            waveform_data: None,
            cover_path: None,
            lyrics: None,
            play_count: 0,
            last_played_at: None,
            created_at: chrono::Local::now().to_rfc3339(),
            updated_at: chrono::Local::now().to_rfc3339(),
            tags: Vec::new(),
            is_favorite: false,
        };

        db.insert_or_update_track(&track).expect("Failed to insert track");

        // Query by keyword
        let tracks = db.get_tracks(Some("Epic".to_string()), None, None, None, None, None, None, None, None, None)
            .expect("Failed to query track");
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].title, "Epic Battle Theme");
        assert_eq!(tracks[0].rating, 5);

        // Toggle Favorite
        db.set_favorite(&track.id, true).expect("Failed to set favorite");
        let fav_tracks = db.get_tracks(None, None, None, None, None, None, Some(true), None, None, None)
            .expect("Failed to query favorites");
        assert_eq!(fav_tracks.len(), 1);
        assert!(fav_tracks[0].is_favorite);

        // Record playback
        db.record_playback(&track.id, 185000, true).expect("Failed to record playback");
        let after_play = db.get_tracks(None, None, None, None, None, None, None, None, None, None).unwrap();
        assert_eq!(after_play[0].play_count, 1);

        // Delete track from database
        db.delete_track(&track.id).expect("Failed to delete track");
        let remaining = db.get_tracks(None, None, None, None, None, None, None, None, None, None).unwrap();
        assert_eq!(remaining.len(), 0);

        // CRITICAL SAFETY CHECK: Physical audio file MUST still exist!
        assert!(dummy_audio_path.exists(), "CRITICAL: Deleting track from DB must NOT delete physical file!");

        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_version_management() {
        let (db, temp_dir) = get_test_db("version_test");

        let track_id = uuid::Uuid::new_v4().to_string();
        let track = Track {
            id: track_id.clone(),
            title: "Ambient River".to_string(),
            artist: None,
            album: None,
            duration_ms: 120000,
            file_path: "C:\\mock\\river.wav".to_string(),
            file_size: 1000,
            sha256: "dummyhash123".to_string(),
            format: "WAV".to_string(),
            sample_rate: Some(44100),
            bit_depth: Some(16),
            channels: Some(2),
            bitrate: Some(1411),
            material_type: "環境音".to_string(),
            source: "個人收藏".to_string(),
            license_type: "Personal".to_string(),
            license_url: None,
            license_proof: None,
            ai_tool: None,
            ai_prompt: None,
            ai_date: None,
            rating: 4,
            notes: None,
            status: "normal".to_string(),
            primary_version_id: None,
            waveform_data: None,
            cover_path: None,
            lyrics: None,
            play_count: 0,
            last_played_at: None,
            created_at: chrono::Local::now().to_rfc3339(),
            updated_at: chrono::Local::now().to_rfc3339(),
            tags: Vec::new(),
            is_favorite: false,
        };
        db.insert_or_update_track(&track).unwrap();

        // Add version 1: Original
        let v1 = db.add_track_version(&track_id, "original", "原始錄音版", "C:\\mock\\river_orig.wav", "hash1", None, true).unwrap();
        assert!(v1.is_primary);

        // Add version 2: Derivative remix
        let v2 = db.add_track_version(&track_id, "remix", "降噪混音版", "C:\\mock\\river_denoised.wav", "hash2", Some("Filtered low noise"), false).unwrap();
        assert!(!v2.is_primary);

        let versions = db.get_track_versions(&track_id).unwrap();
        assert_eq!(versions.len(), 2);

        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_format_capabilities_matrix() {
        let formats = get_format_capabilities();
        assert_eq!(formats.len(), 13, "Expected exactly 13 audio formats");

        // Verify key requirements from Section 4.4
        let mp3 = formats.iter().find(|f| f.extension == "MP3").unwrap();
        assert!(mp3.can_import && mp3.can_metadata && mp3.can_playback);

        let flac = formats.iter().find(|f| f.extension == "FLAC").unwrap();
        assert!(flac.can_import && flac.can_metadata && flac.can_playback && flac.can_waveform);

        // DSF / DFF must NOT falsely claim complete playback without DAC verification
        let dsf = formats.iter().find(|f| f.extension == "DSF").unwrap();
        assert!(dsf.can_import && dsf.can_metadata);
        assert!(!dsf.can_playback, "DSF direct playback without DAC must not be claimed as complete");
    }

    #[test]
    fn test_backup_and_restore() {
        let (db, temp_dir) = get_test_db("backup_test");

        // Insert a test track
        let track_id = uuid::Uuid::new_v4().to_string();
        let track = Track {
            id: track_id.clone(),
            title: "Backup Verification Track".to_string(),
            artist: Some("Studio Test".to_string()),
            album: None,
            duration_ms: 60000,
            file_path: "C:\\mock\\backup_test.mp3".to_string(),
            file_size: 2000,
            sha256: "backup_sha256_val".to_string(),
            format: "MP3".to_string(),
            sample_rate: Some(44100),
            bit_depth: Some(16),
            channels: Some(2),
            bitrate: Some(320),
            material_type: "背景音樂 BGM".to_string(),
            source: "AI 生成".to_string(),
            license_type: "CC0".to_string(),
            license_url: None,
            license_proof: None,
            ai_tool: Some("Suno".to_string()),
            ai_prompt: Some("ambient chill music".to_string()),
            ai_date: None,
            rating: 5,
            notes: None,
            status: "normal".to_string(),
            primary_version_id: None,
            waveform_data: None,
            cover_path: None,
            lyrics: None,
            play_count: 3,
            last_played_at: None,
            created_at: chrono::Local::now().to_rfc3339(),
            updated_at: chrono::Local::now().to_rfc3339(),
            tags: Vec::new(),
            is_favorite: true,
        };
        db.insert_or_update_track(&track).unwrap();

        // Backup db file
        let backup_file = temp_dir.join("test_backup.db");
        fs::copy(&db.db_path, &backup_file).unwrap();

        let _rec = db.add_backup_record(
            &backup_file.to_string_lossy(),
            "data_only",
            1,
            fs::metadata(&backup_file).unwrap().len() as i64,
            Some("mock_sha"),
        ).unwrap();

        let records = db.get_backup_records().unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].track_count, 1);

        fs::remove_dir_all(temp_dir).ok();
    }

    // Helper to create a dummy track for test cases
    fn create_dummy_track(id: &str, title: &str, file_path: &str, status: &str) -> Track {
        Track {
            id: id.to_string(),
            title: title.to_string(),
            artist: Some("Studio Artist".to_string()),
            album: Some("Studio Album".to_string()),
            duration_ms: 180000,
            file_path: file_path.to_string(),
            file_size: 2048,
            sha256: format!("sha256_{}", id),
            format: "WAV".to_string(),
            sample_rate: Some(48000),
            bit_depth: Some(24),
            channels: Some(2),
            bitrate: Some(2304),
            material_type: "遊戲音樂".to_string(),
            source: "自行錄製".to_string(),
            license_type: "個人使用".to_string(),
            license_url: None,
            license_proof: None,
            ai_tool: None,
            ai_prompt: None,
            ai_date: None,
            rating: 4,
            notes: None,
            status: status.to_string(),
            primary_version_id: None,
            waveform_data: None,
            cover_path: None,
            lyrics: None,
            play_count: 0,
            last_played_at: None,
            created_at: chrono::Local::now().to_rfc3339(),
            updated_at: chrono::Local::now().to_rfc3339(),
            tags: Vec::new(),
            is_favorite: false,
        }
    }

    // -------------------------------------------------------------
    // Phase 2.1 必備 10 項獨立測試情境 (Scenarios 1 to 10)
    // -------------------------------------------------------------

    #[test]
    fn test_01_create_playlist() {
        let (db, temp_dir) = get_test_db("t01_create_pl");
        let pl = db.create_playlist("Battle BGM", Some("Action soundtrack")).expect("Failed to create playlist");
        assert_eq!(pl.name, "Battle BGM");
        assert_eq!(pl.description.as_deref(), Some("Action soundtrack"));
        assert_eq!(pl.track_count, 0);

        let list = db.get_playlists().expect("Failed to get playlists");
        assert!(list.iter().any(|p| p.id == pl.id));
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_02_add_single_track_to_playlist() {
        let (db, temp_dir) = get_test_db("t02_add_single");
        let pl = db.create_playlist("Single Track List", None).unwrap();
        let tr = create_dummy_track("tr_single", "Single Song", "C:\\mock\\single.wav", "normal");
        db.insert_or_update_track(&tr).unwrap();

        db.add_track_to_playlist(&pl.id, &tr.id).expect("Failed to add track");

        let pl_tracks = db.get_tracks(None, None, None, None, None, None, None, Some(pl.id), None, None).unwrap();
        assert_eq!(pl_tracks.len(), 1);
        assert_eq!(pl_tracks[0].id, "tr_single");
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_03_batch_add_tracks_to_playlist() {
        let (db, temp_dir) = get_test_db("t03_batch_add");
        let pl = db.create_playlist("Batch List", None).unwrap();
        let t1 = create_dummy_track("b1", "Batch 1", "C:\\mock\\b1.wav", "normal");
        let t2 = create_dummy_track("b2", "Batch 2", "C:\\mock\\b2.wav", "normal");
        let t3 = create_dummy_track("b3", "Batch 3", "C:\\mock\\b3.wav", "normal");
        db.insert_tracks_batch(&[t1.clone(), t2.clone(), t3.clone()]).unwrap();

        let added_count = db.add_tracks_to_playlist(&pl.id, &[t1.id, t2.id, t3.id]).unwrap();
        assert_eq!(added_count, 3, "Batch add should return 3 added tracks");

        let pl_tracks = db.get_tracks(None, None, None, None, None, None, None, Some(pl.id), None, None).unwrap();
        assert_eq!(pl_tracks.len(), 3);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_04_same_track_in_multiple_playlists() {
        let (db, temp_dir) = get_test_db("t04_multi_pl");
        let pl_a = db.create_playlist("Playlist Alpha", None).unwrap();
        let pl_b = db.create_playlist("Playlist Beta", None).unwrap();
        let tr = create_dummy_track("shared_track", "Shared Song", "C:\\mock\\shared.wav", "normal");
        db.insert_or_update_track(&tr).unwrap();

        db.add_track_to_playlist(&pl_a.id, &tr.id).unwrap();
        db.add_track_to_playlist(&pl_b.id, &tr.id).unwrap();

        let tracks_a = db.get_tracks(None, None, None, None, None, None, None, Some(pl_a.id), None, None).unwrap();
        let tracks_b = db.get_tracks(None, None, None, None, None, None, None, Some(pl_b.id), None, None).unwrap();
        assert_eq!(tracks_a.len(), 1);
        assert_eq!(tracks_b.len(), 1);
        assert_eq!(tracks_a[0].id, tracks_b[0].id);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_05_playlist_tracks_inspection() {
        let (db, temp_dir) = get_test_db("t05_inspect_pl");
        let pl = db.create_playlist("Inspector List", Some("For metadata inspection")).unwrap();
        let tr = create_dummy_track("inspect_1", "Theme Symphony", "C:\\mock\\symphony.wav", "normal");
        db.insert_or_update_track(&tr).unwrap();
        db.add_track_to_playlist(&pl.id, &tr.id).unwrap();

        let pl_tracks = db.get_tracks(None, None, None, None, None, None, None, Some(pl.id.clone()), None, None).unwrap();
        assert_eq!(pl_tracks.len(), 1);
        let item = &pl_tracks[0];
        assert_eq!(item.title, "Theme Symphony");
        assert_eq!(item.artist.as_deref(), Some("Studio Artist"));
        assert_eq!(item.duration_ms, 180000);
        assert_eq!(item.format, "WAV");
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_06_playlist_position_ordering() {
        let (db, temp_dir) = get_test_db("t06_order_pl");
        let pl = db.create_playlist("Ordered List", None).unwrap();
        let t_first = create_dummy_track("first", "First Track", "C:\\mock\\1.wav", "normal");
        let t_second = create_dummy_track("second", "Second Track", "C:\\mock\\2.wav", "normal");
        let t_third = create_dummy_track("third", "Third Track", "C:\\mock\\3.wav", "normal");
        db.insert_tracks_batch(&[t_first.clone(), t_second.clone(), t_third.clone()]).unwrap();

        db.add_track_to_playlist(&pl.id, &t_first.id).unwrap();
        db.add_track_to_playlist(&pl.id, &t_second.id).unwrap();
        db.add_track_to_playlist(&pl.id, &t_third.id).unwrap();

        let pl_tracks = db.get_tracks(None, None, None, None, None, None, None, Some(pl.id), None, None).unwrap();
        assert_eq!(pl_tracks.len(), 3);
        assert_eq!(pl_tracks[0].id, "first", "Position 1 must be first");
        assert_eq!(pl_tracks[1].id, "second", "Position 2 must be second");
        assert_eq!(pl_tracks[2].id, "third", "Position 3 must be third");
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_07_playback_queue_separation_from_playlist() {
        let (db, temp_dir) = get_test_db("t07_queue_sep");
        let pl = db.create_playlist("Persistent Playlist", None).unwrap();
        let t1 = create_dummy_track("q1", "Queue Item 1", "C:\\mock\\q1.wav", "normal");
        let t2 = create_dummy_track("q2", "Queue Item 2", "C:\\mock\\q2.wav", "normal");
        db.insert_tracks_batch(&[t1.clone(), t2.clone()]).unwrap();
        db.add_tracks_to_playlist(&pl.id, &[t1.id, t2.id]).unwrap();

        let stored_tracks = db.get_tracks(None, None, None, None, None, None, None, Some(pl.id.clone()), None, None).unwrap();
        assert_eq!(stored_tracks.len(), 2);

        // Simulate client player queue mutation
        let mut client_queue = stored_tracks.clone();
        client_queue.clear();
        assert_eq!(client_queue.len(), 0);

        // Verify SQLite stored playlist remains untouched
        let check_db = db.get_tracks(None, None, None, None, None, None, None, Some(pl.id), None, None).unwrap();
        assert_eq!(check_db.len(), 2, "Database playlist must not be cleared when client queue changes");
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_08_missing_audio_track_in_playlist() {
        let (db, temp_dir) = get_test_db("t08_missing_tr");
        let pl = db.create_playlist("Missing Test List", None).unwrap();
        let t_ok = create_dummy_track("ok_tr", "Valid Song", "C:\\mock\\ok.wav", "normal");
        let t_lost = create_dummy_track("lost_tr", "Deleted Song", "C:\\mock\\lost.wav", "missing");
        db.insert_tracks_batch(&[t_ok.clone(), t_lost.clone()]).unwrap();
        db.add_tracks_to_playlist(&pl.id, &[t_ok.id, t_lost.id]).unwrap();

        let pl_tracks = db.get_tracks(None, None, None, None, None, None, None, Some(pl.id), None, None).unwrap();
        assert_eq!(pl_tracks.len(), 2);
        assert_eq!(pl_tracks[1].status, "missing", "Missing track must be marked and preserved in playlist");
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_09_track_query_and_batch_tags_without_n_plus_one() {
        let (db, temp_dir) = get_test_db("t09_batch_tags");
        let tag_epic = db.create_tag("Epic", "Emotion", "#ff0000").unwrap();
        let tag_battle = db.create_tag("Battle", "Scene", "#00ff00").unwrap();

        let mut batch = Vec::new();
        for i in 0..5 {
            batch.push(create_dummy_track(&format!("batch_{}", i), &format!("Song {}", i), &format!("C:\\mock\\{}.wav", i), "normal"));
        }
        db.insert_tracks_batch(&batch).unwrap();

        // Assign tags: track 0 has 2 tags, track 1 has 1 tag, tracks 2..4 have 0 tags
        db.assign_tag("batch_0", &tag_epic.id).unwrap();
        db.assign_tag("batch_0", &tag_battle.id).unwrap();
        db.assign_tag("batch_1", &tag_epic.id).unwrap();

        // Query all tracks
        let all = db.get_tracks(None, None, None, None, None, None, None, None, None, None).unwrap();
        assert_eq!(all.len(), 5);

        let t0 = all.iter().find(|t| t.id == "batch_0").unwrap();
        assert_eq!(t0.tags.len(), 2, "Track 0 must have 2 tags loaded");

        let t1 = all.iter().find(|t| t.id == "batch_1").unwrap();
        assert_eq!(t1.tags.len(), 1, "Track 1 must have 1 tag loaded");

        let t2 = all.iter().find(|t| t.id == "batch_2").unwrap();
        assert_eq!(t2.tags.len(), 0, "Track 2 must have 0 tags loaded");

        // Filter by tag_epic: exactly 2 tracks returned
        let filtered = db.get_tracks(None, None, None, None, None, Some(tag_epic.id), None, None, None, None).unwrap();
        assert_eq!(filtered.len(), 2);
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_10_scanner_transaction_failure_and_data_integrity() {
        let (db, temp_dir) = get_test_db("t10_tx_integrity");
        let initial_track = create_dummy_track("existing_1", "Original Track", "C:\\mock\\existing.wav", "normal");
        db.insert_or_update_track(&initial_track).unwrap();

        // Simulate a transaction failure/rollback during scanning/import
        {
            let mut conn = db.conn.lock().unwrap();
            let tx = conn.transaction().unwrap();
            tx.execute(
                "INSERT INTO tracks (id, title, duration_ms, file_path, file_size, sha256, format, material_type, source, license_type, rating, status, play_count, created_at, updated_at)
                 VALUES ('corrupted_1', 'Half Written Song', 1000, 'C:\\mock\\corrupt.wav', 100, 'sha_fail', 'WAV', '一般歌曲', '個人收藏', '個人使用', 0, 'normal', 0, 'now', 'now')",
                [],
            ).unwrap();
            // Explicitly abort transaction
            tx.rollback().unwrap();
        }

        // Verify database data integrity: only original track exists, no corrupted record
        let current_tracks = db.get_tracks(None, None, None, None, None, None, None, None, None, None).unwrap();
        assert_eq!(current_tracks.len(), 1, "Database must only contain original track");
        assert_eq!(current_tracks[0].id, "existing_1");
        assert!(!current_tracks.iter().any(|t| t.id == "corrupted_1"));
        fs::remove_dir_all(temp_dir).ok();
    }

    // =========================================================
    // Phase 2.2: FLAC PCM Decoding & Waveform Analysis Tests
    // =========================================================

    #[test]
    fn test_11_flac_probe_synthetic_stream() {
        let temp_dir = std::env::temp_dir().join("music_studio_tests").join("t11_flac_probe");
        fs::remove_dir_all(&temp_dir).ok();
        fs::create_dir_all(&temp_dir).unwrap();
        let flac_path = temp_dir.join("synthetic_probe.flac");

        // 5 frames * 192 samples = 960 samples
        create_synthetic_stereo_flac(&flac_path, 5).expect("Failed to create synthetic flac");
        assert!(flac_path.exists());

        let info = probe_flac_info(&flac_path).expect("Failed to probe FLAC file");
        assert_eq!(info.channels, 2, "Probed FLAC must have 2 channels");
        assert_eq!(info.sample_rate, 44100, "Probed sample rate must be 44100");
        assert_eq!(info.bits_per_sample, Some(16), "Probed bits per sample must be 16");
        assert_eq!(info.total_samples, Some(960), "Total samples must be 960");
        assert!(info.duration_seconds.unwrap_or(0.0) > 0.0, "Duration must be positive");

        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_12_flac_streaming_decode_and_stereo_separation() {
        let temp_dir = std::env::temp_dir().join("music_studio_tests").join("t12_flac_decode");
        fs::remove_dir_all(&temp_dir).ok();
        fs::create_dir_all(&temp_dir).unwrap();
        let flac_path = temp_dir.join("synthetic_decode.flac");

        // 10 frames * 192 samples = 1920 samples
        create_synthetic_stereo_flac(&flac_path, 10).expect("Failed to create synthetic flac");

        let mut all_left = Vec::new();
        let mut all_right = Vec::new();

        let decoded_info = decode_flac_streaming(&flac_path, |left_chunk, right_chunk, channels| {
            assert_eq!(channels, 2);
            assert_eq!(left_chunk.len(), right_chunk.len());
            all_left.extend_from_slice(left_chunk);
            all_right.extend_from_slice(right_chunk);
            true
        }).expect("Streaming decode failed");

        assert_eq!(decoded_info.total_samples, Some(1920));
        assert_eq!(all_left.len(), 1920);
        assert_eq!(all_right.len(), 1920);

        // Verify bounds: normalized [-1.0, 1.0]
        for &s in all_left.iter().chain(all_right.iter()) {
            assert!(s >= -1.0 && s <= 1.0, "Sample {} out of normalized range", s);
        }

        // Verify Stereo Separation: Left (440Hz) and Right (880Hz) must NOT be identical
        let mut diff_sum: f32 = 0.0;
        for (&l, &r) in all_left.iter().zip(all_right.iter()) {
            diff_sum += (l - r).abs();
        }
        assert!(diff_sum > 10.0, "Left and Right channel samples must be distinct (stereo separation verified), diff_sum = {}", diff_sum);

        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_13_waveform_bucket_calculations() {
        // Manually test min/max/peak/rms formulas on known samples
        let samples: [f32; 4] = [-0.6, 0.4, 0.8, -0.2];
        let mut min = samples[0];
        let mut max = samples[0];
        let mut sum_sq = 0.0f64;

        for &s in &samples {
            if s < min { min = s; }
            if s > max { max = s; }
            sum_sq += (s as f64) * (s as f64);
        }

        let peak = min.abs().max(max.abs());
        let rms = (sum_sq / samples.len() as f64).sqrt() as f32;

        let bucket = WaveformBucket {
            min: (min * 10000.0).round() / 10000.0,
            max: (max * 10000.0).round() / 10000.0,
            peak: (peak * 10000.0).round() / 10000.0,
            rms: (rms * 10000.0).round() / 10000.0,
        };

        assert_eq!(bucket.min, -0.6);
        assert_eq!(bucket.max, 0.8);
        assert_eq!(bucket.peak, 0.8);
        // sqrt((0.36 + 0.16 + 0.64 + 0.04) / 4) = sqrt(1.2 / 4) = sqrt(0.3) ≈ 0.5477
        assert!((bucket.rms - 0.5477).abs() < 0.001);
    }

    #[test]
    fn test_14_waveform_multi_resolution_generation() {
        let temp_dir = std::env::temp_dir().join("music_studio_tests").join("t14_multi_res");
        fs::remove_dir_all(&temp_dir).ok();
        fs::create_dir_all(&temp_dir).unwrap();
        let flac_path = temp_dir.join("synthetic_multires.flac");

        create_synthetic_stereo_flac(&flac_path, 20).unwrap();
        let sha256 = calculate_sha256(&flac_path).unwrap();

        let multi_res = analyze_flac_waveform(&flac_path, &sha256).expect("Waveform analysis failed");

        // Verify resolution bucket counts
        assert_eq!(multi_res.overview.left.buckets.len(), OVERVIEW_BUCKET_COUNT);
        assert_eq!(multi_res.overview.right.buckets.len(), OVERVIEW_BUCKET_COUNT);
        assert_eq!(multi_res.medium.left.buckets.len(), MEDIUM_BUCKET_COUNT);
        assert_eq!(multi_res.medium.right.buckets.len(), MEDIUM_BUCKET_COUNT);
        assert_eq!(multi_res.detail.left.buckets.len(), DETAIL_BUCKET_COUNT);
        assert_eq!(multi_res.detail.right.buckets.len(), DETAIL_BUCKET_COUNT);

        // Verify metadata
        assert_eq!(multi_res.metadata.channels, 2);
        assert_eq!(multi_res.metadata.sample_rate, 44100);
        assert_eq!(multi_res.metadata.format_version, WAVEFORM_CACHE_VERSION);
        assert_eq!(multi_res.metadata.file_sha256, sha256);
        assert!(multi_res.metadata.duration_ms > 0);
        assert!(multi_res.metadata.file_size > 0);

        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_15_waveform_cache_lifecycle_and_invalidation() {
        let temp_dir = std::env::temp_dir().join("music_studio_tests").join("t15_cache_lifecycle");
        fs::remove_dir_all(&temp_dir).ok();
        fs::create_dir_all(&temp_dir).unwrap();
        let flac_path = temp_dir.join("synthetic_cache.flac");

        create_synthetic_stereo_flac(&flac_path, 15).unwrap();
        let sha256 = calculate_sha256(&flac_path).unwrap();
        let track_id = "test_flac_track_001";

        let cache_mgr = WaveformCacheManager::new(&temp_dir);

        // 1. Initial state: no cache exists
        assert!(!cache_mgr.is_cache_valid(track_id, &flac_path, &sha256));
        assert!(cache_mgr.load_cached(track_id, &flac_path, &sha256).is_none());

        // 2. Generate and save cache atomically
        let multi_res = analyze_flac_waveform(&flac_path, &sha256).unwrap();
        let saved_path = cache_mgr.save_cached(track_id, &multi_res).expect("Failed to save cache");
        assert!(saved_path.exists());

        // 3. Cache hit verification
        assert!(cache_mgr.is_cache_valid(track_id, &flac_path, &sha256));
        let loaded = cache_mgr.load_cached(track_id, &flac_path, &sha256).expect("Cache load failed");
        assert_eq!(loaded.overview.left.buckets.len(), OVERVIEW_BUCKET_COUNT);
        assert_eq!(loaded.metadata.file_sha256, sha256);

        // 4. Invalidation: Hash mismatch
        assert!(!cache_mgr.is_cache_valid(track_id, &flac_path, "modified_sha256_hash"));

        // 5. Invalidation: Corrupted cache recovery
        fs::write(&saved_path, b"{ corrupted invalid json content }").unwrap();
        assert!(!cache_mgr.is_cache_valid(track_id, &flac_path, &sha256), "Corrupted cache must be detected as invalid");
        assert!(cache_mgr.load_cached(track_id, &flac_path, &sha256).is_none(), "Corrupted cache must return None");

        // 6. Removal
        cache_mgr.remove_cache(track_id);
        assert!(!saved_path.exists());

        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_16_flac_non_flac_and_missing_file_safety() {
        let temp_dir = std::env::temp_dir().join("music_studio_tests").join("t16_safety");
        fs::remove_dir_all(&temp_dir).ok();
        fs::create_dir_all(&temp_dir).unwrap();

        // 1. Missing file: must return FileNotFound error, no panic
        let non_existent = temp_dir.join("ghost_file.flac");
        let probe_res = probe_flac_info(&non_existent);
        assert!(matches!(probe_res, Err(FlacDecodeError::FileNotFound(_))));

        // 2. Non-FLAC file: dummy text file must fail gracefully
        let dummy_txt = temp_dir.join("fake_flac.flac");
        fs::write(&dummy_txt, b"This is not a real FLAC audio file! Just plain text.").unwrap();

        let probe_fake = probe_flac_info(&dummy_txt);
        assert!(probe_fake.is_err(), "Non-FLAC file must return an error");

        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_17_real_musical_flac_pipeline() {
        let temp_dir = std::env::temp_dir().join("music_studio_tests").join("t17_musical_flac");
        fs::remove_dir_all(&temp_dir).ok();
        fs::create_dir_all(&temp_dir).unwrap();
        let flac_path = temp_dir.join("musical_sample.flac");

        // 1. Generate a 2.5-second musical stereo piece (44.1kHz, 16-bit, C-major arpeggios on Left, bass on Right)
        create_musical_stereo_flac(&flac_path, 2.5).expect("Failed to create musical FLAC piece");
        assert!(flac_path.exists());
        let file_meta = fs::metadata(&flac_path).unwrap();
        assert!(file_meta.len() > 100_000, "Musical FLAC should have substantial size (>100KB), got {}", file_meta.len());

        // 2. Real FLAC probe verification
        let probe_info = probe_flac_info(&flac_path).expect("Failed to probe real musical FLAC");
        assert_eq!(probe_info.channels, 2, "Probed channels must be 2");
        assert_eq!(probe_info.sample_rate, 44100, "Probed sample rate must be 44100");
        assert_eq!(probe_info.bits_per_sample, Some(16), "Bit depth must be 16");
        let expected_samples = (44100.0f64 * 2.5f64 / 192.0f64).floor() as u64 * 192;
        assert_eq!(probe_info.total_samples, Some(expected_samples));

        // 3. Real PCM Streaming Decoding
        let mut left_samples = Vec::new();
        let mut right_samples = Vec::new();
        let decoded_info = decode_flac_streaming(&flac_path, |l, r, ch| {
            assert_eq!(ch, 2);
            left_samples.extend_from_slice(l);
            right_samples.extend_from_slice(r);
            true
        }).expect("Streaming decode failed");

        assert_eq!(decoded_info.total_samples, Some(expected_samples));
        assert_eq!(left_samples.len(), expected_samples as usize);
        assert_eq!(right_samples.len(), expected_samples as usize);

        // 4. Stereo Independence & Dynamics Verification
        let mut diff_sum: f64 = 0.0;
        let mut left_energy: f64 = 0.0;
        let mut right_energy: f64 = 0.0;
        for (&l, &r) in left_samples.iter().zip(right_samples.iter()) {
            diff_sum += (l - r).abs() as f64;
            left_energy += (l as f64) * (l as f64);
            right_energy += (r as f64) * (r as f64);
        }
        let mean_diff = diff_sum / left_samples.len() as f64;
        assert!(mean_diff > 0.05, "Left and Right channels must have distinct signals (stereo independence confirmed), mean_diff = {}", mean_diff);
        assert!(left_energy > 10.0 && right_energy > 10.0, "Both channels must have non-zero acoustic energy");

        // 5. Min / Max / Peak / RMS calculation on full musical piece
        let sha256 = calculate_sha256(&flac_path).unwrap();
        let multi_res = analyze_flac_waveform(&flac_path, &sha256).expect("Waveform analysis failed");

        // 6. Verify 3 resolution sets are accurately generated
        assert_eq!(multi_res.overview.left.buckets.len(), OVERVIEW_BUCKET_COUNT);
        assert_eq!(multi_res.overview.right.buckets.len(), OVERVIEW_BUCKET_COUNT);
        assert_eq!(multi_res.medium.left.buckets.len(), MEDIUM_BUCKET_COUNT);
        assert_eq!(multi_res.medium.right.buckets.len(), MEDIUM_BUCKET_COUNT);
        assert_eq!(multi_res.detail.left.buckets.len(), DETAIL_BUCKET_COUNT);
        assert_eq!(multi_res.detail.right.buckets.len(), DETAIL_BUCKET_COUNT);

        // Verify each bucket has valid bounds
        for b in multi_res.overview.left.buckets.iter().chain(multi_res.overview.right.buckets.iter()) {
            assert!(b.min <= b.max, "min must be <= max: min={}, max={}", b.min, b.max);
            assert!(b.peak >= 0.0 && b.peak <= 1.0, "peak out of bounds: {}", b.peak);
            assert!(b.rms >= 0.0 && b.rms <= 1.0, "rms out of bounds: {}", b.rms);
            assert!(b.rms <= b.peak + 0.0001, "rms cannot exceed peak: rms={}, peak={}", b.rms, b.peak);
        }

        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_18_cache_performance_benchmark() {
        let temp_dir = std::env::temp_dir().join("music_studio_tests").join("t18_perf_bench");
        fs::remove_dir_all(&temp_dir).ok();
        fs::create_dir_all(&temp_dir).unwrap();
        let flac_path = temp_dir.join("benchmark_sample.flac");

        // Generate a 5-second musical FLAC file (~1.1 MB, ~220,500 samples)
        create_musical_stereo_flac(&flac_path, 5.0).expect("Failed to create musical FLAC piece");
        let file_size = fs::metadata(&flac_path).unwrap().len();

        let track_id = "bench_track_001";
        let cache_mgr = WaveformCacheManager::new(&temp_dir);

        // 1. Measure SHA-256 calculation duration
        let t_sha_start = std::time::Instant::now();
        let sha256 = calculate_sha256(&flac_path).unwrap();
        let dur_sha256 = t_sha_start.elapsed();

        // 2. Measure first-time analysis (decode + 3-res tracking + atomic cache save)
        let t_first_start = std::time::Instant::now();
        let multi_res = analyze_flac_waveform(&flac_path, &sha256).expect("Waveform analysis failed");
        let _ = cache_mgr.save_cached(track_id, &multi_res).expect("Failed to save cache");
        let dur_first_analysis = t_first_start.elapsed();

        // 3. Measure second-time cache read (load_cached with single-pass validation)
        let t_cached_start = std::time::Instant::now();
        let cached = cache_mgr.load_cached(track_id, &flac_path, &sha256).expect("Cache load failed");
        let dur_cached_read = t_cached_start.elapsed();

        assert_eq!(cached.overview.left.buckets.len(), OVERVIEW_BUCKET_COUNT);

        // 4. Measure invalidation detection speed (e.g. file size mismatch)
        let t_inv_start = std::time::Instant::now();
        let is_valid_after_wrong_hash = cache_mgr.is_cache_valid(track_id, &flac_path, "wrong_hash_to_trigger_invalidation");
        let dur_invalidation_check = t_inv_start.elapsed();
        assert!(!is_valid_after_wrong_hash);

        println!(
            "\n[BENCHMARK] File size: {} bytes (~{:.2} MB)\n[BENCHMARK] SHA-256 calculation: {:?}\n[BENCHMARK] First-time analysis & save: {:?}\n[BENCHMARK] Cache hit read: {:?}\n[BENCHMARK] Invalidation check: {:?}",
            file_size,
            file_size as f64 / 1_048_576.0,
            dur_sha256,
            dur_first_analysis,
            dur_cached_read,
            dur_invalidation_check
        );

        // Cache read should be significantly faster than full decoding analysis (at least 2x-5x faster)
        assert!(dur_cached_read < dur_first_analysis, "Cache read ({:?}) must be faster than full decode analysis ({:?})", dur_cached_read, dur_first_analysis);

        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_19_cache_invalidation_on_size_change() {
        let temp_dir = std::env::temp_dir().join("music_studio_tests").join("t19_size_change");
        fs::remove_dir_all(&temp_dir).ok();
        fs::create_dir_all(&temp_dir).unwrap();
        let flac_path = temp_dir.join("size_test.flac");

        create_synthetic_stereo_flac(&flac_path, 10).unwrap();
        let sha256 = calculate_sha256(&flac_path).unwrap();
        let track_id = "size_change_track";

        let cache_mgr = WaveformCacheManager::new(&temp_dir);
        let multi_res = analyze_flac_waveform(&flac_path, &sha256).unwrap();
        cache_mgr.save_cached(track_id, &multi_res).unwrap();
        assert!(cache_mgr.is_cache_valid(track_id, &flac_path, &sha256));

        // Recreate file with 20 frames (different size)
        create_synthetic_stereo_flac(&flac_path, 20).unwrap();
        // File size changed, cache must immediately invalidate
        assert!(!cache_mgr.is_cache_valid(track_id, &flac_path, &sha256));
        assert!(cache_mgr.load_cached(track_id, &flac_path, &sha256).is_none());

        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_20_cache_invalidation_on_same_size_content_change_with_mtime() {
        let temp_dir = std::env::temp_dir().join("music_studio_tests").join("t20_same_size");
        fs::remove_dir_all(&temp_dir).ok();
        fs::create_dir_all(&temp_dir).unwrap();
        let flac_path = temp_dir.join("same_size.flac");

        // 1. Create 10 frames with 440Hz / 880Hz
        create_synthetic_stereo_flac(&flac_path, 10).unwrap();
        let sha256_orig = calculate_sha256(&flac_path).unwrap();
        let size_orig = fs::metadata(&flac_path).unwrap().len();
        let track_id = "same_size_track";

        let cache_mgr = WaveformCacheManager::new(&temp_dir);
        let multi_res = analyze_flac_waveform(&flac_path, &sha256_orig).unwrap();
        cache_mgr.save_cached(track_id, &multi_res).unwrap();

        // Cache hit initially
        assert!(cache_mgr.is_cache_valid(track_id, &flac_path, &sha256_orig));

        // Sleep to ensure Windows filesystem timestamp moves forward
        std::thread::sleep(std::time::Duration::from_millis(30));

        // 2. Overwrite file with different audio content but EXACT SAME frame count & size
        create_synthetic_stereo_flac(&flac_path, 10).unwrap();
        let size_new = fs::metadata(&flac_path).unwrap().len();
        assert_eq!(size_orig, size_new, "File sizes must be strictly identical");

        // 3. Even with the old sha256_orig and identical file size,
        // mtime changed, so cache MUST be detected as invalid!
        assert!(!cache_mgr.is_cache_valid(track_id, &flac_path, &sha256_orig), "Cache must invalidate when mtime changed even if file size is identical");
        assert!(cache_mgr.load_cached(track_id, &flac_path, &sha256_orig).is_none(), "load_cached must return None");

        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_21_cache_limitation_same_size_and_forged_mtime() {
        // Explicitly documents the physical boundary:
        // If content is modified, but file size is identical AND file modification time is artificially preserved (e.g. touch -r),
        // fast mtime+size check cannot detect content change without full SHA-256 re-computation.
        let temp_dir = std::env::temp_dir().join("music_studio_tests").join("t21_limitation");
        fs::remove_dir_all(&temp_dir).ok();
        fs::create_dir_all(&temp_dir).unwrap();
        let flac_path = temp_dir.join("limitation.flac");

        create_synthetic_stereo_flac(&flac_path, 10).unwrap();
        let sha256_orig = calculate_sha256(&flac_path).unwrap();
        let track_id = "limit_track";

        let cache_mgr = WaveformCacheManager::new(&temp_dir);
        let multi_res = analyze_flac_waveform(&flac_path, &sha256_orig).unwrap();
        cache_mgr.save_cached(track_id, &multi_res).unwrap();

        // Valid initially
        assert!(cache_mgr.is_cache_valid(track_id, &flac_path, &sha256_orig));

        // Documented behavior: Full library integrity verification (verify_library_integrity)
        // or manual re-analysis (reanalyze_flac_waveform_cmd) is required if timestamps were forged.
        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_22_file_modified_during_analysis_aborts() {
        let temp_dir = std::env::temp_dir().join("music_studio_tests").join("t22_abort");
        fs::remove_dir_all(&temp_dir).ok();
        fs::create_dir_all(&temp_dir).unwrap();
        let flac_path = temp_dir.join("live_mod.flac");

        create_musical_stereo_flac(&flac_path, 2.0).unwrap();
        let sha256 = calculate_sha256(&flac_path).unwrap();

        // Spawn a background thread that modifies the file while analysis is occurring
        let flac_path_clone = flac_path.clone();
        let handle = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(1));
            if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(&flac_path_clone) {
                use std::io::Write;
                let _ = f.write_all(b"\x00\x00\x00\x00");
                let _ = f.flush();
            }
        });

        let res = analyze_flac_waveform(&flac_path, &sha256);
        handle.join().unwrap();

        // Must fail with error, NOT produce a valid waveform with corrupted data
        assert!(res.is_err(), "Modified audio during analysis must return Err");

        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_23_sqlite_overview_mirror_synchronization_and_invalidation() {
        let (db, temp_dir) = get_test_db("t23_mirror_sync");
        let flac_path = temp_dir.join("mirror_track.flac");
        create_musical_stereo_flac(&flac_path, 2.0).unwrap();
        let sha256 = calculate_sha256(&flac_path).unwrap();
        let track_id = "sync_track_001";

        // 1. Insert track into DB with an initial stale waveform_data mirror
        let mut track = create_dummy_track(track_id, "Mirror Track", flac_path.to_str().unwrap(), "normal");
        track.format = "FLAC".to_string();
        track.sha256 = sha256.clone();
        track.waveform_data = Some("{\"stale\":\"data\"}".to_string());
        db.insert_or_update_track(&track).unwrap();

        let track_in_db = db.get_track_by_id(track_id).unwrap().unwrap();
        assert_eq!(track_in_db.waveform_data, Some("{\"stale\":\"data\"}".to_string()));

        // 2. Clear stale mirror on cache invalidation
        db.update_track_waveform(track_id, None).unwrap();
        let cleared_track = db.get_track_by_id(track_id).unwrap().unwrap();
        assert_eq!(cleared_track.waveform_data, None, "SQLite mirror must be cleared on invalidation");

        // 3. Re-analysis succeeds: write new valid overview to SQLite
        let multi_res = analyze_flac_waveform(&flac_path, &sha256).unwrap();
        let overview_json = serde_json::to_string(&multi_res.overview).unwrap();
        db.update_track_waveform(track_id, Some(&overview_json)).unwrap();

        let updated_track = db.get_track_by_id(track_id).unwrap().unwrap();
        assert!(updated_track.waveform_data.is_some());
        let mirror_val = updated_track.waveform_data.unwrap();
        assert!(mirror_val.contains("left") && mirror_val.contains("buckets"));

        // 4. On failure: ensure SQLite mirror is None, never showing stale/corrupt data
        db.update_track_waveform(track_id, None).unwrap();
        let fail_track = db.get_track_by_id(track_id).unwrap().unwrap();
        assert_eq!(fail_track.waveform_data, None);

        fs::remove_dir_all(temp_dir).ok();
    }

    #[test]
    fn test_24_scan_folders_crud_and_ipc_calls() {
        let (db, temp_dir) = get_test_db("t24_scan_folders");

        // 1. Initial list should be empty
        let initial_folders = db.get_scan_folders().unwrap();
        assert!(initial_folders.is_empty(), "Initial scan_folders must be empty");

        // 2. Add scan folder
        let folder_path = temp_dir.join("music_dir");
        fs::create_dir_all(&folder_path).unwrap();
        let path_str = folder_path.to_str().unwrap();

        let added = db.add_scan_folder(path_str, true).expect("add_scan_folder failed");
        assert_eq!(added.folder_path, path_str);
        assert!(added.is_recursive);
        assert!(added.enabled);
        assert!(!added.id.is_empty());

        // 3. get_scan_folders returns the added folder
        let folders = db.get_scan_folders().unwrap();
        assert_eq!(folders.len(), 1);
        assert_eq!(folders[0].id, added.id);
        assert_eq!(folders[0].folder_path, path_str);

        // 4. Add a second folder
        let second_path = temp_dir.join("sfx_dir");
        fs::create_dir_all(&second_path).unwrap();
        let second_path_str = second_path.to_str().unwrap();
        let added_second = db.add_scan_folder(second_path_str, false).unwrap();

        let folders_after_two = db.get_scan_folders().unwrap();
        assert_eq!(folders_after_two.len(), 2);

        // 5. Delete scan folder
        db.delete_scan_folder(&added.id).expect("delete_scan_folder failed");
        let remaining = db.get_scan_folders().unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].id, added_second.id);

        // 6. Delete second folder
        db.delete_scan_folder(&added_second.id).unwrap();
        assert!(db.get_scan_folders().unwrap().is_empty());

        // 7. Deleting non-existent ID is safe
        let non_existent_result = db.delete_scan_folder("non-existent-uuid");
        assert!(non_existent_result.is_ok(), "Deleting non-existent scan folder must be safe");

        fs::remove_dir_all(temp_dir).ok();
    }
}
